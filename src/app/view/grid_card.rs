//! Card layout measurement, rich card painting, and tag chip painting.

use super::*;
use crate::app::programs::Program;
use crate::code_colors::Colored;

/// How tall a color card's full-width banner swatch is.
pub(super) const COLOR_BANNER_H: f32 = 44.0;

/// Header height above a code card's inset surface, and padding inside it.
pub(super) const CODE_HEADER_H: f32 = 20.0;
pub(super) const CODE_SURFACE_PAD: f32 = space::SMALL;

/// How many lines a link card's site and the rest of its address take at
/// most.
const SITE_LINES: usize = 2;
const ADDRESS_LINES: usize = 3;

/// Height of the OCR match strip shown on image cards during search.
pub(super) const OCR_STRIP_H: f32 = 24.0;

/// How tall a card is when cards are as tall as their content (D69): its
/// content as `paint_card` lays it out in a card `card_w` wide, with the
/// tags row when it has tags and the footer. A picture's card is at least
/// as tall as a card with one line of text; no card is taller than
/// `tallest`, and longer text is cut there.
pub(super) fn fitted_height(
    ui: &Ui,
    it: &Item,
    by_meaning: bool,
    card_w: f32,
    tallest: f32,
) -> f32 {
    let probe = Rect::from_min_size(Pos2::ZERO, Vec2::new(card_w, tallest));
    let most = below_name(ui, it, card_body(probe, rows_below(it, by_meaning)));
    let around = probe.height() - most.height();
    let body = if it.kind == Kind::Image {
        let picture = if it.width > 0 && it.height > 0 {
            (most.width() * it.height as f32 / it.width as f32).min(it.height as f32 * 2.0)
        } else {
            80.0
        };
        picture.max(line_height(ui, &FontId::proportional(size::BODY)))
    } else if it.kind == Kind::Text && color_in(&it.text).is_some() {
        color_content_height(ui)
    } else if it.kind == Kind::Text && path_in(&it.text).is_some() {
        // The icon, then the name and the folder, as `paint_lines` puts them.
        PATH_ICON
            + PATH_ICON_GAP
            + line_height(ui, &FontId::proportional(size::LARGE))
            + LINE_GAP
            + line_height(ui, &FontId::proportional(size::SMALL))
    } else if is_code(it) {
        let extra = CODE_HEADER_H + space::TINY + 2.0 * CODE_SURFACE_PAD;
        let line_h = line_height(ui, &FontId::monospace(size::CONTROL));
        let inner = Vec2::new(
            (most.width() - 2.0 * CODE_SURFACE_PAD).max(40.0),
            (most.height() - extra).max(line_h),
        );
        let (lines, _) = card_text(ui, it, &[], inner, None);
        extra + lines.iter().map(|(g, _)| g.size().y).sum::<f32>()
    } else if it.kind == Kind::Link {
        let (site, address) = link_text(ui, it, &[], most.size());
        let height = |lines: &[Arc<egui::Galley>]| lines.iter().map(|g| g.size().y).sum::<f32>();
        let gap = if address.is_empty() { 0.0 } else { LINE_GAP };
        height(&site) + gap + height(&address)
    } else {
        let (lines, _) = card_text(ui, it, &[], most.size(), None);
        lines.iter().map(|(g, _)| g.size().y).sum()
    };
    around + body.min(most.height())
}

/// Room around a card's content, and beside its tags and footer.
pub(super) const CARD_PADDING: f32 = 16.0;

/// Between a card's content and its tags row or footer.
pub(super) const BELOW_CONTENT: f32 = 4.0;

/// The icon of a card that shows a path, and the room below it.
pub(super) const PATH_ICON: f32 = 28.0;
pub(super) const PATH_ICON_GAP: f32 = 10.0;

/// Between the lines of a color's or a path's card.
pub(super) const LINE_GAP: f32 = 2.0;

/// How tall a color card's content is: its banner swatch plus the conversion
/// and copy row underneath it.
pub(super) fn color_content_height(ui: &Ui) -> f32 {
    let other_way = line_height(ui, &FontId::proportional(size::SMALL)).max(22.0);
    COLOR_BANNER_H + space::SMALL + other_way
}

/// Where a card's content goes in `rect`: inside its padding, above its
/// `rows` (its tags, its meaning chip) and its footer.
pub(super) fn card_body(rect: Rect, rows: usize) -> Rect {
    let rows = rows as f32 * TAG_ROW;
    Rect::from_min_max(
        rect.min + Vec2::splat(CARD_PADDING),
        Pos2::new(
            rect.right() - CARD_PADDING,
            rect.bottom() - CARD_FOOTER - rows - BELOW_CONTENT,
        ),
    )
}

/// The part of a card's `body` its content gets: all of it, or what the
/// line of the item's name leaves.
fn below_name(ui: &Ui, it: &Item, body: Rect) -> Rect {
    if it.name.is_none() {
        return body;
    }
    let name_height = line_height(ui, &semibold(size::BODY)) + space::TINY;
    body.with_min_y((body.top() + name_height).min(body.bottom()))
}

