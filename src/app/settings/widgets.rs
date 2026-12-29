//! The building blocks of a settings page: sections, each a card of rows,
//! switches, segmented choices and notes.

use super::*;
use eframe::egui::layers::ShapeIdx;

fn row_title_id() -> egui::Id {
    egui::Id::unique("setting-row-title")
}

/// The title of the setting row being drawn, to name its control for
/// screen readers: a switch or a text field has no text of its own.
pub(super) fn row_title(ui: &Ui) -> String {
    ui.ctx()
        .data(|d| d.get_temp::<String>(row_title_id()))
        .unwrap_or_default()
}

/// iOS-style switch, named by its setting row for screen readers.
pub(super) fn toggle(ui: &mut Ui, on: &mut bool) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(38.0, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let (title, now_on) = (row_title(ui), *on);
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), now_on, &title)
    });
    // Quick at first, then settling, as the rest of the app moves.
    let t = ui
        .ctx()
        .animate_bool_with_easing(resp.id, *on, crate::app::view::ease_out);
    let off = ui.visuals().widgets.inactive.bg_fill;
    let bg = off.lerp_to_gamma(accent(), t);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(radius::ROUND), bg);
    // An outline while off, so the track stands out from the page.
    let edge = switch_edge(ui.visuals()).gamma_multiply(1.0 - t);
    p.rect_stroke(
        rect,
        CornerRadius::same(radius::ROUND),
        Stroke::new(1.0, edge),
        egui::StrokeKind::Inside,
    );
    // Right to left, "on" is to the left.
    let travel = t * (rect.width() - 22.0);
    let x = if i18n::rtl() {
        rect.right() - 11.0 - travel
    } else {
        rect.left() + 11.0 + travel
    };
    p.circle_filled(egui::pos2(x, rect.center().y), 8.0, Color32::WHITE);
    resp
}

/// How far a choice's text is from the sides of its part of the track, and
/// from the track's top and bottom.
const CHOICE_PADDING: Vec2 = Vec2::new(12.0, 7.0);

/// Options side by side on a track in reading order, each in its own part
/// of it. The chosen one fills its part, the track's rounded end included,
/// with the accent's face and edge, so no gray shows around it. Every part
/// keeps its size under the pointer, so nothing moves. While the choice is
/// switched off, the chosen part still reads in full: it is the one in use.
pub(super) fn segmented<T: PartialEq + Copy, L: AsRef<str>>(
    ui: &mut Ui,
    value: &mut T,
    options: &[(T, L)],
) -> bool {
    segmented_or_why(ui, value, options, None)
}

/// `segmented`, with `why` the other options can't be chosen while the
/// choice is switched off: their tip, which screen readers hear too.
pub(super) fn segmented_or_why<T: PartialEq + Copy, L: AsRef<str>>(
    ui: &mut Ui,
    value: &mut T,
    options: &[(T, L)],
    why: Option<&str>,
) -> bool {
    let dark = ui.visuals().dark_mode;
    let (track, _) = choice_track(dark);
    let parts: Vec<_> = options
        .iter()
        .map(|(option, label)| {
            let chosen = *value == *option;
            let color = if chosen {
                text_shade(accent(), dark)
            } else {
                ui.visuals().text_color()
            };
            let words = txt(label.as_ref(), size::CONTROL, Some(color)).into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                egui::FontSelection::Default,
            );
            let width = words.size().x + 2.0 * CHOICE_PADDING.x;
            (chosen, color, words, width)
        })
        .collect();
    let tallest = parts.iter().map(|(.., words, _)| words.size().y);
    let height = tallest.fold(0.0, f32::max) + 2.0 * CHOICE_PADDING.y;
    let width = parts.iter().map(|(.., part_width)| part_width).sum();
    let first_id = ui.next_auto_id();
    let (whole, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    ui.painter()
        .rect_filled(whole, CornerRadius::same(radius::MEDIUM), track);
    let mut changed = false;
    let mut x = whole.left();
    for (i, ((option, label), (chosen, color, words, part_width))) in
        options.iter().zip(parts).enumerate()
    {
        // Laid out from the left, then mirrored for Arabic.
        let part = Rect::from_min_size(Pos2::new(x, whole.top()), Vec2::new(part_width, height));
        let part = flip(whole, part);
        x += part_width;
        let resp = ui.interact(part, first_id.with(("choice", i)), Sense::click());
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), chosen, label.as_ref())
        });
        let corners = part_corners(whole, part, radius::MEDIUM);
        let v = ui.visuals();
        let mut p = ui.painter().clone();
        if chosen {
            p.set_opacity(1.0);
            let edge = Stroke::new(1.0, chosen_edge(accent()));
            let face = chosen_face(accent(), dark);
            p.rect(part, corners, face, edge, egui::StrokeKind::Inside);
        } else if resp.hovered() || resp.has_focus() {
            p.rect_filled(part, corners, v.widgets.hovered.weak_bg_fill);
        }
        p.galley(part.center() - words.size() / 2.0, words, color);
        if let Some(cursor) = v.interact_cursor.filter(|_| resp.hovered()) {
            ui.ctx().set_cursor_icon(cursor);
        }
        if resp.clicked() && !chosen {
            *value = *option;
            changed = true;
        }
        if let Some(why) = why.filter(|_| !chosen) {
            let description = why.to_string();
            ui.ctx()
                .accesskit_node_builder(resp.id, |node| node.set_description(description));
            tip_when_unavailable(resp, why);
        }
    }
    changed
}

/// A setting's menu, `width` wide, showing the `chosen` option, after the
/// `logo` of its server if it has one: the value at the reading start and
/// the arrow at the reading end. The caller shows its options and names it
/// (`set_choice_name`).
pub(super) fn setting_menu(
    ui: &mut Ui,
    id_salt: &str,
    width: f32,
    chosen: &str,
    logo: Option<ServerKind>,
) -> egui::ComboBox<'static> {
    use egui::{AtomExt, IntoAtoms};
    field_look(ui);
    let value = txt(chosen, size::BODY, None);
    let strong = ui.visuals().strong_text_color();
    let logo = logo.map(|kind| {
        egui::Atom::paint(Vec2::splat(MENU_LOGO), move |ui, args| {
            icons::paint_logo(ui.painter(), args.rect, kind, strong)
        })
    });
    let menu = egui::ComboBox::from_id_salt(id_salt).width(width);
    if !i18n::rtl() {
        let menu = menu.icon(menu_arrow);
        return match logo {
            Some(logo) => menu.selected_text((logo, value)),
            None => menu.selected_text(value),
        };
    }
    // egui keeps the arrow at the right whatever the direction, so its own
    // draws nothing and takes no room, and the button holds, from the left,
    // an arrow, the value against the right end of the room left, and the
    // logo. All the rest of the menu is egui's, its keys too.
    let spacing = ui.spacing_mut();
    let (arrow_room, gap) = (spacing.icon_width, spacing.icon_spacing);
    let inside = width - 2.0 * spacing.button_padding.x;
    (spacing.icon_width, spacing.icon_spacing) = (0.0, 0.0);
    let arrow = egui::Atom::paint(Vec2::splat(arrow_room), |ui, args| {
        paint_menu_arrow(ui, args.rect, args.fallback_text_color)
    });
    let words = value
        .clone()
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::FontSelection::Default,
        )
        .size();
    let logo_room = if logo.is_some() { MENU_LOGO + gap } else { 0.0 };
    // A value too long for the button makes it wider, as in English.
    let value_room = (inside - arrow_room - logo_room).max(gap + words.x);
    let value = value
        .atom_size(Vec2::new(value_room, words.y))
        .atom_align(egui::Align2::RIGHT_CENTER);
    let menu = menu.icon(|_, _, _, _| {});
    match logo {
        Some(logo) => {
            let apart = egui::Atom::default().atom_size(Vec2::new(gap, 0.0));
            menu.selected_text((arrow, value, apart, logo).into_atoms())
        }
        None => menu.selected_text((arrow, value).into_atoms()),
    }
}

/// The options of a `setting_menu`, which `add` draws, from the reading
/// start as its value is.
pub(super) fn menu_options(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    if i18n::rtl() {
        ui.with_layout(egui::Layout::top_down_justified(egui::Align::Max), add);
    } else {
        add(ui);
    }
}

/// Gives the menus drawn next in `ui` the look of a field: the face of a
/// chosen option and a thin edge, so they don't read as switched off.
fn field_look(ui: &mut Ui) {
    let dark = ui.visuals().dark_mode;
    let (_, face) = choice_track(dark);
    let w = &mut ui.visuals_mut().widgets.inactive;
    w.weak_bg_fill = face;
    w.bg_fill = face;
    w.bg_stroke = Stroke::new(1.0, line_color(dark));
}

/// The arrow of a setting's menu: the same thin one as the window's menus.
fn menu_arrow(ui: &Ui, rect: Rect, visuals: &egui::style::WidgetVisuals, _open: bool) {
    paint_menu_arrow(ui, rect, visuals.fg_stroke.color);
}

fn paint_menu_arrow(ui: &Ui, rect: Rect, color: Color32) {
    icons::paint(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(MENU_ARROW)),
        Icon::Dropdown,
        color,
    );
}

/// How big a menu's arrow is.
const MENU_ARROW: f32 = 10.0;

/// How big the logo of the chosen model's server is in a menu's button.
const MENU_LOGO: f32 = 18.0;

/// How big the info button is.
const INFO_BUTTON_SIZE: f32 = 22.0;

