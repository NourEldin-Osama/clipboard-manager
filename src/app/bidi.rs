//! Showing right-to-left (Arabic) text correctly.
//!
//! egui shapes Arabic letters (joining, ligatures) but places text runs left to
//! right and wraps in logical order. So for any text containing RTL characters:
//! lines are broken here, and each line is laid out in display order with the
//! Unicode bidi algorithm. Inside a right-to-left run every word gets its own
//! section, in reverse, because egui also splits a run wherever the font changes
//! (an Arabic word, then a space from the Latin font, …) and keeps those pieces
//! in logical order.
//!
//! Text without RTL characters takes egui's normal path.

use std::cell::RefCell;
use std::ops::Range;
use std::sync::Arc;

use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{Galley, Pos2, Rect, Ui};
use unicode_bidi::{BidiClass, Direction, Level, ParagraphBidiInfo};

use super::view::READING_WIDTH;

use super::*;

thread_local! {
    /// Arabic text drawn in this frame: display order to reading order
    /// (see `read_in_reading_order`).
    static DRAWN: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}

/// Starts a frame's list of Arabic text drawn.
pub(super) fn forget_drawn() {
    DRAWN.with(|drawn| drawn.borrow_mut().clear());
}

/// Gives screen readers this viewport's Arabic text in reading order.
/// egui names a widget by the text it shows, which is in display order
/// here, so a screen reader read the words reversed. While no screen
/// reader listens, egui builds no accessibility tree and this does nothing.
pub(super) fn read_in_reading_order(ctx: &egui::Context) {
    type Fix = (egui::Id, Option<String>, Option<String>);
    let fixes: Vec<Fix> = ctx.viewport(|v| {
        let Some(state) = &v.this_pass.accesskit_state else {
            return Vec::new();
        };
        DRAWN.with(|drawn| {
            let drawn = drawn.borrow();
            let logical = |text: Option<&str>| text.and_then(|t| drawn.get(t)).cloned();
            state
                .nodes
                .iter()
                // A label's text is its value; other widgets' is their label.
                .map(|(id, node)| (*id, logical(node.label()), logical(node.value())))
                .filter(|(_, label, value)| label.is_some() || value.is_some())
                .collect()
        })
    });
    for (id, label, value) in fixes {
        ctx.accesskit_node_builder(id, |node| {
            if let Some(label) = label {
                node.set_label(label);
            }
            if let Some(value) = value {
                node.set_value(value);
            }
        });
    }
}

pub(super) fn is_rtl_char(c: char) -> bool {
    matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF)
}

pub(super) fn has_rtl(s: &str) -> bool {
    s.chars().any(is_rtl_char)
}

/// Direction of a paragraph from its first strong letter; `fallback` when it has none.
pub(super) fn starts_rtl(s: &str, fallback: bool) -> bool {
    match unicode_bidi::get_base_direction(s) {
        Direction::Rtl => true,
        Direction::Ltr => false,
        Direction::Mixed => fallback,
    }
}

/// Unicode's direction isolates: invisible marks around a part of a line
/// that keeps its own direction, left to right or right to left, and the
/// mark that ends the part. egui draws them as nothing.
const LTR_ISOLATE: char = '\u{2066}';
const RTL_ISOLATE: char = '\u{2067}';
const ISOLATE_END: char = '\u{2069}';

/// `text` as a part of a line that keeps its own direction: that of its
/// first letter, or the window's when it has none. A name or a value
/// beside Arabic then doesn't run into the words and numbers around it.
pub(super) fn isolate(text: &str) -> String {
    let start = if starts_rtl(text, crate::i18n::rtl()) {
        RTL_ISOLATE
    } else {
        LTR_ISOLATE
    };
    format!("{start}{text}{ISOLATE_END}")
}

/// `text` as a part of a line that reads left to right, whatever its
/// first letter: an address, a link or a file path. `isolate` takes the
/// window's direction for a part with no letters, and in Arabic an
/// address such as `[::1]:8080` then showed its parts out of order.
pub(crate) fn left_to_right(text: &str) -> String {
    format!("{LTR_ISOLATE}{text}{ISOLATE_END}")
}

fn mirror(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        c => c,
    }
}

