//! The quick popup: a small window where the user writes, else at the mouse
//! pointer, with the search field and the list. It is a window of its own, made each time it opens and
//! closed with it; the full window stays where it is.

use super::*;

/// The popup's size, in points (list + live preview pane).
pub(in crate::app) const POPUP_SIZE: Vec2 = Vec2::new(760.0, 544.0);

/// The least height the popup shrinks to beside the line being written on:
/// three rows still show whole.
const LEAST_POPUP_HEIGHT: f32 = 314.0;

/// Width of the reading-end live preview pane inside the quick popup.
pub(super) const POPUP_PREVIEW_WIDTH: f32 = 320.0;

/// The room for the preview's scroll bar in the pane's margin, beside the
/// content: as wide as the bar under the pointer. The 2 points the margin
/// has left keep the bar off the popup's edge.
const PREVIEW_BAR_ROOM: f32 = 10.0;

/// A button in the popup's bar: how big it is, and its icon.
const BAR_BUTTON: f32 = 30.0;
const BAR_ICON: f32 = 15.0;

/// Where everything in the popup starts and ends, from its sides: its
/// bar, its search field, its list, its key hints and its error.
const POPUP_EDGE: i8 = space::MEDIUM as i8;

/// Between two kinds in the popup's bar.
const KINDS_GAP: f32 = 2.0;

/// The keys that go through the kinds, as their tips name them.
const KIND_KEYS: &str = "← →";

/// Splits the popup preview's `remaining` area into the scrollable content
/// area, an optional transform strip (`Trim spaces`, `Strip Markdown`)
/// directly above the divider, and the fixed-position bottom action bar.
fn popup_preview_rects(remaining: Rect, transform_h: f32) -> (Rect, Option<Rect>, Rect) {
    let actions_h = space::SMALL + details::BUTTON_HEIGHT;
    let actions_top = (remaining.bottom() - actions_h).max(remaining.top());
    let above_bottom = (actions_top - space::SMALL).max(remaining.top());
    let actions_rect = Rect::from_min_max(Pos2::new(remaining.left(), actions_top), remaining.max);
    if transform_h > 0.0 {
        let transform_top = (above_bottom - transform_h).max(remaining.top());
        let content_bottom = (transform_top - space::SMALL).max(remaining.top());
        let content_rect =
            Rect::from_min_max(remaining.min, Pos2::new(remaining.right(), content_bottom));
        let transform_rect = Rect::from_min_max(
            Pos2::new(remaining.left(), transform_top),
            Pos2::new(remaining.right(), above_bottom),
        );
        (content_rect, Some(transform_rect), actions_rect)
    } else {
        let content_rect =
            Rect::from_min_max(remaining.min, Pos2::new(remaining.right(), above_bottom));
        (content_rect, None, actions_rect)
    }
}

/// The kind after `chosen` in `kinds`, or before it; the row goes around.
fn kind_beside(kinds: &[Filter], chosen: Filter, forward: bool) -> Filter {
    let count = kinds.len();
    let at = kinds.iter().position(|&kind| kind == chosen).unwrap_or(0);
    let step = if forward { 1 } else { count.saturating_sub(1) };
    kinds
        .get((at + step) % count.max(1))
        .copied()
        .unwrap_or(chosen)
}

fn popup_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("popup")
}

/// Whether the popup's window exists (it may be hidden).
fn popup_made(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.raw.viewports.contains_key(&popup_id()))
}

fn popup_builder(height: f32) -> egui::ViewportBuilder {
    egui::ViewportBuilder::default()
        .with_title(t!("popup-title"))
        .with_decorations(false)
        .with_resizable(false)
        .with_taskbar(false)
        .with_window_level(egui::WindowLevel::AlwaysOnTop)
        .with_inner_size(Vec2::new(POPUP_SIZE.x, height))
}

