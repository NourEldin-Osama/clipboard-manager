//! Settings as a full page with sections. Changes apply as you make them,
//! except a server's settings, which wait for Save in its editor, and the
//! global shortcuts.

use eframe::egui::{Frame, Margin, Pos2, Rect, Ui};

use super::icons::{self, Icon};
use super::shortcut;
use super::view::{
    accent, accent_name, button_fill, card_frame, chip, choice_track, chosen_edge, chosen_face,
    chosen_page, cut_line, divider, enter_in, faint_tint, far, far_layout, flip, lbl, line_color,
    matches, menu_search_words, menus, note_fill, nothing_matches, open_row, paint_option_back,
    paint_progress, paint_text, part_corners, primary_button, program_row, radius, reveal, row,
    row_layout, row_of, search_hit, set_choice_name, set_name, size, slow_spinner, space,
    start_anchor, steady_list, switch_edge, text_shade, tip, tip_when_unavailable, title_lbl, txt,
    warning_fill, Field, Reacts, ACCENTS, ACTION_HEIGHT, AMBER, BACK_ARROW, BACK_BUTTON,
    CARD_CHIP_PADDING, CHIP_SIDE, GREEN, PROGRESS_LINE, RED,
};
use super::*;
use crate::config::{CardHeight, DarkPanels, Density, Language, TextReader, TimeFormat};

mod about;
mod appearance;
mod clipboard;
mod general;
mod privacy;
mod search;
mod servers;
mod shortcuts;
mod widgets;

// The helpers of every page, for this file and the pages.
use appearance::*;
use servers::*;
use widgets::*;

pub(super) use servers::{
    llama_command, model_label, server_in_sentence, use_found, PendingSend, ServerEditor, UseTest,
};

/// How wide a settings page is at most.
const COLUMN_WIDTH: f32 = 800.0;

/// How far a settings page starts after the page list's rows.
const COLUMN_GAP: f32 = 32.0;

/// How wide the page list is, and the room it keeps beside its rows.
const PAGE_LIST_WIDTH: f32 = 220.0;
const PAGE_LIST_PADDING: i8 = 10;

/// The room at a page's far side, where its scroll bar is.
const PAGE_FAR_MARGIN: i8 = 20;

/// The pages, each about one question.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum SettingsPage {
    General,
    Appearance,
    /// What is kept, and for how long.
    Clipboard,
    /// What is never kept, and where the data goes.
    Privacy,
    Search,
    /// The saved servers and the ones found on this PC (D68).
    Servers,
    Shortcuts,
    About,
}

impl SettingsPage {
    const ALL: [SettingsPage; 8] = [
        Self::General,
        Self::Appearance,
        Self::Clipboard,
        Self::Privacy,
        Self::Search,
        Self::Servers,
        Self::Shortcuts,
        Self::About,
    ];

    fn label(self) -> (Icon, String) {
        match self {
            Self::General => (Icon::General, t!("settings-page-general")),
            Self::Appearance => (Icon::Palette, t!("settings-page-appearance")),
            Self::Clipboard => (Icon::Clipboard, t!("settings-page-clipboard")),
            Self::Privacy => (Icon::Lock, t!("settings-page-privacy")),
            Self::Search => (Icon::Search, t!("settings-page-search")),
            Self::Servers => (Icon::Server, t!("settings-page-servers")),
            Self::Shortcuts => (Icon::Keyboard, t!("settings-page-shortcuts")),
            Self::About => (Icon::Info, t!("settings-page-about")),
        }
    }
}

impl App {
    pub(super) fn open_settings(&mut self, page: SettingsPage) {
        self.stash_server_editor();
        self.settings.server_lists = Default::default();
        self.settings.draft = Some(self.cfg.clone());
        self.settings.page = page;
        self.recording = None;
        self.confirm = None;
        self.settings.pending_send = None;
    }

    /// Leaving settings applies everything. A server being edited and not
    /// saved stays as it was, and a server outside this PC that the user
    /// hasn't agreed to gets nothing.
    pub(super) fn close_settings(&mut self, ctx: &egui::Context) {
        self.stash_server_editor();
        self.settings.pending_send = None;
        if let Some(d) = self.settings.draft.take() {
            self.apply_settings(d, ctx, true);
        }
        self.recording = None;
        if self.hotkey.paused {
            ctx.request_repaint();
        }
        self.confirm = None;
    }