/// Appends one line (no newlines) in display order. `marks` are highlighted byte ranges.
fn append_line(
    job: &mut LayoutJob,
    line: &str,
    rtl: bool,
    plain: &TextFormat,
    hl: &TextFormat,
    marks: &[(usize, usize)],
) {
    if line.is_empty() {
        return;
    }
    let info = ParagraphBidiInfo::new(line, Some(if rtl { Level::rtl() } else { Level::ltr() }));
    let (levels, runs) = info.visual_runs(0..line.len());
    let is_hl = |at: usize| marks.iter().any(|&(a, b)| at >= a && at < b);
    let fmt = |at: usize| if is_hl(at) { hl } else { plain };
    for run in runs {
        if !levels[run.start].is_rtl() {
            // Left-to-right run: egui handles it; split only where highlighting changes.
            let (mut start, mut cur) = (run.start, is_hl(run.start));
            for (i, _) in line[run.clone()].char_indices() {
                let i = i + run.start;
                if is_hl(i) != cur {
                    job.append(&line[start..i], 0.0, fmt(start).clone());
                    (start, cur) = (i, !cur);
                }
            }
            job.append(&line[start..run.end], 0.0, fmt(start).clone());
            continue;
        }
        // Right-to-left run: the pieces go in reverse. A word is highlighted
        // whole when a mark covers any of it: egui shapes each piece alone, so
        // the letters of a word in two pieces would come apart.
        let pieces = rtl_pieces(line, run.clone());
        let covered =
            |piece: &Range<usize>| marks.iter().any(|&(a, b)| a < piece.end && piece.start < b);
        for (piece, s) in pieces.into_iter().rev() {
            let format = if covered(&piece) { hl } else { plain };
            job.append(&s, 0.0, format.clone());
        }
    }
}

/// The pieces of the right-to-left run `run` of `line`, in reading order,
/// each with its byte range in `line`: words (letters plus combining marks)
/// stay whole and are shaped right to left by egui; everything else is one
/// char at a time, mirrored. They are shown in reverse.
pub(super) fn rtl_pieces(line: &str, run: Range<usize>) -> Vec<(Range<usize>, String)> {
    let mut pieces: Vec<(Range<usize>, String)> = Vec::new();
    let mut word = String::new();
    let mut word_at = run.start;
    for (i, c) in line[run.clone()]
        .char_indices()
        .map(|(i, c)| (i + run.start, c))
    {
        let joins = is_rtl_char(c) || unicode_bidi::bidi_class(c) == BidiClass::NSM;
        if joins {
            if word.is_empty() {
                word_at = i;
            }
            word.push(c);
        } else {
            if !word.is_empty() {
                pieces.push((word_at..i, std::mem::take(&mut word)));
            }
            pieces.push((i..i + c.len_utf8(), mirror(c).to_string()));
        }
    }
    if !word.is_empty() {
        pieces.push((word_at..run.end, word));
    }
    pieces
}

/// Greedy word wrap of one paragraph into lines that fit `width`.
/// Fast-paths single-line paragraphs and binary-searches overlong word breaks.
fn wrap(ui: &Ui, text: &str, font: &FontId, width: f32) -> Vec<String> {
    let measure = |s: &str| {
        ui.fonts_mut(|f| {
            f.layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE)
                .size()
                .x
        })
    };
    let trimmed = text.trim_end();
    if trimmed.is_empty() || measure(trimmed) <= width {
        return vec![trimmed.to_string()];
    }
    let words: Vec<&str> = text.split_inclusive(' ').collect();
    let mut lines = Vec::new();
    let mut wi = 0;
    while wi < words.len() {
        let mut line = words[wi].to_string();
        wi += 1;
        if measure(line.trim_end()) > width {
            // Single word wider than the line: break by characters with binary search.
            while measure(line.trim_end()) > width && line.chars().count() > 1 {
                let mut bounds: Vec<usize> = line.char_indices().map(|(i, _)| i).collect();
                bounds.push(line.len());
                let (mut lo, mut hi) = (1usize, bounds.len() - 1);
                let mut best = 1usize;
                while lo <= hi {
                    let mid = (lo + hi) / 2;
                    if measure(&line[..bounds[mid]]) <= width {
                        best = mid;
                        lo = mid + 1;
                    } else if mid == 0 {
                        break;
                    } else {
                        hi = mid - 1;
                    }
                }
                let cut = bounds[best];
                lines.push(line[..cut].to_string());
                line = line[cut..].to_string();
            }
            if wi < words.len() {
                // Continue packing subsequent words onto the remainder of the broken word.
                let mut candidate = line.clone();
                while wi < words.len() {
                    let next_len = candidate.len();
                    candidate.push_str(words[wi]);
                    if measure(candidate.trim_end()) <= width {
                        line.push_str(words[wi]);
                        wi += 1;
                    } else {
                        candidate.truncate(next_len);
                        break;
                    }
                }
            }
            lines.push(line.trim_end().to_string());
            continue;
        }
        // Binary search the furthest word index that fits on this line.
        let mut lo = wi;
        let mut hi = words.len();
        let mut best = wi;
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            let mut probe = line.clone();
            for w in &words[wi..mid] {
                probe.push_str(w);
            }
            if measure(probe.trim_end()) <= width {
                best = mid;
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        for w in &words[wi..best] {
            line.push_str(w);
        }
        wi = best;
        lines.push(line.trim_end().to_string());
    }
    lines
}

const MAX_BIDI_CACHE: usize = 512;