/// The info button beside a setting's name: a click, or Enter or Space,
/// opens its details; screen readers read them as the button's name. It
/// takes the name's `height` in its line, its square on the line's middle,
/// so a name has the same place and line with it or without it.
pub(super) fn info(ui: &mut Ui, text: &str, height: f32) {
    let (id, place) = ui.allocate_space(Vec2::new(INFO_BUTTON_SIZE, height));
    let rect = Rect::from_center_size(place.center(), Vec2::splat(INFO_BUTTON_SIZE));
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let v = ui.visuals();
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(radius::MEDIUM),
            v.widgets.hovered.weak_bg_fill,
        );
    }
    let color = if resp.hovered() {
        v.strong_text_color()
    } else {
        v.weak_text_color()
    };
    icons::paint(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(14.0)),
        Icon::Info,
        color,
    );
    egui::Popup::from_toggle_button_response(&resp)
        .width(360.0)
        .show(|ui| {
            let strong = ui.visuals().strong_text_color();
            super::bidi::paragraph(ui, text, FontId::proportional(size::BODY), strong);
        });
}

/// How wide a setting's menu is, the same on every page, so the menus'
/// edges line up.
pub(super) const MENU_WIDTH: f32 = 280.0;

/// The reset button beside a changed setting.
const RESET_BUTTON_SIZE: f32 = 28.0;

/// How far a setting's short line is under its name.
const LINE_GAP: f32 = space::TINY;

/// The room between a setting's text and its control beside it.
const TEXT_GAP: f32 = space::HUGE;

/// The least width a setting's text keeps beside its control; with less,
/// the control goes under the text. A reset beside the control doesn't
/// count: it takes its room from the text, so it never moves the control.
const TEXT_LEAST_WIDTH: f32 = 260.0;

/// The room between a setting's text and its control under it.
const STACKED_GAP: f32 = space::SMALL;

/// The room inside a card's rows at their sides, where their text and
/// their controls end.
const ROW_SIDE_PADDING: f32 = space::LARGE;

/// The room inside a card's rows above and below their content.
const ROW_VERTICAL_PADDING: f32 = space::MEDIUM;

/// The same in rows of one line with nothing to change (`short_rows`).
const SHORT_ROW_PADDING: f32 = space::SMALL;

/// How far rows that belong to the row above them are set in.
const NESTED_INDENT: f32 = space::LARGE;

/// What a card holds so far, for the lines between its rows and the
/// corners of their tints.
#[derive(Clone, Copy, Default)]
struct CardState {
    /// What came last: nothing yet, a row or a note.
    last: Option<Part>,
    /// The tint of the last row, while that row is the card's last part: it
    /// takes the card's bottom corners when the card ends.
    tint: Option<Tint>,
    /// How far rows are set in from the reading-start side (`nested`).
    indent: f32,
    /// The room above and below a row's content (`short_rows`).
    row_padding: f32,
    /// The gap between lines inside a row, as elsewhere on the page.
    line_gap: f32,
    /// The corners inside the card's edge, which tints take.
    corner: u8,
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Row,
    Note,
}

/// The accent's tint behind an open row, painted under its content.
#[derive(Clone, Copy)]
struct Tint {
    shape: ShapeIdx,
    rect: Rect,
    color: Color32,
    /// The card's first part, so the tint takes its top corners.
    first: bool,
}

fn card_id() -> egui::Id {
    egui::Id::unique("settings-card")
}

fn card_state(ui: &Ui) -> Option<CardState> {
    ui.ctx().data(|d| d.get_temp::<CardState>(card_id()))
}

fn set_card_state(ui: &Ui, state: Option<CardState>) {
    ui.ctx().data_mut(|d| match state {
        Some(state) => {
            d.insert_temp(card_id(), state);
        }
        None => d.remove::<CardState>(card_id()),
    });
}

/// A part of a page: its title in SemiBold, a step larger than the
/// settings' gray lines, on the card's reading-start edge, and its
/// settings in one card under it.
pub(super) fn section<R>(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    // The first part of a page has its title level with the first page's
    // name in the page list; the others keep a wide gap from the card above.
    let page_top = ui.ctx().data(|d| d.get_temp::<f32>(super::column_top_id()));
    let first = page_top.is_some_and(|top| ui.cursor().top() <= top + 0.5);
    ui.add_space(if first { space::SMALL } else { space::HUGE });
    let strong = ui.visuals().strong_text_color();
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        row(ui, |ui| title_lbl(ui, title, size::LARGE, strong));
        ui.add_space(space::SMALL);
        card(ui, add)
    })
    .inner
}

/// Settings on a card with the surface of the window's cards, as wide as
/// the page. Rows, notes and states go in it, one under the other.
pub(super) fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let surface = card_frame(ui.visuals(), false);
    // A tint keeps inside the card's edge, so its corners are the card's
    // less the edge.
    let corner = surface
        .corner_radius
        .nw
        .saturating_sub(surface.stroke.width.round() as u8);
    let line_gap = ui.ctx().global_style().spacing.item_spacing.y;
    let outer = card_state(ui);
    let inner = surface
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            let state = CardState {
                row_padding: ROW_VERTICAL_PADDING,
                line_gap,
                corner,
                ..Default::default()
            };
            set_card_state(ui, Some(state));
            let inner = add(ui);
            let state = card_state(ui).unwrap_or_default();
            if state.last == Some(Part::Note) {
                // As much room under a last note as a row has.
                ui.add_space(ROW_VERTICAL_PADDING);
            }
            if let Some(tint) = state.tint {
                paint_tint(ui, tint, corner, true);
            }
            inner
        })
        .inner;
    set_card_state(ui, outer);
    inner
}

/// Paints a row's tint in the place kept for it: square corners, except
/// the card's own where the row is its first or last part.
fn paint_tint(ui: &Ui, tint: Tint, corner: u8, last: bool) {
    let top = if tint.first { corner } else { 0 };
    let bottom = if last { corner } else { 0 };
    let corners = CornerRadius {
        nw: top,
        ne: top,
        sw: bottom,
        se: bottom,
    };
    let shape = egui::epaint::RectShape::filled(tint.rect, corners, tint.color);
    ui.painter().set(tint.shape, shape);
}

/// A row that goes on with the row above it: no line between them, such as
/// an error's buttons under what says it.
pub(super) fn card_row_joined<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    if let Some(mut state) = card_state(ui) {
        if state.last == Some(Part::Row) {
            state.last = Some(Part::Note);
            set_card_state(ui, Some(state));
        }
    }
    card_row(ui, false, add)
}

/// One row of a card: room at its sides and above and below, a thin line
/// between it and a row before it, and the accent's tint while it is `open`,
/// as a model's row is over its settings. Outside a card it is drawn as a
/// card's first row.
pub(super) fn card_row<R>(ui: &mut Ui, open: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    let state = card_state(ui);
    let first = state.is_none_or(|s| s.last.is_none());
    let after_row = state.is_some_and(|s| s.last == Some(Part::Row));
    let indent = state.map_or(0.0, |s| s.indent);
    let padding = state.map_or(ROW_VERTICAL_PADDING, |s| s.row_padding);
    let line_gap = state.map_or(ui.spacing().item_spacing.y, |s| s.line_gap);
    // The tint goes under the content, which is drawn first.
    let background = ui.painter().add(egui::Shape::Noop);
    let start = ROW_SIDE_PADDING + indent;
    let (left, right) = if i18n::rtl() {
        (ROW_SIDE_PADDING, start)
    } else {
        (start, ROW_SIDE_PADDING)
    };
    let shown = Frame::new()
        .inner_margin(Margin {
            left: left as i8,
            right: right as i8,
            top: padding as i8,
            bottom: padding as i8,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = line_gap;
            add(ui)
        });
    let rect = shown.response.rect;
    if after_row {
        // As far in as the row's text, so a nested row's line starts where
        // its text does.
        let line = flip(
            rect,
            Rect::from_x_y_ranges(
                rect.left() + start..=rect.right() - ROW_SIDE_PADDING,
                rect.top()..=rect.top(),
            ),
        );
        let color = line_color(ui.visuals().dark_mode);
        ui.painter()
            .hline(line.x_range(), rect.top(), Stroke::new(1.0, color));
    }
    let tint = open.then(|| Tint {
        shape: background,
        rect,
        color: open_row(accent(), ui.visuals().dark_mode),
        first,
    });
    if let Some(tint) = tint {
        paint_tint(ui, tint, state.map_or(0, |s| s.corner), false);
    }
    if let Some(mut state) = state {
        state.last = Some(Part::Row);
        state.tint = tint;
        set_card_state(ui, Some(state));
    }
    shown.inner
}

/// Rows that belong to the row above them, such as a model's settings
/// under the model: their text and the lines between them set in from the
/// reading-start side.
pub(super) fn nested<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let indent = |ui: &Ui, by: f32| {
        if let Some(mut state) = card_state(ui) {
            state.indent += by;
            set_card_state(ui, Some(state));
        }
    };
    indent(ui, NESTED_INDENT);
    let inner = add(ui);
    indent(ui, -NESTED_INDENT);
    inner
}

/// Rows of one line with nothing to change in them, closer to each other
/// than a card's other rows: a list to look something up in.
pub(super) fn short_rows<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let pad = |ui: &Ui, row_padding: f32| {
        if let Some(mut state) = card_state(ui) {
            state.row_padding = row_padding;
            set_card_state(ui, Some(state));
        }
    };
    pad(ui, SHORT_ROW_PADDING);
    let inner = add(ui);
    pad(ui, ROW_VERTICAL_PADDING);
    inner
}

/// How big the arrow of a fold row is.
const FOLD_ARROW: f32 = 16.0;

/// The Advanced row: a fold row named Advanced (`fold`).
pub(super) fn advanced(ui: &mut Ui, id_salt: &str, add: impl FnOnce(&mut Ui)) {
    fold(ui, id_salt, &t!("settings-advanced"), add);
}

