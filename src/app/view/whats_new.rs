//! What is new in the running version: the notes from the change log built
//! into the app, opened by the message after an update (D47).

use super::*;
use crate::update;

/// How wide the sheet's content is at most, for lines of about 70 letters.
const SHEET_WIDTH: f32 = 520.0;

/// The room inside the sheet's edge, the same on every side.
const SHEET_MARGIN: f32 = space::HUGE;

/// The room the sheet keeps from the window's edges.
pub(super) const WINDOW_ROOM: f32 = 48.0;

/// How tall the list of notes is at most.
const LIST_HEIGHT: f32 = 480.0;

/// How tall the title's row and the Close button's row are.
const BAR_HEIGHT: f32 = 36.0;

/// How wide the place of a note's dot is.
const DOT_PLACE: f32 = 12.0;

impl App {
    /// Draws the notes while they are open over the full window.
    pub(super) fn whats_new(&mut self, ctx: &egui::Context) {
        if !self.whats_new_open {
            return;
        }
        let response = notes_sheet(ctx, &update::notes(update::VERSION));
        let (_, clicked) = response.inner;
        if clicked || response.should_close() {
            self.whats_new_open = false;
        }
    }
}

/// The sheet of `notes`.
fn notes_sheet(ctx: &egui::Context, notes: &[String]) -> egui::ModalResponse<(Rect, bool)> {
    let title = t!("whats-new-title", version = update::VERSION);
    sheet(ctx, "whats-new", &title, &t!("whats-new-close"), |ui| {
        // The notes are in English: they read left to right in either
        // language.
        ui.with_layout(Layout::top_down(Align::Min), |ui| {
            for note in notes {
                note_row(ui, note);
            }
        });
    })
}

/// A sheet over the window: the `title` with the close button, `content`
/// in a list that scrolls, and a `close` button, with the same room inside
/// the edge on every side. Its content holds where the title, list and
/// Close button are together, and whether a close button was clicked.
pub(super) fn sheet(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    close: &str,
    content: impl FnOnce(&mut Ui),
) -> egui::ModalResponse<(Rect, bool)> {
    sheet_with(
        ctx,
        id,
        title,
        (close, "Escape"),
        SheetShape::default(),
        false,
        |_| {},
        content,
    )
}

/// How big a sheet gets, and whether it has a Close button under its list
/// beside the cross.
pub(super) struct SheetShape {
    /// The room it keeps from the window's edges.
    pub(super) window_room: f32,
    /// How wide its content and how tall its list are at most.
    pub(super) width: f32,
    pub(super) list_height: f32,
    pub(super) has_close_button: bool,
}

impl Default for SheetShape {
    fn default() -> Self {
        Self {
            window_room: WINDOW_ROOM,
            width: SHEET_WIDTH,
            list_height: LIST_HEIGHT,
            has_close_button: true,
        }
    }
}

fn sheet_frame(ctx: &egui::Context) -> egui::Frame {
    egui::Frame::popup(&ctx.global_style()).inner_margin(egui::Margin::same(SHEET_MARGIN as i8))
}

/// The room around a sheet's content on each side: `window_room`, the
/// sheet's edge and its margin.
fn sheet_side(ctx: &egui::Context, window_room: f32) -> f32 {
    window_room + sheet_frame(ctx).stroke.width + SHEET_MARGIN
}

/// How wide a sheet's content can be in this window, `window_room` from
/// its edges.
pub(super) fn room_for_content(ctx: &egui::Context, window_room: f32) -> f32 {
    ctx.content_rect().width() - 2.0 * sheet_side(ctx, window_room)
}

/// The room a sheet's list keeps for the scroll bar's handle.
pub(super) fn handle_room(ctx: &egui::Context) -> f32 {
    ctx.global_style().spacing.scroll.floating_width + space::SMALL
}