impl App {
    /// The main window makes the popup's window while drawing, and draws
    /// nothing while minimised: one drawn frame is asked for so the popup
    /// can open. Runs from `logic`, which runs in every frame, before
    /// `window_logic`: a full window opened as the popup closes gets its
    /// own search back before it starts at the top.
    pub(super) fn popup_logic(&mut self, ctx: &egui::Context) {
        let open = self.win.is_popup_open();
        // Each time it opens, the popup starts from the newest copies, with
        // no search and no filter, while the full window's own search,
        // filters and selection wait aside.
        if open && self.main_list.is_none() {
            self.keep_typed_name();
            self.main_edit = self.editing_clip.take();
            self.main_list = Some(self.swap_list_state(ListState::fresh()));
            // Both windows draw the same QR code: the full window's would
            // cover the popup.
            self.qr_modal = None;
        }
        if open
            && (!popup_made(ctx)
                || self.win.popup_placing.load(Ordering::SeqCst)
                || self.popup.hidden_last_frame)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint();
        }
        if !open {
            if self.popup.was_open {
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
                ctx.request_repaint();
            }
            // Closed: the full window gets its own back, unless it goes on
            // with the popup's (`WindowCtl::continue_in_full`).
            let continued = self.win.continued.swap(false, Ordering::SeqCst);
            if let Some(main) = self.main_list.take() {
                self.keep_typed_name();
                // An edit left open goes with the popup, and the one the full
                // window had is there again: it needs its own list too.
                self.editing_clip = self.main_edit.take();
                self.edit_focus = self.editing_clip.is_some();
                if continued && self.editing_clip.is_none() {
                    // The full window's own Sort by applies again.
                    self.dirty = true;
                } else {
                    self.swap_list_state(main);
                    // Deletes in the popup may have taken a tag or a program
                    // off every item.
                    self.drop_stale_tag_filter();
                    self.drop_stale_program_filter();
                }
                self.scroll_to_selected = true;
                // A QR code opened in the popup goes with it. Only here, as
                // the popup closes: this function runs in every frame, and
                // one opened in the full window has to stay.
                self.qr_modal = None;
            }
            // A question the popup asked goes with it, answered no.
            super::messages::close_question(&mut self.messages.list, true);
        }
    }

    /// Draws the popup's window while it is open, and keeps the viewport warm
    /// and hidden after first creation so subsequent opens feel instant.
    pub(super) fn popup_window(&mut self, ctx: &egui::Context) {
        if !self.win.is_popup_open() {
            if self.popup.was_open {
                self.popup.was_open = false;
                self.popup.hidden_last_frame = true;
                ctx.send_viewport_cmd_to(popup_id(), egui::ViewportCommand::Visible(false));
            }
            if self.popup.warm && popup_made(ctx) && !self.quitting {
                ctx.show_viewport_deferred(
                    popup_id(),
                    popup_builder(self.popup.height).with_visible(false),
                    |_, _| {},
                );
            }
            return;
        }
        if !popup_made(ctx) {
            // eframe makes the window of a "deferred" viewport itself,
            // after the frame. An "immediate" one is made during the frame,
            // which needs a context eframe lacks while the main window is
            // hidden or minimised, and egui then panics. So the window is
            // made empty and hidden first, and drawn immediately after.
            let hidden = popup_builder(self.popup.height).with_visible(false);
            ctx.show_viewport_deferred(popup_id(), hidden, |_, _| {});
            ctx.request_repaint();
            return;
        }
        self.popup.warm = true;
        self.popup.was_open = true;
        let placing = self.win.popup_placing.swap(false, Ordering::SeqCst);
        if placing {
            let place = popup_place(ctx);
            self.popup.at = place.map(|place| place.min);
            self.popup.height = place.map_or(POPUP_SIZE.y, |place| place.height());
            if let Some(at) = self.popup.at {
                ctx.send_viewport_cmd_to(popup_id(), egui::ViewportCommand::OuterPosition(at));
            }
            ctx.request_repaint();
        }
        // Shown from its second frame, once there is something drawn in it.
        let mut builder = popup_builder(self.popup.height).with_visible(!placing);
        if let Some(at) = self.popup.at {
            builder = builder.with_position(at);
        }
        let showing = self.popup.hidden_last_frame && !placing;
        self.popup.hidden_last_frame = placing;
        // Before it is first drawn: the title bar has to be off by then.
        #[cfg(windows)]
        if self
            .popup
            .window_handle
            .is_none_or(|h| !note::is_window_alive(h))
        {
            self.popup.window_handle = note::find_own_window(&t!("popup-title"));
        }
        ctx.show_viewport_immediate(popup_id(), builder, |ui, _| self.popup_ui(ui));
        // Sent from the main window's frame: eframe drops what the popup's
        // own frame sends while the main window is hidden or minimised.
        if showing {
            ctx.send_viewport_cmd_to(popup_id(), egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd_to(popup_id(), egui::ViewportCommand::Focus);
        }
        if std::mem::take(&mut self.popup.moving) {
            ctx.send_viewport_cmd_to(popup_id(), egui::ViewportCommand::StartDrag);
        }
    }

    /// The bar at the top: Settings, open full window, the paste-target badge
    /// pill when pasting into another program, a drag handle on empty space,
    /// and Close at the end.
    fn popup_bar(&mut self, ui: &mut Ui) {
        let bar = Rect::from_min_size(
            ui.available_rect_before_wrap().min,
            Vec2::new(ui.available_width(), 32.0),
        );
        // Made before the buttons, so they stay on top of it.
        let drag = ui
            // Not in the Tab order: the keyboard has nothing to do there.
            .interact(bar, ui.scope_id().with("move"), Sense::DRAG)
            .on_hover_cursor(egui::CursorIcon::Grab);
        if drag.drag_started() {
            self.popup.moving = true;
        }
        let prev = self.win.previous.load(Ordering::SeqCst);
        let has_target = paste::exists(prev);
        if !has_target {
            let handle = Rect::from_center_size(bar.center(), Vec2::new(36.0, 4.0));
            let weak = ui.visuals().weak_text_color();
            ui.painter()
                .rect_filled(handle, CornerRadius::same(radius::ROUND), weak);
        }
        let kinds = self.popup_kinds();
        row(ui, |ui| {
            let button = |ui: &mut Ui, icon: Icon, tip: &str| {
                let side = Vec2::splat(BAR_BUTTON);
                icon_button_ex(ui, icon, tip, side, BAR_ICON, None, None).clicked()
            };
            if button(ui, Icon::Settings, &t!("top-settings")) {
                self.open_settings(SettingsPage::General);
            }
            let tip = hint(&t!("popup-open-window"), &self.cfg.window_hotkey);
            if button(ui, Icon::Open, &tip) {
                self.win.continue_in_full();
            }
            // The kinds and Close at the far end, added in reading order, as
            // Tab goes through them.
            let gap = ui.spacing().item_spacing.x;
            let kinds_width = kinds.len() as f32 * (BAR_BUTTON + KINDS_GAP);
            let far_width = kinds_width + space::MEDIUM + BAR_BUTTON;
            if has_target {
                ui.add_space(space::TINY);
                let room = ui.available_width() - gap - far_width;
                self.paint_target_badge(ui, prev, room);
            }
            ui.add_space((ui.available_width() - far_width).max(0.0));
            ui.spacing_mut().item_spacing.x = 0.0;
            self.kind_buttons(ui, &kinds);
            ui.add_space(space::MEDIUM);
            if button(ui, Icon::Close, &hint(&t!("popup-close"), "Escape")) {
                self.win.hide();
            }
        });
    }

    /// The kinds the popup's bar offers, as the full window's chips do: All,
    /// the kinds the history has, and the one chosen.
    fn popup_kinds(&self) -> Vec<Filter> {
        let chosen = self.list.filter;
        Filter::ALL
            .into_iter()
            .filter(|&kind| {
                let any = || self.library.items().iter().any(|it| kind.accepts(it));
                kind == Filter::All || kind == chosen || any()
            })
            .collect()
    }

    /// A button for each of `kinds`, its symbol in the kind's color and the
    /// chosen one tinted too; a click lists that kind alone.
    fn kind_buttons(&mut self, ui: &mut Ui, kinds: &[Filter]) {
        let dark = ui.visuals().dark_mode;
        for &kind in kinds {
            let is_chosen = kind == self.list.filter;
            let color = filter_color(kind);
            let fill = is_chosen.then(|| chip_fill(color, dark));
            let shade = if is_chosen {
                Some(text_shade(color, dark))
            } else {
                resting_filter_color(kind, dark)
            };
            let side = Vec2::splat(BAR_BUTTON);
            let icon = filter_icon(kind, is_chosen);
            // The arrows go through the kinds until something is typed.
            let tip = if self.list.query.is_empty() {
                hint(&kind.label(), &bidi::left_to_right(KIND_KEYS))
            } else {
                kind.label()
            };
            let button = icon_button_ex(ui, icon, &tip, side, BAR_ICON, fill, shade);
            ui.ctx().accesskit_node_builder(button.id, |node| {
                node.set_toggled(egui::accesskit::Toggled::from(is_chosen));
            });
            if button.clicked() {
                self.show_kind(kind);
            }
            ui.add_space(KINDS_GAP);
        }
    }

    /// Lists one kind alone in the popup, or all, from its newest item.
    fn show_kind(&mut self, kind: Filter) {
        if kind != self.list.filter {
            self.list.filter = kind;
            self.list.selected = None;
            self.dirty = true;
        }
    }

    /// The next kind in the popup's bar, or the one before; past the last
    /// comes the first again.
    pub(super) fn step_kind(&mut self, forward: bool) {
        let kinds = self.popup_kinds();
        self.show_kind(kind_beside(&kinds, self.list.filter, forward));
    }

    /// Shows the prominent `[Icon] Pasting into <App>` pill, at most `room`
    /// wide: a longer text is cut.
    pub(super) fn paint_target_badge(&mut self, ui: &mut Ui, window: paste::Window, room: f32) {
        let target = self.paste_target(window);
        let (label, app_icon) = match target {
            Some((name, icon)) => (t!("popup-pasting-into", app = bidi::isolate(&name)), icon),
            None => (t!("popup-ready-to-paste"), None),
        };
        let dark = ui.visuals().dark_mode;
        let a = accent();
        let shade = text_shade(a, dark);
        let fill = theme::target_pill_fill(a, dark);
        Frame::new()
            .fill(fill)
            .corner_radius(CornerRadius::same(radius::ROUND))
            .inner_margin(Margin::symmetric(
                pill_room::SMALL.x as i8,
                pill_room::SMALL.y as i8,
            ))
            .show(ui, |ui| {
                row(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = ICON_GAP;
                    match app_icon {
                        Some(tex) => {
                            ui.add(egui::Image::new((tex.id(), Vec2::splat(size::BODY))));
                        }
                        None => {
                            icons::glyph(ui, Icon::Clipboard, size::SMALL, shade);
                        }
                    }
                    let icon_width = size::BODY + ICON_GAP;
                    let text_room = room - 2.0 * pill_room::SMALL.x - icon_width;
                    let hover = Sense::hover();
                    cut_line(ui, &label, text_room.max(0.0), size::SMALL, shade, hover);
                });
            });
    }

    /// The quiet line at the bottom: each key, then what it does. Pasting
    /// as text, the numbers and F1 for the rest, so it stays one line; keys
    /// turned off in Settings are left out.
    fn key_hints(&self, ui: &mut Ui) {
        let can_paste = paste::exists(self.win.previous.load(Ordering::SeqCst));
        let found_nothing = self.results.is_empty() && !self.searching;
        let selected = self.list.selected.and_then(|id| self.library.get(id));
        let has_text = selected.is_some_and(|it| match it.kind {
            Kind::Text | Kind::Link => true,
            Kind::Image => image_text(it).is_some(),
            Kind::Files => false,
        });
        let is_editing = self.list.selected.is_some_and(|id| self.is_editing(id));
        let mut hints = popup_hints(&self.cfg.keys, can_paste, has_text);
        if is_editing {
            // The other keys type into the text now.
            hints = vec![
                (super::new_text::SAVE_KEYS.to_string(), t!("popup-key-save")),
                ("Esc".to_string(), t!("popup-key-cancel")),
            ];
        } else if found_nothing {
            // Nothing to paste or copy: the key that brings the list back,
            // and the key for all the others.
            hints.drain(..hints.len() - 1);
            if !self.list.query.is_empty() {
                hints.insert(0, ("Esc".to_string(), t!("popup-key-clear")));
            }
        }
        paint_key_hints(ui, &hints);
    }

    /// The live preview pane on the reading-end side of the split quick popup.
    fn popup_preview(&mut self, ui: &mut Ui) {
        let Some(it) = self
            .list
            .selected
            .and_then(|id| self.library.get(id))
            .cloned()
        else {
            ui.add_space(space::EMPTY_PAGE);
            ui.vertical_centered(|ui| {
                lbl(
                    ui,
                    &t!("details-select-an-item"),
                    size::BODY,
                    ui.visuals().weak_text_color(),
                );
            });
            return;
        };
        let dark = ui.visuals().dark_mode;
        let weak = ui.visuals().weak_text_color();
        // Header, one line: what it is and the program it came from, then
        // when at the far end. A long program name is cut.
        row(ui, |ui| {
            ui.spacing_mut().item_spacing.x = space::TINY;
            let (chip_icon, chip_text) = if is_code(&it) {
                let lang = crate::code_colors::language_label(&it.text)
                    .map(String::from)
                    .unwrap_or_else(|| t!("card-code"));
                (Icon::Code, lang)
            } else {
                (icons::kind(it.kind), it.kind.label())
            };
            icons::chip(ui, chip_icon, &chip_text, item_color(&it));
            far(ui, |ui| {
                lbl(ui, &short_when(it.created), size::SMALL, weak);
                if let Some(app) = it.app.as_deref() {
                    let program = self.programs.get_for(Some(app), it.program.as_deref());
                    let name = crate::app::programs::shown_name(app, program);
                    let room = ui.available_width();
                    ui.with_layout(row_layout(), |ui| {
                        cut_line(ui, &name, room, size::SMALL, weak, Sense::hover());
                    });
                }
            });
        });
        ui.add_space(space::SMALL);
        // Pin the bottom action bar to a fixed height so Copy and the quiet
        // buttons never jump vertically when an item shows contextual quick
        // pills. Quick pills (max 2) sit above the divider line instead.
        let remaining = ui.available_rect_before_wrap();
        let actions = self.item_actions(&it);
        // While the text is edited, only Save and Cancel: the others act on
        // the text as it was.
        let is_editing = self.is_editing(it.id);
        let transform_h = if is_editing {
            0.0
        } else {
            self.quick_pills_height(ui, &actions.quick_pills, remaining.width(), true)
        };
        let (content_rect, transform_rect, actions_rect) =
            popup_preview_rects(remaining, transform_h);
        self.popup.buttons_top = Some(transform_rect.unwrap_or(actions_rect).top());
        // The scroll bar floats in the pane's margin, as in the full window's
        // details, so it never covers the content.
        let scroll_rect = content_rect.with_max_x(content_rect.right() + PREVIEW_BAR_ROOM);
        let mut content_ui = ui.new_child(egui::UiBuilder::new().max_rect(scroll_rect));
        egui::ScrollArea::vertical()
            .id_salt("popup-preview-scroll")
            .auto_shrink([false, false])
            .max_height(content_rect.height())
            .content_margin(Margin {
                left: 0,
                right: PREVIEW_BAR_ROOM as i8,
                top: 0,
                bottom: 0,
            })
            .show(&mut content_ui, |ui| {
                self.details_content(ui, &it, true);
                if !it.tags.is_empty() {
                    ui.add_space(space::SMALL);
                    let chips = grid::tag_chips(ui, &it.tags, ui.available_width(), 0.14);
                    let row_rect = Rect::from_min_size(
                        ui.available_rect_before_wrap().min,
                        Vec2::new(ui.available_width(), 22.0),
                    );
                    let (_, _) = ui.allocate_exact_size(row_rect.size(), Sense::hover());
                    // The row starts on the side its first tag is written
                    // from.
                    let rtl = bidi::starts_rtl(&it.tags[0], i18n::rtl());
                    grid::paint_chips(
                        &ui.painter_at(row_rect),
                        chips,
                        Pos2::new(row_rect.left(), row_rect.center().y),
                        CARD_CHIP_PADDING,
                        false,
                        (rtl, row_rect),
                    );
                }
            });
        if let Some(transform_rect) = transform_rect {
            let mut transform_ui = ui.new_child(egui::UiBuilder::new().max_rect(transform_rect));
            self.quick_pills_bar(&mut transform_ui, &it, &actions.quick_pills, true);
        }
        let mut actions_ui = ui.new_child(egui::UiBuilder::new().max_rect(actions_rect));
        actions_ui.painter().hline(
            actions_rect.x_range(),
            actions_rect.top(),
            Stroke::new(1.0, line_color(dark)),
        );
        actions_ui.add_space(space::SMALL);
        if is_editing {
            let end = row_of(&mut actions_ui, details::BUTTON_HEIGHT, |ui| {
                self.edit_buttons(ui, &it)
            });
            ui.advance_cursor_after_rect(remaining);
            if let Some(end) = end {
                self.end_edit(end);
            }
            return;
        }
        // The same main button as the full window, with its key and the
        // other ways to copy, then the quiet ones; Delete last.
        let mut ways = self.ways_to_copy(&it);
        if let Some(main) = ways.first_mut().filter(|way| way.paste == Paste::Yes) {
            // The popup's bar names the program already.
            main.text = t!("item-paste");
        }
        let marks = self.cfg.markdown_marks;
        let presets = self.cfg.combine_presets.clone();
        let can_append = self.can_append_to_newest(&it);
        let keys = self.cfg.keys.clone();
        let mut copy_action = None;
        let mut toggle_pin = false;
        let mut start_edit = false;
        let mut delete = false;
        let can_edit = matches!(it.kind, Kind::Text | Kind::Link);
        row_of(&mut actions_ui, details::BUTTON_HEIGHT, |ui| {
            let gap = space::TINY;
            ui.spacing_mut().item_spacing.x = gap;
            let quiet_buttons = if can_edit { 3.0 } else { 2.0 };
            let quiet_width = quiet_buttons * (details::BUTTON_HEIGHT + gap) - gap;
            copy_action = details::main_button(
                ui,
                &it,
                &ways,
                &actions.shapes,
                &presets,
                can_append,
                &marks,
                quiet_width,
            );
            // At the far end, in reading order, as Tab goes through them.
            ui.add_space((ui.available_width() - quiet_width).max(0.0));
            let mut quiet = |icon: Icon, tip: &str, color: Option<Color32>| {
                let size = Vec2::splat(details::BUTTON_HEIGHT);
                icon_button_ex(ui, icon, tip, size, 16.0, None, color).clicked()
            };
            start_edit = can_edit && quiet(Icon::Edit, &t!("details-edit"), None);
            toggle_pin = if it.pinned {
                let shade = pin_color(accent(), dark);
                quiet(
                    Icon::PinFilled,
                    &hint(&t!("item-unpin"), &keys.pin),
                    Some(shade),
                )
            } else {
                quiet(Icon::Pin, &hint(&t!("item-pin"), &keys.pin), None)
            };
            delete = quiet(Icon::Delete, &hint(&t!("item-delete"), &keys.delete), None);
        });
        ui.advance_cursor_after_rect(remaining);
        if let Some(picked) = copy_action {
            self.put_back(ui.ctx(), &it, picked);
        }
        if toggle_pin {
            self.run(Command::Pin(it.id));
        }
        if delete {
            self.run(Command::Delete(it.id));
        }
        if start_edit {
            self.editing_clip = Some((it.id, it.text.to_string()));
            self.edit_focus = true;
        }
    }

    /// The bar, the search field, the list, and the live preview pane. The
    /// keys work as in the full window.
    fn popup_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(false));
        // Like a menu, the popup closes when the user clicks elsewhere.
        let left = self.win.popup_focused.swap(focused, Ordering::SeqCst) && !focused;
        if left || ctx.input(|i| i.viewport().close_requested()) {
            self.win.hide();
            self.left_for_another_program();
            return;
        }
        let had_settings = self.settings.draft.is_some();
        self.keyboard_focus = keyboard_moved_focus(&ctx, self.keyboard_focus);
        self.keyboard(&ctx, true);
        let fill = ui.visuals().panel_fill;
        let preview_fill = ui.visuals().extreme_bg_color;
        let dark = ui.visuals().dark_mode;
        egui::Panel::top("popup-bar")
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .inner_margin(Margin {
                        left: POPUP_EDGE,
                        right: POPUP_EDGE,
                        top: space::TINY as i8,
                        bottom: 0,
                    })
                    .fill(fill),
            )
            .show(ui, |ui| self.popup_bar(ui));
        egui::Panel::top("popup-top")
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .inner_margin(Margin {
                        left: POPUP_EDGE,
                        right: POPUP_EDGE,
                        top: space::TINY as i8,
                        bottom: space::TINY as i8,
                    })
                    .fill(fill),
            )
            .show(ui, |ui| {
                let width = ui.available_width();
                let searching = !self.list.query.trim().is_empty();
                let found = (searching && !self.results.is_empty()).then_some(self.results.len());
                self.search_field(ui, width, found);
                self.active_inline_filter_pills(ui);
            });
        egui::Panel::bottom("popup-keys")
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .inner_margin(Margin {
                        left: POPUP_EDGE,
                        right: POPUP_EDGE,
                        top: space::TINY as i8,
                        bottom: space::SMALL as i8,
                    })
                    .fill(fill),
            )
            .show(ui, |ui| self.key_hints(ui));
        if let Some((error, _)) = self.error.clone() {
            egui::Panel::bottom("popup-error")
                .show_separator_line(false)
                .frame(
                    Frame::new()
                        .inner_margin(Margin::symmetric(POPUP_EDGE, space::TINY as i8))
                        .fill(fill),
                )
                .show(ui, |ui| {
                    row(ui, |ui| {
                        let red = text_shade(RED, dark);
                        icons::glyph(ui, Icon::Warning, 13.0, red);
                        let room = ui.available_width();
                        let r = cut_line(ui, &error, room, size::SMALL, red, Sense::click());
                        if tip(r, &t!("status-dismiss-error")).clicked() {
                            self.error = None;
                        }
                    });
                });
        }
        self.popup.buttons_top = None;
        // With nothing found there is nothing to preview: the message takes
        // the whole width.
        if !self.results.is_empty() {
            let preview_panel = if i18n::rtl() {
                egui::Panel::left("popup-preview")
            } else {
                egui::Panel::right("popup-preview")
            };
            let preview_resp = preview_panel
                .exact_size(POPUP_PREVIEW_WIDTH)
                .show_separator_line(false)
                .frame(
                    Frame::new()
                        .inner_margin(Margin::same(space::MEDIUM as i8))
                        .fill(preview_fill),
                )
                .show(ui, |ui| self.popup_preview(ui));
            let sep_x = if i18n::rtl() {
                preview_resp.response.rect.right()
            } else {
                preview_resp.response.rect.left()
            };
            ui.painter().vline(
                sep_x,
                preview_resp.response.rect.y_range(),
                Stroke::new(1.0, line_color(dark)),
            );
        }
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .inner_margin(Margin {
                        left: POPUP_EDGE,
                        right: POPUP_EDGE,
                        top: space::TINY as i8,
                        bottom: space::TINY as i8,
                    })
                    .fill(fill),
            )
            .show(ui, |ui| self.list(ui, true));
        self.toasts(&ctx, true);
        self.keys_sheet(&ctx, true);
        self.qr_modal_ui(&ctx);
        // Settings opened here, by a link in the empty list, need the full window.
        if !had_settings && self.settings.draft.is_some() {
            self.win.show_full();
        }
        // Without a title bar, a thin edge sets the popup apart from what is
        // behind it: the edge menus have.
        let edge = ui.visuals().window_stroke.color;
        let corner = if cfg!(windows) {
            CornerRadius::same(radius::LARGE)
        } else {
            CornerRadius::ZERO
        };
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("popup-edge"),
        ))
        .rect_stroke(
            ctx.content_rect(),
            corner,
            Stroke::new(1.0, edge),
            egui::StrokeKind::Inside,
        );
        if self.keyboard_focus {
            focus_outline(&ctx);
        }
        bidi::read_in_reading_order(&ctx);
    }
}

