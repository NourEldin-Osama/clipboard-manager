//! Row painting, second-line metadata, time column, and popup fade.

use super::list::{paint_relevance, relevance_level, ROW_PADDING};
use super::*;
use crate::app::programs::Program;

/// `hot` while the pointer is over the row: its hover buttons then take the
/// far end, so the time and badges are left out and the text ends in a
/// fade before them, laid out as at rest. A row with two lines
/// names the `program` the item came from on its second line. Rows
/// `in_popup` leave room at the start for the numbers of quick paste, and
/// show `number`; a picture there is a thumbnail at the symbols' size.
/// `dated` rows sit under a day header, which gives their day; rows
/// `under_pinned` sit under the Pinned header, which says they are pinned.
/// The rows share a time column `time_column` wide, and each keeps the
/// pin's slot before it, so times, pins and relevance bars line up down
/// the list. In the popup the time stands under the title, at the end of the
/// second line, so the title has the first line to itself, but for the pin
/// and the bars. A one-line row gives its title `title_lines` lines: one, or
/// two on the popup's selected row when one line cuts its title; the row
/// is then that much taller, and everything else stays on its first line.
/// A row selected together with others shows its `turn`, the order they are
/// pasted in, in the kind's place (`paint_turn`).
/// Returns where the meaning chip is on the second line, for its tip.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_row(
    ui: &Ui,
    rect: Rect,
    hot: bool,
    it: &Item,
    hit: &Hit,
    thumb: Option<TextureHandle>,
    program: Option<&Program>,
    selected: bool,
    compact: bool,
    terms: &[String],
    in_popup: bool,
    number: Option<usize>,
    dated: bool,
    under_pinned: bool,
    time_column: f32,
    title_lines: usize,
    can_open: bool,
    turn: Option<usize>,
) -> Option<Rect> {
    let show_pin = it.pinned && !under_pinned;
    let two_lines = TwoLines::of(in_popup);
    let v = ui.visuals();
    // The row's first line: all of it, or all but the title's second line.
    let below_first = (title_lines.max(1) - 1) as f32;
    let first = rect.with_max_y(
        rect.bottom() - below_first * grid::line_height(ui, &FontId::proportional(size::BODY)),
    );
    let p = ui.painter_at(rect);
    let a = accent();
    // Laid out left to right, then mirrored for Arabic.
    let m = |r: Rect| flip(rect, r);
    let rtl = i18n::rtl();
    let fill = if selected {
        Some(selected_row(a, v.dark_mode))
    } else if hot {
        Some(v.widgets.hovered.weak_bg_fill.gamma_multiply(0.35))
    } else {
        None
    };
    if let Some(fill) = fill {
        p.rect_filled(rect, CornerRadius::same(radius::MEDIUM), fill);
    }
    // Rows selected together have their turn there instead.
    if selected && turn.is_none() {
        p.rect_filled(
            m(Rect::from_min_size(
                rect.min + Vec2::new(0.0, 8.0),
                Vec2::new(3.0, rect.height() - 16.0),
            )),
            CornerRadius::same(radius::SMALL),
            a,
        );
    }

    // Two lines name the program under the title, with a fact/KWIC snippet and
    // tags; one line has no room for a second line.
    let second = if compact {
        None
    } else {
        SecondLine::of_for(it, program, hit.by_meaning, terms, in_popup)
    };
    let time_below = in_popup && second.is_some();
    let across = Across::of(
        rect.width(),
        (in_popup, compact),
        time_column,
        badges(hit, show_pin),
        time_below,
    );
    // Under the pointer the hover buttons take the row's far end. The text
    // stays as it is at rest and ends in a short fade before them, so
    // nothing in the row moves or is cut anew: but for a line that reads
    // against the window (`room_under_pointer`).
    let buttons_edge = rect.right() - hover_room(if can_open { 4 } else { 3 });
    let text_painter = if hot {
        let before_buttons = Rect::from_min_max(rect.min, Pos2::new(buttons_edge, rect.bottom()));
        p.with_clip_rect(m(before_buttons))
    } else {
        p.clone()
    };
    let gutter = across.gutter;
    if let Some(n) = number {
        // The number Ctrl presses to paste it, as a plain quiet digit, so
        // nine of them down the edge don't pull the eye from the text.
        let at = m(Rect::from_center_size(
            Pos2::new(rect.left() + ROW_PADDING + gutter / 2.0, first.center().y),
            Vec2::ZERO,
        ))
        .center();
        let font = FontId::proportional(size::SMALL);
        let weak = v.weak_text_color();
        paint_text(
            ui,
            &p,
            at,
            Align2::CENTER_CENTER,
            &n.to_string(),
            font,
            weak,
        );
    }
    // The kind's place: a tile on two lines; on one line a slot as wide
    // as a picture's thumbnail, so every title starts on one edge.
    let av = across.kind;
    let av_rect = m(Rect::from_min_size(
        Pos2::new(
            rect.left() + ROW_PADDING + gutter,
            first.center().y - av / 2.0,
        ),
        Vec2::splat(av),
    ));
    // A text that is a colour or a path shows that before its program.
    let color = (it.kind == Kind::Text)
        .then(|| color_in(&it.text))
        .flatten();
    let path = (it.kind == Kind::Text).then(|| path_in(&it.text)).flatten();
    // The kind's symbol in its readable shade, so it doesn't look faded,
    // and darker in the popup's light theme: on a tile of the kind's color,
    // or on its own in a one-line row.
    let symbol = |c: Color32, icon: Icon| {
        if !compact {
            p.rect_filled(
                av_rect,
                CornerRadius::same(radius::MEDIUM),
                chip_fill(c, v.dark_mode),
            );
        }
        let side = if compact { ONE_LINE_SYMBOL } else { av * 0.46 };
        let color = if in_popup {
            theme::popup_symbol(c, v.dark_mode)
        } else {
            text_shade(c, v.dark_mode)
        };
        let at = Rect::from_center_size(av_rect.center(), Vec2::splat(side));
        icons::paint(&p, on_whole_pixels(ui, at), icon, color);
    };
    // On one line a picture is a thumbnail that nearly fills the slot, so
    // two pictures can be told apart.
    let picture = if compact {
        on_whole_pixels(
            ui,
            Rect::from_center_size(av_rect.center(), Vec2::splat(ONE_LINE_PICTURE)),
        )
    } else {
        av_rect
    };
    let has_picture = thumb.is_some();
    match thumb {
        Some(t) => {
            let side = picture.width();
            let s = t.resolution_vec2();
            let k = (side / s.x).max(side / s.y);
            // Fill the square, cropping the longer side.
            let uv_w = (side / (s.x * k)).min(1.0);
            let uv_h = (side / (s.y * k)).min(1.0);
            let uv = Rect::from_min_max(
                Pos2::new((1.0 - uv_w) / 2.0, (1.0 - uv_h) / 2.0),
                Pos2::new((1.0 + uv_w) / 2.0, (1.0 + uv_h) / 2.0),
            );
            let id = ui.scope_id().with(("row-picture", it.id));
            let corner = if compact {
                radius::SMALL
            } else {
                radius::MEDIUM
            };
            egui::Image::new((t.id(), Vec2::splat(side)))
                .uv(uv)
                .tint(small_picture_tint(ui, id, hot || selected))
                .corner_radius(corner)
                .paint_at(ui, picture);
            // A thin edge, so a picture with a pale border keeps its shape.
            p.rect_stroke(
                picture,
                CornerRadius::same(corner),
                Stroke::new(1.0, line_color(v.dark_mode)),
                egui::StrokeKind::Inside,
            );
        }
        None if color.is_some() => {
            // On one line a dot about the size of the kind's symbol.
            let swatch = if compact {
                Rect::from_center_size(av_rect.center(), Vec2::splat(ONE_LINE_DOT))
            } else {
                av_rect.shrink(3.0)
            };
            p.rect_filled(
                swatch,
                CornerRadius::same(radius::MEDIUM),
                color.expect("checked above"),
            );
            p.rect_stroke(
                swatch,
                CornerRadius::same(radius::MEDIUM),
                Stroke::new(1.0, v.weak_text_color().gamma_multiply(0.3)),
                egui::StrokeKind::Inside,
            );
        }
        None if path.is_some() => {
            let icon = match path.and_then(|p| p.extension()) {
                Some(_) => Icon::File,
                None => Icon::Folder,
            };
            symbol(kind_color(Kind::Files), icon);
        }
        None => symbol(item_color(it), item_icon(it)),
    }
    // A picture stays in sight, with the number on its far top corner; a
    // symbol or a color gives the number its place.
    let row_color = fill.map_or(v.panel_fill, |fill| v.panel_fill.blend(fill));
    if has_picture {
        let side = if compact {
            TURN_ON_SMALL
        } else {
            TURN_ON_PICTURE
        };
        let inside = side * TURN_INSIDE;
        let across = if rtl {
            picture.left() + inside
        } else {
            picture.right() - inside
        };
        let middle = Pos2::new(across, picture.top() + inside);
        let badge = Rect::from_center_size(middle, Vec2::splat(side));
        let badge = on_whole_pixels(ui, badge);
        let round = CornerRadius::same(radius::ROUND);
        if turn.is_some() {
            p.rect_filled(badge.expand(TURN_RING), round, row_color);
        }
        paint_turn(ui, &p, it.id, badge, turn, round);
    } else {
        let place = on_whole_pixels(ui, if compact { picture } else { av_rect });
        let corner = CornerRadius::same(if compact {
            radius::SMALL
        } else {
            radius::MEDIUM
        });
        paint_turn(ui, &p, it.id, place, turn, corner);
    }
    let x = rect.left() + across.text_start;
    let time = row_time(it.created, dated);
    // The text column, mirrored with the rest; lines start at its reading edge.
    let column = m(Rect::from_min_size(
        Pos2::new(x, rect.top()),
        Vec2::new(across.text_width, rect.height()),
    ));
    let title_color = v.strong_text_color();
    let weak = v.weak_text_color();
    // How much of the text column the hover buttons and the fade leave.
    let clear = hot.then_some(buttons_edge - HOVER_FADE - x);
    let mut shown = shown_title(it, compact);
    // On one line what a named item holds follows its name, laid out on its
    // own: only the name is bold.
    let mut content = (compact && it.name.is_some())
        .then(|| subtitle_detail(it))
        .filter(|content| !content.is_empty());
    let has_term = |text: &str| !crate::search::find_words(text, terms).is_empty();
    let is_found = has_term(&shown) || content.as_deref().is_some_and(has_term);
    if compact && !terms.is_empty() && !is_found {
        let source = match it.kind {
            Kind::Image => it.ocr.as_deref().unwrap_or(""),
            _ => it.text.as_ref(),
        };
        if let Some((snippet, _)) = kwic_snippet(source, terms, 24) {
            let line = content.as_mut().unwrap_or(&mut shown);
            *line = format!("{line} · {snippet}");
        }
    }
    let title = text_lines(
        ui,
        &shown,
        terms,
        title_font(it),
        title_color,
        room_under_pointer(&shown, across.title_width, clear),
        title_lines.max(1),
    );
    // One line sits on the first line's middle, beside the icon; a title's
    // second line goes under it; a second line of facts shares the row.
    let title_y = if second.is_none() {
        let line = &title[0];
        first.center().y - line.size().y / line.rows.len().max(1) as f32 / 2.0
    } else {
        rect.top() + two_lines.title
    };
    let line_x = |w: f32| {
        if rtl {
            column.right() - w
        } else {
            column.left()
        }
    };
    let name_width = title[0].size().x;
    let mut y = title_y;
    for line in title {
        let at = Pos2::new(line_x(line.size().x), y);
        y += line.size().y;
        text_painter.galley(at, line, title_color);
    }
    if let Some(content) = content {
        let font = FontId::proportional(size::BODY);
        let dot = line_galley(ui, details::FACTS_DOT, font.clone(), title_color);
        let dot_x = name_width + space::TINY;
        let content_x = dot_x + dot.size().x + space::TINY;
        let room = across.title_width - content_x;
        if room >= LEAST_FACT {
            let room = room_under_pointer(&content, room, clear.map(|clear| clear - content_x));
            let content = one_line(ui, &content, terms, font, title_color, room);
            for (x, line) in [(dot_x, dot), (content_x, content)] {
                let start = Pos2::new(column.left() + x, title_y);
                let at = flip(column, Rect::from_min_size(start, line.size())).min;
                text_painter.galley(at, line, title_color);
            }
        }
    }
    let chip = second.as_ref().and_then(|second| {
        let top = rect.top() + two_lines.second;
        let place = LinePlace { column, top, clear };
        second.paint(ui, &text_painter, place, terms, fill.is_some())
    });

    if hot {
        // The row's own color over the panel, so the text fades into it.
        let behind = row_color;
        let fade = Rect::from_min_max(
            Pos2::new(buttons_edge - HOVER_FADE, rect.top()),
            Pos2::new(buttons_edge, rect.bottom()),
        );
        paint_fade_across(&p, m(fade), behind, rtl);
        return chip;
    }
    // Far edge, on the first line: the time, then the pin and the
    // relevance bars before it. In the popup the time goes under them.
    let one_line_row = compact || second.is_none();
    let first_middle = if one_line_row {
        first.center().y
    } else {
        rect.top() + two_lines.first_middle
    };
    let small_line = grid::line_height(ui, &FontId::proportional(size::SMALL));
    let second_middle = rect.top() + two_lines.second + small_line / 2.0;
    let time_y = if time_below {
        second_middle
    } else {
        first_middle
    };
    let time_at = m(Rect::from_min_size(
        Pos2::new(rect.right() - ROW_PADDING, time_y),
        Vec2::ZERO,
    ))
    .min;
    let time_anchor = if rtl {
        Align2::LEFT_CENTER
    } else {
        Align2::RIGHT_CENTER
    };
    paint_text(
        ui,
        &p,
        time_at,
        time_anchor,
        &time,
        FontId::proportional(size::SMALL),
        weak,
    );
    let mut ix = if time_below {
        // The pin ends where the time under it does.
        rect.right() - ROW_PADDING + PIN_GAP
    } else {
        rect.right() - ROW_PADDING - time_column
    };
    let iy = first_middle;
    if show_pin {
        icons::paint(
            &p,
            m(Rect::from_center_size(
                Pos2::new(ix - PIN_GAP - PIN_SIZE / 2.0, iy),
                Vec2::splat(PIN_SIZE),
            )),
            Icon::PinFilled,
            pin_color(a, v.dark_mode),
        );
    }
    ix -= PIN_SLOT;
    if let Some(level) = relevance_level(hit) {
        paint_relevance(&p, rect, ix, iy + 6.0, level, a, weak);
    }
    chip
}