/// `sheet`, its close buttons named `close` with the key that closes it
/// too, in `shape`; `content_from_right` when the content reads from the
/// right, as Arabic does. `bar` adds to the title's row, from the cross
/// back.
#[allow(clippy::too_many_arguments)]
pub(super) fn sheet_with(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    (close, close_key): (&str, &str),
    shape: SheetShape,
    content_from_right: bool,
    bar: impl FnOnce(&mut Ui),
    content: impl FnOnce(&mut Ui),
) -> egui::ModalResponse<(Rect, bool)> {
    let side = sheet_side(ctx, shape.window_room);
    let width = room_for_content(ctx, shape.window_room).clamp(200.0, shape.width);
    // The list takes what is left after those, the bars and the gaps
    // beside them.
    let bars = if shape.has_close_button { 2.0 } else { 1.0 };
    let around = 2.0 * side + bars * (BAR_HEIGHT + space::MEDIUM);
    let room = ctx.content_rect().height();
    let list_height = (room - around).clamp(120.0, shape.list_height);
    egui::Modal::new(egui::Id::unique(id))
        .frame(sheet_frame(ctx))
        .show(ctx, |ui| {
            let mut closed = false;
            ui.set_width(width);
            // The gaps between the bars and the list are set here; the notes
            // keep the usual gap between them.
            let note_gap = ui.spacing().item_spacing.y;
            ui.spacing_mut().item_spacing.y = 0.0;
            row_of(ui, BAR_HEIGHT, |ui| {
                ui.label(title_txt(title, size::LARGE, None));
                far(ui, |ui| {
                    let tip = hint(close, close_key);
                    let size = Vec2::splat(CLOSE_BUTTON);
                    closed |= icon_button_ex(ui, Icon::Close, &tip, size, CLOSE_CROSS, None, None)
                        .clicked();
                    bar(ui);
                });
            });
            ui.add_space(space::MEDIUM);
            // The scroll bar's handle floats on the right in every language,
            // with a clear gap before it: the handle's width at rest and
            // `space::SMALL`. Content that reads from the right moves right
            // by that room, so its reading start lines up with the title's
            // and the handle floats in the sheet's margin.
            let handle_room = handle_room(ui.ctx());
            let place = ui.available_rect_before_wrap();
            let shift = if content_from_right { handle_room } else { 0.0 };
            let mut list = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(place.translate(Vec2::new(shift, 0.0)))
                    .layout(*ui.layout()),
            );
            // As tall as set from the start: the sheet first opens with its
            // top at the middle of the window, where little room is left.
            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .max_height(list_height)
                .min_scrolled_height(list_height)
                .show(&mut list, |ui| {
                    ui.spacing_mut().item_spacing.y = note_gap;
                    // The content keeps clear of the scroll bar's handle.
                    ui.set_max_width(ui.available_width() - handle_room);
                    content(ui);
                });
            // The sheet keeps its width: the list takes its place unmoved.
            let used = list.min_rect().translate(Vec2::new(-shift, 0.0));
            ui.advance_cursor_after_rect(used);
            if shape.has_close_button {
                ui.add_space(space::MEDIUM);
                row_of(ui, BAR_HEIGHT, |ui| {
                    far(ui, |ui| {
                        closed |= primary_button(ui, close).clicked();
                    });
                });
            }
            (ui.min_rect(), closed)
        })
}

/// One note: a dot, then the note on as many lines as it needs.
fn note_row(ui: &mut Ui, note: &str) {
    let color = ui.visuals().text_color();
    // The dot's place and the gap after it, so the row keeps to its width.
    let text_w = (ui.available_width() - DOT_PLACE - ui.spacing().item_spacing.x).max(0.0);
    ui.horizontal_top(|ui| {
        let line_h = size::BODY * 1.45;
        let (dot, _) = ui.allocate_exact_size(Vec2::new(DOT_PLACE, line_h), Sense::hover());
        let center = Pos2::new(dot.center().x, dot.top() + line_h / 2.0);
        ui.painter().circle_filled(center, 2.5, color);
        ui.vertical(|ui| {
            ui.set_width(text_w);
            let text = RichText::new(note)
                .size(size::BODY)
                .line_height(Some(line_h))
                .color(color);
            ui.add(egui::Label::new(text).wrap());
        });
    });
    ui.add_space(space::SMALL);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sheet in a window `size` big, with the app's fonts and look,
    /// once it has settled.
    fn shown(size: Vec2) -> egui::ModalResponse<(Rect, bool)> {
        let ctx = crate::test_ui::window();
        let notes = update::notes(update::VERSION);
        assert!(!notes.is_empty(), "no notes for {}", update::VERSION);
        let mut last = None;
        // The sheet takes its place from its size in the frame before.
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            };
            crate::test_ui::frame(&ctx, input, |ui| last = Some(notes_sheet(ui.ctx(), &notes)));
        }
        last.expect("a frame ran")
    }

    #[test]
    fn the_sheet_has_the_same_room_on_every_side() {
        // A maximized window at 125%, the docs' window, and a small one.
        for size in [
            Vec2::new(1536.0, 794.0),
            Vec2::new(1280.0, 800.0),
            Vec2::new(640.0, 480.0),
        ] {
            let response = shown(size);
            let (outer, (inner, _)) = (response.response.rect, response.inner);
            let start = inner.min - outer.min;
            let end = outer.max - inner.max;
            let at = format!("{size:?}: {inner:?} in {outer:?}");
            assert!((start.x - end.x).abs() < 0.5, "sides differ, {at}");
            assert!((start.y - end.y).abs() < 0.5, "top and bottom differ, {at}");
            assert!((start.x - start.y).abs() < 0.5, "side and top differ, {at}");
            assert!(inner.width() <= SHEET_WIDTH + 0.5, "too wide, {at}");
            assert!(outer.top() >= WINDOW_ROOM - 0.5, "near the top, {at}");
            assert!(
                outer.bottom() <= size.y - WINDOW_ROOM + 0.5,
                "near the bottom, {at}"
            );
        }
    }
}