/// The rows a card of `it` has between its content and its footer: its
/// tags when it has some, and the meaning chip above them when Smart
/// search found it `by_meaning`.
pub(super) fn rows_below(it: &Item, by_meaning: bool) -> usize {
    usize::from(!it.tags.is_empty()) + usize::from(by_meaning)
}

/// The height of one line of text in `font`, as egui lays it out: on whole
/// pixels, so at the screen's scale.
pub(super) fn line_height(ui: &Ui, font: &FontId) -> f32 {
    ui.fonts_mut(|f| f.layout_no_wrap(String::new(), font.clone(), Color32::WHITE))
        .size()
        .y
}

/// How many lines of `font` fit in `height`, at least one.
pub(super) fn lines_that_fit(ui: &Ui, font: &FontId, height: f32) -> usize {
    // egui puts lines on whole pixels but sizes text in steps of 1/32 of a
    // point, so the height of some lines is not quite that many times one
    // line's: half a point over counts every line of a height laid out
    // for them. A line can then go past `height` by that much, which the
    // room below a card's text takes.
    ((height + 0.5) / line_height(ui, font)).floor().max(1.0) as usize
}

/// Builds the up-to-14-line excerpt for a text card, centering around the
/// first search match when the opening lines don't contain it.
pub(super) fn text_card_excerpt(full: &str, terms: &[String]) -> String {
    let first: String = full
        .lines()
        .take(14)
        .collect::<Vec<_>>()
        .join("\n")
        .chars()
        .take(900)
        .collect();
    if terms.is_empty() || !crate::search::find_words(&first, terms).is_empty() {
        return first;
    }
    let Some(&(byte_start, _)) = crate::search::find_words(full, terms).first() else {
        return first;
    };
    let match_line = full[..byte_start].bytes().filter(|&b| b == b'\n').count();
    let start_line = match_line.saturating_sub(1);
    let body: String = full
        .lines()
        .skip(start_line)
        .take(14)
        .collect::<Vec<_>>()
        .join("\n")
        .chars()
        .take(900)
        .collect();
    if start_line > 0 {
        format!("…\n{body}")
    } else {
        body
    }
}

/// A link as its card shows it in `size`: the site, and under it as many
/// lines of the address as fit whole, none for a site's first page. As rows
/// show it, without https:// and www., letters decoded.
fn link_text(
    ui: &Ui,
    it: &Item,
    terms: &[String],
    size: Vec2,
) -> (Vec<Arc<egui::Galley>>, Vec<Arc<egui::Galley>>) {
    let v = ui.visuals();
    let width = size.x;
    let whole = content_title(it);
    let site_end = whole.find(['/', '?', '#']).unwrap_or(whole.len());
    let (site, address) = whole.split_at(site_end);
    // Under a name the site is the second thing to read.
    let site_size = if it.name.is_none() {
        size::LARGE
    } else {
        size::BODY
    };
    let font = FontId::proportional(site_size);
    let site = text_lines(ui, site, terms, font, v.hyperlink_color, width, SITE_LINES);
    if matches!(address, "" | "/") {
        return (site, Vec::new());
    }
    let font = FontId::proportional(size::SMALL);
    let color = v.weak_text_color();
    let site_height: f32 = site.iter().map(|line| line.size().y).sum();
    let left = size.y - site_height - LINE_GAP;
    let fitting = ((left + 0.5) / line_height(ui, &font)).floor().max(0.0) as usize;
    if fitting == 0 {
        return (site, Vec::new());
    }
    let lines = fitting.min(ADDRESS_LINES);
    let address = text_lines(ui, address, terms, font, color, width, lines);
    (site, address)
}

/// The text of a card as it is drawn in `size`: as `card_text` lays it out,
/// but a short text in the largest size all of it fits in, so a card as
/// tall as a picture beside it isn't left mostly empty. A card is still
/// only as tall as the text needs in its usual size (`fitted_height`).
fn drawn_card_text(
    ui: &Ui,
    it: &Item,
    terms: &[String],
    size: Vec2,
    colored: Option<&Colored>,
) -> (Vec<(Arc<egui::Galley>, bool)>, Color32) {
    if is_short_text(it) && words_fit(ui, &it.text, size.x) {
        // Laid out once, with every line, as this runs in every frame.
        let whole = Vec2::new(size.x, f32::INFINITY);
        let (lines, color) = card_text_in(ui, it, terms, whole, colored, size::TITLE);
        let height: f32 = lines.iter().map(|(g, _)| g.size().y).sum();
        if height <= size.y + 0.5 {
            return (lines, color);
        }
    }
    card_text(ui, it, terms, size, colored)
}

/// Whether each word of `text` is narrower than `width` in the size of a
/// title, so none breaks in the middle.
fn words_fit(ui: &Ui, text: &str, width: f32) -> bool {
    let longest = text.split_whitespace().max_by_key(|word| word.len());
    let Some(word) = longest else {
        return true;
    };
    // No letter is wider than its size, so most words need no measuring.
    if word.chars().count() as f32 * size::TITLE <= width {
        return true;
    }
    let font = FontId::proportional(size::TITLE);
    let line = ui.fonts_mut(|f| f.layout_no_wrap(word.to_string(), font, Color32::WHITE));
    line.size().x <= width
}