#[derive(Clone, Hash, PartialEq, Eq)]
struct LinesCacheKey {
    text_hash: u64,
    terms_hash: u64,
    width_q: u32,
    font_size_q: u32,
    font_family: u8,
    color: [u8; 4],
    highlight: [u8; 4],
    strong: [u8; 4],
    max_rows: usize,
    rtl_override: Option<bool>,
    ui_rtl: bool,
    ppp_q: u32,
}

/// The lines of a text as egui lays them out. The laid out lines themselves
/// (`Galley`) are never kept from one frame to the next: they say where each
/// letter is in the font texture, and egui draws that texture again when the
/// theme changes or the texture is nearly full. egui keeps its own copy of
/// them, which it drops then.
struct LinesCacheEntry {
    text: String,
    terms: Vec<String>,
    jobs: Vec<(LayoutJob, bool)>,
}

#[derive(Clone, Hash, PartialEq, Eq)]
struct BalanceCacheKey {
    text_hash: u64,
    width_q: u32,
    font_size_q: u32,
    font_family: u8,
    ppp_q: u32,
}

thread_local! {
    static LINES_CACHE: RefCell<HashMap<LinesCacheKey, LinesCacheEntry>> =
        RefCell::new(HashMap::new());
    static BALANCE_CACHE: RefCell<HashMap<BalanceCacheKey, (String, f32)>> =
        RefCell::new(HashMap::new());
}

fn font_family_tag(font: &FontId) -> u8 {
    match font.family {
        egui::FontFamily::Proportional => 0,
        egui::FontFamily::Monospace => 1,
        egui::FontFamily::Name(_) => 2,
    }
}

fn hash_terms(terms: &[String]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for t in terms {
        h ^= crate::store::fnv1a(t.as_bytes());
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Laid-out lines of `text`, at most `max_rows` (the last ends in "…" when cut),
/// each with whether it reads right to left.
#[allow(clippy::too_many_arguments)]
/// `rtl` fixes the direction of every paragraph; `None` takes each one's from
/// its first letter.
pub(super) fn lines(
    ui: &Ui,
    text: &str,
    terms: &[String],
    font: FontId,
    color: Color32,
    highlight: Color32,
    width: f32,
    max_rows: usize,
    rtl: Option<bool>,
) -> Vec<(Arc<Galley>, bool)> {
    let strong_color = ui.visuals().strong_text_color();
    let cacheable = !matches!(font.family, egui::FontFamily::Name(_));
    let key = cacheable.then(|| LinesCacheKey {
        text_hash: crate::store::fnv1a(text.as_bytes()),
        terms_hash: hash_terms(terms),
        width_q: (width * 2.0).round() as u32,
        font_size_q: (font.size * 10.0).round() as u32,
        font_family: font_family_tag(&font),
        color: color.to_array(),
        highlight: highlight.to_array(),
        strong: strong_color.to_array(),
        max_rows,
        rtl_override: rtl,
        ui_rtl: crate::i18n::rtl(),
        ppp_q: (ui.pixels_per_point() * 100.0).round() as u32,
    });
    if let Some(ref k) = key {
        let hit = LINES_CACHE.with(|cache| {
            let cache = cache.borrow();
            cache
                .get(k)
                .filter(|e| e.text == text && e.terms.as_slice() == terms)
                .map(|e| e.jobs.clone())
        });
        if let Some(jobs) = hit {
            return lay_out(ui, jobs);
        }
    }
    let plain = TextFormat {
        font_id: font.clone(),
        color,
        ..Default::default()
    };
    // Hits are drawn in the strong text colour, which reads on the tint even
    // where the rest of the line is gray.
    let hl = TextFormat {
        background: highlight,
        color: strong_color,
        ..plain.clone()
    };
    let mut out: Vec<(String, bool)> = Vec::new();
    for para in text.split('\n') {
        let rtl = rtl.unwrap_or_else(|| starts_rtl(para, crate::i18n::rtl()));
        out.extend(wrap(ui, para, &font, width).into_iter().map(|l| (l, rtl)));
        if out.len() > max_rows {
            break;
        }
    }
    if out.len() > max_rows {
        out.truncate(max_rows.max(1));
        // Shorten the last line until it fits with an ellipsis, using binary search.
        if let Some((last, _)) = out.last_mut() {
            let fits = |s: &str| {
                ui.fonts_mut(|f| {
                    f.layout_no_wrap(format!("{s}…"), font.clone(), color)
                        .size()
                        .x
                }) <= width
            };
            if !fits(last) {
                let mut bounds: Vec<usize> = last.char_indices().map(|(i, _)| i).collect();
                bounds.push(last.len());
                let (mut lo, mut hi) = (0usize, bounds.len() - 1);
                let mut best = 0usize;
                while lo <= hi {
                    let mid = (lo + hi) / 2;
                    if fits(&last[..bounds[mid]]) {
                        best = mid;
                        lo = mid + 1;
                    } else if mid == 0 {
                        break;
                    } else {
                        hi = mid - 1;
                    }
                }
                last.truncate(bounds[best]);
            }
            last.push('…');
        }
    }
    let jobs: Vec<(LayoutJob, bool)> = out
        .into_iter()
        .map(|(l, rtl)| {
            let marks = crate::search::find_words(&l, terms);
            let mut job = LayoutJob::default();
            append_line(&mut job, &l, rtl, &plain, &hl, &marks);
            job.wrap = TextWrapping {
                max_width: f32::INFINITY,
                ..Default::default()
            };
            (job, rtl)
        })
        .collect();
    if let Some(k) = key {
        LINES_CACHE.with(|cache| {
            let mut cache = cache.borrow_mut();
            if cache.len() >= MAX_BIDI_CACHE {
                cache.clear();
            }
            cache.insert(
                k,
                LinesCacheEntry {
                    text: text.to_string(),
                    terms: terms.to_vec(),
                    jobs: jobs.clone(),
                },
            );
        });
    }
    lay_out(ui, jobs)
}

/// Each of `jobs` laid out, with its direction.
fn lay_out(ui: &Ui, jobs: Vec<(LayoutJob, bool)>) -> Vec<(Arc<Galley>, bool)> {
    ui.fonts_mut(|f| {
        jobs.into_iter()
            .map(|(job, rtl)| (f.layout_job(job), rtl))
            .collect()
    })
}

/// Paints lines from `lines` from the top of `rect`, each against its own edge
/// (right for right-to-left), or all against the right edge when `right` is set.
pub(super) fn paint(
    p: &egui::Painter,
    rect: Rect,
    lines: Vec<(Arc<Galley>, bool)>,
    color: Color32,
    right: Option<bool>,
    gap: f32,
) {
    let mut y = rect.top();
    for (g, rtl) in lines {
        let h = g.size().y;
        let x = if right.unwrap_or(rtl) {
            rect.right() - g.size().x
        } else {
            rect.left()
        };
        p.galley(Pos2::new(x, y), g, color);
        y += h + gap;
    }
}

/// Single-line (or newline-separated) text in display order, for labels and buttons.
pub(super) fn job(text: &str, font: FontId, color: Color32) -> LayoutJob {
    let plain = TextFormat {
        font_id: font,
        color,
        ..Default::default()
    };
    let mut job = LayoutJob::default();
    let ui_rtl = crate::i18n::rtl();
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            job.append("\n", 0.0, plain.clone());
        }
        append_line(
            &mut job,
            line,
            starts_rtl(line, ui_rtl),
            &plain,
            &plain,
            &[],
        );
    }
    if job.text != text {
        DRAWN.with(|drawn| {
            drawn
                .borrow_mut()
                .insert(job.text.clone(), text.to_string())
        });
    }
    job
}