/// `rect` moved onto whole pixels at its size, so that a symbol or a
/// thumbnail drawn in it is as sharp on every row. One-line rows are 42
/// points apart, which at 1.25 pixels per point puts every second row
/// half a pixel off, and a picture there is drawn blurred.
pub(super) fn on_whole_pixels(ui: &Ui, rect: Rect) -> Rect {
    let scale = ui.pixels_per_point();
    let min = (rect.min.to_vec2() * scale).round() / scale;
    Rect::from_min_size(min.to_pos2(), rect.size())
}

/// The room the pin and the relevance bars take at the end of a row's first
/// line, before its time when that is there, so the title ends before them.
/// The bars keep the pin's slot free when there is no pin, so they line up
/// with the bars below.
pub(super) fn badges(hit: &Hit, show_pin: bool) -> f32 {
    let bars = if relevance_level(hit).is_some() {
        22.0
    } else {
        0.0
    };
    let pin = if show_pin || bars > 0.0 {
        PIN_SLOT
    } else {
        0.0
    };
    pin + bars
}

/// Where a row's places go across, from the row's start.
pub(super) struct Across {
    /// The place of the popup's number of quick paste, with its gap.
    gutter: f32,
    /// The kind's place.
    kind: f32,
    /// Where the text column starts.
    text_start: f32,
    text_width: f32,
    title_width: f32,
}