/// Whether a card shows `it` as a short text, larger than other texts. A
/// text under a name isn't: it is the second thing to read.
fn is_short_text(it: &Item) -> bool {
    const MOST_LETTERS: usize = 60;
    it.kind == Kind::Text
        && it.name.is_none()
        && it.text.trim_end().lines().count() <= 2
        && it.text.trim_end().chars().take(MOST_LETTERS + 1).count() <= MOST_LETTERS
        && !is_code(it)
}

/// The text of a card that shows text, laid out as the card shows it in
/// `size`: as many lines as fit, the last cut with "…" when there are
/// more. Text with Arabic comes line by line, each with whether it reads
/// right to left; other text is one galley. With the text's color.
pub(super) fn card_text(
    ui: &Ui,
    it: &Item,
    terms: &[String],
    size: Vec2,
    colored: Option<&Colored>,
) -> (Vec<(Arc<egui::Galley>, bool)>, Color32) {
    card_text_in(ui, it, terms, size, colored, size::LARGE)
}

/// `card_text` with a short text in `short_size`.
fn card_text_in(
    ui: &Ui,
    it: &Item,
    terms: &[String],
    size: Vec2,
    colored: Option<&Colored>,
    short_size: f32,
) -> (Vec<(Arc<egui::Galley>, bool)>, Color32) {
    let v = ui.visuals();
    let code = is_code(it);
    let text: String = match it.kind {
        Kind::Files => it
            .text
            .lines()
            .map(|l| {
                std::path::Path::new(l)
                    .file_name()
                    .map(|f| f.to_string_lossy().into_owned())
                    .unwrap_or_else(|| l.to_string())
            })
            .collect::<Vec<_>>()
            .join("\n"),
        Kind::Text => text_card_excerpt(&it.text, terms),
        _ => it
            .text
            .lines()
            .take(14)
            .collect::<Vec<_>>()
            .join("\n")
            .chars()
            .take(900)
            .collect(),
    };
    let text = if text.trim().is_empty() {
        t!("item-empty")
    } else {
        text
    };
    // Code a step smaller than text, not two, so it reads as easily.
    let font = if code {
        FontId::monospace(size::CONTROL)
    } else if is_short_text(it) {
        FontId::proportional(short_size)
    } else {
        FontId::proportional(size::BODY)
    };
    let color = v.strong_text_color();
    let rows = lines_that_fit(ui, &font, size.y);
    let hit = theme::search_hit(v.dark_mode);
    let lines = if bidi::has_rtl(&text) {
        // Each line lines up with its own reading edge.
        bidi::lines(
            ui,
            text.trim_end(),
            terms,
            font,
            color,
            hit,
            size.x,
            rows,
            None,
        )
    } else {
        let mut job = highlighted(
            text.trim_end(),
            terms,
            font,
            color,
            (v.strong_text_color(), hit),
            size.x,
            rows,
        );
        // Code in its colors once they are ready (D95).
        if let Some(colored) = colored.filter(|_| code) {
            color_job(&mut job, colored, v.dark_mode);
        }
        vec![(ui.fonts_mut(|f| f.layout_job(job)), false)]
    };
    (lines, color)
}

/// Height of the action strip a card shows while hovered.
pub(super) const CARD_FOOTER: f32 = 42.0;

/// Height of a card's tags row, above the action strip.
pub(super) const TAG_ROW: f32 = 28.0;

/// Interactive sub-parts returned by `paint_card_full`.
pub(super) struct CardParts {
    pub(super) meaning_chip: Option<Rect>,
    /// Optional quick copy button for color cards: `(button_rect, converted_text)`.
    pub(super) color_copy: Option<(Rect, String)>,
}

/// One card: its content, the tags row when it has tags, the meaning chip
/// in a row of its own above them when Smart search found it `by_meaning`,
/// and a quiet footer with the program it came from and when. While
/// hovered, the footer holds the buttons instead, drawn by the grid.
/// Returns where the meaning chip is, for its tip.
#[cfg_attr(not(test), allow(dead_code))]
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_card(
    ui: &Ui,
    rect: Rect,
    hot: bool,
    it: &Item,
    thumb: Option<TextureHandle>,
    program: Option<&Program>,
    relevance: Option<usize>,
    selected: bool,
    terms: &[String],
    colored: Option<&Colored>,
    by_meaning: bool,
) -> Option<Rect> {
    paint_card_full(
        ui, rect, hot, it, thumb, program, relevance, selected, terms, colored, by_meaning,
    )
    .meaning_chip
}