/// A wrapped paragraph as a widget: Arabic breaks into lines in reading order
/// and lines up on the right.
pub(super) fn paragraph(ui: &mut Ui, text: &str, font: FontId, color: Color32) -> egui::Response {
    let width = ui.available_width();
    block(ui, text, font, color, width, 0.0)
}

/// A paragraph as `paragraph` lays it out, its lines evened out: when it
/// takes more than one line in the width it has, it is laid out at the
/// narrowest width that keeps as many lines, so they come out about equally
/// long and the last isn't one short word.
pub(super) fn balanced(ui: &mut Ui, text: &str, font: FontId, color: Color32) -> egui::Response {
    let width = balanced_width(ui, text, &font, ui.available_width());
    block(ui, text, font, color, width, 0.0)
}

/// How many widths `balanced_width` tries at most.
const BALANCE_TRIES: usize = 8;

/// The narrowest width, at most `width`, at which `text` wraps into as many
/// lines as at `width`; `width` itself when each of its paragraphs fits on
/// one line, which measures nothing `lines` doesn't. It halves the range
/// between a width too narrow and one that keeps the lines, and a try that
/// keeps them narrows to its widest line, where they wrap the same. egui
/// keeps what it laid out, so frames after the first lay out nothing new.
fn balanced_width(ui: &Ui, text: &str, font: &FontId, width: f32) -> f32 {
    let key = (!matches!(font.family, egui::FontFamily::Name(_))).then(|| BalanceCacheKey {
        text_hash: crate::store::fnv1a(text.as_bytes()),
        width_q: (width * 2.0).round() as u32,
        font_size_q: (font.size * 10.0).round() as u32,
        font_family: font_family_tag(font),
        ppp_q: (ui.pixels_per_point() * 100.0).round() as u32,
    });
    if let Some(ref k) = key {
        let hit = BALANCE_CACHE.with(|cache| {
            cache
                .borrow()
                .get(k)
                .filter(|(cached, _)| cached == text)
                .map(|(_, w)| *w)
        });
        if let Some(w) = hit {
            return w;
        }
    }
    let measure = |s: &str| {
        ui.fonts_mut(|f| {
            f.layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE)
                .size()
                .x
        })
    };
    let result = if text.split('\n').all(|p| measure(p.trim_end()) <= width) {
        width
    } else {
        // How many lines `text` takes at `w`, and how wide the widest is.
        let wrapped = |w: f32| {
            let lines: Vec<String> = text
                .split('\n')
                .flat_map(|p| wrap(ui, p, font, w))
                .collect();
            let widest = lines.iter().map(|l| measure(l)).fold(0.0, f32::max);
            (lines.len(), widest)
        };
        let (count, mut wide) = wrapped(width);
        // The text shared out over that many lines, less a space at each
        // break: anything narrower takes more lines.
        let whole: f32 = text.split('\n').map(|p| measure(p.trim_end())).sum();
        let mut narrow = whole / count as f32 - font.size;
        for _ in 0..BALANCE_TRIES {
            if wide - narrow <= 1.0 {
                break;
            }
            let middle = (narrow + wide) / 2.0;
            let (lines, widest) = wrapped(middle);
            if lines <= count {
                wide = widest;
            } else {
                narrow = middle;
            }
        }
        wide
    };
    if let Some(k) = key {
        BALANCE_CACHE.with(|cache| {
            let mut cache = cache.borrow_mut();
            if cache.len() >= 256 {
                cache.clear();
            }
            cache.insert(k, (text.to_string(), result));
        });
    }
    result
}

