//! The grid view and the cards it paints.

use super::*;
use crate::app::programs::Program;
use crate::code_colors::Colored;

/// Between cards, across and down: as far as the cards keep from the
/// window's edge.
pub(crate) const GRID_GAP: f32 = space::LARGE;

/// How many cards fit side by side in `width`, each at least 240 points
/// wide.
fn cards_per_row(width: f32) -> usize {
    ((width + GRID_GAP) / (240.0 + GRID_GAP)).floor().max(1.0) as usize
}

/// How tall a grid section header is (matching the list view).
const GRID_HEADER_H: f32 = 30.0;

/// How tall a color card's full-width banner swatch is.
const COLOR_BANNER_H: f32 = 44.0;

/// Header height above a code card's inset surface, and padding inside it.
const CODE_HEADER_H: f32 = 20.0;
const CODE_SURFACE_PAD: f32 = space::SMALL;

/// Header height above a link card's URL showing its domain.
const LINK_HEADER_H: f32 = 20.0;

/// Height of the OCR match strip shown on image cards during search.
const OCR_STRIP_H: f32 = 24.0;

/// How tall a card is when cards are as tall as their content (D69): its
/// content as `paint_card` lays it out in a card `card_w` wide, with the
/// tags row when it has tags and the footer. A picture's card is at least
/// as tall as a card with one line of text; no card is taller than 1.6
/// times the height cards have when they are all the same (`same`), and
/// longer text is cut there.
fn fitted_height(ui: &Ui, it: &Item, by_meaning: bool, card_w: f32, same: f32) -> f32 {
    let probe = Rect::from_min_size(Pos2::ZERO, Vec2::new(card_w, same * 1.6));
    let most = card_body(probe, rows_below(it, by_meaning));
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
        let extra = LINK_HEADER_H + space::TINY;
        let line_h = line_height(ui, &FontId::proportional(size::BODY));
        let inner = Vec2::new(most.width(), (most.height() - extra).max(line_h));
        let (lines, _) = card_text(ui, it, &[], inner, None);
        extra + lines.iter().map(|(g, _)| g.size().y).sum::<f32>()
    } else {
        let (lines, _) = card_text(ui, it, &[], most.size(), None);
        lines.iter().map(|(g, _)| g.size().y).sum()
    };
    around + body.min(most.height())
}

/// Room around a card's content, and beside its tags and footer.
const CARD_PADDING: f32 = 16.0;

/// Between a card's content and its tags row or footer.
const BELOW_CONTENT: f32 = 4.0;

/// The icon of a card that shows a path, and the room below it.
const PATH_ICON: f32 = 28.0;
const PATH_ICON_GAP: f32 = 10.0;

/// Between the lines of a color's or a path's card.
const LINE_GAP: f32 = 2.0;

/// How tall a color card's content is: its banner swatch plus the conversion
/// and copy row underneath it.
fn color_content_height(ui: &Ui) -> f32 {
    let other_way = line_height(ui, &FontId::proportional(size::SMALL)).max(22.0);
    COLOR_BANNER_H + space::SMALL + other_way
}

/// Where a card's content goes in `rect`: inside its padding, above its
/// `rows` (its tags, its meaning chip) and its footer.
fn card_body(rect: Rect, rows: usize) -> Rect {
    let rows = rows as f32 * TAG_ROW;
    Rect::from_min_max(
        rect.min + Vec2::splat(CARD_PADDING),
        Pos2::new(
            rect.right() - CARD_PADDING,
            rect.bottom() - CARD_FOOTER - rows - BELOW_CONTENT,
        ),
    )
}