/// A row named `name`, closed until it is clicked, and the rows `add`
/// draws under it in the same card while it is open. The row is its name
/// in the rows' name style and, at the far end, the menus' arrow: pointing
/// down while open, to the reading end while closed. A click, or Enter or
/// Space while it has the keyboard focus, opens or closes it, and screen
/// readers hear a button that says whether it is open. It starts closed
/// when the app starts and stays as it was left while the app runs; the
/// settings don't keep it. `id_salt` tells one fold row from another.
pub(super) fn fold(ui: &mut Ui, id_salt: &str, name: &str, add: impl FnOnce(&mut Ui)) {
    let id = egui::Id::unique(("settings-fold", id_salt));
    let open_id = id.with("open");
    let mut open = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(open_id))
        .unwrap_or(false);
    card_row(ui, false, |ui| {
        let strong = ui.visuals().strong_text_color();
        let galley = txt(name, size::BODY, Some(strong)).into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::FontSelection::Default,
        );
        let (content, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), galley.size().y),
            Sense::hover(),
        );
        // The whole row answers, a little inside its edges.
        let place = content.expand(space::SMALL);
        let resp = ui.interact(place, id, Sense::click());
        if resp.clicked() {
            open = !open;
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), name));
        ui.ctx()
            .accesskit_node_builder(resp.id, |node| node.set_expanded(open));
        let v = ui.visuals();
        if resp.hovered() {
            ui.painter().rect_filled(
                place,
                CornerRadius::same(radius::MEDIUM),
                v.widgets.hovered.weak_bg_fill,
            );
        }
        let text_at = flip(content, Rect::from_min_size(content.min, galley.size())).min;
        ui.painter().galley(text_at, galley, strong);
        let arrow = flip(
            content,
            Rect::from_center_size(
                Pos2::new(content.right() - FOLD_ARROW / 2.0, content.center().y),
                Vec2::splat(FOLD_ARROW),
            ),
        );
        let color = if resp.hovered() {
            v.strong_text_color()
        } else {
            v.text_color()
        };
        if open {
            icons::paint(ui.painter(), arrow, Icon::Dropdown, color);
        } else {
            icons::paint_toward_end(ui.painter(), arrow, Icon::Dropdown, color);
        }
        let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    });
    ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
    if open {
        add(ui);
    }
}

/// How big a checkbox's box is.
const CHECKBOX_SIZE: f32 = 16.0;

/// How big the check in a checked box is.
const CHECK_SIZE: f32 = 12.0;

/// A checkbox: a rounded box at the reading start, its `label` after it,
/// and `after` in gray after that, such as the marks a kind of mark has.
/// Checked, the box is the accent with a white check; unchecked, the
/// card's color with a thin outline, as a switch has while off. A click on
/// the box or its words, or Space or Enter while it has the keyboard
/// focus, checks or unchecks it, and screen readers hear a checkbox named
/// `label` that says whether it is checked.
pub(super) fn checkbox(
    ui: &mut Ui,
    checked: &mut bool,
    label: &str,
    after: &str,
) -> egui::Response {
    let (text_color, weak) = (ui.visuals().text_color(), ui.visuals().weak_text_color());
    let laid_out = |text: egui::WidgetText| {
        text.into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::FontSelection::Default,
        )
    };
    let words = laid_out(txt(label, size::BODY, Some(text_color)));
    // Symbols, in the code's font so each one stands out.
    let gray = (!after.is_empty()).then(|| {
        let symbols = egui::RichText::new(after).font(FontId::monospace(size::CONTROL));
        laid_out(symbols.color(weak).into())
    });
    let gray_room = gray
        .as_ref()
        .map_or(0.0, |gray| space::MEDIUM + gray.size().x);
    let width = CHECKBOX_SIZE + space::SMALL + words.size().x + gray_room;
    let height = gray
        .as_ref()
        .map_or(words.size().y, |gray| gray.size().y.max(words.size().y))
        .max(CHECKBOX_SIZE);
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    if resp.clicked() {
        *checked = !*checked;
        resp.mark_changed();
    }
    let now_checked = *checked;
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), now_checked, label)
    });
    // Laid out from the left, then mirrored for Arabic.
    let at_middle = |x: f32, size: Vec2| {
        let place = Rect::from_min_size(Pos2::new(x, rect.center().y - size.y / 2.0), size);
        flip(rect, place)
    };
    let v = ui.visuals();
    let p = ui.painter();
    let square = at_middle(rect.left(), Vec2::splat(CHECKBOX_SIZE));
    let corners = CornerRadius::same(radius::SMALL);
    if now_checked {
        p.rect_filled(square, corners, accent());
        let check = Rect::from_center_size(square.center(), Vec2::splat(CHECK_SIZE));
        icons::paint(p, check, Icon::Check, Color32::WHITE);
    } else {
        let edge = Stroke::new(1.0, switch_edge(v));
        p.rect(
            square,
            corners,
            v.extreme_bg_color,
            edge,
            egui::StrokeKind::Inside,
        );
    }
    let words_x = rect.left() + CHECKBOX_SIZE + space::SMALL;
    let gray_x = words_x + words.size().x + space::MEDIUM;
    p.galley(at_middle(words_x, words.size()).min, words, text_color);
    if let Some(gray) = gray {
        p.galley(at_middle(gray_x, gray.size()).min, gray, weak);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One setting as a row of its card: its name, a short gray line under it
/// and an info button with the details, and the control at the far edge.
/// A value changed from its default offers a reset, and the row looks like
/// the others; the caller must act on the returned click. An empty line or
/// details are left out.
#[must_use = "a changed row shows a reset button; act on its click"]
pub(super) fn setting(
    ui: &mut Ui,
    label: &str,
    line: &str,
    details: &str,
    changed: bool,
    control: impl FnOnce(&mut Ui),
) -> bool {
    setting_row(ui, label, line, details, false, changed, control)
}

/// A row for one value with a default: while the value differs, "Back to
/// default" shows and puts the default back. The control edits the value.
pub(super) fn setting_for<T: PartialEq, R>(
    ui: &mut Ui,
    label: &str,
    line: &str,
    details: &str,
    value: &mut T,
    default: T,
    control: impl FnOnce(&mut Ui, &mut T) -> R,
) {
    if setting(ui, label, line, details, *value != default, |ui| {
        control(ui, value);
    }) {
        *value = default;
    }
}

/// A row with nothing to reset: an action, a path, or a fixed value.
pub(super) fn plain_setting(
    ui: &mut Ui,
    label: &str,
    line: &str,
    details: &str,
    control: impl FnOnce(&mut Ui),
) {
    setting_row(ui, label, line, details, false, false, control);
}

/// A setting as a row of its card; see `setting`. `open` tints it,
/// `resettable` offers the reset.
pub(super) fn setting_row(
    ui: &mut Ui,
    label: &str,
    line: &str,
    details: &str,
    open: bool,
    resettable: bool,
    control: impl FnOnce(&mut Ui),
) -> bool {
    card_row(ui, open, |ui| {
        setting_content(ui, label, line, details, open, resettable, control)
    })
}

/// What a setting's row holds, for a row that shows more under it: its
/// text at the reading-start side, the name with its info button and the
/// gray line under it, its lines evened out when it wraps, and the control
/// at the far end, the two centred on each other. True when the reset was
/// clicked.
pub(super) fn setting_content(
    ui: &mut Ui,
    label: &str,
    line: &str,
    details: &str,
    open: bool,
    resettable: bool,
    control: impl FnOnce(&mut Ui),
) -> bool {
    let weak = ui.visuals().weak_text_color();
    let under = (!line.is_empty()).then_some(|ui: &mut Ui| {
        super::bidi::balanced(ui, line, FontId::proportional(size::SMALL), weak);
    });
    setting_parts(ui, label, None, under, details, open, resettable, control)
}

/// A setting's state as a chip after its name: its color, gray
/// (`Color32::GRAY`) for a state without one, and a word or two.
pub(super) struct StateChip {
    pub(super) color: Color32,
    pub(super) words: String,
}

/// How big the dot of a state's chip is.
const STATE_DOT: f32 = 10.0;

impl StateChip {
    /// Its words laid out in their color, that color, and its fill: the
    /// tint of the other chips (`chip`), of the rows' gray for a state
    /// without a color.
    fn parts(&self, ui: &Ui) -> (std::sync::Arc<egui::Galley>, Color32, Color32) {
        let v = ui.visuals();
        let (text, tint) = if self.color == Color32::GRAY {
            (v.weak_text_color(), v.weak_text_color())
        } else {
            (text_shade(self.color, v.dark_mode), self.color)
        };
        let words = txt(&self.words, size::SMALL, Some(text)).into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::FontSelection::Default,
        );
        (words, text, faint_tint(tint))
    }

    /// How big the chip of `words` is: as tall as a tag's chip on a card,
    /// with its room beside the dot and the words.
    fn size(words: &egui::Galley) -> Vec2 {
        Vec2::new(
            CHIP_SIDE + STATE_DOT + space::TINY + words.size().x + CHIP_SIDE,
            words.size().y + 2.0 * CARD_CHIP_PADDING,
        )
    }

    /// The chip in a row of the row's own height; see `show`.
    pub(super) fn add_to(&self, ui: &mut Ui) -> egui::Response {
        let parts = self.parts(ui);
        let height = Self::size(&parts.0).y;
        self.show(ui, parts, height)
    }

    /// The chip, in a place `height` tall in its row and centred on it, the
    /// dot at its reading-start side and the words after it. It only says
    /// the state: no edge, nothing under the pointer and no stop for the
    /// keyboard; screen readers read its words.
    fn show(
        &self,
        ui: &mut Ui,
        (words, text, fill): (std::sync::Arc<egui::Galley>, Color32, Color32),
        height: f32,
    ) -> egui::Response {
        let size = Self::size(&words);
        let (place, resp) = ui.allocate_exact_size(Vec2::new(size.x, height), Sense::hover());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &self.words));
        let chip = Rect::from_center_size(place.center(), size);
        let p = ui.painter();
        p.rect_filled(chip, CornerRadius::same(radius::MEDIUM), fill);
        let dot = Rect::from_center_size(
            Pos2::new(chip.left() + CHIP_SIDE + STATE_DOT / 2.0, chip.center().y),
            Vec2::splat(STATE_DOT),
        );
        icons::paint(p, flip(chip, dot), Icon::Dot, text);
        let words_at = Pos2::new(
            chip.left() + CHIP_SIDE + STATE_DOT + space::TINY,
            chip.center().y - words.size().y / 2.0,
        );
        let words_at = flip(chip, Rect::from_min_size(words_at, words.size())).min;
        p.galley(words_at, words, text);
        resp
    }
}