impl Across {
    /// The places across a row `width` wide, `in_popup` as the popup's,
    /// `compact` with one line. The text column ends before the time
    /// column, and the title also before the pin and the bars, `badges`
    /// wide; with the time `time_below` it, the title goes on over the time
    /// column. The same under the pointer, so no text is cut anew there:
    /// the hover buttons cover the row's far end (`hover_room`).
    pub(super) fn of(
        width: f32,
        (in_popup, compact): (bool, bool),
        time_column: f32,
        badges: f32,
        time_below: bool,
    ) -> Self {
        let gutter = if in_popup { NUMBER_SLOT + 6.0 } else { 0.0 };
        let kind = if compact {
            ONE_LINE_SLOT
        } else {
            TwoLines::of(in_popup).kind
        };
        let text_start = ROW_PADDING + gutter + kind + 12.0;
        let right_w = time_column + 8.0;
        let text_width = (width - text_start - right_w - 8.0).max(LEAST_TEXT);
        let title_room = if time_below {
            width - text_start - ROW_PADDING
        } else {
            text_width
        };
        let title_width = (title_room - badges).max(LEAST_TEXT);
        Self {
            gutter,
            kind,
            text_start,
            text_width,
            title_width,
        }
    }
}

/// The font of a row's title: a name the user gave is bold, as on a card,
/// so it stands out among the copied texts.
fn title_font(it: &Item) -> FontId {
    if it.name.is_some() {
        semibold(size::BODY)
    } else {
        FontId::proportional(size::BODY)
    }
}