/// Where pairs `widths` wide go in lines `room` wide: each pair's line and
/// where it starts in it. The pairs of a line spread across it with equal
/// gaps; a lone pair is centred. In a narrow line the gaps shrink first,
/// down to `least`, before a pair starts the next line.
fn spread(widths: &[f32], room: f32, least: f32) -> Vec<(usize, f32)> {
    let mut lines: Vec<Vec<f32>> = Vec::new();
    for &width in widths {
        match lines.last_mut() {
            Some(line) if line.iter().map(|w| w + least).sum::<f32>() + width <= room => {
                line.push(width);
            }
            _ => lines.push(vec![width]),
        }
    }
    let mut places = Vec::new();
    for (row, line) in lines.iter().enumerate() {
        let total: f32 = line.iter().sum();
        let (mut x, gap) = match line.len() {
            1 => ((room - total) / 2.0, 0.0),
            n => (0.0, (room - total) / (n - 1) as f32),
        };
        for width in line {
            places.push((row, x));
            x += width + gap;
        }
    }
    places
}

/// Pairs of keys and what they do, spread across a line with equal gaps.
/// A pair that doesn't fit on a line, even with the gaps at their least,
/// starts the next one.
pub(super) fn paint_key_hints(ui: &mut Ui, hints: &[(String, String)]) {
    let room = ui.available_width().max(0.0);
    let laid = KeyHints::new(ui, hints, room);
    let places = spread(&laid.widths(), room, space::MEDIUM);
    let lines = places.last().map_or(0, |(row, _)| row + 1);
    let line_h = HINT_CAP + 6.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(room, line_h * lines as f32), Sense::hover());
    for (n, (row, start)) in places.into_iter().enumerate() {
        let y = rect.top() + line_h * (row as f32 + 0.5);
        laid.paint(ui.painter(), rect, n, start, y);
    }
}