/// Full version of `paint_card` also returning the color card's quick-copy rect.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_card_full(
    ui: &Ui,
    rect: Rect,
    hot: bool,
    it: &Item,
    thumb: Option<TextureHandle>,
    program: Option<&Program>,
    relevance: Option<usize>,
    selected: bool,
    terms: &[String],
    colored: Option<&Colored>,
    by_meaning: bool,
) -> CardParts {
    let v = ui.visuals();
    let a = accent();
    let radius = CornerRadius::same(radius::LARGE);
    let p = ui.painter();
    // The surface settings cards share: fill, shadow and the dark edge.
    let surface = theme::card_frame(v, hot);
    p.add(surface.paint(rect - surface.total_margin()));
    // A selected card is tinted as well as outlined, so it stands out as
    // more than a focus ring. Its outline covers the edge under the tint.
    if selected {
        p.rect_filled(rect, radius, theme::selected_card(a, v.dark_mode));
    }
    let pad = CARD_PADDING;
    let weak = v.weak_text_color();

    // Bottom up: the footer, the tags row above it when there are tags,
    // then the content. Hovering only changes the footer, so nothing else
    // moves.
    let footer = Rect::from_min_max(
        Pos2::new(rect.left(), rect.bottom() - CARD_FOOTER),
        rect.max,
    );
    if hot {
        let r = CornerRadius {
            nw: 0,
            ne: 0,
            sw: radius::LARGE,
            se: radius::LARGE,
        };
        let fill = theme::card_footer(v.dark_mode);
        p.rect_filled(footer, r, fill);
    } else {
        paint_footer(
            ui,
            footer.shrink2(Vec2::new(pad, 0.0)),
            it,
            program,
            relevance,
        );
    }
    let strip_top = footer.top();
    let tags_top = if it.tags.is_empty() {
        strip_top
    } else {
        strip_top - TAG_ROW
    };
    if !it.tags.is_empty() {
        paint_tags(ui, rect, it, pad, (tags_top, strip_top), selected);
    }
    let chip = by_meaning.then(|| {
        let row = Rect::from_min_max(
            Pos2::new(rect.left() + pad, tags_top - TAG_ROW),
            Pos2::new(rect.right() - pad, tags_top - 2.0),
        );
        // On a selected card the card's own color, as its tags have.
        let fill = selected.then_some(v.extreme_bg_color);
        let start = Pos2::new(row.left(), row.center().y);
        MeaningChip::new(ui).paint(
            &ui.painter_at(row),
            start,
            CARD_CHIP_PADDING,
            fill,
            (i18n::rtl(), rect),
        )
    });
    let whole_body = card_body(rect, rows_below(it, by_meaning));
    if let Some(name) = &it.name {
        let color = v.strong_text_color();
        let font = semibold(size::BODY);
        let line = one_line(ui, name, terms, font, color, whole_body.width());
        let x = if reads_rtl(name) {
            whole_body.right() - line.size().x
        } else {
            whole_body.left()
        };
        ui.painter_at(whole_body)
            .galley(Pos2::new(x, whole_body.top()), line, color);
    }
    let body = below_name(ui, it, whole_body);
    let bp = ui.painter_at(body);
    let color = (it.kind == Kind::Text)
        .then(|| color_in(&it.text))
        .flatten();
    let path = (it.kind == Kind::Text).then(|| path_in(&it.text)).flatten();
    let mut color_copy = None;
    match (it.kind, thumb) {
        // Every picture in the same frame: as big as fits, with an optional
        // OCR match snippet strip at the bottom during search.
        (Kind::Image, Some(t)) => {
            let ocr_strip = (!terms.is_empty())
                .then(|| {
                    it.ocr
                        .as_deref()
                        .and_then(|o| kwic_snippet(o, terms, 32))
                        .map(|(s, _)| s)
                })
                .flatten();
            let img_area = if ocr_strip.is_some() {
                body.with_max_y((body.bottom() - OCR_STRIP_H - space::TINY).max(body.top()))
            } else {
                body
            };
            let s = t.resolution_vec2();
            let k = (img_area.width() / s.x)
                .min(img_area.height() / s.y)
                .min(2.0);
            let img = Rect::from_center_size(img_area.center(), s * k);
            let id = ui.scope_id().with(("card-picture", it.id));
            egui::Image::new((t.id(), s * k))
                .tint(small_picture_tint(ui, id, hot || selected))
                .corner_radius(CornerRadius::same(radius::MEDIUM))
                .paint_at(ui, img);
            bp.rect_stroke(
                img,
                CornerRadius::same(radius::MEDIUM),
                Stroke::new(1.0, weak.gamma_multiply(0.25)),
                egui::StrokeKind::Inside,
            );
            if let Some(snippet) = ocr_strip {
                let strip = Rect::from_min_max(
                    Pos2::new(body.left(), body.bottom() - OCR_STRIP_H),
                    body.max,
                );
                bp.rect_filled(
                    strip,
                    CornerRadius::same(radius::MEDIUM),
                    theme::ocr_strip_fill(v.dark_mode),
                );
                bp.rect_stroke(
                    strip,
                    CornerRadius::same(radius::MEDIUM),
                    Stroke::new(1.0, line_color(v.dark_mode)),
                    egui::StrokeKind::Inside,
                );
                let icon_r = flip(
                    strip,
                    Rect::from_center_size(
                        Pos2::new(strip.left() + space::SMALL + 6.0, strip.center().y),
                        Vec2::splat(size::SMALL),
                    ),
                );
                icons::paint(&bp, icon_r, Icon::Search, weak);
                let text_room =
                    (strip.width() - space::LARGE - size::SMALL - space::TINY).max(20.0);
                let g = one_line(
                    ui,
                    &snippet,
                    terms,
                    FontId::proportional(size::SMALL),
                    v.text_color(),
                    text_room,
                );
                let x = if i18n::rtl() {
                    icon_r.left() - space::TINY - g.size().x
                } else {
                    icon_r.right() + space::TINY
                };
                bp.galley(
                    Pos2::new(x, strip.center().y - g.size().y / 2.0),
                    g,
                    v.text_color(),
                );
            }
        }
        (Kind::Image, None) => {
            bp.text(
                body.center(),
                Align2::CENTER_CENTER,
                format!("{} × {}", it.width, it.height),
                FontId::proportional(size::CONTROL),
                weak,
            );
        }
        _ if color.is_some() => {
            let color = color.expect("checked above");
            let banner = Rect::from_min_size(body.min, Vec2::new(body.width(), COLOR_BANNER_H));
            bp.rect_filled(banner, CornerRadius::same(radius::MEDIUM), color);
            bp.rect_stroke(
                banner,
                CornerRadius::same(radius::MEDIUM),
                Stroke::new(1.0, weak.gamma_multiply(0.3)),
                egui::StrokeKind::Inside,
            );
            let fg = theme::on_swatch(color);
            let value_text = it.text.trim();
            bp.text(
                banner.center(),
                Align2::CENTER_CENTER,
                value_text,
                FontId::monospace(size::BODY),
                fg,
            );
            let row_top = banner.bottom() + space::SMALL;
            let row_h = (body.bottom() - row_top).max(22.0);
            let row_rect = Rect::from_min_size(
                Pos2::new(body.left(), row_top),
                Vec2::new(body.width(), row_h.min(26.0)),
            );
            let other_raw = color_other_way(&it.text, color);
            let copy_label = t!("item-copy");
            let copy_font = FontId::proportional(size::SMALL);
            let copy_g =
                ui.fonts_mut(|f| f.layout_no_wrap(copy_label.clone(), copy_font, v.text_color()));
            let btn_w = space::SMALL + size::SMALL + space::TINY + copy_g.size().x + space::SMALL;
            let btn_h = row_rect.height().min(22.0);
            let btn = flip(
                row_rect,
                Rect::from_min_size(
                    Pos2::new(row_rect.right() - btn_w, row_rect.center().y - btn_h / 2.0),
                    Vec2::new(btn_w, btn_h),
                ),
            );
            bp.rect_filled(
                btn,
                CornerRadius::same(radius::ROUND),
                theme::target_pill_fill(a, v.dark_mode),
            );
            let shade = text_shade(a, v.dark_mode);
            let btn_icon = flip(
                btn,
                Rect::from_center_size(
                    Pos2::new(btn.left() + space::SMALL + 6.0, btn.center().y),
                    Vec2::splat(size::SMALL),
                ),
            );
            icons::paint(&bp, btn_icon, Icon::Copy, shade);
            let tx = if i18n::rtl() {
                btn_icon.left() - space::TINY - copy_g.size().x
            } else {
                btn_icon.right() + space::TINY
            };
            bp.galley(
                Pos2::new(tx, btn.center().y - copy_g.size().y / 2.0),
                copy_g,
                shade,
            );
            color_copy = Some((btn, other_raw.clone()));
            let other_room = (row_rect.width() - btn_w - space::SMALL).max(24.0);
            let other_g = one_line(
                ui,
                &other_raw,
                terms,
                FontId::monospace(size::SMALL),
                weak,
                other_room,
            );
            let ox = if i18n::rtl() {
                row_rect.right() - other_g.size().x
            } else {
                row_rect.left()
            };
            bp.galley(
                Pos2::new(ox, row_rect.center().y - other_g.size().y / 2.0),
                other_g,
                weak,
            );
        }
        _ if path.is_some() => {
            let path = path.expect("checked above");
            let c = kind_color(Kind::Files);
            let icon = match path.extension() {
                Some(_) => Icon::File,
                None => Icon::Folder,
            };
            // On the side the path is written from, like its name.
            let rtl = bidi::starts_rtl(&it.text, i18n::rtl());
            let at = flip_if(
                rtl,
                body,
                Rect::from_min_size(body.min, Vec2::splat(PATH_ICON)),
            );
            icons::paint(&bp, at, icon, text_shade(c, v.dark_mode));
            let name = path
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            let folder = path
                .parent()
                .map(|f| f.display().to_string())
                .unwrap_or_default();
            let below = Pos2::new(body.left(), at.bottom() + PATH_ICON_GAP);
            let lines = [
                (name, size::LARGE, v.strong_text_color()),
                (folder, size::SMALL, weak),
            ];
            paint_lines(ui, &bp, body, below, &lines, rtl);
        }
        _ if is_code(it) => {
            let header = Rect::from_min_size(body.min, Vec2::new(body.width(), CODE_HEADER_H));
            let code_color = text_shade(kind_color(Kind::Text), v.dark_mode);
            let ic = flip(
                header,
                Rect::from_center_size(
                    Pos2::new(header.left() + 6.0, header.center().y),
                    Vec2::splat(size::SMALL),
                ),
            );
            icons::paint(&bp, ic, Icon::Code, code_color);
            let lang = crate::code_colors::language_label(&it.text)
                .map(String::from)
                .unwrap_or_else(|| t!("card-code"));
            let lines_text = t!("details-code-lines", count = it.text.lines().count());
            // The name keeps its own direction, so in Arabic the number of
            // lines stays beside its word.
            let header_label = format!("{} · {lines_text}", bidi::isolate(&lang));
            let h_room = (header.width() - size::SMALL - space::TINY).max(20.0);
            let h_g = one_line(
                ui,
                &header_label,
                &[],
                FontId::proportional(size::SMALL),
                weak,
                h_room,
            );
            let hx = if i18n::rtl() {
                ic.left() - space::TINY - h_g.size().x
            } else {
                ic.right() + space::TINY
            };
            bp.galley(
                Pos2::new(hx, header.center().y - h_g.size().y / 2.0),
                h_g,
                weak,
            );
            let surface_rect = Rect::from_min_max(
                Pos2::new(body.left(), header.bottom() + space::TINY),
                body.max,
            );
            bp.rect_filled(
                surface_rect,
                CornerRadius::same(radius::MEDIUM),
                theme::code_card_fill(v.dark_mode),
            );
            let inner = surface_rect.shrink(CODE_SURFACE_PAD);
            if inner.height() > 0.0 && inner.width() > 0.0 {
                let (lines, color) = card_text(ui, it, terms, inner.size(), colored);
                bidi::paint(&ui.painter_at(inner), inner, lines, color, None, 0.0);
            }
        }
        (Kind::Link, _) => {
            // Its blue says it is a link, so the site needs no icon.
            let (site, address) = link_text(ui, it, terms, body.size());
            let mut top = body.top();
            for (lines, gap) in [(site, LINE_GAP), (address, 0.0)] {
                for line in lines {
                    // An address reads from the left in every language.
                    let height = line.size().y;
                    bp.galley(Pos2::new(body.left(), top), line, weak);
                    top += height;
                }
                top += gap;
            }
        }
        _ => {
            let (lines, color) = drawn_card_text(ui, it, terms, body.size(), colored);
            // Arabic letters and their marks reach above and below their
            // lines, and a card as tall as its text ends at its last line:
            // the room around the text keeps them whole.
            let clip = Rect::from_min_max(
                body.min - Vec2::new(0.0, CARD_PADDING / 2.0),
                body.max + Vec2::new(0.0, BELOW_CONTENT),
            );
            bidi::paint(&ui.painter_at(clip), body, lines, color, None, 0.0);
        }
    }
    // Outline last, so the footer doesn't cover it. On a dark card the
    // accent's lighter shade and a little wider, so it stands out from the
    // dark cards around.
    if selected {
        let (edge, width) = if v.dark_mode {
            (text_shade(a, true), 2.5)
        } else {
            (a, 2.0)
        };
        p.rect_stroke(
            rect,
            radius,
            Stroke::new(width, edge),
            egui::StrokeKind::Inside,
        );
    } else if hot {
        p.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, weak.gamma_multiply(0.35)),
            egui::StrokeKind::Inside,
        );
    }
    CardParts {
        meaning_chip: chip,
        color_copy,
    }
}