/// The title a row shows for `it`; a `compact` row has one line, where
/// `paint_row` adds what a named item holds after its name.
pub(super) fn shown_title(it: &Item, compact: bool) -> String {
    let title = row_title(it);
    if title.is_empty() {
        t!("item-empty")
    } else if it.name.is_some() {
        title
    } else if compact && it.kind == Kind::Image {
        // One line has no room for the size under the title: it follows it.
        format!("{title} · {}", subtitle(it))
    } else if compact && it.kind == Kind::Files && it.text.lines().count() > 1 {
        // Nor for how many files there are, which the first one's name
        // alone would hide.
        let count = t!("item-files-count", count = it.text.lines().count());
        format!("{title} · {count}")
    } else {
        title
    }
}

/// How many lines the title of `it`'s row takes in the popup, at most
/// two: laid out as `paint_row` lays it out at rest in a row `width` wide
/// whose times take `time_column`, two when one line cuts it.
pub(super) fn popup_title_lines(
    ui: &Ui,
    it: &Item,
    hit: &Hit,
    width: f32,
    time_column: f32,
    terms: &[String],
) -> usize {
    let badges = badges(hit, it.pinned);
    let across = Across::of(width, (true, true), time_column, badges, false);
    let title = text_lines(
        ui,
        &shown_title(it, true),
        terms,
        title_font(it),
        ui.visuals().strong_text_color(),
        across.title_width,
        2,
    );
    title
        .iter()
        .map(|line| line.rows.len())
        .sum::<usize>()
        .clamp(1, 2)
}

