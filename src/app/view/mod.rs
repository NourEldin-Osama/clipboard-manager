//! Main window: search bar, filter chips, grouped list, details pane, status bar.
//!
//! Structure comes from alignment, background tone and type weight rather than
//! borders: the list and details panes differ by fill, rows by tint, groups by
//! small headers on the same left edge as the content.

use std::sync::atomic::AtomicUsize;

use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{Align, Align2, Frame, Layout, Margin, Pos2, Rect, Ui};

use super::bidi;
use super::icons::{self, icon_button_at, icon_button_ex, view_icon, Icon};
use super::shortcut;
use super::*;
use crate::config::{CardHeight, Density};

mod checklist;
mod chrome;
mod code;
mod copy_menu;
mod details;
mod field;
mod grid;
mod grid_card;
mod items;
mod key_hints;
mod keyboard;
mod keys_sheet;
mod licenses;
mod list;
mod list_row;
mod menu;
mod messages;
mod motion;
mod new_text;
mod note;
mod order_window;
mod popup;
mod theme;
mod time_format;
mod top_bar;
mod viewer;
mod whats_new;
mod widgets;

// The helpers of every part, for this file and its parts.
use code::*;
use items::*;
pub(in crate::app) use items::{color_in, domain, is_code, path_in, row_title};
use key_hints::*;
use keyboard::*;
use list::*;
use theme::*;
use time_format::*;
use widgets::*;

// The ones the rest of the app uses.
pub(crate) use details::reveal;
pub(crate) use field::Field;
pub(crate) use grid::{CardHeights, GridLayoutCache, GRID_GAP};
pub(crate) use grid_card::{CARD_CHIP_PADDING, CHIP_SIDE};
pub(crate) use items::looks_like_code;
pub(crate) use keyboard::Touchpad;
pub(crate) use keys_sheet::select_rows;
pub(crate) use list::ListLayoutCache;
pub(crate) use messages::{Question, UpdateParts};
pub(crate) use motion::ease_out;
pub(in crate::app) use new_text::NewText;
pub(in crate::app) use popup::POPUP_SIZE;
pub(crate) use theme::{
    accent, accent_name, add_fonts, apply_theme, button_fill, card_frame, choice_track,
    chosen_edge, chosen_face, chosen_option_lit, chosen_page, chosen_pill, faint_tint, key_cap,
    line_color, lit, menus, note_fill, open_row, pill_room, radius, recording_field, search_fill,
    search_hit, semibold, set_accent, set_tag_colors, size, space, style, switch_edge, tag_color,
    text_shade, warning_fill, with_tag_colors, ACCENTS, AMBER, BACK_ARROW, BACK_BUTTON,
    CLOSE_BUTTON, CLOSE_CROSS, GREEN, ICON_GAP, READING_WIDTH, RED,
};
pub(crate) use viewer::Viewer;
#[cfg(test)]
pub(crate) use widgets::search_words;
pub(crate) use widgets::{
    chip, cut_line, divider, enter_in, far, far_layout, flip, lbl, matches, menu_search_words,
    nothing_matches, paint_option_back, paint_progress, paint_text, part_corners, pill_job,
    primary_button, program_row, row, row_layout, row_of, row_wrapped, section_title,
    set_choice_name, set_name, slow_spinner, start_anchor, steady_list, tip, tip_when_unavailable,
    title_lbl, txt, Reacts, ACTION_HEIGHT, PROGRESS_LINE,
};

/// How big the folder is in the note shown while files are dragged over
/// the window.
const DROP_ICON: f32 = 26.0;

/// Where a view `view` tall scrolls to so that an item `top` from the
/// content's start and `height` tall sits `at` below the top of what
/// shows: as near as it can while the item shows whole and the view stays
/// inside the content, `total` tall.
fn offset_keeping(top: f32, height: f32, at: f32, view: f32, total: f32) -> f32 {
    let at = at.clamp(0.0, (view - height).max(0.0));
    (top - at).clamp(0.0, (total - view).max(0.0))
}