/// A setting's name wrapped onto `lines`, from the reading-start side, as
/// tall as they are; screen readers read `label`.
fn wrapped_name(
    ui: &mut Ui,
    label: &str,
    lines: Vec<(std::sync::Arc<egui::Galley>, bool)>,
    color: Color32,
) {
    let width = lines
        .iter()
        .map(|(line, _)| line.size().x)
        .fold(0.0, f32::max);
    let height = lines.iter().map(|(line, _)| line.size().y).sum();
    let (block, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, label));
    let mut top = block.top();
    for (line, _) in lines {
        let place = Rect::from_min_size(Pos2::new(block.left(), top), line.size());
        top += line.size().y;
        ui.painter().galley(flip(block, place).min, line, color);
    }
}

/// What a setting's row measured when it was drawn last, to lay its text
/// and its control out before they are drawn.
#[derive(Clone, Copy, Default)]
struct RowSizes {
    /// The control's size, without the reset beside it. The control gets
    /// the row's whole width and a place as tall as itself, beside the text
    /// as well as under it, so this is its own size wherever it is, and its
    /// width says whether it fits beside the text: a value cut to the room
    /// it gets, such as a path, is as wide as all of it.
    control: Vec2,
    /// How tall the text is.
    text: f32,
}

impl RowSizes {
    fn differs(self, other: Self) -> bool {
        let apart = |a: f32, b: f32| (a - b).abs() > 0.5;
        apart(self.control.x, other.control.x)
            || apart(self.control.y, other.control.y)
            || apart(self.text, other.text)
    }
}

/// `setting_content` with `under` the name what the caller draws there in
/// place of the gray line, and a `state` chip after the name and its info
/// button.
///
/// The text takes the width the control and its reset leave, its lines
/// wrapping there. When the control alone leaves less than
/// `TEXT_LEAST_WIDTH`, or too little for the name on one line, the control
/// goes under the text, where it may take the row's whole width. The reset
/// counts for neither, so one that shows or goes never moves the control,
/// and nor does the state's chip: the name wraps to leave the chip its
/// room. The control ends on the row's far edge whether the reset shows or
/// not, so the controls of a card share one edge. The reset sits on the
/// control's reading-start side and comes after the info button and
/// before the control for the keyboard, as it reads. The parts are placed
/// by their sizes from the frame before; a part that changed size has the
/// frame drawn again.
#[allow(clippy::too_many_arguments)]
pub(super) fn setting_parts(
    ui: &mut Ui,
    label: &str,
    state: Option<&StateChip>,
    under: Option<impl FnOnce(&mut Ui)>,
    details: &str,
    open: bool,
    resettable: bool,
    control: impl FnOnce(&mut Ui),
) -> bool {
    let sizes_id = ui.unique_id().with(("setting sizes", label));
    let last = ui.ctx().data(|d| d.get_temp::<RowSizes>(sizes_id));
    let sizes = last.unwrap_or_default();
    let spacing = ui.spacing().item_spacing.x;
    let reset_room = if resettable {
        RESET_BUTTON_SIZE + spacing
    } else {
        0.0
    };
    let whole = ui.available_rect_before_wrap();
    let width = whole.width();
    let color = if open {
        text_shade(accent(), ui.visuals().dark_mode)
    } else {
        ui.visuals().strong_text_color()
    };
    let name = txt(label, size::BODY, Some(color)).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::FontSelection::Default,
    );
    let name_width = if details.is_empty() {
        name.size().x
    } else {
        name.size().x + spacing + INFO_BUTTON_SIZE
    };
    let state = state.map(|chip| (chip, chip.parts(ui)));
    let state_width = state
        .as_ref()
        .map_or(0.0, |(_, (words, ..))| spacing + StateChip::size(words).x);

    // Whether the control fits beside the text. The reset doesn't count, so
    // it never moves the control: it takes its room from the text, whose
    // lines may wrap a little more. The name, which never wraps, may then
    // come close to the reset.
    let room = (width - TEXT_GAP - TEXT_LEAST_WIDTH).max(0.0);
    let name_room = width - sizes.control.x - TEXT_GAP;
    let beside = sizes.control.x <= room && name_width <= name_room;
    let far_part = sizes.control.x + reset_room;
    // The control's place spans the row, less the reset's room, beside the
    // text as under it, so the control takes its own width in both; it is
    // beside the text only while that width leaves the text its room.
    let area_left = whole.left() + reset_room;
    let area_width = (width - reset_room).max(0.0);
    let (text_width, text_top, area) = if beside {
        // The taller of the two sets the row's height, and the other is
        // centred on it. The control's place is only as tall as the
        // control: controls in a row take all the height they are given,
        // and that height is kept as the control's size, which would stay
        // with it under the text.
        let height = sizes.text.max(sizes.control.y);
        let area = Rect::from_min_size(
            Pos2::new(area_left, whole.top() + (height - sizes.control.y) / 2.0),
            Vec2::new(area_width, sizes.control.y),
        );
        let top = whole.top() + (height - sizes.text) / 2.0;
        (width - far_part - TEXT_GAP, top, area)
    } else {
        let area = Rect::from_min_size(
            Pos2::new(area_left, whole.top() + sizes.text + STACKED_GAP),
            Vec2::new(area_width, sizes.control.y),
        );
        (width, whole.top(), area)
    };
    // The name wraps where it would leave its state's chip too little room.
    let wrapped = (state.is_some() && name_width + state_width > text_width).then(|| {
        let room = text_width - (name_width - name.size().x) - state_width;
        let font = FontId::proportional(size::BODY);
        let none = Color32::TRANSPARENT;
        super::bidi::lines(ui, label, &[], font, color, none, room, usize::MAX, None)
    });
    let name_height = wrapped.as_ref().map_or(name.size().y, |lines| {
        lines.iter().map(|(line, _)| line.size().y).sum()
    });

    let text_rect = Rect::from_min_size(
        Pos2::new(whole.left(), text_top),
        Vec2::new(text_width, sizes.text.max(name_height)),
    );
    let start = if i18n::rtl() {
        egui::Align::Max
    } else {
        egui::Align::Min
    };
    let mut text_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(flip(whole, text_rect))
            .layout(egui::Layout::top_down(start)),
    );
    text_ui.spacing_mut().item_spacing.y = 0.0;
    row_of(&mut text_ui, name_height, |ui| {
        match wrapped {
            Some(lines) => wrapped_name(ui, label, lines, color),
            None => {
                ui.label(name);
            }
        }
        if !details.is_empty() {
            info(ui, details, name_height);
        }
        if let Some((chip, parts)) = state {
            chip.show(ui, parts, name_height);
        }
    });
    if let Some(under) = under {
        text_ui.add_space(LINE_GAP);
        under(&mut text_ui);
    }
    let text = text_ui.min_rect();

    let mut reset = false;
    let mut control_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(flip(whole, area))
            .layout(far_layout()),
    );
    // Placed first, by the control's width from the frame before, and kept
    // off the control's layout so the control doesn't move. Its place is
    // centred on the control's and at least as tall as the button, which
    // would otherwise be pushed down beside a shorter control.
    let reset_place = Rect::from_center_size(
        area.center(),
        Vec2::new(area.width(), area.height().max(RESET_BUTTON_SIZE)),
    );
    let mut slot = control_ui.new_child(egui::UiBuilder::new().max_rect(flip(whole, reset_place)));
    if resettable {
        slot.add_space(sizes.control.x + spacing);
        if icons::icon_button_ex(
            &mut slot,
            Icon::Reset,
            &t!("settings-back-to-default"),
            Vec2::splat(RESET_BUTTON_SIZE),
            14.0,
            None,
            Some(text_shade(accent(), ui.visuals().dark_mode)),
        )
        .clicked()
        {
            reset = true;
        }
    }
    ui.ctx()
        .data_mut(|d| d.insert_temp(row_title_id(), label.to_string()));
    // The control's own height is that of the places its widgets take:
    // egui counts each widget of a centred row as tall as the place the
    // row gives it, which is as tall as the control was the frame before,
    // so a control that got shorter, such as a box of several lines cut
    // back to one, would keep its old height.
    let layer = control_ui.layer_id();
    let widgets_before = ui
        .ctx()
        .viewport(|viewport| viewport.this_pass.widgets.get_layer(layer).count());
    control(&mut control_ui);
    ui.ctx().data_mut(|d| d.remove::<String>(row_title_id()));
    let drawn = control_ui.min_rect();
    let own = ui.ctx().viewport(|viewport| {
        let widgets = viewport.this_pass.widgets.get_layer(layer);
        widgets
            .skip(widgets_before)
            .fold(Rect::NOTHING, |own, widget| own.union(widget.rect))
    });
    let height = if own.is_positive() {
        own.height().min(drawn.height())
    } else {
        drawn.height()
    };

    let now = RowSizes {
        control: Vec2::new(drawn.width(), height),
        text: text.height(),
    };
    if last.is_none_or(|last| last.differs(now)) {
        ui.ctx().data_mut(|d| d.insert_temp(sizes_id, now));
        ui.ctx()
            .request_discard("a setting's row follows its parts' sizes");
        // Drawn again later if this frame can't be.
        ui.ctx().request_repaint();
    }
    let bottom = text.bottom().max(drawn.bottom());
    ui.advance_cursor_after_rect(Rect::from_x_y_ranges(whole.x_range(), whole.top()..=bottom));
    reset
}

/// A note about the settings above it, as a callout in their card.
pub(super) fn note(ui: &mut Ui, text: &str) {
    callout(ui, Icon::Info, text, false);
}