/// The tint of a picture in a row or a card, `id` its place: dimmer at rest
/// in the dark theme, in full while `lit`, under the pointer or selected.
/// It fades between the two, or switches at once with animations off.
pub(super) fn small_picture_tint(ui: &Ui, id: egui::Id, lit: bool) -> Color32 {
    let fade = if ui.style().animation_time > 0.0 {
        theme::PICTURE_FADE
    } else {
        0.0
    };
    let lit = ui.ctx().animate_bool_with_time(id, lit, fade);
    theme::picture_tint(ui.visuals().dark_mode, lit)
}

/// How big the pin of a pinned item is on rows and cards, big enough to
/// read as a pin.
pub(super) const PIN_SIZE: f32 = 15.0;

/// Between a row's pin and its time column, so the pin keeps clear of the
/// widest time.
pub(super) const PIN_GAP: f32 = space::TINY;

/// The pin's place before a row's time, with its gaps: from the time, and
/// from the relevance bars before it.
pub(super) const PIN_SLOT: f32 = PIN_GAP + PIN_SIZE + 5.0;

/// How wide a row's time is drawn: its line, laid out as `paint_text` lays
/// it out, and any letter that reaches past the line's ends, as an Arabic
/// letter can at its reading start.
pub(super) fn time_width(ui: &Ui, time: &str) -> f32 {
    let color = ui.visuals().weak_text_color();
    let line = line_galley(ui, time, FontId::proportional(size::SMALL), color);
    line.rect.union(line.mesh_bounds).width()
}

/// The time column rows share: as wide as the widest of their times, each
/// row's item with whether it is `dated`, as `paint_row` takes them.
pub(super) fn time_column<'a>(ui: &Ui, rows: impl Iterator<Item = (&'a Item, bool)>) -> f32 {
    rows.map(|(it, dated)| time_width(ui, &row_time(it.created, dated)))
        .fold(0.0, f32::max)
}

/// How big the program's icon is on a row's second line.
pub(super) const PROGRAM_ICON: f32 = 16.0;

/// Room in a row's tag chip above and below its text, so the chip is about
/// as tall as the line.
pub(super) const ROW_CHIP_PADDING: f32 = 1.0;

/// How strong the gray tint behind a row's "+N tags" is on a row at rest:
/// a little fainter than on a card, so the gray text keeps the dark theme's
/// contrast on the list's panel, which can be lighter than a card.
pub(super) const ROW_REST_TINT: f32 = 0.12;

/// The least room a fact gets on a row's second line, a few letters and
/// "…"; with less it is left out.
pub(super) const LEAST_FACT: f32 = 24.0;

/// A two-line row's second line: the program the item came from with its
/// icon, one fact about the item, the meaning chip and its tags.
pub(super) struct SecondLine<'a> {
    /// The program's name, empty for its icon alone, and its own icon when
    /// it has one.
    program: Option<(String, Option<&'a TextureHandle>)>,
    pub(super) fact: Option<String>,
    /// Smart search found it by its meaning alone.
    by_meaning: bool,
    tags: &'a [String],
    /// The program shows as its icon alone when its name would leave the
    /// fact too little room: in the popup, whose preview names it too.
    name_gives_way: bool,
}

/// Where a row's second line goes.
pub(super) struct LinePlace {
    /// The text column, mirrored with the row.
    column: Rect,
    top: f32,
    /// Under the pointer, how much of the column the hover buttons and
    /// their fade leave.
    clear: Option<f32>,
}

#[cfg(test)]
impl LinePlace {
    /// At the top of `column`, away from the pointer.
    pub(super) fn at_rest(column: Rect) -> Self {
        Self {
            column,
            top: column.top(),
            clear: None,
        }
    }
}