/// The rows a card of `it` has between its content and its footer: its
/// tags when it has some, and the meaning chip above them when Smart
/// search found it `by_meaning`.
fn rows_below(it: &Item, by_meaning: bool) -> usize {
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
fn lines_that_fit(ui: &Ui, font: &FontId, height: f32) -> usize {
    // egui puts lines on whole pixels but sizes text in steps of 1/32 of a
    // point, so the height of some lines is not quite that many times one
    // line's: half a point over counts every line of a height laid out
    // for them. A line can then go past `height` by that much, which the
    // room below a card's text takes.
    ((height + 0.5) / line_height(ui, font)).floor().max(1.0) as usize
}

/// Builds the up-to-14-line excerpt for a text card, centering around the
/// first search match when the opening lines don't contain it.
fn text_card_excerpt(full: &str, terms: &[String]) -> String {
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

/// The text of a card that shows text, laid out as the card shows it in
/// `size`: as many lines as fit, the last cut with "…" when there are
/// more. Text with Arabic comes line by line, each with whether it reads
/// right to left; other text is one galley. With the text's color.
fn card_text(
    ui: &Ui,
    it: &Item,
    terms: &[String],
    size: Vec2,
    colored: Option<&Colored>,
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
        // As rows show it: without https:// and www., letters decoded.
        Kind::Link => row_title(it),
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
    // Short text shows larger, so the card is used.
    let short = !code && text.chars().count() <= 60 && text.lines().count() <= 2;
    // Code a step smaller than text, not two, so it reads as easily.
    let font = if code {
        FontId::monospace(size::CONTROL)
    } else if short {
        FontId::proportional(size::LARGE)
    } else {
        FontId::proportional(size::BODY)
    };
    let color = if it.kind == Kind::Link {
        v.hyperlink_color
    } else {
        v.strong_text_color()
    };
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

/// Cards `heights` tall stacked in `cols` columns `card_w` wide, each in
/// the shortest column so far, the leftmost of equals: where each goes from
/// the top left.
fn stack(heights: &[f32], cols: usize, card_w: f32, gap: f32) -> Vec<Rect> {
    let mut tops = vec![0.0f32; cols.max(1)];
    heights
        .iter()
        .map(|&h| {
            let col = (0..tops.len())
                .min_by(|&a, &b| tops[a].total_cmp(&tops[b]))
                .unwrap_or(0);
            let place = Rect::from_min_size(
                Pos2::new(col as f32 * (card_w + gap), tops[col]),
                Vec2::new(card_w, h),
            );
            tops[col] += h + gap;
            place
        })
        .collect()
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
    let body = card_body(rect, rows_below(it, by_meaning));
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
            let copy_label = t!("popup-key-copy");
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
            let header_label = format!("{lang} · {lines_text}");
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
            let header = Rect::from_min_size(body.min, Vec2::new(body.width(), LINK_HEADER_H));
            let link_accent = text_shade(kind_color(Kind::Link), v.dark_mode);
            let ic = flip(
                header,
                Rect::from_center_size(
                    Pos2::new(header.left() + 6.0, header.center().y),
                    Vec2::splat(size::SMALL),
                ),
            );
            icons::paint(&bp, ic, Icon::Link, link_accent);
            let dom = domain(&it.text);
            let h_room = (header.width() - size::SMALL - space::TINY).max(20.0);
            let h_g = one_line(
                ui,
                dom,
                terms,
                FontId::proportional(size::SMALL),
                link_accent,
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
                link_accent,
            );
            let below = Rect::from_min_max(
                Pos2::new(body.left(), header.bottom() + space::TINY),
                body.max,
            );
            let (lines, color) = card_text(ui, it, terms, below.size(), colored);
            bidi::paint(&ui.painter_at(below), below, lines, color, None, 0.0);
        }
        _ => {
            let (lines, color) = card_text(ui, it, terms, body.size(), colored);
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
const MEANING_ICON: f32 = 12.0;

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
fn paint_lines(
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
fn paint_footer(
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
fn paint_tags(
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
const CHIP_GAP: f32 = 6.0;

/// Room in a card's tag chip above and below its text.
pub(crate) const CARD_CHIP_PADDING: f32 = 3.0;

/// How strong the gray tint behind a card's "+N tags" is.
const CARD_REST_TINT: f32 = 0.15;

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

/// How long a frame may spend measuring cards (see `CardHeights`).
const MEASURE_TIME: Duration = Duration::from_millis(4);

/// What the fitted heights of cards depend on besides the items: the
/// cards' width, the density, the language and the screen's scale.
#[derive(Clone, Copy, PartialEq)]
struct CardLayout {
    width: f32,
    compact: bool,
    rtl: bool,
    pixels_per_point: f32,
}

/// The fitted heights of cards (D69), kept so that each card is measured
/// once for each layout of the grid: a frame with nothing new measures
/// nothing. A new layout, such as each new width while the window is
/// resized, measures the cards again in the results' order for as long as
/// a frame may (`MEASURE_TIME`); until its turn, a card keeps the height
/// it had in an earlier layout. Heights are kept for one item each, and
/// those of items no longer in the history are dropped.
#[derive(Default)]
pub(crate) struct CardHeights {
    layout: Option<CardLayout>,
    /// Goes up with each new layout, so a height knows whether it is up to
    /// date.
    generation: u64,
    by_item: HashMap<u64, Measured>,
}

struct Measured {
    generation: u64,
    /// The rows the card had between its content and its footer.
    rows: usize,
    height: f32,
}

impl CardHeights {
    /// Starts a frame with cards laid out as `layout`.
    fn start(&mut self, layout: CardLayout) {
        if self.layout != Some(layout) {
            self.layout = Some(layout);
            self.generation += 1;
        }
    }

    /// The height of `it`'s card, with the meaning chip when `by_meaning`,
    /// and whether it is up to date: as measured for this layout; or
    /// measured now by `measure` before `deadline`; or else, until a later
    /// frame, its height in an earlier layout, or `stand_in` when it has
    /// none.
    fn height(
        &mut self,
        it: &Item,
        by_meaning: bool,
        deadline: Instant,
        stand_in: f32,
        measure: impl FnOnce() -> f32,
    ) -> (f32, bool) {
        let rows = rows_below(it, by_meaning);
        let known = self
            .by_item
            .get(&it.id)
            .filter(|m| m.rows == rows)
            .map(|m| (m.generation, m.height));
        if let Some((generation, height)) = known {
            if generation == self.generation {
                return (height, true);
            }
        }
        if Instant::now() >= deadline {
            return (known.map_or(stand_in, |(_, height)| height), false);
        }
        let height = measure();
        let generation = self.generation;
        self.by_item.insert(
            it.id,
            Measured {
                generation,
                rows,
                height,
            },
        );
        (height, true)
    }

    /// Drops the heights of items no longer in `library`, once there are
    /// more heights than items.
    fn forget_gone(&mut self, library: &Library) {
        if self.by_item.len() > library.items().len() {
            self.by_item.retain(|id, _| library.get(*id).is_some());
        }
    }

    /// Drops the cached fitted height for one item after it is edited inline.
    pub(crate) fn forget_item(&mut self, id: u64) {
        self.by_item.remove(&id);
    }
}

/// Splits contiguous items with the same `Group` into `(group, start..end)` runs.
fn group_runs(groups: impl Iterator<Item = Group>) -> Vec<(Group, std::ops::Range<usize>)> {
    let mut runs: Vec<(Group, std::ops::Range<usize>)> = Vec::new();
    for (idx, group) in groups.enumerate() {
        match runs.last_mut() {
            Some((g, range)) if *g == group => range.end = idx + 1,
            _ => runs.push((group, idx..idx + 1)),
        }
    }
    runs
}

impl App {
    /// The height of each result's card when cards are as tall as their
    /// content, `card_w` wide, `same` tall when they are all the same.
    fn fitted_heights(&mut self, ui: &Ui, card_w: f32, same: f32) -> Vec<f32> {
        self.card_heights.start(CardLayout {
            width: card_w,
            compact: self.cfg.density == Density::Compact,
            rtl: i18n::rtl(),
            pixels_per_point: ui.pixels_per_point(),
        });
        let deadline = Instant::now() + MEASURE_TIME;
        let mut behind = false;
        let heights = self
            .results
            .iter()
            .map(|hit| match self.library.get(hit.id) {
                Some(it) => {
                    let by_meaning = hit.by_meaning;
                    let measure = || fitted_height(ui, it, by_meaning, card_w, same);
                    let (height, current) = self
                        .card_heights
                        .height(it, by_meaning, deadline, same, measure);
                    behind |= !current;
                    height
                }
                None => same,
            })
            .collect();
        self.card_heights.forget_gone(&self.library);
        // The cards not measured in time are measured in the next frames.
        if behind {
            ui.ctx().request_repaint();
        }
        heights
    }

    /// Cards in as many columns as fit, like a pinboard.
    pub(super) fn grid(&mut self, ui: &mut Ui) {
        if self.results.is_empty() {
            // Until the first results come, show nothing rather than "no matches".
            if !self.searching {
                self.empty_list(ui);
            }
            return;
        }
        // As wide as the cards, which leave room for the scroll bar.
        let full = ui.available_width();
        self.checklist_above(ui, 0.0, full - 12.0);
        let compact = self.cfg.density == Density::Compact;
        let gap = GRID_GAP;
        let card_h = if compact { 150.0 } else { 210.0 };
        // Leave room for the scroll bar so cards don't jump when it appears.
        let width = ui.available_width() - 12.0;
        let cols = cards_per_row(width);
        let card_w = (width - gap * (cols as f32 - 1.0)) / cols as f32;
        self.grid_cols = cols;
        // Where each card goes from the grid's top left, in the results'
        // order: in rows, or stacked in columns, each card in the shortest
        // one (D69); cards of one height make plain rows. When browsing in
        // date order with group_by_date on, section headers split groups.
        let fit = self.cfg.card_height == CardHeight::Fit;
        let heights: Vec<f32> = if fit {
            self.fitted_heights(ui, card_w, card_h)
        } else {
            vec![card_h; self.results.len()]
        };
        let link = self.weaker_link_place();
        let split = link
            .and_then(|link| link.first_weak)
            .unwrap_or(self.results.len());
        let searching = !crate::search::parse_query(&self.list.query).text.is_empty();
        let day_headers = !searching
            && link.is_none()
            && self.cfg.group_by_date
            && self.sort() == SortOrder::Recent;
        let pinned_first = self.cfg.pinned_first;
        let bottom = |places: &[Rect]| places.iter().map(|p| p.bottom() + gap).fold(0.0, f32::max);
        let mut headers: Vec<(Group, usize, f32)> = Vec::new();
        let (places, strong_h, link_h, total) = if day_headers {
            let runs = group_runs(self.results.iter().map(|h| {
                self.library
                    .get(h.id)
                    .map_or(Group::Older, |it| Group::of(it, pinned_first))
            }));
            let mut places = Vec::with_capacity(self.results.len());
            let mut y = 0.0;
            for (group, range) in runs {
                headers.push((group, range.len(), y));
                y += GRID_HEADER_H;
                let group_places = stack(&heights[range], cols, card_w, gap);
                places.extend(
                    group_places
                        .into_iter()
                        .map(|p| p.translate(Vec2::new(0.0, y))),
                );
                y = bottom(&places);
            }
            let total = y;
            (places, total, 0.0, total)
        } else {
            let mut places = stack(&heights[..split], cols, card_w, gap);
            let strong_h = bottom(&places);
            let link_h = if link.is_some() { WEAKER_LINE } else { 0.0 };
            let below = Vec2::new(0.0, strong_h + link_h);
            places.extend(
                stack(&heights[split..], cols, card_w, gap)
                    .into_iter()
                    .map(|p| p.translate(below)),
            );
            let total = bottom(&places).max(strong_h + link_h);
            (places, strong_h, link_h, total)
        };
        // Plain rows step by index; otherwise the arrow keys go by place.
        self.grid_places = if fit || split < self.results.len() || day_headers {
            self.results
                .iter()
                .map(|h| h.id)
                .zip(places.iter().copied())
                .collect()
        } else {
            Vec::new()
        };

        // A scroll place of its own: the list's rows are shorter than cards.
        let mut sa = egui::ScrollArea::vertical()
            .id_salt("grid")
            .auto_shrink([false, false]);
        let placing = self.placing_anchor();
        let card_places = || {
            self.results
                .iter()
                .zip(&places)
                .map(|(hit, place)| (hit.id, place.top(), place.bottom()))
        };
        if placing {
            let anchor = self.view_anchor;
            let view = ui.available_height();
            if let Some(offset) = anchored_offset(anchor, card_places(), view, total) {
                sa = sa.vertical_scroll_offset(offset);
            }
        }
        let (off, view_h) = self.list_view;
        // Until the grid has been drawn once, its height is unknown: the
        // scroll waits for that frame.
        if self.scroll_to_selected && view_h > 0.0 {
            self.scroll_to_selected = false;
            if let Some(i) = self
                .list
                .selected
                .and_then(|id| self.results.iter().position(|h| h.id == id))
            {
                let place = places[i];
                if place.top() < off {
                    sa = sa.vertical_scroll_offset(place.top());
                } else if place.bottom() > off + view_h {
                    sa = sa.vertical_scroll_offset(place.bottom() + gap - view_h);
                }
            }
        }

        let terms = search_words(&self.list.query);
        let mut actions = Vec::new();
        // A right-click, or Shift+F10 on the selected card, opens a menu.
        let mut open_menu = None;
        let menu_key = self.menu_by_key;
        // After a delete the cards after it glide into the gap.
        let moving = ui.ctx().style_of(ui.ctx().theme()).animation_time > 0.0;
        let glide = if moving && self.glide_until.is_some_and(|t| Instant::now() < t) {
            GLIDE_TIME
        } else {
            0.0
        };
        // The hover buttons' tips name their keys.
        let keys = self.cfg.keys.clone();
        let quick_way = quick_copy_way(&keys, self.win.previous.load(Ordering::SeqCst));
        // While an item's menu is open, the cards under it stay calm.
        let menu_open = self.item_menu.as_ref().is_some_and(|m| !m.in_popup);
        let frame = ui.ctx().cumulative_pass_nr();
        let (library, results, thumbs, loader, selected, seen, programs, marked) = (
            &self.library,
            &self.results,
            &self.thumbs,
            &mut self.loader,
            self.list.selected,
            &mut self.thumb_seen,
            &mut self.programs,
            &self.list.marked,
        );
        let (code_colors, color_code) = (&mut self.code_colors, self.cfg.code_colors);
        let out = sa.show_viewport(ui, |ui, viewport| {
            ui.set_height(total);
            let origin = ui.max_rect().min;
            for &(group, count, header_y) in &headers {
                if header_y + GRID_HEADER_H >= viewport.min.y && header_y <= viewport.max.y {
                    let hrect = Rect::from_min_size(
                        Pos2::new(origin.x, origin.y + header_y),
                        Vec2::new(width, GRID_HEADER_H),
                    );
                    list::paint_header(ui, hrect, group, count);
                }
            }
            let shows =
                |place: &Rect| place.bottom() >= viewport.min.y && place.top() <= viewport.max.y;
            // Cards fill from the reading-start side.
            let corner = |place: &Rect| {
                let x = if i18n::rtl() {
                    (cols as f32 - 1.0) * (card_w + gap) - place.left()
                } else {
                    place.left()
                };
                Pos2::new(x, place.top())
            };
            // Only the cards that show glide: one that comes into view is
            // at its place, not on its way from where it last showed.
            let (card_ids, corners): (Vec<u64>, Vec<Pos2>) = results
                .iter()
                .zip(&places)
                .filter(|(_, place)| shows(place))
                .map(|(hit, place)| (hit.id, corner(place)))
                .unzip();
            let glides = egui::Id::unique("card-glides");
            let on_the_way = motion::glide(ui.ctx(), glides, &card_ids, &corners, glide);
            let mut corners = on_the_way.into_iter();
            for (hit, place) in results.iter().zip(&places) {
                if !shows(place) {
                    continue;
                }
                let at = corners.next().unwrap_or(corner(place));
                let rect = Rect::from_min_size(
                    Pos2::new(origin.x + at.x, origin.y + at.y + 2.0),
                    place.size(),
                );
                let Some(it) = library.get(hit.id) else {
                    continue;
                };
                let thumb = thumb_for(it, thumbs, loader, (&mut *seen, frame));
                let resp = ui.interact(rect, egui::Id::unique(("card", it.id)), Sense::CLICK);
                let chosen = Some(it.id) == selected;
                // Selected alone or together with others.
                let lit = chosen || marked.contains(&it.id);
                let program = it.program.as_deref().and_then(|p| programs.get(p));
                resp.widget_info(|| {
                    let mut name = item_name(it, program);
                    if hit.by_meaning {
                        name = format!("{name}, {}", t!("item-by-meaning"));
                    }
                    egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, lit, name)
                });
                let hot = !menu_open && ui.rect_contains_pointer(rect);
                let relevance = relevance_level(hit);
                // Code in its colors once they are ready (D95).
                let colored = (color_code && is_code(it))
                    .then(|| code_colors.of(it))
                    .flatten();
                let colored = colored.as_deref();
                let parts = paint_card_full(
                    ui,
                    rect,
                    hot,
                    it,
                    thumb,
                    program,
                    relevance,
                    lit,
                    &terms,
                    colored,
                    hit.by_meaning,
                );
                if let Some(chip) = parts.meaning_chip {
                    let id = egui::Id::unique(("meaning-chip", it.id));
                    tip(
                        ui.interact(chip, id, Sense::hover()),
                        &t!("item-by-meaning-tip"),
                    );
                }
                let mut copied_color = false;
                if let Some((copy_rect, other_value)) = parts.color_copy {
                    let c_resp = ui
                        .interact(
                            copy_rect,
                            egui::Id::unique(("color-copy", it.id)),
                            Sense::click(),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    let tip_label = t!("details-copy-color", value = bidi::isolate(&other_value));
                    if tip(c_resp, &tip_label).clicked() {
                        actions.push(Command::CopyText(other_value));
                        copied_color = true;
                    }
                }
                if resp.clicked() && !copied_color {
                    // Ctrl and Shift select several.
                    let keys = ui.input(|i| i.modifiers);
                    actions.push(match (keys.command, keys.shift) {
                        (true, _) => Command::ToggleMark(it.id),
                        (_, true) => Command::MarkRange(it.id),
                        _ => Command::Select(it.id),
                    });
                }
                if resp.double_clicked() {
                    actions.push(Command::Copy(it.id, Paste::Yes));
                }
                if resp.secondary_clicked() {
                    let at = resp.interact_pointer_pos().unwrap_or(rect.center());
                    open_menu = Some((it.id, at, false));
                } else if menu_key && chosen {
                    let corner = Pos2::new(rect.left() + 16.0, rect.bottom() - 8.0);
                    let at = flip(rect, Rect::from_min_size(corner, Vec2::ZERO)).min;
                    open_menu = Some((it.id, at, true));
                }
                if hot {
                    let size = 30.0;
                    let y = rect.bottom() - CARD_FOOTER / 2.0 - size / 2.0;
                    let at = |x: f32| {
                        flip(
                            rect,
                            Rect::from_min_size(Pos2::new(x, y), Vec2::splat(size)),
                        )
                    };
                    let pin = if it.pinned {
                        (Icon::PinFilled, hint(&t!("item-unpin"), &keys.pin))
                    } else {
                        (Icon::Pin, hint(&t!("item-pin"), &keys.pin))
                    };
                    for (b, icon, tip, action) in [
                        (
                            at(rect.left() + 8.0),
                            Icon::Delete,
                            hint(&t!("item-delete"), &keys.delete),
                            Command::Delete(it.id),
                        ),
                        (
                            at(rect.right() - 8.0 - 3.0 * size - 8.0),
                            pin.0,
                            pin.1,
                            Command::Pin(it.id),
                        ),
                        (
                            at(rect.right() - 8.0 - 2.0 * size - 4.0),
                            quick_way.0,
                            quick_way.1.clone(),
                            Command::Copy(it.id, quick_way.2),
                        ),
                        (
                            at(rect.right() - 8.0 - size),
                            Icon::Open,
                            t!("item-open-details"),
                            Command::Open(it.id),
                        ),
                    ] {
                        if icon_button_at(
                            ui,
                            b,
                            egui::Id::unique(("card-action", it.id, &tip)),
                            icon,
                            &tip,
                        )
                        .clicked()
                        {
                            actions.push(action);
                        }
                    }
                }
            }
            let link_shown = strong_h <= viewport.max.y && strong_h + link_h >= viewport.min.y;
            if let Some(link) = link.filter(|_| link_shown) {
                let rect = Rect::from_min_size(
                    Pos2::new(origin.x, origin.y + strong_h),
                    Vec2::new(width, link_h),
                );
                actions.extend(link.clicked(ui, rect));
            }
        });
        self.list_view = (out.state.clamped_offset().y, out.inner_rect.height());
        let (offset, view) = self.list_view;
        self.view_anchor = anchor_among(card_places(), self.list.selected, offset, view);
        self.apply_actions(actions);
        self.after_rows(open_menu, false);
        self.item_menu(ui, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_stack_in_the_shortest_column() {
        let places = stack(&[100.0, 50.0, 80.0, 30.0], 2, 200.0, 10.0);
        let at = |i: usize| (places[i].left(), places[i].top());
        assert_eq!(at(0), (0.0, 0.0));
        assert_eq!(at(1), (210.0, 0.0));
        // The second column ends at 60, the first at 110.
        assert_eq!(at(2), (210.0, 60.0));
        assert_eq!(at(3), (0.0, 110.0));
    }

    /// Runs `check` in a frame of a window with the app's fonts, at
    /// `scale` pixels per point.
    fn in_window(scale: f32, mut check: impl FnMut(&Ui)) {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(scale);
        add_fonts(&ctx);
        // The fonts apply from the next frame; the font atlas uploads no
        // renderer takes here are dropped.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        ctx.run_ui(egui::RawInput::default(), |ui| check(ui))
            .textures_delta
            .clear();
        assert_eq!(ctx.pixels_per_point(), scale);
    }

    /// How many lines laid-out text has.
    fn rows(lines: &[(Arc<egui::Galley>, bool)]) -> usize {
        lines.iter().map(|(g, _)| g.rows.len()).sum()
    }

    /// A card as tall as its content shows every line the cap allows, with
    /// no room left over, and a one-line card is as tall as one line needs.
    #[test]
    fn a_fitted_card_holds_every_line_the_cap_allows() {
        let text = |id: u64, text: &str| Item::new(id, Kind::Text, Origin::Clipboard, text.into());
        let long = "word ".repeat(400);
        let samples = [
            text(1, "Lunch at noon"),
            text(2, "Call the bank\nPick up the parcel\nBook the flights"),
            text(3, "fn main() {\n    println!(\"Hello, world!\");\n}"),
            text(
                4,
                "Dear team, the new version is out. Please update and tell me what you think.",
            ),
            text(
                5,
                "SELECT name, total FROM orders WHERE total > 1000 ORDER BY total DESC;",
            ),
            text(6, "موعد الاجتماع يوم الخميس الساعة العاشرة والنصف صباحًا"),
            text(7, &long),
        ];
        let tagged: Vec<Item> = samples
            .iter()
            .map(|it| {
                let mut it = it.clone();
                it.tags = vec!["work".into()];
                it
            })
            .collect();
        for scale in [1.0, 1.25, 1.5] {
            in_window(scale, |ui| {
                for (it, width, same) in samples.iter().chain(&tagged).flat_map(|it| {
                    [240.0, 300.0, 370.0, 494.0]
                        .into_iter()
                        .flat_map(move |width| [150.0, 210.0].map(|same| (it, width, same)))
                }) {
                    let case = format!("{:?} at {width} by {same}, scale {scale}", it.text);
                    let tagged = !it.tags.is_empty();
                    let height = fitted_height(ui, it, false, width, same);
                    assert!(height <= same * 1.6, "{case}: {height}");
                    let card = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height));
                    let body = card_body(card, usize::from(tagged));
                    let code = is_code(it);
                    let extra = if code {
                        CODE_HEADER_H + space::TINY + 2.0 * CODE_SURFACE_PAD
                    } else {
                        0.0
                    };
                    let inner_of = |b: Rect| {
                        if code {
                            Vec2::new(
                                (b.width() - 2.0 * CODE_SURFACE_PAD).max(40.0),
                                (b.height() - extra)
                                    .max(line_height(ui, &FontId::monospace(size::CONTROL))),
                            )
                        } else {
                            b.size()
                        }
                    };
                    // As the card draws it, all of it, and at the cap.
                    let (shown, _) = card_text(ui, it, &[], inner_of(body), None);
                    let every = Vec2::new(inner_of(body).x, f32::INFINITY);
                    let (all, _) = card_text(ui, it, &[], every, None);
                    let tallest = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, same * 1.6));
                    let (capped, _) = card_text(
                        ui,
                        it,
                        &[],
                        inner_of(card_body(tallest, usize::from(tagged))),
                        None,
                    );
                    assert_eq!(rows(&shown), rows(&capped), "{case}");
                    if *it.text == *long {
                        assert!(rows(&shown) < rows(&all), "{case}: the long text is cut");
                        assert!(shown[0].0.elided, "{case}: it ends with the cut-off mark");
                    } else {
                        assert_eq!(rows(&shown), rows(&all), "{case}: a line was lost");
                    }
                    // Exactly as tall as its lines (plus header & padding for code).
                    let lines_h: f32 = shown.iter().map(|(g, _)| g.size().y).sum();
                    assert!(
                        (lines_h + extra - body.height()).abs() < 0.01,
                        "{case}: {lines_h} + {extra} vs {}",
                        body.height()
                    );
                }
                let one_line = fitted_height(ui, &samples[0], false, 370.0, 210.0);
                let line = line_height(ui, &FontId::proportional(size::LARGE));
                let expected = CARD_PADDING + line + BELOW_CONTENT + CARD_FOOTER;
                assert!((one_line - expected).abs() < 0.01, "{one_line} {expected}");
            });
        }
    }

    /// A weaker match's card shows no bars, and its program's name takes
    /// their room, as on the card of a match without a meaning score. A
    /// strong match's card shows its bars.
    #[test]
    fn a_weaker_match_shows_no_bars_on_its_card() {
        let ctx = egui::Context::default();
        add_fonts(&ctx);
        // The fonts apply from the next frame.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let mut it = Item::new(1, Kind::Text, Origin::Clipboard, "Lunch at noon".into());
        it.app = Some("Inventory and Order Tracker Desktop.exe".into());
        // How many bars the card shows, and its program's name as shown.
        let card = |closeness: Option<f32>, weak: bool| {
            let hit = Hit {
                id: 1,
                closeness,
                weak,
                by_meaning: false,
            };
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let rect = Rect::from_min_size(Pos2::new(0.0, 100.0), Vec2::new(240.0, 210.0));
                let relevance = relevance_level(&hit);
                paint_card(
                    ui,
                    rect,
                    false,
                    &it,
                    None,
                    None,
                    relevance,
                    false,
                    &[],
                    None,
                    false,
                );
            });
            output.textures_delta.clear();
            let mut bars = 0;
            let mut name = None;
            for clipped in &output.shapes {
                match &clipped.shape {
                    egui::Shape::Rect(shape) if shape.rect.width() == 4.0 => bars += 1,
                    egui::Shape::Text(text) if text.galley.text().starts_with("Inventory") => {
                        name = Some(text.galley.text().to_string());
                    }
                    _ => {}
                }
            }
            (bars, name.expect("the program's name"))
        };
        let (strong, strong_name) = card(Some(1.0), false);
        let (weak, weak_name) = card(Some(0.2), true);
        let (plain, plain_name) = card(None, false);
        assert_eq!((strong, weak, plain), (3, 0, 0), "bars");
        assert_eq!(weak_name, plain_name);
        assert!(
            weak_name.chars().count() > strong_name.chars().count(),
            "{weak_name} {strong_name}"
        );
    }

    /// A color's card: a swatch 40 points square at the top of its body,
    /// on the side its value is written from, and its two lines 12 points
    /// beside it, centred on its height. A card as tall as its content is
    /// as tall as that. From the left, or in Arabic a value with no letters
    /// from the right.
    fn check_color_card() {
        let ctx = egui::Context::default();
        add_fonts(&ctx);
        // The fonts apply from the next frame.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        for value in ["#5865F2", "#123456"] {
            let it = Item::new(1, Kind::Text, Origin::Clipboard, value.into());
            let color = color_in(value).expect("a color");
            let other_way = color_other_way(value, color);
            let rtl = bidi::starts_rtl(value, i18n::rtl());
            for fitted in [false, true] {
                let case = format!("{value}, fitted {fitted}, rtl {rtl}");
                let mut card = Rect::NOTHING;
                let mut expected_body = 0.0;
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    expected_body = color_content_height(ui);
                    let height = if fitted {
                        fitted_height(ui, &it, false, 300.0, 210.0)
                    } else {
                        210.0
                    };
                    card = Rect::from_min_size(Pos2::new(0.0, 100.0), Vec2::new(300.0, height));
                    paint_card(
                        ui,
                        card,
                        false,
                        &it,
                        None,
                        None,
                        None,
                        false,
                        &[],
                        None,
                        false,
                    );
                });
                output.textures_delta.clear();
                let body = card_body(card, 0);
                let mut swatches = Vec::new();
                let (mut value_line, mut other_line) = (None, None);
                for clipped in &output.shapes {
                    match &clipped.shape {
                        egui::Shape::Rect(shape) if shape.fill == color => {
                            swatches.push(shape.rect)
                        }
                        egui::Shape::Text(text) => {
                            let at = text.galley.rect.translate(text.pos.to_vec2());
                            let words = text.galley.text();
                            if words == value {
                                value_line = Some(at);
                            } else if words.contains(&other_way) {
                                other_line = Some(at);
                            }
                        }
                        _ => {}
                    }
                }
                assert_eq!(swatches.len(), 1, "{case}: {swatches:?}");
                let swatch = swatches[0];
                assert_eq!(swatch.width(), body.width(), "{case}");
                assert_eq!(swatch.height(), COLOR_BANNER_H, "{case}");
                assert_eq!(swatch.left_top(), body.left_top(), "{case}");
                let (value_line, other_line) = (value_line.expect(&case), other_line.expect(&case));
                assert!(
                    swatch.contains(value_line.center()),
                    "{case}: value should be centered on banner"
                );
                assert!(other_line.top() >= swatch.bottom(), "{case}");
                if fitted {
                    assert!(
                        (body.height() - expected_body).abs() <= 0.01,
                        "{case}: {} vs {expected_body}",
                        body.height()
                    );
                    assert!(other_line.bottom() <= body.bottom() + 1.0, "{case}");
                }
            }
        }
    }

    #[test]
    fn a_color_card_shows_a_small_swatch() {
        check_color_card();
    }

    #[test]
    fn a_color_card_shows_a_small_swatch_right_to_left() {
        crate::i18n::passes_in_arabic(
            module_path!(),
            "a_color_card_shows_a_small_swatch_in_arabic",
        );
    }

    #[test]
    #[ignore = "run in a process of its own by a_color_card_shows_a_small_swatch_right_to_left"]
    fn a_color_card_shows_a_small_swatch_in_arabic() {
        if crate::i18n::arabic_run() {
            check_color_card();
        }
    }

    /// In the dark theme a card's picture rests dimmer and shows in full
    /// under the pointer or selected; the light theme shows it in full.
    #[test]
    fn a_cards_picture_rests_dimmer_in_the_dark_theme() {
        let mut it = Item::new(1, Kind::Image, Origin::Clipboard, "".into());
        (it.width, it.height) = (480, 320);
        for dark in [true, false] {
            for (hot, selected) in [(false, false), (true, false), (false, true)] {
                let ctx = egui::Context::default();
                add_fonts(&ctx);
                ctx.set_theme(if dark {
                    egui::Theme::Dark
                } else {
                    egui::Theme::Light
                });
                let white = egui::ColorImage::filled([48, 32], Color32::WHITE);
                let thumb = ctx.load_texture("picture", white, Default::default());
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    let rect = Rect::from_min_size(Pos2::new(0.0, 100.0), Vec2::new(300.0, 210.0));
                    let picture = Some(thumb.clone());
                    paint_card(
                        ui,
                        rect,
                        hot,
                        &it,
                        picture,
                        None,
                        None,
                        selected,
                        &[],
                        None,
                        false,
                    );
                });
                output.textures_delta.clear();
                let tints: Vec<Color32> = output
                    .shapes
                    .iter()
                    .filter_map(|clipped| match &clipped.shape {
                        egui::Shape::Rect(shape) => shape
                            .brush
                            .as_ref()
                            .filter(|brush| brush.fill_texture_id == thumb.id())
                            .map(|_| shape.fill),
                        _ => None,
                    })
                    .collect();
                let lit = hot || selected;
                let expected = theme::picture_tint(dark, if lit { 1.0 } else { 0.0 });
                let case = format!("dark {dark}, hot {hot}, selected {selected}");
                assert_eq!(tints, [expected], "{case}");
                let full = !dark || lit;
                assert_eq!(expected == Color32::WHITE, full, "{case}");
            }
        }
    }

    /// On a selected card, alone or with others, each tag's chip and the
    /// "+N tags" chip are the card's own color at rest, opaque; on a card
    /// at rest or under the pointer they keep their see-through tints. In
    /// both themes, with both Dark panels choices. The theme's tests check
    /// the contrasts.
    #[test]
    fn a_tag_chip_takes_the_cards_color_on_a_selected_card() {
        let mut it = Item::new(1, Kind::Text, Origin::Clipboard, "Invoice 4821".into());
        let tags = [
            "finance",
            "quarterly reports",
            "to read later",
            "receipts",
            "travel plans",
            "taxes 2026",
        ];
        it.tags = tags.map(String::from).to_vec();
        let more: Vec<String> = (1..=tags.len())
            .map(|n| t!("tags-more", count = n))
            .collect();
        let is_more = |shown: &str| more.iter().any(|m| m == shown);
        let card = Rect::from_min_size(Pos2::new(0.0, 100.0), Vec2::new(300.0, 210.0));
        for panels in [
            crate::config::DarkPanels::Darker,
            crate::config::DarkPanels::Lighter,
        ] {
            for theme in [egui::Theme::Light, egui::Theme::Dark] {
                let ctx = egui::Context::default();
                add_fonts(&ctx);
                style(&ctx, panels);
                ctx.set_theme(theme);
                // The fonts apply from the next frame.
                ctx.run_ui(egui::RawInput::default(), |_| {})
                    .textures_delta
                    .clear();
                for (hot, selected) in [(false, false), (true, false), (false, true)] {
                    let mut fill = Color32::PLACEHOLDER;
                    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                        fill = ui.visuals().extreme_bg_color;
                        paint_card(
                            ui,
                            card,
                            hot,
                            &it,
                            None,
                            None,
                            None,
                            selected,
                            &[],
                            None,
                            false,
                        );
                    });
                    output.textures_delta.clear();
                    let (mut fills, mut words) = (Vec::new(), Vec::new());
                    for clipped in &output.shapes {
                        match &clipped.shape {
                            egui::Shape::Rect(shape) => fills.push((shape.rect, shape.fill)),
                            egui::Shape::Text(text) => {
                                let shown = text.galley.text();
                                if shown.starts_with("# ") || is_more(shown) {
                                    let at = text.galley.rect.translate(text.pos.to_vec2());
                                    words.push((shown.to_string(), at));
                                }
                            }
                            _ => {}
                        }
                    }
                    let case = format!("{panels:?}, {theme:?}, hot {hot}, selected {selected}");
                    assert!(words.iter().any(|(w, _)| !is_more(w)), "{case}: a tag");
                    assert!(words.iter().any(|(w, _)| is_more(w)), "{case}: +N tags");
                    for (shown, at) in &words {
                        let chip = fills
                            .iter()
                            .filter(|(rect, _)| rect.contains_rect(*at) && rect.height() < 40.0)
                            .min_by(|a, b| a.0.area().total_cmp(&b.0.area()))
                            .map(|(_, fill)| *fill)
                            .unwrap_or_else(|| panic!("{case}: the chip of {shown:?}"));
                        if selected {
                            assert_eq!(chip, fill, "{case}: {shown:?}");
                            assert_eq!(chip.a(), 255, "{case}: {shown:?}");
                        } else {
                            assert!(chip.a() < 255, "{case}: {shown:?} on {chip:?}");
                        }
                    }
                }
            }
        }
    }

    /// In the dark theme a card at rest has an edge as strong with both
    /// Dark panels choices: gray 110 around the cards of Lighter panels
    /// (gray 30), 99 around Darker's (gray 10). The theme's tests check
    /// that both have the same contrast. In the light theme the edge is
    /// not seen.
    #[test]
    fn a_dark_cards_edge_is_as_strong_with_both_panels() {
        use crate::config::DarkPanels;
        let it = Item::new(1, Kind::Text, Origin::Clipboard, "Lunch at noon".into());
        let card = Rect::from_min_size(Pos2::new(0.0, 100.0), Vec2::new(300.0, 210.0));
        for (panels, theme, fill, edge) in [
            (DarkPanels::Darker, egui::Theme::Dark, 10, Some(99)),
            (DarkPanels::Lighter, egui::Theme::Dark, 30, Some(110)),
            (DarkPanels::Lighter, egui::Theme::Light, 255, None),
        ] {
            let ctx = egui::Context::default();
            add_fonts(&ctx);
            style(&ctx, panels);
            ctx.set_theme(theme);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                paint_card(
                    ui,
                    card,
                    false,
                    &it,
                    None,
                    None,
                    None,
                    false,
                    &[],
                    None,
                    false,
                );
            });
            output.textures_delta.clear();
            // The card's surface: the rect as big as the card, under its
            // shadow.
            let mut shapes: Vec<&egui::Shape> =
                output.shapes.iter().map(|clipped| &clipped.shape).collect();
            let mut surfaces = Vec::new();
            while let Some(shape) = shapes.pop() {
                match shape {
                    egui::Shape::Vec(inner) => shapes.extend(inner),
                    egui::Shape::Rect(rect) if rect.rect == card => surfaces.push(rect.clone()),
                    _ => {}
                }
            }
            let case = format!("{panels:?}, {theme:?}");
            assert_eq!(surfaces.len(), 1, "{case}: {surfaces:?}");
            let surface = &surfaces[0];
            assert_eq!(surface.fill, Color32::from_gray(fill), "{case}");
            assert_eq!(surface.stroke.width, 1.0, "{case}");
            let expected = edge.map_or(Color32::TRANSPARENT, Color32::from_gray);
            assert_eq!(surface.stroke.color, expected, "{case}");
        }
    }

    /// A card found by meaning shows the chip in a row of its own above its
    /// tags, at the reading start, and its content leaves room for both.
    fn check_meaning_chip() {
        let ctx = egui::Context::default();
        add_fonts(&ctx);
        icons::register(&ctx);
        // The fonts apply from the next frame.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let mut it = Item::new(1, Kind::Text, Origin::Clipboard, "Lunch at noon".into());
        it.tags = vec!["work".into()];
        let card = Rect::from_min_size(Pos2::new(0.0, 100.0), Vec2::new(300.0, 210.0));
        let mut chip = None;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            chip = paint_card(
                ui,
                card,
                false,
                &it,
                None,
                None,
                None,
                false,
                &[],
                None,
                true,
            );
        });
        output.textures_delta.clear();
        let chip = chip.expect("a chip on a card found by meaning");
        let tags_top = card.bottom() - CARD_FOOTER - TAG_ROW;
        assert!(chip.bottom() <= tags_top, "above the tags: {chip:?}");
        assert!(
            card_body(card, 2).bottom() <= chip.top(),
            "the content ends above it"
        );
        if i18n::rtl() {
            assert!(
                (chip.right() - (card.right() - CARD_PADDING)).abs() < 0.5,
                "{chip:?}"
            );
        } else {
            assert!(
                (chip.left() - (card.left() + CARD_PADDING)).abs() < 0.5,
                "{chip:?}"
            );
        }
        let label = t!("item-by-meaning");
        let drawn = output.shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => {
                text.galley.text() == label
                    && chip.contains_rect(text.galley.rect.translate(text.pos.to_vec2()))
            }
            _ => false,
        });
        assert!(drawn, "its words inside it");
        // Without it, no chip.
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let none = paint_card(
                ui,
                card,
                false,
                &it,
                None,
                None,
                None,
                false,
                &[],
                None,
                false,
            );
            assert!(none.is_none());
        });
        output.textures_delta.clear();
    }

    #[test]
    fn a_card_found_by_meaning_shows_the_chip() {
        check_meaning_chip();
    }

    #[test]
    fn a_card_found_by_meaning_shows_the_chip_in_arabic_too() {
        crate::i18n::passes_in_arabic(
            module_path!(),
            "a_card_found_by_meaning_shows_the_chip_in_arabic",
        );
    }

    #[test]
    #[ignore = "run in a process of its own by a_card_found_by_meaning_shows_the_chip_in_arabic_too"]
    fn a_card_found_by_meaning_shows_the_chip_in_arabic() {
        if crate::i18n::arabic_run() {
            check_meaning_chip();
        }
    }

    #[test]
    fn a_card_is_measured_once_for_each_layout() {
        let mut heights = CardHeights::default();
        let mut it = Item::new(1, Kind::Text, Origin::Clipboard, "Lunch at noon".into());
        let layout = |width: f32| CardLayout {
            width,
            compact: false,
            rtl: false,
            pixels_per_point: 1.0,
        };
        let later = Instant::now() + Duration::from_secs(600);
        heights.start(layout(300.0));
        assert_eq!(
            heights.height(&it, false, later, 210.0, || 84.0),
            (84.0, true)
        );
        // The next frame with nothing new measures nothing.
        heights.start(layout(300.0));
        let not_again = || -> f32 { panic!("measured again") };
        assert_eq!(
            heights.height(&it, false, later, 210.0, not_again),
            (84.0, true)
        );
        // Another width measures again; out of time, the height of the
        // earlier width stands in.
        heights.start(layout(280.0));
        let no_time = Instant::now();
        assert_eq!(
            heights.height(&it, false, no_time, 210.0, not_again),
            (84.0, false)
        );
        assert_eq!(
            heights.height(&it, false, later, 210.0, || 106.0),
            (106.0, true)
        );
        // Tags add their row: measured again, and until then the card is as
        // tall as cards of one height.
        it.tags = vec!["work".into()];
        assert_eq!(
            heights.height(&it, false, no_time, 210.0, not_again),
            (210.0, false)
        );
        assert_eq!(
            heights.height(&it, false, later, 210.0, || 134.0),
            (134.0, true)
        );
        // So does the meaning chip, in a search that finds the item by meaning.
        assert_eq!(
            heights.height(&it, true, no_time, 210.0, not_again),
            (210.0, false)
        );
        assert_eq!(
            heights.height(&it, true, later, 210.0, || 162.0),
            (162.0, true)
        );
    }

    #[test]
    fn group_runs_splits_contiguous_sections() {
        let runs = group_runs(
            [
                Group::Pinned,
                Group::Pinned,
                Group::Today,
                Group::Older,
                Group::Older,
                Group::Older,
            ]
            .into_iter(),
        );
        assert_eq!(
            runs,
            vec![
                (Group::Pinned, 0..2),
                (Group::Today, 2..3),
                (Group::Older, 3..6),
            ]
        );
    }

    #[test]
    fn text_card_excerpt_centers_on_deep_match() {
        let mut lines: Vec<String> = (1..=30).map(|i| format!("line {i}")).collect();
        lines[24] = "critical timeout reached on port 5432".into();
        let doc = lines.join("\n");
        let excerpt = text_card_excerpt(&doc, &["timeout".into()]);
        assert!(excerpt.starts_with("…\n"), "{excerpt}");
        assert!(excerpt.contains("critical timeout reached"), "{excerpt}");
    }

    #[test]
    fn image_card_draws_ocr_match_strip_during_search() {
        let ctx = egui::Context::default();
        add_fonts(&ctx);
        icons::register(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let white = egui::ColorImage::filled([64, 48], Color32::WHITE);
        let thumb = ctx.load_texture("ocr-img", white, Default::default());
        let mut it = Item::new(1, Kind::Image, Origin::Clipboard, "".into());
        (it.width, it.height) = (640, 480);
        it.ocr = Some("Monthly Receipt Total $42.00".into());
        let card = Rect::from_min_size(Pos2::ZERO, Vec2::new(280.0, 210.0));
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            paint_card(
                ui,
                card,
                false,
                &it,
                Some(thumb.clone()),
                None,
                None,
                false,
                &["receipt".into()],
                None,
                false,
            );
        });
        output.textures_delta.clear();
        let has_ocr_text = output.shapes.iter().any(|c| match &c.shape {
            egui::Shape::Text(t) => t.galley.text().contains("Receipt"),
            _ => false,
        });
        assert!(
            has_ocr_text,
            "expected OCR match snippet strip on image card"
        );
    }
}