/// Where the popup goes: by the text caret, else at the mouse pointer,
/// inside the work area of its screen, in points.
fn popup_place(ctx: &egui::Context) -> Option<Rect> {
    let pointer = crate::screen::caret_or_pointer()?;
    let to_pixels = pointer.scale * ctx.zoom_factor();
    let size = (POPUP_SIZE * to_pixels).min(pointer.work_area.size());
    let least_height = LEAST_POPUP_HEIGHT * to_pixels;
    let place = crate::screen::popup_place(&pointer, size, least_height, i18n::rtl());
    // On a screen too small for it, the popup keeps its size.
    let height = if place.height() < size.y {
        (place.height() / to_pixels).floor()
    } else {
        POPUP_SIZE.y
    };
    // The popup's window turns points into pixels with the scale of the
    // screen it is on before it moves: where it is now, or for a new window
    // most likely the pointer's (it may differ with screens of mixed scales).
    let scale = ctx
        .input(|i| {
            i.raw
                .viewports
                .get(&popup_id())
                .and_then(|v| v.native_pixels_per_point)
        })
        .unwrap_or(pointer.scale);
    let corner = (place.min.to_vec2() / (scale * ctx.zoom_factor())).to_pos2();
    Some(Rect::from_min_size(corner, Vec2::new(POPUP_SIZE.x, height)))
}