impl<'a> SecondLine<'a> {
    pub(super) fn of_for(
        it: &'a Item,
        program: Option<&'a Program>,
        by_meaning: bool,
        terms: &[String],
        in_popup: bool,
    ) -> Option<Self> {
        let mut fact = None;
        if !terms.is_empty() && crate::search::find_words(&row_title(it), terms).is_empty() {
            let source = match it.kind {
                Kind::Image => it.ocr.as_deref().unwrap_or(""),
                _ => it.text.as_ref(),
            };
            if let Some((snippet, line_no)) = kwic_snippet(source, terms, 32) {
                fact = Some(if line_no > 1 {
                    format!("L{line_no}: {snippet}")
                } else {
                    snippet
                });
            }
        }
        if fact.is_none() && in_popup && it.kind == Kind::Text && it.name.is_none() {
            fact = second_non_empty_line(&it.text);
        }
        if fact.is_none() {
            fact = row_fact(it);
        }
        // The popup's rows are narrow: what a named item holds takes the
        // place of its program's name, beside that program's icon.
        let icon_alone = in_popup && content_under_name(it).is_some();
        let line = Self {
            program: it.app.as_deref().map(|app| {
                let icon = program.and_then(|p| p.icon.as_ref());
                let name = if icon_alone {
                    String::new()
                } else {
                    crate::app::programs::shown_name(app, program)
                };
                (name, icon)
            }),
            fact,
            by_meaning,
            tags: &it.tags,
            name_gives_way: in_popup,
        };
        let shows = line.program.is_some()
            || line.fact.is_some()
            || line.by_meaning
            || !line.tags.is_empty();
        shows.then_some(line)
    }

    /// Paints the line in the text `column` from `top`, in the row's small
    /// gray. From the reading start: the program's icon, its plain icon
    /// when it has none of its own, and its name; a dot and the fact, its
    /// found words marked; the meaning chip; then the tags as chips. Laid
    /// out left to right, then mirrored with the row, the name and the fact
    /// each in their own direction. Text that doesn't fit is cut with "…",
    /// and the meaning chip and the tags keep room for themselves (the tags
    /// for their first chip or "+N tags"). `on_tint` while the row is
    /// tinted: selected, or under the pointer. Returns where the meaning
    /// chip is.
    pub(super) fn paint(
        &self,
        ui: &Ui,
        p: &egui::Painter,
        LinePlace { column, top, clear }: LinePlace,
        terms: &[String],
        on_tint: bool,
    ) -> Option<Rect> {
        let weak = ui.visuals().weak_text_color();
        let font = FontId::proportional(size::SMALL);
        let line_height = ui
            .fonts_mut(|f| f.layout_no_wrap(String::new(), font.clone(), weak))
            .size()
            .y;
        let middle = top + line_height / 2.0;
        // A part `size` big at `x` from the column's start, on the line.
        let place = |x: f32, size: Vec2| {
            let at = Pos2::new(x, middle - size.y / 2.0);
            flip(column, Rect::from_min_size(at, size))
        };
        let paint_text = |x: &mut f32, galley: Arc<egui::Galley>| {
            let at = place(*x, galley.size()).min;
            *x += galley.size().x;
            p.galley(at, galley, weak);
        };
        let tags_room = if self.tags.is_empty() {
            0.0
        } else {
            let least = space::SMALL + grid::tags_least_width(ui, self.tags);
            least.min(column.width() / 2.0)
        };
        let chip = self.by_meaning.then(|| grid::MeaningChip::new(ui));
        let chip_room = chip
            .as_ref()
            .map_or(0.0, |chip| space::SMALL + chip.size(ROW_CHIP_PADDING).x);
        let text_end = column.right() - tags_room - chip_room;
        // Under the pointer, where the hover buttons' fade starts.
        let clear_end = clear.map(|clear| column.left() + clear);
        let mut x = column.left();
        // The dot before the fact, with its gaps.
        let dot = line_galley(ui, details::FACTS_DOT, font.clone(), weak);
        let dot_room = dot.size().x + 2.0 * space::TINY;
        let (mut is_after_program, mut is_after_name) = (false, false);
        if let Some((name, icon)) = &self.program {
            let at = place(x, Vec2::splat(PROGRAM_ICON));
            match icon {
                Some(icon) => egui::Image::new((icon.id(), at.size())).paint_at(ui, at),
                None => icons::paint(p, at, Icon::AppGeneric, weak),
            }
            x += PROGRAM_ICON + space::TINY;
            let room = (text_end - x).max(0.0);
            let width_of = |text: &str| line_galley(ui, text, font.clone(), weak).size().x;
            let is_fact_cut = self
                .fact
                .as_ref()
                .is_some_and(|fact| width_of(name) + dot_room + width_of(fact) > room);
            let name = if self.name_gives_way && is_fact_cut {
                ""
            } else {
                name
            };
            is_after_program = true;
            is_after_name = !name.is_empty();
            let room = room_under_pointer(name, room, clear_end.map(|end| end - x));
            paint_text(&mut x, one_line(ui, name, &[], font.clone(), weak, room));
        }
        if let Some(fact) = &self.fact {
            // After the icon alone its own gap is there already.
            let gap = if is_after_name { space::TINY } else { 0.0 };
            let before = if is_after_program {
                gap + dot.size().x + space::TINY
            } else {
                0.0
            };
            let room = text_end - x - before;
            let room = room_under_pointer(fact, room, clear_end.map(|end| end - x - before));
            if room >= LEAST_FACT {
                if is_after_program {
                    x += gap;
                    paint_text(&mut x, dot);
                    x += space::TINY;
                }
                paint_text(&mut x, one_line(ui, fact, terms, font.clone(), weak, room));
            }
        }
        // A cut text can end a fraction past its room, which would leave the
        // chips too little of theirs.
        x = x.min(text_end);
        // Opaque: on a row at rest, its tint over the list's color; on a
        // tinted row, a fill that stands out from the row's tint. The tags'
        // chips take the same.
        let panel = ui.visuals().panel_fill;
        let dark = ui.visuals().dark_mode;
        let fill_on_row = |resting: Color32| {
            if on_tint {
                theme::chip_on_tint(panel, resting, dark)
            } else {
                panel.blend(resting)
            }
        };
        let edged = on_tint && dark;
        let chip = chip.map(|chip| {
            if x > column.left() {
                x += space::SMALL;
            }
            let fill = fill_on_row(chip.fill());
            let width = chip.size(ROW_CHIP_PADDING).x;
            let start = Pos2::new(x, middle);
            let within = (i18n::rtl(), column);
            let placed = chip.paint(
                &p.with_clip_rect(column),
                start,
                ROW_CHIP_PADDING,
                Some(fill),
                edged,
                within,
            );
            x += width;
            placed
        });
        if !self.tags.is_empty() {
            if x > column.left() {
                x += space::SMALL;
            }
            let chips = grid::tag_chips(ui, self.tags, column.right() - x, ROW_REST_TINT)
                .into_iter()
                .map(|(text, color, fill)| (text, color, fill_on_row(fill)))
                .collect();
            // Never past the column, under the time or the hover buttons.
            let within = (i18n::rtl(), column);
            let start = Pos2::new(x, middle);
            grid::paint_chips(
                &p.with_clip_rect(column),
                chips,
                start,
                ROW_CHIP_PADDING,
                edged,
                within,
            );
        }
        chip
    }
}