/// A note that warns, as a callout in the card of the settings it is about.
pub(super) fn warning(ui: &mut Ui, text: &str) {
    callout(ui, Icon::Warning, text, true);
}

/// How big a note's icon is.
const NOTE_ICON: f32 = 14.0;

/// A note in a card: its icon at the reading start and its text, in the
/// gray of the rows' lines, on a faint tint; one that `warns` has its icon
/// in amber on a faint amber tint. It is set in as far as the rows' text
/// and has no line above or below it, so it reads as one note about the
/// rows around it and not as a row, a field or a button.
fn callout(ui: &mut Ui, icon: Icon, text: &str, warns: bool) {
    let state = card_state(ui);
    // A row before it has its room below, unless its tint fills that room:
    // then the note keeps as much room above as it has below.
    let above = match state.and_then(|s| s.last) {
        Some(Part::Row) if state.is_some_and(|s| s.tint.is_some()) => ROW_VERTICAL_PADDING,
        Some(Part::Row) => 0.0,
        Some(Part::Note) => space::SMALL,
        None => ROW_VERTICAL_PADDING,
    };
    ui.add_space(above);
    let start = ROW_SIDE_PADDING + state.map_or(0.0, |s| s.indent);
    let (left, right) = if i18n::rtl() {
        (ROW_SIDE_PADDING, start)
    } else {
        (start, ROW_SIDE_PADDING)
    };
    let weak = ui.visuals().weak_text_color();
    let dark = ui.visuals().dark_mode;
    let (fill, icon_color) = if warns {
        (warning_fill(dark), text_shade(AMBER, dark))
    } else {
        (note_fill(dark), weak)
    };
    let font = FontId::proportional(size::SMALL);
    Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(radius::MEDIUM))
        .inner_margin(Margin::symmetric(space::MEDIUM as i8, space::SMALL as i8))
        .outer_margin(Margin {
            left: left as i8,
            right: right as i8,
            top: 0,
            bottom: 0,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.with_layout(row_layout().with_cross_align(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.x = space::SMALL;
                // On the middle of the text's first line.
                let line = ui.fonts_mut(|f| f.row_height(&font));
                let (place, _) = ui.allocate_exact_size(Vec2::new(NOTE_ICON, line), Sense::hover());
                let at = Rect::from_center_size(place.center(), Vec2::splat(NOTE_ICON));
                icons::paint(ui.painter(), at, icon, icon_color);
                super::bidi::paragraph(ui, text, font, weak);
            });
        });
    if let Some(mut state) = state {
        state.last = Some(Part::Note);
        state.tint = None;
        set_card_state(ui, Some(state));
    }
}

/// An error as a server or a model gave it: all of its text, wrapped to
/// the width it has, after a red warning icon on a faint red tint, and a
/// button at the end that copies it. True when the button was clicked.
pub(super) fn error_note(ui: &mut Ui, text: &str) -> bool {
    let dark = ui.visuals().dark_mode;
    let font = FontId::proportional(size::SMALL);
    let color = ui.visuals().text_color();
    let mut copy = false;
    Frame::new()
        .fill(faint_tint(RED))
        .corner_radius(CornerRadius::same(radius::MEDIUM))
        .inner_margin(Margin::symmetric(space::MEDIUM as i8, space::SMALL as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.with_layout(row_layout().with_cross_align(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.x = space::SMALL;
                let line = ui.fonts_mut(|f| f.row_height(&font));
                let (place, _) = ui.allocate_exact_size(Vec2::new(NOTE_ICON, line), Sense::hover());
                let at = Rect::from_center_size(place.center(), Vec2::splat(NOTE_ICON));
                icons::paint(ui.painter(), at, Icon::Warning, text_shade(RED, dark));
                // The button at the far end, the text in the room between.
                let button = Vec2::splat(24.0);
                let room = (ui.available_width() - button.x - space::SMALL).max(0.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(room, line),
                    row_layout().with_cross_align(egui::Align::Min),
                    |ui| super::bidi::paragraph(ui, text, font.clone(), color),
                );
                copy = icons::icon_button_ex(
                    ui,
                    Icon::Copy,
                    &t!("settings-copy-error"),
                    button,
                    13.0,
                    None,
                    None,
                )
                .clicked();
            });
        });
    copy
}

/// A command to run in a terminal: all of it, wrapped to the width it has,
/// in the code font on the notes' faint tint, and a button at the right
/// that copies it. It reads left to right in Arabic too, so the button is
/// never where the lines start. True when the button was clicked.
pub(super) fn command_box(ui: &mut Ui, command: &str) -> bool {
    let dark = ui.visuals().dark_mode;
    let font = FontId::monospace(size::SMALL);
    let color = ui.visuals().text_color();
    let mut copy = false;
    Frame::new()
        .fill(note_fill(dark))
        .corner_radius(CornerRadius::same(radius::MEDIUM))
        .inner_margin(Margin::symmetric(space::MEDIUM as i8, space::SMALL as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let left_to_right = egui::Layout::left_to_right(egui::Align::Min);
            ui.with_layout(left_to_right, |ui| {
                ui.spacing_mut().item_spacing.x = space::SMALL;
                let line = ui.fonts_mut(|f| f.row_height(&font));
                let button = Vec2::splat(24.0);
                let room = (ui.available_width() - button.x - space::SMALL).max(0.0);
                let shown = flags_with_values(command);
                ui.allocate_ui_with_layout(Vec2::new(room, line), left_to_right, |ui| {
                    super::bidi::code_paragraph(ui, &shown, font.clone(), color)
                });
                copy = icons::icon_button_ex(
                    ui,
                    Icon::Copy,
                    &t!("settings-copy-command"),
                    button,
                    13.0,
                    None,
                    None,
                )
                .clicked();
            });
        });
    copy
}

/// `command` as `command_box` shows it: each flag joined to its value by a
/// space that doesn't break, so a line never ends between `-hf` and the
/// model's name. Quoted values keep their own spaces.
fn flags_with_values(command: &str) -> String {
    const JOINED: char = '\u{a0}';
    let mut shown = String::with_capacity(command.len());
    let mut word_start = 0;
    let mut in_quotes = false;
    for (index, letter) in command.char_indices() {
        if letter == '"' {
            in_quotes = !in_quotes;
        }
        if letter != ' ' || in_quotes {
            shown.push(letter);
            continue;
        }
        let word = &command[word_start..index];
        let next = &command[index + 1..];
        let is_flag = word.starts_with('-');
        let has_value = !next.is_empty() && !next.starts_with('-') && !next.starts_with(' ');
        shown.push(if is_flag && has_value { JOINED } else { ' ' });
        word_start = index + 1;
    }
    shown
}