/// The popup's key hints. With a program to paste into, the plain text key
/// for an item that `has_text`, as the main button names its own key, and
/// paste for others; without one, copy, as the status bar does. Then the
/// numbers and F1. Keys turned off in Settings are left out.
fn popup_hints(
    keys: &crate::config::Keys,
    can_paste: bool,
    has_text: bool,
) -> Vec<(String, String)> {
    let first = if can_paste && has_text {
        (keys.paste_plain.clone(), t!("popup-key-plain"))
    } else if can_paste {
        (keys.paste.clone(), t!("popup-key-paste"))
    } else {
        (keys.copy_only.clone(), t!("popup-key-copy"))
    };
    [
        first,
        (t!("quick-paste-keys"), t!("popup-key-quick")),
        ("F1".to_string(), t!("popup-key-all")),
    ]
    .into_iter()
    .filter(|(keys, _)| !keys.trim().is_empty())
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With a program to paste into, the first hint is the plain text key
    /// for an item with text and paste for others; without one it is copy
    /// for both. A key turned off goes with its word.
    #[test]
    fn the_first_hint_is_as_text_or_paste_only_with_a_program_to_paste_into() {
        let keys = crate::config::Keys::default();
        assert_eq!(
            popup_hints(&keys, true, true)[0],
            (keys.paste_plain.clone(), t!("popup-key-plain"))
        );
        assert_eq!(
            popup_hints(&keys, false, true)[0],
            (keys.copy_only.clone(), t!("popup-key-copy"))
        );
        let first =
            |keys: &crate::config::Keys, can_paste| popup_hints(keys, can_paste, false)[0].clone();
        assert_eq!(
            first(&keys, true),
            (keys.paste.clone(), t!("popup-key-paste"))
        );
        assert_eq!(
            first(&keys, false),
            (keys.copy_only.clone(), t!("popup-key-copy"))
        );
        let no_copy = crate::config::Keys {
            copy_only: String::new(),
            ..Default::default()
        };
        assert_eq!(first(&no_copy, false).1, t!("popup-key-quick"));
    }

    /// The arrows go through the kinds the history has, and around.
    #[test]
    fn the_kinds_go_around() {
        let kinds = [Filter::All, Filter::Links, Filter::Pinned];
        let next = |chosen| kind_beside(&kinds, chosen, true);
        let before = |chosen| kind_beside(&kinds, chosen, false);
        assert_eq!(next(Filter::All), Filter::Links);
        assert_eq!(next(Filter::Pinned), Filter::All);
        assert_eq!(before(Filter::All), Filter::Pinned);
        assert_eq!(before(Filter::Links), Filter::All);
        let only_all = [Filter::All];
        assert_eq!(kind_beside(&only_all, Filter::All, true), Filter::All);
        assert_eq!(kind_beside(&only_all, Filter::All, false), Filter::All);
    }

    #[test]
    fn hints_spread_with_equal_gaps_and_shrink_them_before_wrapping() {
        // Room to spare: the first at the start, the last at the end.
        assert_eq!(
            spread(&[100.0, 120.0, 110.0], 420.0, 12.0),
            [(0, 0.0), (0, 145.0), (0, 310.0)]
        );
        // Just room for the least gaps: still one line.
        assert_eq!(
            spread(&[100.0, 120.0, 110.0], 354.0, 12.0),
            [(0, 0.0), (0, 112.0), (0, 244.0)]
        );
        // Less: the last one goes on a line of its own, centred.
        assert_eq!(
            spread(&[100.0, 120.0, 110.0], 353.0, 12.0),
            [(0, 0.0), (0, 233.0), (1, 121.5)]
        );
    }

    /// The popup's hints in `language`, at the popup's width: every text
    /// on them, the caps' names and the words, stands on one line, and the
    /// hints reach from the line's start to its end.
    fn check_hints_on_one_line(language: crate::config::Language) {
        let ctx = egui::Context::default();
        add_fonts(&ctx);
        style(&ctx, crate::config::DarkPanels::Lighter);
        // The fonts apply from the next frame.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let text = |key: &str| crate::i18n::text_in(language, key, None);
        let hints = [
            ("Shift+Enter".to_string(), text("popup-key-plain")),
            (text("quick-paste-keys"), text("popup-key-quick")),
            ("F1".to_string(), text("popup-key-all")),
        ];
        // The popup's width less its hints' margins.
        let line = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(POPUP_SIZE.x - 20.0, 60.0));
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(line), |ui| {
                paint_key_hints(ui, &hints);
            });
        });
        output.textures_delta.clear();
        let (mut baselines, mut start, mut end) = (Vec::new(), f32::INFINITY, f32::NEG_INFINITY);
        for clipped in &output.shapes {
            match &clipped.shape {
                egui::Shape::Text(text) => {
                    baselines.push(text.pos.y + shortcut::baseline(&text.galley));
                    end = end.max(text.pos.x + text.galley.rect.right());
                }
                egui::Shape::Rect(shape) => start = start.min(shape.rect.left()),
                _ => {}
            }
        }
        // Shift, Enter, Ctrl, 1, to, 9, F1 and the three words.
        assert_eq!(baselines.len(), 10, "{language:?}");
        for at in &baselines {
            assert!(
                (at - baselines[0]).abs() <= 0.5,
                "{language:?}: {baselines:?}"
            );
        }
        assert!((start - line.left()).abs() <= 0.5, "{language:?}: {start}");
        assert!((end - line.right()).abs() <= 1.0, "{language:?}: {end}");
    }

    #[test]
    fn the_hints_fit_on_one_line_in_english_and_arabic() {
        check_hints_on_one_line(crate::config::Language::English);
        check_hints_on_one_line(crate::config::Language::Arabic);
    }

    /// The quick paste hint in the window's language reads Ctrl+1, the
    /// word, 9, then what the keys do: from the left in English, from the
    /// right in Arabic, where Ctrl+1 still reads from the left, as a key
    /// combination is written. Checked by where each piece's centre is.
    fn check_quick_paste_order() {
        let ctx = egui::Context::default();
        add_fonts(&ctx);
        style(&ctx, crate::config::DarkPanels::Lighter);
        // The fonts apply from the next frame.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let keys = t!("quick-paste-keys");
        let word = keys.split_whitespace().nth(1).expect("a word").to_string();
        let hints = [(keys.clone(), t!("popup-key-quick"))];
        let line = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(POPUP_SIZE.x - 20.0, 60.0));
        let mut what = String::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            // What the keys do, as the hints lay it out.
            let font = FontId::proportional(size::SMALL);
            what = one_line(ui, &hints[0].1, &[], font, Color32::WHITE, line.width())
                .text()
                .to_string();
            ui.scope_builder(egui::UiBuilder::new().max_rect(line), |ui| {
                paint_key_hints(ui, &hints);
            });
        });
        output.textures_delta.clear();
        let centres: Vec<(String, f32)> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some((
                    text.galley.text().to_string(),
                    text.pos.x + text.galley.rect.center().x,
                )),
                _ => None,
            })
            .collect();
        let at = |piece: &str| {
            centres
                .iter()
                .find(|(text, _)| text == piece)
                .map(|(_, x)| *x)
                .unwrap_or_else(|| panic!("{piece:?} in {centres:?}"))
        };
        let [ctrl, one, word, nine, what] = [at("Ctrl"), at("1"), at(&word), at("9"), at(&what)];
        let from_left = if i18n::rtl() {
            [what, nine, word, ctrl, one]
        } else {
            [ctrl, one, word, nine, what]
        };
        assert!(
            from_left.windows(2).all(|pair| pair[0] < pair[1]),
            "{keys}: {centres:?}"
        );
    }

    crate::test_ui::arabic_test_pair!(
        the_quick_paste_hint_reads_in_order,
        the_quick_paste_hint_reads_in_order_right_to_left,
        the_quick_paste_hint_reads_in_order_in_arabic,
        check_quick_paste_order
    );

    /// The popup preview's bottom action bar stays at the exact same vertical
    /// position whether or not transform chips (`Trim spaces`, `Strip Markdown`)
    /// are shown, and the transform strip sits cleanly above the divider.
    #[test]
    fn the_popup_preview_actions_never_jump_when_transforms_appear() {
        let remaining = Rect::from_min_size(Pos2::new(12.0, 48.0), Vec2::new(296.0, 360.0));
        let (c0, t0, a0) = popup_preview_rects(remaining, 0.0);
        let (c1, t1, a1) = popup_preview_rects(remaining, 26.0);
        let (c2, t2, a2) = popup_preview_rects(remaining, 56.0);
        assert!(t0.is_none());
        assert_eq!(a0, a1);
        assert_eq!(a0, a2);
        for (content, transform, actions) in [(c1, t1.unwrap(), a1), (c2, t2.unwrap(), a2)] {
            assert!(content.bottom() < transform.top());
            assert!(transform.bottom() < actions.top());
            assert_eq!(actions.bottom(), remaining.bottom());
        }
        assert!(c0.bottom() < a0.top());
    }
}