/// How big the sparkle is in the meaning chip.
pub(super) const MEANING_ICON: f32 = 12.0;

/// The chip of a result Smart search found by its meaning alone: the
/// sparkle and "By meaning" in the accent's text shade on a tint of the
/// accent, as a tag's chip is tinted with its color.
pub(super) struct MeaningChip {
    text: Arc<egui::Galley>,
    color: Color32,
    fill: Color32,
}

impl MeaningChip {
    pub(super) fn new(ui: &Ui) -> Self {
        let v = ui.visuals();
        let color = tag_shade(accent(), v.dark_mode);
        let fill = chip_fill(accent(), v.dark_mode);
        let label = t!("item-by-meaning");
        let font = FontId::proportional(size::SMALL);
        let text = ui.fonts_mut(|f| f.layout_job(bidi::job(&label, font, color)));
        Self { text, color, fill }
    }

    /// Its own tint, see-through.
    pub(super) fn fill(&self) -> Color32 {
        self.fill
    }

    /// How big it is with `padding` above and below its text.
    pub(super) fn size(&self, padding: f32) -> Vec2 {
        let width = CHIP_SIDE + MEANING_ICON + space::TINY + self.text.size().x + CHIP_SIDE;
        Vec2::new(width, self.text.size().y + 2.0 * padding)
    }