/// Where a new view `view` tall over content `total` tall scrolls to, to
/// keep `anchor` (an item and how far it was below the top of what showed)
/// where it was; None when it isn't among `places`, each item's id with
/// where it starts and ends.
fn anchored_offset(
    anchor: Option<(u64, f32)>,
    mut places: impl Iterator<Item = (u64, f32, f32)>,
    view: f32,
    total: f32,
) -> Option<f32> {
    let (id, at) = anchor?;
    let (_, top, bottom) = places.find(|(item, ..)| *item == id)?;
    Some(offset_keeping(top, bottom - top, at, view, total))
}

/// The item a view keeps in place if it changes: the `selected` one while
/// it shows, else the first that shows (`places` in their order), with how
/// far its top is below the top of what shows, `offset` down and `view`
/// tall.
fn anchor_among(
    places: impl Iterator<Item = (u64, f32, f32)>,
    selected: Option<u64>,
    offset: f32,
    view: f32,
) -> Option<(u64, f32)> {
    let mut first = None;
    for (id, top, bottom) in places {
        if bottom <= offset || top >= offset + view {
            continue;
        }
        if Some(id) == selected {
            return Some((id, top - offset));
        }
        first.get_or_insert((id, top - offset));
    }
    first
}

/// The least width that shows the first steps with the details pane beside
/// them, before anything is copied.
const FIRST_STEPS_AND_PANE: f32 = 800.0;

impl App {
    /// Everything below the top bar: list, grid or list + details, per the view mode.
    fn main_area(&mut self, ui: &mut Ui) {
        let fill = ui.visuals().panel_fill;
        // The details at the reading end: always in Detail view, and while
        // open over the grid or the list, with a Back button there. The list
        // or the grid takes the rest.
        // With nothing copied yet, a narrow window leaves the room to the
        // first steps: the pane would only show keys the steps name too.
        let is_too_narrow = ui.available_width() < FIRST_STEPS_AND_PANE;
        let steps_alone = self.library.items().is_empty() && is_too_narrow;
        if self.pane_shown() && !steps_alone {
            let closeable = self.cfg.view != ViewMode::Detail;
            details::details_panel(ui, |ui| self.details(ui, closeable));
        }
        // The cards end 16 points from the window's edge, after the 12 the
        // grid keeps for its scroll bar; rows add their own 8 to the 8 here.
        // Both start the same gap under the top bar.
        let margin = if self.cfg.view == ViewMode::Grid {
            Margin {
                left: space::LARGE as i8,
                right: space::TINY as i8,
                top: space::SMALL as i8,
                bottom: space::TINY as i8,
            }
        } else {
            Margin {
                left: space::SMALL as i8,
                right: space::SMALL as i8,
                top: space::SMALL as i8,
                bottom: space::TINY as i8,
            }
        };
        egui::CentralPanel::default()
            .frame(Frame::new().inner_margin(margin).fill(fill))
            .show(ui, |ui| {
                if self.cfg.view == ViewMode::Grid {
                    self.grid(ui)
                } else {
                    self.list(ui, false)
                }
            });
    }

    pub(super) fn set_view(&mut self, v: ViewMode) {
        self.cfg.view = v;
        self.details_open = false;
        // The new view keeps the item that showed where it was.
        self.place_anchor = true;
        self.save_config();
    }

    /// Whether the view just changed, so the new one places `view_anchor`;
    /// the anchor then decides where it starts, not the selected item.
    fn placing_anchor(&mut self) -> bool {
        let placing = std::mem::take(&mut self.place_anchor);
        if placing {
            self.scroll_to_selected = false;
        }
        placing
    }

    /// The details pane shows beside the list or the grid: always in
    /// Detail, and after Open details in the other two.
    fn pane_shown(&self) -> bool {
        self.cfg.view == ViewMode::Detail || (self.details_open && self.list.selected.is_some())
    }

    /// Shows `view` with the details pane `open` beside it or not, as the
    /// layout controls ask. Only the view is saved: the pane beside the grid
    /// or the list is the one Open details opens.
    fn show_layout(&mut self, (view, open): (ViewMode, bool)) {
        if view != self.cfg.view {
            self.set_view(view);
        }
        if view == ViewMode::Detail {
            return;
        }
        if !open {
            self.details_open = false;
            return;
        }
        // With none selected, the pane shows the first item shown.
        if self.list.selected.is_none() {
            self.list.selected = self.results.first().map(|hit| hit.id);
            self.scroll_to_selected = true;
        }
        self.details_open = self.list.selected.is_some();
    }