    pub(super) fn apply_settings(&mut self, mut d: Config, ctx: &egui::Context, prune: bool) {
        if d == self.cfg && !prune {
            return;
        }
        let backend_changed = d.search_backend() != self.cfg.search_backend();
        let keys_changed = d.popup_hotkey != self.cfg.popup_hotkey
            || d.window_hotkey != self.cfg.window_hotkey
            || d.ignore_next_hotkey != self.cfg.ignore_next_hotkey
            || d.paste_order_hotkey != self.cfg.paste_order_hotkey;
        let cleaning = |cfg: &Config| {
            let ways = (cfg.trim_copied_text, cfg.remove_copied_markdown);
            (cfg.clean_ctrl_v, ways, cfg.markdown_marks)
        };
        if cleaning(&d) != cleaning(&self.cfg) {
            // The next copy is cleaned the new way.
            self.leave_ctrl_v();
        }
        let reader = d.text_reader();
        if reader != self.cfg.text_reader() {
            self.worker.send(Job::SetTextReader(reader.clone()));
            self.read_state = super::ReadState::NotYet;
            // Images not read yet get read now; images already read keep
            // their text.
            if reader != TextReader::Off {
                for id in self.library.images_without_ocr() {
                    self.worker.send_backfill(Job::Ocr(id));
                }
            }
        }
        let tray_changed = d.tray != self.cfg.tray;
        let login_changed = d.start_at_login != self.cfg.start_at_login;
        #[cfg(windows)]
        let win_v_changed = d.win_v != self.cfg.win_v;
        let look_changed = d.accent != self.cfg.accent
            || d.theme != self.cfg.theme
            || d.dark_panels != self.cfg.dark_panels;
        let language_changed = d.language != self.cfg.language;
        i18n::set(d.language, d.time_format);
        let search_changed =
            d.search_mode != self.cfg.search_mode || d.min_similarity != self.cfg.min_similarity;
        if d.rules != self.cfg.rules {
            self.rules = crate::rules::Rules::new(&d.rules);
        }
        // Kept by the app itself, not by the page.
        d.history_warned = self.cfg.history_warned;
        d.tag_colors = self.cfg.tag_colors.clone();
        self.cfg = d;
        self.flags
            .enabled
            .store(self.cfg.monitor_clipboard, Ordering::SeqCst);
        self.flags
            .skip_secrets
            .store(self.cfg.skip_secrets, Ordering::SeqCst);
        if look_changed {
            set_accent(self.cfg.accent);
            style(ctx, self.cfg.dark_panels);
            apply_theme(ctx, self.cfg.theme);
        }
        self.save_config();
        if backend_changed {
            self.set_backend(self.cfg.search_backend());
        }
        if keys_changed {
            self.register_hotkeys(ctx);
        }
        #[cfg(windows)]
        if win_v_changed {
            self.switch_win_v(ctx);
        }
        // The tray menu is built once, so a new language rebuilds it.
        if tray_changed || (language_changed && self.cfg.tray) {
            self.set_tray(self.cfg.tray);
        }
        if language_changed {
            self.shapes = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(t!("app-title")));
        }
        if login_changed {
            if let Err(e) = crate::autostart::set(self.cfg.start_at_login) {
                self.set_error(log_error!(
                    "error-start-at-sign-in",
                    error = format!("{e:#}")
                ));
                self.cfg.start_at_login = !self.cfg.start_at_login;
                self.save_config();
            }
        }
        if search_changed {
            self.query_changed = Some(Instant::now() - QUERY_DEBOUNCE);
        }
        if prune {
            self.prune(true);
        }
        self.dirty = true;
    }

    pub(super) fn settings_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let Some(mut d) = self.settings.draft.take() else {
            return;
        };
        let before = d.clone();
        let mut close = false;
        let mut apply_keys = false;

        // A server's settings wait for its Save.
        if top_bar(ui, self.settings.server_editor.is_none()) {
            close = true;
        }

        let panel = ui.visuals().panel_fill;
        page_list_panel(panel).show(ui, |ui| {
            for page in SettingsPage::ALL {
                let (icon, name) = page.label();
                let sel = self.settings.page == page;
                let (rect, r) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), Sense::click());
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, sel, &name));
                let v = ui.visuals();
                let color = if sel {
                    text_shade(accent(), v.dark_mode)
                } else if r.hovered() {
                    v.strong_text_color()
                } else {
                    v.text_color()
                };
                if sel {
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(radius::MEDIUM),
                        chosen_page(accent()),
                    );
                } else if r.is_pointer_button_down_on() {
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(radius::MEDIUM),
                        v.widgets.active.weak_bg_fill,
                    );
                } else if r.hovered() {
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(radius::MEDIUM),
                        v.widgets.hovered.weak_bg_fill,
                    );
                }
                let icon_rect = flip(
                    rect,
                    Rect::from_center_size(
                        Pos2::new(rect.left() + 22.0, rect.center().y),
                        Vec2::splat(16.0),
                    ),
                );
                icons::paint(ui.painter(), icon_rect, icon, color);
                let at = flip(
                    rect,
                    Rect::from_min_size(Pos2::new(rect.left() + 42.0, rect.center().y), Vec2::ZERO),
                )
                .min;
                paint_text(
                    ui,
                    ui.painter(),
                    at,
                    start_anchor(egui::Align::Center),
                    &name,
                    FontId::proportional(size::BODY),
                    color,
                );
                if r.clicked() {
                    self.settings.page = page;
                    self.confirm = None;
                    self.recording = None;
                    self.stash_server_editor();
                }
            }
        });

        page_column(ui, self.settings.page, |ui| match self.settings.page {
            SettingsPage::General => self.general_page(ui, &mut d),
            SettingsPage::Appearance => appearance_page(ui, &mut d),
            SettingsPage::Clipboard => self.clipboard_page(ui, &mut d),
            SettingsPage::Privacy => self.privacy_page(ui, &mut d),
            SettingsPage::Search => self.search_page(ui, &mut d),
            SettingsPage::Servers => self.servers_page(ui, &mut d),
            SettingsPage::Shortcuts => self.shortcuts_page(ui, &mut d, &mut apply_keys),
            SettingsPage::About => self.about_page(ui, &mut d),
        });

        // A server outside this PC gets nothing before the user agrees.
        self.hold_unagreed(&mut d, before);
        if close {
            // Back from a server's editor goes to the page, not out of Settings.
            if !self.stash_server_editor() {
                self.settings.draft = Some(d);
                self.close_settings(&ctx);
                return;
            }
        }
        // Everything except the global shortcuts applies immediately.
        let mut live = d.clone();
        live.popup_hotkey = self.cfg.popup_hotkey.clone();
        live.window_hotkey = self.cfg.window_hotkey.clone();
        live.ignore_next_hotkey = self.cfg.ignore_next_hotkey.clone();
        live.paste_order_hotkey = self.cfg.paste_order_hotkey.clone();
        if live != self.cfg {
            self.apply_settings(live, &ctx, false);
            // A setting the system refused (start at sign-in, Win+V) snaps
            // back.
            d.start_at_login = self.cfg.start_at_login;
            d.win_v = self.cfg.win_v;
        }
        if apply_keys {
            let mut c = self.cfg.clone();
            c.popup_hotkey = d.popup_hotkey.clone();
            c.window_hotkey = d.window_hotkey.clone();
            c.ignore_next_hotkey = d.ignore_next_hotkey.clone();
            c.paste_order_hotkey = d.paste_order_hotkey.clone();
            self.apply_settings(c, &ctx, false);
        }
        // App::logic turns the global shortcuts back on in the next frame.
        if self.hotkey.paused && self.recording.is_none() {
            ctx.request_repaint();
        }
        self.settings.draft = Some(d);
    }
}