    /// Paints it from `start`, its middle on `start`'s height, with `fill`
    /// instead of its own tint when given. Placed left to right, then
    /// mirrored in `within` when `rtl`. Returns where it is.
    pub(super) fn paint(
        self,
        p: &egui::Painter,
        start: Pos2,
        padding: f32,
        fill: Option<Color32>,
        (rtl, within): (bool, Rect),
    ) -> Rect {
        let size = self.size(padding);
        let chip = Rect::from_min_size(Pos2::new(start.x, start.y - size.y / 2.0), size);
        let icon = Rect::from_center_size(
            Pos2::new(
                chip.left() + CHIP_SIDE + MEANING_ICON / 2.0,
                chip.center().y,
            ),
            Vec2::splat(MEANING_ICON),
        );
        let text = Rect::from_min_size(
            Pos2::new(icon.right() + space::TINY, chip.top() + padding),
            self.text.size(),
        );
        let chip = flip_if(rtl, within, chip);
        p.rect_filled(
            chip,
            CornerRadius::same(radius::MEDIUM),
            fill.unwrap_or(self.fill),
        );
        icons::paint(p, flip_if(rtl, within, icon), Icon::Sparkle, self.color);
        p.galley(flip_if(rtl, within, text).min, self.text, self.color);
        chip
    }
}