pub(super) fn path_field(ui: &mut Ui, p: &mut PathBuf, ext: &[&str]) {
    if ui
        .button(txt(&t!("settings-browse"), size::BODY, None))
        .clicked()
    {
        let mut dlg = rfd::FileDialog::new();
        if !ext.is_empty() {
            dlg = dlg
                .add_filter(t!("settings-filter-matching"), ext)
                .add_filter(t!("settings-filter-all"), &["*"]);
        }
        if let Some(f) = dlg.pick_file() {
            *p = f;
        }
    }
    let mut s = p.to_string_lossy().into_owned();
    let field = ui.add(Field::singleline(&mut s).desired_width(280.0));
    set_name(&field, &row_title(ui));
    if field.changed() {
        *p = PathBuf::from(&s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_ui::{
        arabic_test_pair, far_edge, near, settings_frame as frame, spoken, start_edge, text_rects,
        window, window_with_icons,
    };

    #[test]
    fn a_switch_is_named_by_its_setting_row() {
        let ctx = window();
        let mut on = true;
        let output = frame(&ctx, egui::RawInput::default(), |ui| {
            plain_setting(ui, "Read text in images", "", "", |ui| {
                toggle(ui, &mut on);
            });
        });
        let update = output.platform_output.accesskit_update.expect("a tree");
        let switch = update
            .nodes
            .iter()
            .map(|(_, node)| node)
            .find(|node| node.role() == egui::accesskit::Role::Switch)
            .expect("a switch");
        assert_eq!(switch.label(), Some("Read text in images"));
        assert_eq!(switch.toggled(), Some(egui::accesskit::Toggled::True));
    }

    #[test]
    fn a_command_keeps_each_flag_with_its_value() {
        let command = r#""C:\Program Files\llama\llama-server.exe" -hf ggml-org/model:Q8_0 --embedding --pooling mean --port 8080"#;
        let shown = flags_with_values(command);
        assert_eq!(
            shown,
            "\"C:\\Program Files\\llama\\llama-server.exe\" -hf\u{a0}ggml-org/model:Q8_0 \
             --embedding --pooling\u{a0}mean --port\u{a0}8080"
        );
        // Only the spaces change.
        assert_eq!(shown.replace('\u{a0}', " "), command);
        // Laid out in a narrow box, no line ends on a flag that has a value.
        let ctx = window();
        let mut lines = Vec::new();
        frame(&ctx, egui::RawInput::default(), |ui| {
            let font = FontId::monospace(size::SMALL);
            let color = Color32::BLACK;
            for width in [120.0, 200.0, 260.0] {
                lines.extend(super::super::bidi::lines(
                    ui,
                    &shown,
                    &[],
                    font.clone(),
                    color,
                    Color32::TRANSPARENT,
                    width,
                    usize::MAX,
                    None,
                ));
            }
        });
        for (galley, _) in &lines {
            let line = galley.text().trim_end();
            for flag in ["-hf", "--pooling", "--port"] {
                assert!(!line.ends_with(flag), "{line:?} in {lines:?}");
            }
        }
    }

    /// A command's lines share their left edge in both languages, with the
    /// copy button at their right.
    fn check_command_starts_at_the_left() {
        let ctx = window();
        let command = "llama-server -hf ggml-org/embeddinggemma-300m --embedding --port 8080";
        let output = frame(&ctx, egui::RawInput::default(), |ui| {
            ui.set_max_width(320.0);
            command_box(ui, command);
        });
        let shown = flags_with_values(command);
        let lines = text_rects(&output, &shown);
        assert!(lines.len() > 1, "{lines:?}");
        for line in &lines {
            assert!(near(line.left(), lines[0].left()), "{lines:?}");
        }
        let copy = t!("settings-copy-command");
        let (_, places) = spoken(output);
        let (_, button) = places
            .iter()
            .find(|(name, _)| *name == copy)
            .expect("the copy button");
        assert!(lines.iter().all(|line| line.right() <= button.left()));
    }

    arabic_test_pair!(
        a_command_starts_at_the_left,
        a_command_starts_at_the_left_right_to_left,
        a_command_starts_at_the_left_in_arabic,
        check_command_starts_at_the_left
    );

    /// One frame of a setting's menu of three options, with `events`: where
    /// its button is, where its arrow is, and what screen readers get.
    fn menu_frame(
        ctx: &egui::Context,
        value: &mut usize,
        logo: Option<ServerKind>,
        events: Vec<egui::Event>,
    ) -> (Rect, egui::FullOutput) {
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let label = |n: usize| format!("{n}{n}{n}");
        let mut button = Rect::NOTHING;
        let output = frame(ctx, input, |ui| {
            let chosen = label(*value);
            let menu = setting_menu(ui, "size", 140.0, &chosen, logo).show_ui(ui, |ui| {
                menu_options(ui, |ui| {
                    for n in 1..=3 {
                        ui.selectable_value(value, n, txt(&label(n), size::BODY, None));
                    }
                });
            });
            set_choice_name(&menu.response, "Keep up to", &label(*value));
            button = menu.response.rect;
        });
        (button, output)
    }

    /// A menu's value starts a padding from the reading start and its arrow
    /// ends one from the reading end, the button as wide in both languages;
    /// with a logo, the logo is there and the value after it.
    fn check_menu_reads_from_its_start() {
        let ctx = window_with_icons();
        let padding = ctx.global_style().spacing.button_padding.x;
        for logo in [None, Some(ServerKind::Ollama)] {
            let mut value = 1;
            menu_frame(&ctx, &mut value, logo, Vec::new());
            menu_frame(&ctx, &mut value, logo, Vec::new());
            let (button, output) = menu_frame(&ctx, &mut value, logo, Vec::new());
            assert!((button.width() - 140.0).abs() < 0.5, "{button:?}");
            let from_start = |rect: Rect| (start_edge(rect) - start_edge(button)).abs();
            let text = text_rects(&output, "111")[0];
            let before = if logo.is_some() { MENU_LOGO } else { 0.0 };
            let text_at = from_start(text) - padding - before;
            assert!((0.0..=6.0).contains(&text_at), "{text:?} in {button:?}");
            let images: Vec<Rect> = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Mesh(mesh) => Some(mesh.calc_bounds()),
                    _ => None,
                })
                .collect();
            let arrow = images
                .iter()
                .find(|rect| (rect.width() - MENU_ARROW).abs() < 0.5)
                .expect("an arrow");
            let from_end = (far_edge(*arrow) - far_edge(button)).abs() - padding;
            assert!((0.0..=6.0).contains(&from_end), "{arrow:?} in {button:?}");
            if logo.is_some() {
                let logo = images
                    .iter()
                    .find(|rect| (rect.width() - MENU_LOGO).abs() < 0.5)
                    .expect("a logo");
                assert!((from_start(*logo) - padding).abs() < 1.0, "{logo:?}");
            }
        }
    }

    /// The options in an open menu start on the side the value does.
    fn check_menu_options_start_with_the_value() {
        let ctx = window();
        let mut value = 1;
        let (button, _) = menu_frame(&ctx, &mut value, None, Vec::new());
        let click = |pressed| egui::Event::PointerButton {
            pos: button.center(),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let moved = egui::Event::PointerMoved(button.center());
        menu_frame(&ctx, &mut value, None, vec![moved, click(true)]);
        menu_frame(&ctx, &mut value, None, vec![click(false)]);
        menu_frame(&ctx, &mut value, None, Vec::new());
        let (_, output) = menu_frame(&ctx, &mut value, None, Vec::new());
        let starts = ["111", "333"].map(|words| start_edge(text_rects(&output, words)[0]));
        assert!((starts[0] - starts[1]).abs() < 20.0, "{starts:?}");
    }

    arabic_test_pair!(
        menu_options_start_with_the_value,
        menu_options_start_with_the_value_right_to_left,
        menu_options_start_with_the_value_in_arabic,
        check_menu_options_start_with_the_value
    );

    arabic_test_pair!(
        a_menu_reads_from_its_start,
        a_menu_reads_from_its_start_right_to_left,
        a_menu_reads_from_its_start_in_arabic,
        check_menu_reads_from_its_start
    );

    /// What the keyboard does to a menu and what screen readers get of it:
    /// for each key pressed, whether the menu is open, whether its button
    /// has the focus, and the button's name and value.
    /// The menu is a setting's or, when `plain`, egui's own.
    fn menu_steps(plain: bool, keys: &[egui::Key]) -> Vec<(bool, bool, String)> {
        let ctx = window();
        let mut value = 1;
        let label = |n: usize| format!("{n}{n}{n}");
        let mut draw = |ui: &mut Ui| {
            let chosen = label(value);
            let menu = if plain {
                egui::ComboBox::from_id_salt("size")
                    .width(140.0)
                    .selected_text(txt(&chosen, size::BODY, None))
            } else {
                setting_menu(ui, "size", 140.0, &chosen, None)
            };
            let menu = menu.show_ui(ui, |ui| {
                menu_options(ui, |ui| {
                    for n in 1..=3 {
                        ui.selectable_value(&mut value, n, txt(&label(n), size::BODY, None));
                    }
                });
            });
            set_choice_name(&menu.response, "Keep up to", &chosen);
        };
        let mut steps = Vec::new();
        for key in keys {
            let events = [true, false].map(|pressed| egui::Event::Key {
                key: *key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
            let input = egui::RawInput {
                events: events.to_vec(),
                ..Default::default()
            };
            frame(&ctx, input, &mut draw);
            let output = frame(&ctx, egui::RawInput::default(), &mut draw);
            let update = output.platform_output.accesskit_update.expect("a tree");
            let (id, node) = update
                .nodes
                .iter()
                .find(|(_, node)| node.role() == egui::accesskit::Role::ComboBox)
                .expect("a menu");
            let said = format!("{:?} {:?}", node.label(), node.value());
            let is_open = egui::Popup::is_any_open(&ctx);
            steps.push((is_open, update.focus == *id, said));
        }
        steps
    }

    /// The keyboard and screen readers have a setting's menu as they have
    /// egui's own: Tab reaches it, Enter opens it, the arrows move in it,
    /// Enter chooses and Esc closes it.
    fn check_menu_by_keyboard() {
        use egui::Key;
        let keys = [
            Key::Tab,
            Key::Enter,
            Key::ArrowDown,
            Key::ArrowDown,
            Key::Enter,
            Key::Escape,
            Key::Escape,
            Key::Tab,
            Key::Space,
            Key::ArrowUp,
            Key::Escape,
        ];
        let steps = menu_steps(false, &keys);
        assert_eq!(steps, menu_steps(true, &keys));
        let (is_open, focused, said) = (|n: usize| steps[n].0, steps[0].1, |n: usize| &steps[n].2);
        assert!(focused, "Tab reaches it");
        assert_eq!(said(0), r#"Some("Keep up to") Some("111")"#);
        assert!(!is_open(0) && is_open(1), "Enter opens it");
        assert_eq!(
            said(5),
            r#"Some("Keep up to") Some("222")"#,
            "Enter chooses"
        );
        assert!(!is_open(6), "Esc closes it");
    }

    arabic_test_pair!(
        a_menu_works_by_keyboard,
        a_menu_works_by_keyboard_right_to_left,
        a_menu_works_by_keyboard_in_arabic,
        check_menu_by_keyboard
    );

    /// A card of a switch row, then a changed switch row and a changed menu
    /// row with their resets showing, over two frames: every control ends on
    /// the rows' far edge, each reset sits beside its own control, and the
    /// second frame needs no pass again.
    fn check_controls_share_one_edge() {
        let ctx = window();
        let (mut on, mut size) = (true, 1);
        let mut controls = [Rect::NOTHING; 3];
        let mut inside = Rect::NOTHING;
        let mut draw = |ui: &mut Ui| {
            card(ui, |ui| {
                let _ = setting_row(ui, "Tray", "Keeps running", "", false, false, |ui| {
                    controls[0] = toggle(ui, &mut on).rect;
                });
                let _ = setting_row(ui, "Start", "At sign-in", "", true, true, |ui| {
                    controls[1] = toggle(ui, &mut on).rect;
                });
                inside = card_row(ui, true, |ui| {
                    setting_content(ui, "Keep up to", "Items", "", true, true, |ui| {
                        controls[2] = egui::ComboBox::from_id_salt("size")
                            .width(MENU_WIDTH)
                            .selected_text("1,000")
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut size, 1, "1,000");
                            })
                            .response
                            .rect;
                    });
                    ui.min_rect()
                });
            });
        };
        frame(&ctx, egui::RawInput::default(), &mut draw);
        let output = frame(&ctx, egui::RawInput::default(), &mut draw);
        assert!(!output.platform_output.requested_discard(), "steady");
        let edge = far_edge(inside);
        for control in controls {
            assert!(near(far_edge(control), edge), "{control:?} ends at {edge}");
        }
        let gap = ctx.global_style().spacing.item_spacing.x;
        let reset = t!("settings-back-to-default");
        let (_, places) = spoken(output);
        let mut resets: Vec<Pos2> = places
            .into_iter()
            .filter(|(name, _)| *name == reset)
            .map(|(_, rect)| rect.min)
            .collect();
        resets.sort_by(|a, b| a.y.total_cmp(&b.y));
        let beside = [reset_min(controls[1], gap), reset_min(controls[2], gap)];
        assert_eq!(resets, beside);
    }

    arabic_test_pair!(
        controls_share_one_edge,
        controls_share_one_edge_right_to_left,
        controls_share_one_edge_in_arabic,
        check_controls_share_one_edge
    );

    /// Where the reset button's corner goes beside `control`.
    fn reset_min(control: Rect, gap: f32) -> Pos2 {
        let x = if i18n::rtl() {
            control.right() + gap
        } else {
            control.left() - gap - RESET_BUTTON_SIZE
        };
        Pos2::new(x, control.center().y - RESET_BUTTON_SIZE / 2.0)
    }

    /// A changed setting looks like the others, with no tint and its name in
    /// the same color, and its reset arrow is in the accent.
    #[test]
    fn a_changed_setting_shows_only_by_its_reset() {
        let ctx = window_with_icons();
        let mut on = true;
        let mut draw = |ui: &mut Ui| {
            card(ui, |ui| {
                for changed in [false, true] {
                    ui.push_id(changed, |ui| {
                        let _ = setting(ui, "Tray", "", "", changed, |ui| {
                            toggle(ui, &mut on);
                        });
                    });
                }
            });
        };
        // The icons load in the first frames.
        frame(&ctx, egui::RawInput::default(), &mut draw);
        frame(&ctx, egui::RawInput::default(), &mut draw);
        let output = frame(&ctx, egui::RawInput::default(), &mut draw);
        let visuals = ctx.global_style().visuals.clone();
        let shade = text_shade(accent(), visuals.dark_mode);
        let tint = open_row(accent(), visuals.dark_mode);
        let (mut names, mut arrows) = (Vec::new(), 0);
        for clipped in &output.shapes {
            match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == "Tray" => {
                    names.push(text.galley.job.sections[0].format.color)
                }
                egui::Shape::Rect(rect) => assert_ne!(rect.fill, tint, "{rect:?}"),
                egui::Shape::Mesh(mesh) if mesh.vertices[0].color == shade => arrows += 1,
                _ => {}
            }
        }
        assert_eq!(names, [visuals.strong_text_color(); 2]);
        assert_eq!(arrows, 1, "the reset arrow in the accent");
    }

    /// Tab goes through a changed row as it reads: the details, the reset,
    /// then the control.
    #[test]
    fn the_keyboard_reaches_a_reset_before_its_control() {
        let ctx = window();
        let mut on = true;
        let tab = egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Tab,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        let mut order = Vec::new();
        for _ in 0..3 {
            let output = frame(&ctx, tab.clone(), |ui| {
                card(ui, |ui| {
                    let _ = setting_row(ui, "Tray", "", "Details", true, true, |ui| {
                        toggle(ui, &mut on);
                    });
                });
            });
            order.push(spoken(output).0.unwrap_or_default());
        }
        let reset = t!("settings-back-to-default");
        assert_eq!(order, ["Details", reset.as_str(), "Tray"]);
    }

    /// `draw` in a settings column of the widest kind.
    fn in_column(ui: &mut Ui, draw: impl FnOnce(&mut Ui)) {
        let column = Rect::from_min_size(
            Pos2::new(20.0, 20.0),
            Vec2::new(super::super::COLUMN_WIDTH, 2000.0),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(column), draw);
    }

    /// In a row too narrow for a menu beside its text, the menu goes under
    /// the text, at the row's far edge.
    fn check_control_under_text_when_narrow() {
        let ctx = window();
        let mut size = 1;
        let (mut row, mut menu) = (Rect::NOTHING, Rect::NOTHING);
        let mut draw = |ui: &mut Ui| {
            let narrow = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(300.0, 600.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(narrow), |ui| {
                card(ui, |ui| {
                    row = card_row(ui, false, |ui| {
                        setting_content(ui, "Model", "The one in use", "", false, false, |ui| {
                            menu = egui::ComboBox::from_id_salt("model")
                                .width(MENU_WIDTH / 2.0)
                                .selected_text("EmbeddingGemma")
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut size, 1, "EmbeddingGemma");
                                })
                                .response
                                .rect;
                        });
                        ui.min_rect()
                    });
                });
            });
        };
        frame(&ctx, egui::RawInput::default(), &mut draw);
        let output = frame(&ctx, egui::RawInput::default(), &mut draw);
        assert!(!output.platform_output.requested_discard(), "steady");
        let line = text_rects(&output, "The one in use")[0];
        assert!(
            menu.top() >= line.bottom() + STACKED_GAP - 0.5,
            "{menu:?} under {line:?}"
        );
        let end = far_edge(menu) - far_edge(row);
        assert!(end.abs() <= 0.5, "{menu:?} at the end of {row:?}");
        assert!(
            (row.bottom() - menu.bottom()).abs() <= 0.5,
            "{row:?} holds {menu:?}"
        );
    }

    arabic_test_pair!(
        a_control_goes_under_its_text_in_a_narrow_row,
        a_control_goes_under_its_text_in_a_narrow_row_right_to_left,
        a_control_goes_under_its_text_in_a_narrow_row_in_arabic,
        check_control_under_text_when_narrow
    );

    /// What a frame of a card with How close the meaning must be and the
    /// Advanced row with Model under it shows: the inside of the card, the
    /// Advanced row's button and whether screen readers hear it open, the
    /// lines between rows, its arrow with the place in its texture of the
    /// arrow's top left corner, and whether Model's gray line is painted.
    struct AdvancedFrame {
        inside: Rect,
        button: Rect,
        expanded: Option<bool>,
        lines: Vec<f32>,
        arrow: Rect,
        arrow_top_left: Pos2,
        model: bool,
    }

    fn advanced_frame(ctx: &egui::Context, events: Vec<egui::Event>) -> AdvancedFrame {
        let mut inside = Rect::NOTHING;
        let hint = t!("settings-search-model-hint");
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let output = frame(ctx, input, |ui| {
            in_column(ui, |ui| {
                card(ui, |ui| {
                    // A row with no control, so the keyboard comes to the
                    // Advanced row first.
                    plain_setting(
                        ui,
                        &t!("settings-strictness"),
                        &t!("settings-strictness-hint"),
                        "",
                        |_| {},
                    );
                    advanced(ui, "test", |ui| {
                        plain_setting(ui, &t!("settings-model"), &hint, "", |_| {});
                    });
                    inside = ui.min_rect();
                });
            });
        });
        let advanced = t!("settings-advanced");
        let update = output
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("a tree");
        let (bounds, expanded) = update
            .nodes
            .iter()
            .map(|(_, node)| node)
            .find(|node| {
                node.role() == egui::accesskit::Role::Button
                    && node.label() == Some(advanced.as_str())
            })
            .map(|node| (node.bounds().expect("a place"), node.is_expanded()))
            .expect("the Advanced row");
        let button = Rect::from_min_max(
            Pos2::new(bounds.x0 as f32, bounds.y0 as f32),
            Pos2::new(bounds.x1 as f32, bounds.y1 as f32),
        );
        let mut lines = Vec::new();
        let mut arrows = Vec::new();
        // Model's name and gray line are the only text under the row.
        let mut model = false;
        let color = line_color(false);
        for clipped in &output.shapes {
            match &clipped.shape {
                egui::Shape::LineSegment { points, stroke } if stroke.color == color => {
                    lines.push(points[0].y);
                }
                egui::Shape::Mesh(mesh)
                    if (mesh.calc_bounds().width() - FOLD_ARROW).abs() < 0.01 =>
                {
                    arrows.push(mesh.clone());
                }
                egui::Shape::Text(text) => {
                    model |= text.pos.y > button.bottom();
                }
                _ => {}
            }
        }
        lines.sort_by(f32::total_cmp);
        assert_eq!(arrows.len(), 1, "one arrow");
        let arrow = arrows[0].calc_bounds();
        let arrow_top_left = arrows[0]
            .vertices
            .iter()
            .find(|vertex| (vertex.pos - arrow.left_top()).length() < 0.01)
            .expect("a corner")
            .uv;
        AdvancedFrame {
            inside,
            button,
            expanded,
            lines,
            arrow,
            arrow_top_left,
            model,
        }
    }

    /// The Advanced row: closed at first, the card paints no Model row and
    /// ends with it, and its arrow at the row's far end points to the
    /// reading end; a click opens it, its arrow points down, and the Model
    /// row follows under a line; Space while it has the keyboard focus
    /// closes it again.
    fn check_advanced_row() {
        let ctx = window_with_icons();
        // The arrow's texture loads in the first frames.
        for _ in 0..3 {
            advanced_frame(&ctx, Vec::new());
        }
        let closed = advanced_frame(&ctx, Vec::new());
        assert_eq!(closed.expanded, Some(false));
        assert!(!closed.model, "no Model row while closed");
        assert_eq!(closed.lines.len(), 1, "{:?}", closed.lines);
        // The row ends the card: its room under its button, and no line.
        let room = closed.inside.bottom() - closed.button.bottom();
        assert!(
            (room - (ROW_VERTICAL_PADDING - space::SMALL)).abs() <= 0.5,
            "{room}"
        );
        // At the far end of the row, a step inside its button's edge.
        let end = far_edge(closed.arrow) - far_edge(closed.button);
        let inward = if i18n::rtl() {
            space::SMALL
        } else {
            -space::SMALL
        };
        assert!(
            (end - inward).abs() <= 0.5,
            "{:?} in {:?}",
            closed.arrow,
            closed.button
        );
        // A quarter turn of the downward arrow: to the right, or left in
        // Arabic.
        let toward_end = if i18n::rtl() {
            Pos2::new(0.0, 1.0)
        } else {
            Pos2::new(1.0, 0.0)
        };
        assert_eq!(closed.arrow_top_left, toward_end);

        let at = closed.button.center();
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        advanced_frame(&ctx, vec![egui::Event::PointerMoved(at), press(true)]);
        advanced_frame(&ctx, vec![press(false)]);
        let open = advanced_frame(&ctx, Vec::new());
        assert_eq!(open.expanded, Some(true));
        assert!(open.model, "the Model row while open");
        assert_eq!(open.lines.len(), 2, "{:?}", open.lines);
        let gap = open.lines[1] - open.button.bottom();
        assert!(
            (gap - (ROW_VERTICAL_PADDING - space::SMALL)).abs() <= 0.5,
            "the Model row's line {gap} under the Advanced row"
        );
        assert_eq!(open.arrow_top_left, Pos2::ZERO, "pointing down");

        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        // The pointer leaves, then Tab and Space.
        advanced_frame(&ctx, vec![egui::Event::PointerGone]);
        advanced_frame(&ctx, vec![key(egui::Key::Tab)]);
        advanced_frame(&ctx, vec![key(egui::Key::Space)]);
        let again = advanced_frame(&ctx, Vec::new());
        assert_eq!(again.expanded, Some(false));
        assert!(!again.model, "closed again");
        advanced_frame(&ctx, vec![key(egui::Key::Enter)]);
        let reopened = advanced_frame(&ctx, Vec::new());
        assert_eq!(reopened.expanded, Some(true), "Enter opens it");
    }

    arabic_test_pair!(
        the_advanced_row_opens_and_closes,
        the_advanced_row_opens_and_closes_right_to_left,
        the_advanced_row_opens_and_closes_in_arabic,
        check_advanced_row
    );

    /// How far `b` starts after `a` ends, in reading order.
    fn gap_after(a: Rect, b: Rect) -> f32 {
        if i18n::rtl() {
            a.left() - b.right()
        } else {
            b.left() - a.right()
        }
    }

    /// What a frame of a card with the checkbox of headings shows: the
    /// room in its row, its box with the box's fill and outline, its
    /// check's place and color while checked, its words, its gray marks,
    /// and what screen readers hear: its name, whether it is checked, and
    /// whether it has the keyboard focus.
    struct CheckboxFrame {
        room: Rect,
        square: Rect,
        fill: Color32,
        edge: Stroke,
        check: Option<(Rect, Color32)>,
        words: Rect,
        marks: Rect,
        name: Option<String>,
        toggled: Option<egui::accesskit::Toggled>,
        focused: bool,
    }

    fn checkbox_frame(
        ctx: &egui::Context,
        checked: &mut bool,
        events: Vec<egui::Event>,
    ) -> CheckboxFrame {
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut room = Rect::NOTHING;
        let label = t!("settings-mark-headings");
        let output = frame(ctx, input, |ui| {
            card(ui, |ui| {
                card_row(ui, false, |ui| {
                    room = ui.max_rect();
                    row(ui, |ui| {
                        checkbox(ui, checked, &label, "#");
                    });
                });
            });
        });
        let update = output
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("a tree");
        let (id, node) = update
            .nodes
            .iter()
            .find(|(_, node)| node.role() == egui::accesskit::Role::CheckBox)
            .expect("a checkbox");
        let (name, toggled) = (node.label().map(str::to_string), node.toggled());
        let focused = update.focus == *id;
        let mut left: Vec<egui::Shape> = output.shapes.into_iter().map(|c| c.shape).collect();
        let (mut square, mut check, mut words, mut marks) = (None, None, None, None);
        while let Some(shape) = left.pop() {
            match shape {
                egui::Shape::Vec(inside) => left.extend(inside),
                egui::Shape::Rect(rect)
                    if rect.corner_radius == CornerRadius::same(radius::SMALL) =>
                {
                    square = Some(rect);
                }
                egui::Shape::Mesh(mesh) => {
                    let color = mesh.vertices.first().map(|vertex| vertex.color);
                    check = Some((mesh.calc_bounds(), color.unwrap_or_default()));
                }
                egui::Shape::Text(text) => {
                    let at = text.galley.rect.translate(text.pos.to_vec2());
                    let family = &text.galley.job.sections[0].format.font_id.family;
                    if *family == egui::FontFamily::Monospace {
                        marks = Some(at);
                    } else {
                        words = Some(at);
                    }
                }
                _ => {}
            }
        }
        let square = square.expect("a box");
        CheckboxFrame {
            room,
            square: square.rect,
            fill: square.fill,
            edge: square.stroke,
            check,
            words: words.expect("its words"),
            marks: marks.expect("its marks"),
            name,
            toggled,
            focused,
        }
    }

    /// A checkbox: its 16-point box at its row's reading start, centred on
    /// its words, which follow the box a small gap after it, and its gray
    /// marks a medium gap after them. Checked, the box is the accent with a
    /// white check in its middle; unchecked, the card's white with a
    /// switch's outline. Screen readers hear a checkbox named by its words
    /// that says whether it is checked. A click on its words unchecks it,
    /// and with the keyboard, Tab reaches it, then Space and Enter check
    /// and uncheck it.
    fn check_checkbox() {
        let ctx = window_with_icons();
        let mut checked = true;
        // The check's texture loads in the first frames.
        for _ in 0..3 {
            checkbox_frame(&ctx, &mut checked, Vec::new());
        }
        let on = checkbox_frame(&ctx, &mut checked, Vec::new());
        assert_eq!(on.square.size(), Vec2::splat(CHECKBOX_SIZE));
        let off_start = start_edge(on.square) - start_edge(on.room);
        assert!(off_start.abs() <= 0.5, "{:?} in {:?}", on.square, on.room);
        for (part, gap, want) in [
            ("words", gap_after(on.square, on.words), space::SMALL),
            ("marks", gap_after(on.words, on.marks), space::MEDIUM),
        ] {
            assert!((gap - want).abs() <= 0.5, "{part}: {gap}");
        }
        for part in [on.words, on.marks] {
            let off = part.center().y - on.square.center().y;
            assert!(off.abs() <= 0.5, "{part:?} beside {:?}", on.square);
        }
        assert_eq!((on.fill, on.edge.width), (accent(), 0.0));
        let (check, color) = on.check.expect("a check");
        assert_eq!(color, Color32::WHITE);
        assert!((check.size() - Vec2::splat(CHECK_SIZE)).length() < 0.01);
        assert!((check.center() - on.square.center()).length() < 0.01);
        assert_eq!(on.name, Some(t!("settings-mark-headings")));
        assert_eq!(on.toggled, Some(egui::accesskit::Toggled::True));

        let at = on.words.center();
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        checkbox_frame(
            &ctx,
            &mut checked,
            vec![egui::Event::PointerMoved(at), press(true)],
        );
        checkbox_frame(&ctx, &mut checked, vec![press(false)]);
        assert!(!checked, "a click on its words");
        let off = checkbox_frame(&ctx, &mut checked, vec![egui::Event::PointerGone]);
        assert_eq!(off.toggled, Some(egui::accesskit::Toggled::False));
        assert!(off.check.is_none(), "no check");
        let card = ctx.style_of(egui::Theme::Light).visuals.clone();
        assert_eq!(off.fill, card.extreme_bg_color);
        assert_eq!(off.edge, Stroke::new(1.0, switch_edge(&card)));
        assert_eq!(off.square, on.square, "the box stays");

        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let ctx = window();
        let reached = checkbox_frame(&ctx, &mut checked, vec![key(egui::Key::Tab)]);
        assert!(reached.focused, "Tab reaches it");
        checkbox_frame(&ctx, &mut checked, vec![key(egui::Key::Space)]);
        assert!(checked, "Space checks it");
        checkbox_frame(&ctx, &mut checked, vec![key(egui::Key::Enter)]);
        assert!(!checked, "Enter unchecks it");
    }

    arabic_test_pair!(
        a_checkbox_reads_from_its_box_and_answers_the_keyboard,
        a_checkbox_reads_from_its_box_and_answers_the_keyboard_right_to_left,
        a_checkbox_reads_from_its_box_and_answers_the_keyboard_in_arabic,
        check_checkbox
    );

    /// A server's long error stays in the width it has, wrapped onto more
    /// lines, with a button a screen reader names that copies it.
    #[test]
    fn an_error_wraps_in_its_width_and_can_be_copied() {
        let error = "The server doesn't know this address or model: \u{201c}No endpoints \
                     found matching your data policy (Free model training). Configure: \
                     https://openrouter.ai/settings/privacy\u{201d}";
        let ctx = window();
        let width = 420.0;
        let mut note = Rect::NOTHING;
        let output = frame(&ctx, egui::RawInput::default(), |ui| {
            let room = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(width, 400.0));
            let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(room));
            error_note(&mut inside, error);
            note = inside.min_rect();
        });
        let texts: Vec<Rect> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text.visual_bounding_rect()),
                _ => None,
            })
            .collect();
        assert!(!texts.is_empty());
        for text in &texts {
            assert!(text.right() <= 20.0 + width + 0.5, "{text:?} past {width}");
        }
        let lines = texts.iter().map(|t| t.height()).sum::<f32>() / size::SMALL;
        assert!(lines > 2.0, "one line: {texts:?}");
        assert!(note.width() <= width + 0.5, "{note:?}");
        let (_, spoken) = spoken(output);
        assert!(
            spoken
                .iter()
                .any(|(name, _)| *name == t!("settings-copy-error")),
            "{spoken:?}"
        );
    }

    /// "Dark panels" shows only while the theme in effect is dark.
    #[test]
    fn dark_panels_show_only_in_the_dark_theme() {
        for (theme, shows) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
            let ctx = window();
            ctx.set_theme(theme);
            let mut d = Config::default();
            let draw = |ui: &mut Ui| super::super::appearance::appearance_page(ui, &mut d);
            // The theme takes effect from the next frame.
            frame(&ctx, egui::RawInput::default(), draw);
            let output = frame(&ctx, egui::RawInput::default(), |ui| {
                super::super::appearance::appearance_page(ui, &mut d)
            });
            let name = t!("settings-dark-panels");
            let found = output.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == name)
            });
            assert_eq!(found, shows, "{theme:?}");
        }
    }
}