/// The bar over the page list and the page: the back button, the title and,
/// with `saved_note`, the note that changes are saved. True when the back
/// button was clicked.
fn top_bar(ui: &mut Ui, saved_note: bool) -> bool {
    let mut back = false;
    // The back button's own room makes up the step less at the start; the
    // sides swap in Arabic.
    let (start, end) = (space::MEDIUM as i8, space::LARGE as i8);
    let (left, right) = if i18n::rtl() {
        (end, start)
    } else {
        (start, end)
    };
    egui::Panel::top("settings_top")
        .show_separator_line(false)
        .frame(
            Frame::new()
                .inner_margin(Margin {
                    left,
                    right,
                    top: space::MEDIUM as i8,
                    bottom: space::SMALL as i8,
                })
                .fill(ui.visuals().panel_fill),
        )
        .show(ui, |ui| {
            // The bar ends where the page's column does, so the note at its
            // far end stays beside the cards it is about.
            let mut bar = ui.max_rect();
            if let Some(column) = ui
                .ctx()
                .data(|d| d.get_temp::<egui::Rangef>(column_span_id()))
            {
                if i18n::rtl() {
                    bar.min.x = bar.min.x.max(column.min);
                } else {
                    bar.max.x = bar.max.x.min(column.max);
                }
            }
            ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
                row(ui, |ui| {
                    back = icons::icon_button_ex(
                        ui,
                        Icon::Back,
                        &t!("settings-back"),
                        Vec2::splat(BACK_BUTTON),
                        BACK_ARROW,
                        None,
                        None,
                    )
                    .clicked();
                    ui.add_space(space::SMALL);
                    let strong = ui.visuals().strong_text_color();
                    title_lbl(ui, &t!("settings-title"), size::TITLE, strong);
                    if saved_note {
                        far(ui, |ui| {
                            let weak = ui.visuals().weak_text_color();
                            lbl(ui, &t!("settings-saved-automatically"), size::SMALL, weak);
                            icons::glyph(ui, Icon::Check, 13.0, weak);
                        });
                    }
                });
            });
        });
    back
}