    /// A file dialog took the keyboard focus away: the search box gets it
    /// back, so typing searches again.
    pub(super) fn after_dialog(&self) {
        self.focus_search.store(true, Ordering::SeqCst);
    }

    /// Runs what the list or grid asked for while it was drawn.
    fn apply_actions(&mut self, actions: Vec<Command>) {
        for command in actions {
            self.run(command);
        }
        if self.media.thumbs.len() > MAX_THUMBS {
            for id in thumbs_to_drop(
                &self.media.thumb_seen,
                self.media.thumbs.keys().copied(),
                THUMBS_KEPT,
            ) {
                self.media.thumbs.remove(&id);
                self.media.thumb_seen.remove(&id);
                self.media.loader.forget(id, Size::Thumb);
            }
        }
        if self.media.card_pictures.len() > MAX_CARD_PICTURES {
            for id in thumbs_to_drop(
                &self.media.card_seen,
                self.media.card_pictures.keys().copied(),
                CARD_PICTURES_KEPT,
            ) {
                self.media.card_pictures.remove(&id);
                self.media.card_seen.remove(&id);
                self.media.loader.forget(id, Size::Card);
            }
        }
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        let line_points = ctx.options(|o| o.input_options.line_scroll_speed);
        // The keys held as the frame starts; this frame's changes are events.
        let modifiers = ctx.input(|i| i.modifiers);
        let events = repair_input(std::mem::take(&mut raw_input.events), modifiers);
        let now = raw_input.time.unwrap_or_default();
        let (events, moving) = self.touchpad.steps(events, now, line_points);
        raw_input.events = events;
        // The list moves on by itself while it coasts.
        if moving {
            ctx.request_repaint();
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let is_temporary = self.was_minimized || self.media.viewer.is_some();
        keep_window_state(storage, is_temporary, &mut self.window_state);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.finish_deletes();
        self.install_on_exit();
        #[cfg(windows)]
        super::photos::delete_old_copies();
    }

    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // However a shortcut recording ended (new keys, the same keys, Esc, another
        // settings page, or leaving Settings), the global shortcuts come back.
        // New keys are already registered by apply_settings, which clears the flag.
        if self.hotkey.paused && self.recording.is_none() {
            self.register_hotkeys(ctx);
        }
        self.win_v_logic(ctx);
        // The messages' time runs while a window shows them (D55), and so
        // does a delete's time to undo, so its Undo waits while the window
        // is hidden.
        let main_shown = !self.win.hidden.load(Ordering::SeqCst)
            && ctx.input(|i| i.viewport().minimized != Some(true));
        let shown = main_shown || self.win.popup.load(Ordering::SeqCst);
        self.tick_toasts(ctx, shown);
        // A search server that stopped answering is asked again now and then,
        // also while hidden.
        if let Some(retry) = &mut self.search_retry {
            let now = Instant::now();
            if now >= retry.at {
                retry.again(now);
                self.worker.send(Job::Probe);
            }
            ctx.request_repaint_after(retry.at.saturating_duration_since(now));
        }
        // Deleting by age runs at start and then every hour, also while hidden.
        if self.cfg.delete_after_days > 0
            && self.next_age_prune.is_none_or(|at| Instant::now() >= at)
        {
            self.next_age_prune = Some(Instant::now() + AGE_PRUNE_EVERY);
            self.prune(true);
            ctx.request_repaint_after(AGE_PRUNE_EVERY);
        }
        self.notice_outside_show(frame);
        self.popup_logic(ctx);
        self.window_logic(ctx);
        self.clean_paste_logic();
        self.paste_order_logic(ctx);
        self.order_window_logic(ctx);
        self.note_logic(ctx);
        self.handle_events(ctx);
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(false));
        if self.focused.swap(focused, Ordering::SeqCst) && !focused {
            self.left_for_another_program();
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        if !dropped.is_empty() {
            self.run(Command::Import(dropped));
        }
        if self.query_changed.is_some() {
            ctx.request_repaint_after(QUERY_DEBOUNCE);
        }
        if self.research_pending {
            ctx.request_repaint_after(RESEARCH_EVERY);
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        bidi::forget_drawn();
        self.keyboard_focus = keyboard_moved_focus(&ctx, self.keyboard_focus);
        self.keyboard(&ctx, false);
        self.refresh_results();
        // Before the main window, so the popup's search field takes the
        // keyboard when it opens.
        self.popup_window(&ctx);
        self.order_window(&ctx);
        self.note_window(&ctx);
        // Hidden or minimised, the main window draws nothing; the popup may
        // be open meanwhile.
        if self.win.hidden.load(Ordering::SeqCst)
            || ctx.input(|i| i.viewport().minimized == Some(true))
        {
            return;
        }
        // Settings and what is new need the window: a picture full screen
        // gives it back.
        if self.settings.draft.is_some() || self.whats_new_open {
            self.close_viewer();
        }
        if self.settings.draft.is_some() {
            self.settings_ui(ui);
        } else if self.media.viewer.is_some() {
            self.viewer_ui(ui);
        } else {
            self.top_bar(ui);
            self.status_bar(ui);
            self.main_area(ui);
        }
        self.toasts(&ctx, false);
        self.keys_sheet(&ctx, false);
        self.whats_new(&ctx);
        self.qr_modal_ui(&ctx);
        self.licenses(&ctx);
        self.backup_dialog(&ctx);
        self.new_text_window(&ctx);
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let r = ctx.content_rect();
            let p = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("drop"),
            ));
            p.rect_filled(r, CornerRadius::ZERO, theme::drop_shade());
            let g = ctx.fonts_mut(|f| {
                f.layout_job(bidi::job(
                    &t!("list-drop-files"),
                    semibold(size::TITLE),
                    Color32::WHITE,
                ))
            });
            let row = Rect::from_center_size(
                r.center(),
                Vec2::new(DROP_ICON + ICON_GAP + g.size().x, g.size().y.max(DROP_ICON)),
            );
            icons::paint_icon_text(&p, row, Icon::Folder, DROP_ICON, g, Color32::WHITE);
        }
        if self.keyboard_focus {
            focus_outline(&ctx);
        }
        bidi::read_in_reading_order(&ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::{anchor_among, offset_keeping};

    /// Four rows 60 points tall, 2 points apart: the selected one is kept
    /// while it shows, else the first that shows.
    #[test]
    fn a_view_keeps_the_selected_item_else_the_first_that_shows() {
        let rows = [
            (1, 0.0, 60.0),
            (2, 62.0, 122.0),
            (3, 124.0, 184.0),
            (4, 186.0, 246.0),
        ];
        let anchor =
            |selected, offset, view| anchor_among(rows.into_iter(), selected, offset, view);
        assert_eq!(anchor(Some(3), 50.0, 150.0), Some((3, 74.0)));
        assert_eq!(anchor(Some(4), 0.0, 150.0), Some((1, 0.0)));
        assert_eq!(anchor(None, 70.0, 150.0), Some((2, -8.0)));
        assert_eq!(anchor(None, 300.0, 150.0), None);
    }

    /// An item 60 points tall, 100 points below the top of what showed,
    /// in a view 700 points tall over content 20,000 points tall.
    #[test]
    fn a_new_view_keeps_the_item_where_it_was() {
        assert_eq!(offset_keeping(6000.0, 60.0, 100.0, 700.0, 20_000.0), 5900.0);
        // Near the top, the view can't start above the content.
        assert_eq!(offset_keeping(50.0, 60.0, 100.0, 700.0, 20_000.0), 0.0);
        // Near the end, nor go past it.
        assert_eq!(
            offset_keeping(19_950.0, 60.0, 100.0, 700.0, 20_000.0),
            19_300.0
        );
        // An item that was cut off at the bottom shows whole.
        assert_eq!(
            offset_keeping(6000.0, 280.0, 600.0, 700.0, 20_000.0),
            5580.0
        );
        // One that was cut off at the top too.
        assert_eq!(
            offset_keeping(6000.0, 280.0, -50.0, 700.0, 20_000.0),
            6000.0
        );
    }
}