/// How wide the place of a number of quick paste is.
pub(super) const NUMBER_SLOT: f32 = 20.0;

/// How wide the kind's place is on a one-line row: a picture's thumbnail
/// and a point on each side. The kind's symbol, a color's dot and the
/// popup's smaller thumbnail sit in its middle.
pub(super) const ONE_LINE_SLOT: f32 = 32.0;

/// How big the round number on a selected picture is, on two lines and on
/// one, how far inside the picture's corner its middle is, as a part of its
/// size, and the ring that sets it off from the picture.
const TURN_ON_PICTURE: f32 = 20.0;
const TURN_ON_SMALL: f32 = 17.0;
const TURN_INSIDE: f32 = 0.2;
const TURN_RING: f32 = 1.5;

/// How big a picture's thumbnail is on a one-line row.
pub(super) const ONE_LINE_PICTURE: f32 = 30.0;

/// How big the kind's symbol is on a one-line row, and a picture's
/// thumbnail on a popup's row.
pub(super) const ONE_LINE_SYMBOL: f32 = 16.0;

/// How big a color's dot is on a one-line row.
pub(super) const ONE_LINE_DOT: f32 = 18.0;

/// The room the line after the popup's pinned rows adds between them and
/// the others.
pub(super) const GROUP_END_GAP: f32 = space::TINY;

/// The room after each row of the list.
pub(super) const ROW_GAP: f32 = 2.0;

/// How tall the fade at the end of the popup's list is.
pub(super) const FADE_HEIGHT: f32 = 16.0;

/// A fade at the bottom of a scrolled list while rows go on below, into the
/// panel's color behind it; not over the gap after the last row.
pub(super) fn fade_below<R>(ui: &Ui, out: &egui::scroll_area::ScrollAreaOutput<R>) {
    let (offset, view) = (out.state.clamped_offset().y, out.inner_rect.height());
    if offset + view < out.content_size.y - ROW_GAP - 1.0 {
        let rect = Rect::from_min_max(
            Pos2::new(out.inner_rect.left(), out.inner_rect.bottom() - FADE_HEIGHT),
            out.inner_rect.max,
        );
        paint_fade(ui.painter(), rect, ui.visuals().panel_fill);
    }
}

/// How tall a row with one line is.
pub(super) const ONE_LINE_ROW: f32 = 40.0;

/// How tall a row with two lines is, how big its kind's tile is, and where
/// its lines start and its first line has its middle, from its top.
pub(super) struct TwoLines {
    pub(super) row: f32,
    kind: f32,
    title: f32,
    second: f32,
    first_middle: f32,
}

impl TwoLines {
    const WINDOW: Self = Self {
        row: 58.0,
        kind: 38.0,
        title: 10.0,
        second: 32.0,
        first_middle: 18.0,
    };
    const POPUP: Self = Self {
        row: 46.0,
        kind: 32.0,
        title: 3.0,
        second: 24.0,
        first_middle: 13.0,
    };