/// Lines of text from `at` down, on the right when `rtl`, else on the left.
pub(super) fn paint_lines(
    ui: &Ui,
    p: &egui::Painter,
    body: Rect,
    at: Pos2,
    lines: &[(String, f32, Color32)],
    rtl: bool,
) {
    let mut y = at.y;
    let anchor = if rtl {
        Align2::RIGHT_TOP
    } else {
        Align2::LEFT_TOP
    };
    for (text, text_size, color) in lines {
        let start = flip_if(
            rtl,
            body,
            Rect::from_min_size(Pos2::new(body.left(), y), Vec2::ZERO),
        )
        .min;
        let painted = paint_text(
            ui,
            p,
            start,
            anchor,
            text,
            FontId::proportional(*text_size),
            *color,
        );
        y = painted.bottom() + LINE_GAP;
    }
}

/// The program a card came from, with its icon, and when, with the pin and
/// how close a search match is to the best one.
pub(super) fn paint_footer(
    ui: &Ui,
    row: Rect,
    it: &Item,
    program: Option<&Program>,
    relevance: Option<usize>,
) {
    let v = ui.visuals();
    let weak = v.weak_text_color();
    let p = ui.painter_at(row);
    let y = row.center().y;
    // The far end first: the time, and the pin before it.
    let end = flip(
        row,
        Rect::from_min_size(Pos2::new(row.right(), y), Vec2::ZERO),
    )
    .min;
    let end_anchor = if i18n::rtl() {
        Align2::LEFT_CENTER
    } else {
        Align2::RIGHT_CENTER
    };
    let age = paint_text(
        ui,
        &p,
        end,
        end_anchor,
        &ago(it.created),
        FontId::proportional(size::SMALL),
        weak,
    );
    let mut used = age.width() + 8.0;
    if it.pinned {
        // Big enough to read as a pin beside the time.
        let x = if i18n::rtl() {
            age.right() + 15.0
        } else {
            age.left() - 15.0
        };
        icons::paint(
            &p,
            Rect::from_center_size(Pos2::new(x, y), Vec2::splat(PIN_SIZE)),
            Icon::PinFilled,
            pin_color(accent(), v.dark_mode),
        );
        used += 22.0;
    }
    if let Some(level) = relevance {
        paint_relevance(&p, row, row.right() - used, y + 5.0, level, accent(), weak);
        used += 26.0;
    }
    // Then the program at the reading start: its own icon, or the plain one
    // of a program without its own, and its name, or for older copies the
    // program's file name. The card shows its kind itself.
    let icon_rect = flip(
        row,
        Rect::from_center_size(Pos2::new(row.left() + 8.0, y), Vec2::splat(16.0)),
    );
    match program.and_then(|p| p.icon.as_ref()) {
        Some(texture) => {
            egui::Image::new((texture.id(), Vec2::splat(16.0))).paint_at(ui, icon_rect);
        }
        None => icons::paint(&p, icon_rect, Icon::AppGeneric, weak),
    }
    let name_x = 22.0;
    let room = row.width() - used - name_x;
    let name = match (program, &it.app) {
        (Some(program), _) => program.name.clone(),
        (None, Some(app)) => crate::app::programs::tidy(app),
        (None, None) => it.kind.label(),
    };
    let start = flip(
        row,
        Rect::from_min_size(Pos2::new(row.left() + name_x, y), Vec2::ZERO),
    )
    .min;
    let font = FontId::proportional(size::SMALL);
    let full = ui.fonts_mut(|f| f.layout_no_wrap(name.clone(), font.clone(), weak));
    let shown = if full.size().x > room {
        let mut cut = name.clone();
        while !cut.is_empty() {
            cut.pop();
            let candidate = format!("{}…", cut.trim_end());
            if ui
                .fonts_mut(|f| f.layout_no_wrap(candidate.clone(), font.clone(), weak))
                .size()
                .x
                <= room
            {
                break;
            }
        }
        format!("{}…", cut.trim_end())
    } else {
        name
    };
    // The program in the normal text color, a step above the time.
    paint_text(
        ui,
        &p,
        start,
        start_anchor(egui::Align::Center),
        &shown,
        font,
        v.text_color(),
    );
}