/// Where the page's column is across the window, kept for the top bar,
/// which is drawn before it.
fn column_span_id() -> egui::Id {
    egui::Id::unique("settings-column-span")
}

/// Where the page's column starts, kept for its first section.
fn column_top_id() -> egui::Id {
    egui::Id::unique("settings-column-top")
}

/// The page list's panel, on the reading-start side.
fn page_list_panel(fill: Color32) -> egui::Panel {
    let panel = if i18n::rtl() {
        egui::Panel::right("settings_nav")
    } else {
        egui::Panel::left("settings_nav")
    };
    panel
        .resizable(false)
        .exact_size(PAGE_LIST_WIDTH)
        .show_separator_line(false)
        .frame(
            Frame::new()
                .inner_margin(Margin::symmetric(PAGE_LIST_PADDING, space::SMALL as i8))
                .fill(fill),
        )
}

/// The page beside the page list, on the window's gray as the page list
/// is, so its cards stand on it as the main window's do: a column that
/// starts `COLUMN_GAP` after the page list's rows, narrow enough that each
/// control stays near its name, with room at its far side for the cards'
/// shadow. Each page keeps its own scroll position.
fn page_column(ui: &mut Ui, page: SettingsPage, add: impl FnOnce(&mut Ui)) {
    let (left, right) = if i18n::rtl() {
        (PAGE_FAR_MARGIN, 0)
    } else {
        (0, PAGE_FAR_MARGIN)
    };
    egui::CentralPanel::default()
        .frame(
            Frame::new()
                .inner_margin(Margin {
                    left,
                    right,
                    top: space::SMALL as i8,
                    bottom: space::LARGE as i8,
                })
                .fill(ui.visuals().panel_fill),
        )
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(("settings", page))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // The page list's rows end its padding before this
                    // panel's edge.
                    let area = ui.available_rect_before_wrap();
                    let start = COLUMN_GAP - f32::from(PAGE_LIST_PADDING);
                    let width = (area.width() - start - space::SMALL).clamp(0.0, COLUMN_WIDTH);
                    let column = flip(
                        area,
                        Rect::from_min_size(
                            Pos2::new(area.left() + start, area.top()),
                            Vec2::new(width, area.height()),
                        ),
                    );
                    let span = column.x_range();
                    let ctx = ui.ctx().clone();
                    if ctx.data(|d| d.get_temp::<egui::Rangef>(column_span_id())) != Some(span) {
                        ctx.data_mut(|d| d.insert_temp(column_span_id(), span));
                        ctx.request_discard("the settings' top bar follows the page's column");
                    }
                    ctx.data_mut(|d| d.insert_temp(column_top_id(), column.top()));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(column), |ui| {
                        // The pages set their own gaps between titles and cards.
                        ui.spacing_mut().item_spacing.y = 0.0;
                        add(ui);
                    });
                    ui.add_space(space::HUGE);
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_ui::{arabic_test_pair, frame, window};

    /// Where the page list's rows and the page's column are in a window
    /// `width` wide.
    fn rows_and_column(width: f32) -> (Rect, Rect) {
        let ctx = window();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 700.0))),
            ..Default::default()
        };
        let (mut rows, mut column) = (Rect::NOTHING, Rect::NOTHING);
        frame(&ctx, input, |ui| {
            let fill = ui.visuals().panel_fill;
            // The rows take the page list's whole width.
            page_list_panel(fill).show(ui, |ui| rows = ui.max_rect());
            page_column(ui, SettingsPage::General, |ui| column = ui.max_rect());
        });
        (rows, column)
    }

    /// The gap from the page list's rows to the column, and the room left
    /// at the window's far side.
    fn gap_and_far_room(width: f32, rows: Rect, column: Rect) -> (f32, f32) {
        if i18n::rtl() {
            (rows.left() - column.right(), column.left())
        } else {
            (column.left() - rows.right(), width - column.right())
        }
    }

    fn check_column_beside_page_list() {
        for width in [1280.0, 1920.0] {
            let (rows, column) = rows_and_column(width);
            let (gap, _) = gap_and_far_room(width, rows, column);
            assert_eq!(gap, COLUMN_GAP, "{width}: {rows:?} {column:?}");
            assert_eq!(column.width(), COLUMN_WIDTH, "{width}");
        }
        // Narrower than the page list and a whole column: the column takes
        // the room there is, short of the scroll bar's and the shadow's.
        for width in [560.0, 800.0, 1000.0] {
            let (rows, column) = rows_and_column(width);
            let (gap, far) = gap_and_far_room(width, rows, column);
            assert_eq!(gap, COLUMN_GAP, "{width}");
            assert_eq!(far, f32::from(PAGE_FAR_MARGIN) + space::SMALL, "{width}");
            assert!(column.width() < COLUMN_WIDTH, "{width}: {column:?}");
        }
    }

    /// Where the text `text` is in `shapes`.
    fn text_rect(shapes: &[egui::epaint::ClippedShape], text: &str) -> Option<Rect> {
        shapes.iter().find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => {
                Some(shape.galley.rect.translate(shape.pos.to_vec2()))
            }
            _ => None,
        })
    }

    /// The top bar, the page list and the General page in a window `width`
    /// wide with the app's fonts and look: what they paint, where the page
    /// list's rows are and where the column is.
    fn settings_frame(width: f32) -> (Vec<egui::epaint::ClippedShape>, Rect, Rect) {
        let ctx = window();
        let (mut rows, mut column) = (Rect::NOTHING, Rect::NOTHING);
        let mut shapes = Vec::new();
        let mut d = Config::default();
        // The top bar follows the column from the frame after it is first drawn.
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 800.0))),
                ..Default::default()
            };
            let output = frame(&ctx, input, |ui| {
                top_bar(ui, true);
                let fill = ui.visuals().panel_fill;
                page_list_panel(fill).show(ui, |ui| rows = ui.max_rect());
                page_column(ui, SettingsPage::General, |ui| {
                    column = ui.max_rect();
                    general::general_settings(ui, &mut d);
                });
            });
            shapes = output.shapes;
        }
        (shapes, rows, column)
    }

    #[test]
    fn the_saved_note_ends_with_the_column() {
        for width in [1280.0, 1536.0, 1920.0] {
            let (shapes, _, column) = settings_frame(width);
            let note = text_rect(&shapes, &t!("settings-saved-automatically")).expect("the note");
            assert!(
                (note.right() - column.right()).abs() < 0.5,
                "{width}: {note:?}, column {column:?}"
            );
        }
    }

    #[test]
    fn the_first_title_is_level_with_the_first_page() {
        let (shapes, rows, _) = settings_frame(1536.0);
        let title = text_rect(&shapes, &t!("settings-language-and-time")).expect("the title");
        // The first page's row is 36 points tall at the top of the rows.
        let first_page = rows.top() + 18.0;
        assert!(
            (title.center().y - first_page).abs() <= 1.5,
            "{title:?} beside {first_page}"
        );
    }

    arabic_test_pair!(
        the_column_starts_beside_the_page_list,
        the_column_starts_beside_the_page_list_right_to_left,
        the_column_starts_beside_the_page_list_in_arabic,
        check_column_beside_page_list
    );
}