    pub(super) fn of(in_popup: bool) -> &'static Self {
        if in_popup {
            &Self::POPUP
        } else {
            &Self::WINDOW
        }
    }
}

/// How big a row's hover button is, the gap between two, and the wider one
/// before Delete, the last.
pub(super) const HOVER_BUTTON: f32 = 28.0;
pub(super) const HOVER_GAP: f32 = 2.0;
pub(super) const HOVER_APART: f32 = space::SMALL;

/// The room `buttons` hover buttons take at a row's far end.
pub(super) fn hover_room(buttons: usize) -> f32 {
    space::TINY + buttons as f32 * (HOVER_BUTTON + HOVER_GAP) + HOVER_APART + space::TINY
}

/// The least width a row's text is cut to, however narrow the row.
pub(super) const LEAST_TEXT: f32 = 40.0;
pub(super) const HOVER_FADE: f32 = 16.0;

/// A fade over `rect` in reading direction: from clear at its reading
/// start to `color` at its far end, which is its left edge when `rtl`.
pub(super) fn paint_fade_across(p: &egui::Painter, rect: Rect, color: Color32, rtl: bool) {
    let (left, right) = if rtl {
        (color, Color32::TRANSPARENT)
    } else {
        (Color32::TRANSPARENT, color)
    };
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), left);
    mesh.colored_vertex(rect.right_top(), right);
    mesh.colored_vertex(rect.right_bottom(), right);
    mesh.colored_vertex(rect.left_bottom(), left);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(mesh);
}

/// A fade over `rect`, from clear at its top to `color` at its bottom.
pub(super) fn paint_fade(p: &egui::Painter, rect: Rect, color: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), Color32::TRANSPARENT);
    mesh.colored_vertex(rect.right_top(), Color32::TRANSPARENT);
    mesh.colored_vertex(rect.right_bottom(), color);
    mesh.colored_vertex(rect.left_bottom(), color);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(mesh);
}

/// One line of item text cut to `width`, query terms highlighted; Arabic in
/// reading order.
/// Whether a row's line of `text` reads right to left, as `text_lines`
/// lays it out.
pub(super) fn reads_rtl(text: &str) -> bool {
    let first = text.lines().next().unwrap_or("");
    bidi::has_rtl(text) && (i18n::rtl() || bidi::starts_rtl(first, false))
}

/// How wide a row's line of `text` may be: `room` at rest, and under the
/// pointer too when it reads the window's way, as its last words then go
/// under the hover buttons, behind their fade. A line that reads the other
/// way has its first words at that end, so it is cut anew to the `clear`
/// part of its room, which the buttons leave (`None` away from the pointer).
pub(super) fn room_under_pointer(text: &str, room: f32, clear: Option<f32>) -> f32 {
    match clear {
        Some(clear) if reads_rtl(text) != i18n::rtl() => room.min(clear.max(LEAST_TEXT)),
        _ => room,
    }
}

pub(super) fn one_line(
    ui: &Ui,
    text: &str,
    terms: &[String],
    font: FontId,
    color: Color32,
    width: f32,
) -> Arc<egui::Galley> {
    text_lines(ui, text, terms, font, color, width, 1).remove(0)
}

/// Item text in at most `rows` lines `width` wide, the last cut with "…"
/// when there is more, query terms highlighted. Text with Arabic comes
/// from its first line, line by line in reading order; other text is one
/// galley.
pub(super) fn text_lines(
    ui: &Ui,
    text: &str,
    terms: &[String],
    font: FontId,
    color: Color32,
    width: f32,
    rows: usize,
) -> Vec<Arc<egui::Galley>> {
    if bidi::has_rtl(text) {
        let first = text.lines().next().unwrap_or("");
        // In the Arabic UI a line with Arabic in it reads right to left, even when
        // it starts with a Latin tag or word.
        let base = if i18n::rtl() { Some(true) } else { None };
        let lines: Vec<Arc<egui::Galley>> = bidi::lines(
            ui,
            first,
            terms,
            font,
            color,
            theme::search_hit(ui.visuals().dark_mode),
            width,
            rows,
            base,
        )
        .into_iter()
        .map(|(g, _)| g)
        .collect();
        if lines.is_empty() {
            vec![ui.fonts_mut(|f| {
                f.layout_no_wrap(String::new(), FontId::proportional(size::SMALL), color)
            })]
        } else {
            lines
        }
    } else {
        let v = ui.visuals();
        let hit = (v.strong_text_color(), theme::search_hit(v.dark_mode));
        let job = highlighted(text, terms, font, color, hit, width, rows);
        vec![ui.fonts_mut(|f| f.layout_job(job))]
    }
}