/// The tags row, from `tags_top` to `strip_top`: as many tags as fit,
/// then "+N tags". On a `selected` card each chip is the card's own color
/// at rest, so it stands out from the card's tint, as a list row's chips
/// do on a tinted row; on other cards a tint of its color.
pub(super) fn paint_tags(
    ui: &Ui,
    rect: Rect,
    it: &Item,
    pad: f32,
    (tags_top, strip_top): (f32, f32),
    selected: bool,
) {
    let row = Rect::from_min_max(
        Pos2::new(rect.left() + pad, tags_top),
        Pos2::new(rect.right() - pad, strip_top - 2.0),
    );
    let mut chips = tag_chips(ui, &it.tags, row.width(), CARD_REST_TINT);
    if selected {
        let card = ui.visuals().extreme_bg_color;
        for (_, _, fill) in &mut chips {
            *fill = card;
        }
    }
    // The row starts on the side its first tag is written from.
    let rtl = it
        .tags
        .first()
        .is_some_and(|t| bidi::starts_rtl(t, i18n::rtl()));
    let at = Pos2::new(row.left(), row.center().y);
    paint_chips(
        &ui.painter_at(row),
        chips,
        at,
        CARD_CHIP_PADDING,
        (rtl, rect),
    );
}

/// Room in a tag's chip beside its text.
pub(crate) const CHIP_SIDE: f32 = 7.0;

/// Between two tags' chips.
pub(super) const CHIP_GAP: f32 = 6.0;

/// Room in a card's tag chip above and below its text.
pub(crate) const CARD_CHIP_PADDING: f32 = 3.0;

/// How strong the gray tint behind a card's "+N tags" is.
pub(super) const CARD_REST_TINT: f32 = 0.15;

/// A tag's chip: its text laid out, the text's color and the chip's fill.
pub(super) type Chip = (Arc<egui::Galley>, Color32, Color32);

/// The chips of `tags`: each "# tag" in the tag's text shade on a tint of
/// its color, as many as fit in `room`, then "+N tags" for the rest, in
/// gray on a gray tint `rest_tint` strong.
pub(super) fn tag_chips(ui: &Ui, tags: &[String], room: f32, rest_tint: f32) -> Vec<Chip> {
    let v = ui.visuals();
    let weak = v.weak_text_color();
    let text = |text: &str, c: Color32| {
        ui.fonts_mut(|f| f.layout_job(bidi::job(text, FontId::proportional(size::SMALL), c)))
    };
    let mut chips: Vec<Chip> = tags
        .iter()
        .map(|t| {
            let c = tag_color(t);
            let shade = tag_shade(c, v.dark_mode);
            let fill = chip_fill(c, v.dark_mode);
            (text(&t!("tags-chip", tag = t.as_str()), shade), shade, fill)
        })
        .collect();
    let more = |n: usize| -> Chip {
        (
            text(&t!("tags-more", count = n), weak),
            weak,
            weak.gamma_multiply(rest_tint),
        )
    };
    // Room measured for these very chips can come out a rounding short.
    let room = room + 0.1;
    let all = chips.len();
    let mut shown = all;
    while shown > 0 {
        let rest = (shown < all).then(|| more(all - shown));
        if chips_width(chips[..shown].iter().chain(&rest)) <= room {
            break;
        }
        shown -= 1;
    }
    chips.truncate(shown);
    if shown < all {
        chips.push(more(all - shown));
    }
    chips
}

/// How wide `chips` are side by side.
pub(super) fn chips_width<'a>(chips: impl IntoIterator<Item = &'a Chip>) -> f32 {
    let (mut width, mut count) = (0.0, 0);
    for (text, _, _) in chips {
        width += text.size().x + 2.0 * CHIP_SIDE;
        count += 1;
    }
    width + CHIP_GAP * (count as f32 - 1.0).max(0.0)
}

/// The least room `tags` need as chips: all of them, or, when that is
/// wider, the first one and "+N tags" for the others.
pub(super) fn tags_least_width(ui: &Ui, tags: &[String]) -> f32 {
    let width =
        |tags: &[String], room: f32| chips_width(&tag_chips(ui, tags, room, CARD_REST_TINT));
    let Some(first) = tags.get(..1) else {
        return 0.0;
    };
    let mut first_and_rest = width(first, f32::INFINITY);
    if tags.len() > 1 {
        first_and_rest += CHIP_GAP + width(&tags[1..], 0.0);
    }
    width(tags, f32::INFINITY).min(first_and_rest)
}

/// Paints `chips` side by side from `start`, their middle on its height,
/// each as tall as its text with `padding` above and below. Placed left to
/// right, then mirrored in `within` when `rtl`.
pub(super) fn paint_chips(
    p: &egui::Painter,
    chips: Vec<Chip>,
    start: Pos2,
    padding: f32,
    (rtl, within): (bool, Rect),
) {
    let mut x = start.x;
    for (text, color, fill) in chips {
        let size = text.size() + Vec2::new(2.0 * CHIP_SIDE, 2.0 * padding);
        let chip = flip_if(
            rtl,
            within,
            Rect::from_min_size(Pos2::new(x, start.y - size.y / 2.0), size),
        );
        p.rect_filled(chip, CornerRadius::same(radius::MEDIUM), fill);
        p.galley(chip.min + Vec2::new(CHIP_SIDE, padding), text, color);
        x += size.x + CHIP_GAP;
    }
}