/// An item's own text to read, as a paragraph: lines at most about 70
/// characters wide, with a little room between them, on the side its first
/// letter reads from, so English content lines up on the left in Arabic too.
pub(super) fn content(ui: &mut Ui, text: &str, font: FontId, color: Color32) -> egui::Response {
    let width = ui.available_width().min(font.size * READING_WIDTH);
    let gap = (font.size * 0.2).round();
    let rtl = starts_rtl(text, crate::i18n::rtl());
    block_on(ui, text, font, color, width, gap, rtl)
}

/// Like `content`, highlighting `terms` with `hit` background and returning
/// the rect of the first line containing a match (for auto-scrolling).
pub(super) fn content_highlighted(
    ui: &mut Ui,
    text: &str,
    terms: &[String],
    font: FontId,
    color: Color32,
    hit: Color32,
) -> Option<Rect> {
    let width = ui.available_width().min(font.size * READING_WIDTH);
    let gap = (font.size * 0.2).round();
    let rtl = starts_rtl(text, crate::i18n::rtl());
    let laid = lines(ui, text, terms, font, color, hit, width, usize::MAX, None);
    let first_hit_idx = laid.iter().position(|(g, _)| {
        g.job
            .sections
            .iter()
            .any(|s| s.format.background != Color32::TRANSPARENT)
    });
    let gaps = gap * laid.len().saturating_sub(1) as f32;
    let h: f32 = laid.iter().map(|(g, _)| g.size().y).sum::<f32>() + gaps;
    let (whole, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::hover());
    let rect = if rtl {
        Rect::from_min_max(Pos2::new(whole.right() - width, whole.top()), whole.max)
    } else {
        Rect::from_min_size(whole.min, Vec2::new(width, h))
    };
    let mut hit_rect = None;
    if let Some(target_idx) = first_hit_idx {
        let mut y = rect.top();
        for (i, (g, _)) in laid.iter().enumerate() {
            if i == target_idx {
                hit_rect = Some(Rect::from_min_size(
                    Pos2::new(rect.left(), y),
                    Vec2::new(rect.width(), g.size().y),
                ));
                break;
            }
            y += g.size().y + gap;
        }
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    paint(ui.painter(), rect, laid, color, Some(rtl), gap);
    hit_rect
}

fn block(
    ui: &mut Ui,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
    gap: f32,
) -> egui::Response {
    block_on(ui, text, font, color, width, gap, crate::i18n::rtl())
}

/// Code or a command wrapped to the width there is, its lines starting at
/// the left in Arabic too, as a terminal shows it.
pub(crate) fn code_paragraph(ui: &mut Ui, text: &str, font: FontId, color: Color32) {
    let width = ui.available_width();
    block_on(ui, text, font, color, width, 0.0, false);
}

/// A block of lines on the right side when `rtl`, else on the left.
fn block_on(
    ui: &mut Ui,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
    gap: f32,
    rtl: bool,
) -> egui::Response {
    let lines = lines(
        ui,
        text,
        &[],
        font,
        color,
        Color32::TRANSPARENT,
        width,
        usize::MAX,
        None,
    );
    let gaps = gap * lines.len().saturating_sub(1) as f32;
    let h: f32 = lines.iter().map(|(g, _)| g.size().y).sum::<f32>() + gaps;
    let (whole, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::hover());
    let rect = if rtl {
        Rect::from_min_max(Pos2::new(whole.right() - width, whole.top()), whole.max)
    } else {
        Rect::from_min_size(whole.min, Vec2::new(width, h))
    };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    paint(ui.painter(), rect, lines, color, Some(rtl), gap);
    resp
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::view::size;

    /// The names a screen reader gets for one frame of `draw`.
    fn spoken(draw: impl FnMut(&mut Ui)) -> Vec<String> {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut output = ctx.run_ui(egui::RawInput::default(), draw);
        // The font atlas upload no renderer takes here.
        output.textures_delta.clear();
        let update = output.platform_output.accesskit_update.expect("a tree");
        update
            .nodes
            .iter()
            .flat_map(|(_, node)| [node.label(), node.value()])
            .flatten()
            .map(str::to_string)
            .collect()
    }

    /// Where each letter of `text`'s lines is in the font texture: as `lines`
    /// gives them, and as egui has them now.
    fn letters_in_texture(ui: &Ui, text: &str) -> [Vec<egui::epaint::text::UvRect>; 2] {
        let font = FontId::proportional(size::SMALL);
        let (color, none) = (Color32::GRAY, Color32::TRANSPARENT);
        let laid_out = lines(ui, text, &[], font, color, none, 200.0, usize::MAX, None);
        let places = |galley: &Galley| -> Vec<_> {
            let rows = galley.rows.iter();
            rows.flat_map(|row| row.glyphs.iter().map(|glyph| glyph.uv_rect))
                .collect()
        };
        let given = laid_out.iter().flat_map(|(line, _)| places(line));
        let now = laid_out
            .iter()
            .flat_map(|(line, _)| places(&ui.fonts_mut(|f| f.layout_job((*line.job).clone()))));
        [given.collect(), now.collect()]
    }

    /// egui draws its letters again, in other places of the font texture,
    /// when the theme changes and when the texture is nearly full. Lines
    /// kept from before then showed pieces of other letters.
    #[test]
    fn lines_follow_the_letters_in_the_font_texture() {
        const TEXT: &str = "The theme changes at once, here and in the popup.";
        const OTHERS: &str = "ZYXWVUTSRQPONMLKJIHGFEDCBA0123456789";
        let input = || egui::RawInput {
            max_texture_side: Some(1024),
            ..Default::default()
        };
        let write = |ui: &Ui, size: f32| {
            let font = FontId::proportional(size);
            ui.fonts_mut(|f| f.layout_no_wrap(OTHERS.to_string(), font, Color32::GRAY));
        };
        let check = |ctx: &egui::Context, when: &str| {
            let mut letters = [Vec::new(), Vec::new()];
            let _ = crate::test_ui::frame(ctx, input(), |ui| {
                letters = letters_in_texture(ui, TEXT);
            });
            let [given, now] = letters;
            assert!(!given.is_empty(), "{when}: no letters");
            assert_eq!(given, now, "{when}");
        };
        let ctx = crate::test_ui::window();
        ctx.set_theme(egui::Theme::Dark);
        let _ = crate::test_ui::frame(&ctx, input(), |ui| write(ui, size::BODY));
        check(&ctx, "at first");

        ctx.set_theme(egui::Theme::Light);
        check(&ctx, "in the other theme");
        ctx.set_theme(egui::Theme::Dark);
        let _ = crate::test_ui::frame(&ctx, input(), |ui| write(ui, size::TITLE));
        check(&ctx, "back in the first theme");

        let _ = crate::test_ui::frame(&ctx, input(), |ui| {
            for size in 80..90 {
                write(ui, size as f32);
            }
        });
        check(&ctx, "after the texture was full");
    }

    #[test]
    fn screen_readers_get_arabic_in_reading_order() {
        let text = "سجل الحافظة";
        let font = FontId::proportional(size::BODY);
        let shown = job(text, font.clone(), Color32::WHITE).text;
        assert_ne!(shown, text, "drawn in display order");
        let names = spoken(|ui| {
            forget_drawn();
            ui.label(job(text, font.clone(), Color32::WHITE));
            let _ = ui.button(job(text, font.clone(), Color32::WHITE));
            read_in_reading_order(ui.ctx());
        });
        assert_eq!(names.iter().filter(|n| *n == text).count(), 2, "{names:?}");
        assert!(!names.contains(&shown), "{names:?}");
    }

    /// A part set apart keeps its own direction beside Arabic: a colour's
    /// "#" stays before its digits, a Latin tag's before its word, and a
    /// program's name doesn't take in the hint after it. Each line as
    /// drawn, from the left, without the invisible marks.
    #[test]
    fn a_part_keeps_its_own_direction() {
        let plain = TextFormat::default();
        let shown = |text: &str, rtl: bool| -> String {
            let mut job = LayoutJob::default();
            append_line(&mut job, text, rtl, &plain, &plain, &[]);
            let marks = [LTR_ISOLATE, RTL_ISOLATE, ISOLATE_END];
            job.text.chars().filter(|c| !marks.contains(c)).collect()
        };
        let color = format!("لون · {}", isolate("#5865F2"));
        assert_eq!(shown(&color, true), "#5865F2 · لون");
        let tagged = format!("{}  ·  {}", isolate("#work"), isolate("مرحبا بكم"));
        assert_eq!(shown(&tagged, true), "بكم مرحبا  ·  #work");
        assert_eq!(shown(&tagged, false), "#work  ·  بكم مرحبا");
        let skipped = [isolate("من Visual Studio Code"), isolate("sk-…6789")].join(" · ");
        assert_eq!(shown(&skipped, true), "sk-…6789 · Visual Studio Code من");
    }

    /// Whether `text`, laid out as a label lays it out, shows `value`
    /// whole: its characters in their own order, left to right, in one
    /// unbroken run. egui draws a laid-out line in the order of its text.
    fn shows_whole(text: &str, value: &str) -> bool {
        job(text, FontId::proportional(size::SMALL), Color32::WHITE)
            .text
            .contains(value)
    }

    /// In Arabic, an address or a file path inside the three messages that
    /// name one keeps its characters in their own order, left to right,
    /// in one run. Set apart by its first letter, or not at all, an
    /// address with no letters such as `[::1]:8080` came apart.
    fn check_addresses_read_left_to_right() {
        let path = r"C:\Users\Public\AppData\Roaming\clipboard-manager\data\history.redb.old";
        for value in ["[::1]:8080", "127.0.0.1:18080", path] {
            let sentences = [
                crate::net::ServerError::Unreachable {
                    url: value.to_string(),
                    reason: String::new(),
                }
                .text(),
                t!("status-connecting", host = left_to_right(value)),
                t!("error-history-moved-aside", file = left_to_right(value)),
            ];
            for sentence in &sentences {
                assert!(has_rtl(sentence), "{sentence}");
                assert!(shows_whole(sentence, value), "{value} in {sentence}");
            }
        }
        let address = "[::1]:8080";
        for set_apart in [address.to_string(), isolate(address)] {
            let sentence = t!("status-connecting", host = set_apart);
            assert!(
                !shows_whole(&sentence, address),
                "the test sees the fault: {sentence}"
            );
        }
    }

    crate::test_ui::arabic_test_pair!(
        only_arabic: addresses_read_left_to_right_in_arabic_sentences,
        addresses_read_left_to_right_in_arabic,
        check_addresses_read_left_to_right
    );

    use crate::test_ui::window;

    /// How wide `text` is on one line in `font`.
    fn width_of(ctx: &egui::Context, text: &str, font: &FontId) -> f32 {
        let mut width = 0.0;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            width = ui.fonts_mut(|f| {
                f.layout_no_wrap(text.into(), font.clone(), Color32::WHITE)
                    .size()
                    .x
            });
        });
        output.textures_delta.clear();
        width
    }

    /// The lines `draw` painted in a column `width` wide, top to bottom.
    fn painted_lines(ctx: &egui::Context, width: f32, mut draw: impl FnMut(&mut Ui)) -> Vec<Rect> {
        let column = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(width, 400.0));
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(column), |ui| draw(ui));
        });
        output.textures_delta.clear();
        let mut lines: Vec<Rect> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text.galley.rect.translate(text.pos.to_vec2())),
                _ => None,
            })
            .collect();
        lines.sort_by(|a, b| a.top().total_cmp(&b.top()));
        lines
    }

    /// "Reads the words in screenshots and photos, so search finds them"
    /// in a column where it wraps into two lines, "them" alone on the
    /// second: balanced, it keeps two lines and the second is at least half
    /// as wide as the first. An Arabic line that wraps the same way is
    /// balanced the same way. The lines start on the window's reading side,
    /// and a line that fits on one line is laid out as before.
    fn check_balanced_lines() {
        let ctx = window();
        let font = FontId::proportional(size::SMALL);
        let start = |at: Rect, width: f32| {
            if crate::i18n::rtl() {
                at.right() - (20.0 + width)
            } else {
                at.left() - 20.0
            }
        };
        for (text, last_word) in [
            (
                "Reads the words in screenshots and photos, so search finds them",
                "them",
            ),
            ("يقرأ الكلمات في لقطات الشاشة والصور، ليجدها البحث", "البحث"),
        ] {
            // Just wide enough for all but the last word.
            let rest = text.trim_end_matches(last_word).trim_end();
            let width = width_of(&ctx, rest, &font) + 1.0;
            let plain = painted_lines(&ctx, width, |ui| {
                paragraph(ui, text, font.clone(), Color32::GRAY);
            });
            assert_eq!(plain.len(), 2, "{text}: {plain:?}");
            assert!(
                plain[1].width() < plain[0].width() / 2.0,
                "{text}: {plain:?}"
            );
            let even = painted_lines(&ctx, width, |ui| {
                balanced(ui, text, font.clone(), Color32::GRAY);
            });
            assert_eq!(even.len(), 2, "{text}: {even:?}");
            assert!(even[1].width() >= even[0].width() / 2.0, "{text}: {even:?}");
            for line in &even {
                assert!(start(*line, width).abs() <= 0.5, "{text}: {line:?}");
            }
        }
        let fits = "Keeps running in the tray";
        let plain = painted_lines(&ctx, 300.0, |ui| {
            paragraph(ui, fits, font.clone(), Color32::GRAY);
        });
        let even = painted_lines(&ctx, 300.0, |ui| {
            balanced(ui, fits, font.clone(), Color32::GRAY);
        });
        assert_eq!(plain.len(), 1, "{plain:?}");
        assert_eq!(even, plain);
    }

    crate::test_ui::arabic_test_pair!(
        a_wrapped_line_is_balanced,
        a_wrapped_line_is_balanced_right_to_left,
        a_wrapped_line_is_balanced_in_arabic,
        check_balanced_lines
    );

    /// The parts of `text` that `lines` highlights for `search`, on one
    /// line wide enough for all of it.
    fn highlighted_parts(ctx: &egui::Context, text: &str, search: &str) -> Vec<String> {
        let highlight = Color32::YELLOW;
        let words = crate::app::view::search_words(search);
        let mut parts = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let font = FontId::proportional(size::BODY);
            let laid_out = lines(
                ui,
                text,
                &words,
                font,
                Color32::WHITE,
                highlight,
                2000.0,
                1,
                None,
            );
            for (galley, _) in laid_out {
                let job = &galley.job;
                for section in job.sections.iter() {
                    if section.format.background == highlight {
                        let range = section.byte_range.start.0..section.byte_range.end.0;
                        parts.push(job.text[range].to_string());
                    }
                }
            }
        });
        // The font atlas upload no renderer takes here.
        output.textures_delta.clear();
        parts
    }

    /// A search word in an Arabic word, however its letters were typed,
    /// highlights the whole word: egui shapes each piece of a line alone,
    /// so a word in two pieces would come apart. A Latin word in the same
    /// line is highlighted only where it matches, as before.
    #[test]
    fn a_found_arabic_word_is_highlighted_whole() {
        let ctx = window();
        let lit = |text: &str, search: &str| highlighted_parts(&ctx, text, search);
        assert_eq!(lit("موعد الاجتماع غدا", "إجتماع"), ["الاجتماع"]);
        assert_eq!(lit("محضر الإجتماع", "اجتماع"), ["الإجتماع"]);
        assert_eq!(lit("كتاب عربي", "عربى"), ["عربي"]);
        assert_eq!(lit("مُحَمَّد علي", "محمد"), ["مُحَمَّد"]);
        assert_eq!(lit("ملف report.pdf", "port"), ["port"]);
        assert!(lit("موعد الاجتماع غدا", "").is_empty());
    }

    #[test]
    fn a_word_wider_than_the_line_is_broken_wherever_it_comes() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let font = FontId::proportional(size::SMALL);
            let path = r"(D:\clipboard-manager\target\run\debug\clipboard-manager.part);";
            for text in [path.to_string(), format!("can't be written {path} by hand")] {
                let lines = wrap(ui, &text, &font, 120.0);
                for line in &lines {
                    let width = ui.fonts_mut(|f| {
                        f.layout_no_wrap(line.clone(), font.clone(), Color32::WHITE)
                            .size()
                            .x
                    });
                    assert!(width <= 120.0, "{line:?} is {width} wide, in {lines:?}");
                }
                assert_eq!(lines.concat().replace(' ', ""), text.replace(' ', ""));
            }
        });
        // The font atlas upload no renderer takes here.
        output.textures_delta.clear();
    }

    #[test]
    fn lines_cache_hits_and_invalidates() {
        let ctx = window();
        let text = "مرحبا بالعالم من الاختبار";
        let font = FontId::proportional(size::BODY);
        let run = |width: f32, terms: &[String]| {
            let mut ptr = std::ptr::null();
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let a = lines(
                    ui,
                    text,
                    terms,
                    font.clone(),
                    Color32::WHITE,
                    Color32::YELLOW,
                    width,
                    4,
                    None,
                );
                ptr = Arc::as_ptr(&a[0].0);
            });
            out.textures_delta.clear();
            ptr
        };
        let p0 = run(300.0, &[]);
        let p1 = run(300.0, &[]);
        assert_eq!(p0, p1, "same key hits cache and reuses Galley Arc");
        let p2 = run(300.0, &["مرحبا".to_string()]);
        assert_ne!(p1, p2, "changing terms invalidates cache entry");
        let p3 = run(80.0, &[]);
        assert_ne!(p0, p3, "changing width invalidates cache entry");
    }
}
