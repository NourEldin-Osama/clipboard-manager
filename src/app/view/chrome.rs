//! The status bar.

use super::*;

/// A model's name as a server reports it, short enough for the status bar:
/// llama-server reports its model file's whole path, which shows as the
/// file's name. Names such as `org/model` stay as they are.
fn short_model_name(name: &str) -> &str {
    let is_path = name.contains('\\') || name.starts_with('/') || name.ends_with(".gguf");
    if is_path {
        name.rsplit(['\\', '/']).next().unwrap_or(name)
    } else {
        name
    }
}

impl App {
    /// The search model in use: its name as menus show it, its server's
    /// as a sentence shows it, and its name on the server, which may be
    /// long.
    fn search_model_names(&self) -> Option<(String, String, String)> {
        let at = self.cfg.search_model?;
        let (server, model) = self.cfg.model(at)?;
        let learned = self
            .settings
            .model_list
            .found
            .default
            .clone()
            .filter(|name| !name.is_empty());
        let id = match model.model.trim() {
            "" => learned
                .clone()
                .unwrap_or_else(|| t!("settings-server-default")),
            id => id.to_string(),
        };
        let name = match (model.name.trim(), &learned) {
            ("", Some(learned)) if model.model.trim().is_empty() => {
                short_model_name(learned).to_string()
            }
            _ => super::settings::model_label(model),
        };
        let server = super::settings::server_in_sentence(server);
        Some((name, server, id))
    }

    pub(crate) fn model_status(&self) -> (Color32, String) {
        let on = self.cfg.search_engine == SearchEngine::Server;
        if on && self.search_retry.is_some() {
            return (RED, t!("status-model-failing"));
        }
        match (&self.backend, self.search_model_names()) {
            (BackendState::Loading, _) => (AMBER, t!("status-model-loading")),
            // The model's name is in the tip: the words say what it does.
            (BackendState::Ready { .. }, Some(_)) if on => (GREEN, t!("status-model-on")),
            (BackendState::Off, _) if !on => (Color32::GRAY, t!("status-model-words-only")),
            // On with no model picked yet: nothing is wrong, there is none.
            (BackendState::Off, None) => (Color32::GRAY, t!("status-model-none")),
            (BackendState::Off, _) => (RED, t!("status-model-unavailable")),
            (BackendState::Ready { .. }, _) => (Color32::GRAY, t!("status-model-words-only")),
        }
    }

    /// The state of search by meaning, for its part of Settings: its color,
    /// gray for none, a word or two for its chip, and a short line that
    /// says what it means.
    pub(crate) fn meaning_state(&self) -> (Color32, String, String) {
        let on = self.cfg.search_engine == SearchEngine::Server;
        if let Some(line) = self.search_server_silent().filter(|_| on) {
            return (RED, t!("settings-meaning-chip-not-working"), line);
        }
        if on && self.search_retry.is_some() {
            return (
                RED,
                t!("settings-meaning-chip-not-working"),
                t!("settings-meaning-failing"),
            );
        }
        let picked = self.cfg.search_model.and_then(|at| self.cfg.model(at));
        match (&self.backend, picked) {
            _ if !on => (
                Color32::GRAY,
                t!("settings-meaning-chip-off"),
                t!("settings-meaning-off"),
            ),
            (BackendState::Loading, _) => (
                AMBER,
                t!("settings-meaning-chip-loading"),
                t!("settings-meaning-loading"),
            ),
            (_, None) => (
                Color32::GRAY,
                t!("settings-meaning-chip-not-set-up"),
                t!("settings-meaning-none"),
            ),
            (BackendState::Ready { .. }, Some(_)) => (
                GREEN,
                t!("settings-meaning-chip-ready"),
                t!("settings-meaning-ready"),
            ),
            (BackendState::Off, Some(_)) => (
                RED,
                t!("settings-meaning-chip-not-working"),
                t!("settings-meaning-unavailable"),
            ),
        }
    }

    /// While nothing answers at the search server's address: a line with the
    /// server and its address.
    fn search_server_silent(&self) -> Option<String> {
        let failing = self.search_retry.is_some() || matches!(self.backend, BackendState::Off);
        let error = self.search_error.as_ref().filter(|_| failing)?;
        if !error.is_unreachable {
            return None;
        }
        let (server, _) = self.cfg.model(self.cfg.search_model?)?;
        let host = bidi::left_to_right(crate::net::host(&server.base_url));
        // A server without a name goes by its address alone.
        Some(if server.name.trim().is_empty() {
            t!("settings-meaning-silent-unnamed", host = host)
        } else {
            t!(
                "settings-meaning-silent",
                server = super::settings::server_in_sentence(server),
                host = host
            )
        })
    }

    /// The state of reading the text in images, for its part of Settings,
    /// worded as `meaning_state` words search by meaning's; none while
    /// nothing reads.
    pub(crate) fn reading_state(&self) -> Option<(Color32, String, String)> {
        if self.cfg.text_reader() == crate::config::TextReader::Off {
            return None;
        }
        Some(match &self.read_state {
            ReadState::NotYet => (
                Color32::GRAY,
                t!("settings-read-chip-on"),
                t!("settings-read-not-yet"),
            ),
            ReadState::Works => (
                GREEN,
                t!("settings-read-chip-working"),
                t!("settings-read-works"),
            ),
            ReadState::Failed(_) => (
                RED,
                t!("settings-meaning-chip-not-working"),
                t!("settings-read-failing"),
            ),
        })
    }

    /// The status bar's hint: the search model's full name, when there is
    /// one, why search by meaning doesn't work, or that a click sets it up.
    fn model_tip(&self) -> String {
        if self.search_retry.is_some() {
            return t!("status-model-failing-tip");
        }
        let on = self.cfg.search_engine == SearchEngine::Server;
        if let Some(error) = self.search_error.as_ref().filter(|_| on) {
            return error.text.clone();
        }
        if !on && matches!(self.backend, BackendState::Off) {
            return t!("list-set-up-meaning");
        }
        match self.search_model_names() {
            Some((_, server, id)) if matches!(self.backend, BackendState::Ready { .. }) => {
                t!(
                    "status-model-tip-named",
                    model = bidi::isolate(&id),
                    server = server
                )
            }
            _ => t!("status-model-tip"),
        }
    }

    pub(super) fn status_bar(&mut self, ui: &mut Ui) {
        let recording = self.flags.enabled.load(Ordering::SeqCst);
        let panel = ui.visuals().panel_fill;
        // While recording is paused, the bar is tinted amber, so the state
        // can't be missed.
        let fill = if recording {
            panel
        } else {
            theme::paused_bar(panel, ui.visuals().dark_mode)
        };
        let bar = egui::Panel::bottom("status")
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .inner_margin(Margin::symmetric(space::LARGE as i8, STATUS_BAR_DOWN as i8))
                    .fill(fill),
            )
            .show(ui, |ui| {
                let group = self.group();
                if !group.is_empty() {
                    self.group_bar(ui, &group);
                    return;
                }
                row(ui, |ui| {
                    let weak = ui.visuals().weak_text_color();
                    // The recording button comes last, at the far end; an
                    // error before it leaves it its room.
                    let gap = ui.spacing().item_spacing.x;
                    let button = recording_label(ui, recording).2.x + gap;
                    // No counts here: the filters and the result count beside
                    // the sort menu say how many.
                    let (dot, text) = self.model_status();
                    let color = if dot == Color32::GRAY {
                        weak
                    } else {
                        text_shade(dot, ui.visuals().dark_mode)
                    };
                    let job = pill_job(&text, size::SMALL, color, None);
                    // The dot has the state's color, as the words do.
                    let r = tip(
                        icons::state_pill(ui, Icon::Dot, job, color),
                        &self.model_tip(),
                    );
                    if r.clicked() {
                        if self.search_retry.is_some() {
                            self.run(Command::TrySearchAgain);
                        } else {
                            self.open_settings(SettingsPage::Search);
                        }
                    }
                    let prev = self.win.previous.load(Ordering::SeqCst);
                    if paste::exists(prev) {
                        self.paint_target_badge(ui, prev, f32::INFINITY);
                    }
                    if self.queue > 0 {
                        let total = self.queue_total.max(self.queue);
                        let done = total - self.queue;
                        slow_spinner(ui, 11.0, Some(weak));
                        ui.label(txt(
                            &t!("status-indexing", done = done, total = total),
                            size::SMALL,
                            Some(weak),
                        ));
                        ui.add(
                            egui::ProgressBar::new(done as f32 / total as f32)
                                .desired_width(90.0)
                                .desired_height(6.0),
                        );
                    }
                    if self.imports_running > 0 {
                        slow_spinner(ui, 11.0, Some(weak));
                        ui.label(txt(
                            &t!("status-adding-files", count = self.imported.len()),
                            size::SMALL,
                            Some(weak),
                        ));
                    }
                    if let Some(stage) = self.backup_stage() {
                        let text = match stage {
                            BackupStage::Saving { done, total } => {
                                t!("status-backup-saving", done = done, total = total)
                            }
                            BackupStage::Checking => t!("status-backup-checking"),
                            BackupStage::Restoring { done, total } => {
                                t!("status-backup-restoring", done = done, total = total)
                            }
                        };
                        slow_spinner(ui, 11.0, Some(weak));
                        ui.label(txt(&text, size::SMALL, Some(weak)));
                    }
                    if !self.status.is_empty() {
                        ui.label(txt(&self.status, size::SMALL, Some(weak)));
                    }
                    if self.recording_stopped {
                        let text = t!("status-recording-stopped");
                        let r = icons::chip(ui, Icon::Warning, &text, RED).interact(Sense::click());
                        set_name(&r, &text);
                        if tip(r, &t!("status-recording-stopped-tip")).clicked() {
                            self.run(Command::StartRecordingAgain);
                        }
                    }
                    // A global shortcut that doesn't work must be visible here
                    // too, not only in Settings.
                    if let Some(keys) = self.hotkey.conflicts.first().cloned() {
                        let amber = text_shade(AMBER, ui.visuals().dark_mode);
                        icons::glyph(ui, Icon::Warning, 13.0, amber);
                        let text = t!("status-shortcut-taken", keys = keys);
                        let r = ui.add(
                            egui::Label::new(txt(&text, size::SMALL, Some(amber)))
                                .sense(Sense::click()),
                        );
                        if tip(r, &t!("status-open-shortcut-settings")).clicked() {
                            self.open_settings(SettingsPage::Shortcuts);
                        }
                    }
                    if let Some((e, _)) = &self.error {
                        let red = text_shade(RED, ui.visuals().dark_mode);
                        icons::glyph(ui, Icon::Warning, 13.0, red);
                        let room = ui.available_width() - gap - button;
                        let r = cut_line(ui, e, room.max(0.0), size::SMALL, red, Sense::click());
                        if tip(r, &t!("status-dismiss-error")).clicked() {
                            self.error = None;
                        }
                    }
                    let start = ui.min_rect();
                    let end = far(ui, |ui| {
                        if recording_button(ui, recording).clicked() {
                            self.set_recording(!recording);
                        }
                        ui.min_rect()
                    });
                    // The main keys in the middle of the bar, or of the room
                    // the parts at either end leave.
                    let free = if i18n::rtl() {
                        egui::Rangef::new(end.right(), start.left())
                    } else {
                        egui::Rangef::new(start.right(), end.left())
                    };
                    let can_paste = paste::exists(self.win.previous.load(Ordering::SeqCst));
                    let mut hints = BarHints::new(&self.cfg.keys, can_paste);
                    if self.results.is_empty() && self.weaker.is_empty() {
                        // Nothing to paste or copy: only F1, the last.
                        hints.hints.drain(..hints.hints.len() - 1);
                    }
                    let line = Rect::from_x_y_ranges(ui.max_rect().x_range(), start.y_range());
                    hints.paint(ui, line, free.shrink(BAR_HINTS_GAP));
                });
            });
        // A thin line between the items and the bar: the items go on under it.
        let rect = bar.response.rect;
        ui.painter().hline(
            rect.x_range(),
            rect.top() + 0.5,
            Stroke::new(1.0, line_color(ui.visuals().dark_mode)),
        );
    }

    /// While several items are selected, the status bar holds what can be
    /// done to them all, each with its key, in the order of their menu, with
    /// Delete apart. A window too narrow for the words shows the icons
    /// alone; their tips name them.
    fn group_bar(&mut self, ui: &mut Ui, group: &[u64]) {
        let k = self.cfg.keys.clone();
        let v = ui.visuals().clone();
        let all_pinned = group
            .iter()
            .all(|&id| self.library.get(id).is_some_and(|it| it.pinned));
        let (mut command, mut tags, mut clear) = (None, None, false);
        let count = t!("group-selected", count = group.len());
        let count = selected_count(ui, &count, v.strong_text_color());
        // How wide the bar was when it last had its words.
        let words_id = egui::Id::unique("group-bar-words");
        let room = ui.available_width();
        let words_need = ui.data(|d| d.get_temp::<f32>(words_id)).unwrap_or(0.0);
        let has_words = words_need <= room;
        let mut needed = 0.0;
        // As tall as the pills from the start, so the count sits on their line.
        row_of(ui, icons::pill_height(count.size().y), |ui| {
            ui.label(count);
            ui.add_space(space::MEDIUM);
            let button_with_tip = |ui: &mut Ui,
                                   icon: Icon,
                                   (text, tip_text): (&str, &str),
                                   keys: &str,
                                   color: Color32| {
                let name = hint(tip_text, keys);
                if !has_words {
                    let size = Vec2::splat(icons::pill_height(size::SMALL));
                    return icon_button_ex(ui, icon, &name, size, 14.0, None, Some(color))
                        .clicked();
                }
                let job = pill_job(text, size::SMALL, color, None);
                tip(icons::state_pill(ui, icon, job, color), &name).clicked()
            };
            let button = |ui: &mut Ui, icon: Icon, text: &str, keys: &str, color: Color32| {
                button_with_tip(ui, icon, (text, text), keys, color)
            };
            let plain = v.text_color();
            // The three ways take the items in the order the rows' numbers
            // show; these two say so.
            let (paste, paste_tip) = (t!("group-paste"), t!("group-paste-tip"));
            let paste = (paste.as_str(), paste_tip.as_str());
            // Paste first, as Enter does, when there is a program to paste
            // into.
            if paste::exists(self.win.previous.load(Ordering::SeqCst))
                && button_with_tip(ui, Icon::Clipboard, paste, &k.paste, plain)
            {
                command = Some(Command::CopyTogether(self.group_as_selected(), Paste::Yes));
            }
            let order_keys = &self.cfg.paste_order_hotkey;
            let numbered = Icon::TextNumberListLtr;
            if button(ui, numbered, &t!("group-order"), order_keys, plain) {
                command = Some(Command::PasteInOrder(self.group_as_selected()));
            }
            let (copy, copy_tip) = (t!("group-copy"), t!("group-copy-tip"));
            let copy = (copy.as_str(), copy_tip.as_str());
            if button_with_tip(ui, Icon::Copy, copy, &k.copy_only, plain) {
                command = Some(Command::CopyTogether(self.group_as_selected(), Paste::No));
            }
            let pin = if all_pinned {
                t!("group-unpin")
            } else {
                t!("group-pin")
            };
            if button(ui, Icon::Pin, &pin, &k.pin, plain) {
                command = Some(Command::PinGroup(group.to_vec()));
            }
            if button(ui, Icon::Tag, &t!("group-tag"), &k.tag, plain) {
                self.group_tag = Some(String::new());
            }
            ui.add_space(space::LARGE);
            let red = text_shade(RED, v.dark_mode);
            if button(ui, Icon::Delete, &t!("group-delete"), &k.delete, red) {
                command = Some(Command::DeleteGroup(group.to_vec()));
            }
            if let Some(text) = self.group_tag.as_mut() {
                // Open until Enter adds the tags, or Esc or another
                // selection closes it, so it keeps the keyboard.
                let id = egui::Id::unique("group-tag");
                let enter =
                    ui.memory(|m| m.has_focus(id)) && ui.input(|i| i.key_pressed(Key::Enter));
                let hint_text = t!("details-tag-hint");
                let r = ui.add(
                    Field::singleline(text)
                        .id(id)
                        .hint_text(txt(&hint_text, size::SMALL, None))
                        .desired_width(150.0)
                        .font(FontId::proportional(size::SMALL)),
                );
                set_name(&r, &hint_text);
                r.request_focus();
                if enter && !text.trim().is_empty() {
                    tags = Some(text.clone());
                }
            }
            let before_link = ui.min_rect().width();
            far(ui, |ui| {
                let link = ui.link(txt(&t!("group-clear"), size::SMALL, None));
                needed = before_link + ui.spacing().item_spacing.x + link.rect.width();
                clear = tip(link, &hint(&t!("group-clear"), "Escape")).clicked();
            });
        });
        if has_words && self.group_tag.is_none() && (needed - words_need).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(words_id, needed));
            if needed > room {
                ui.ctx()
                    .request_discard("the bar has no room for its words");
            }
        }
        if let Some(command) = command {
            self.run(command);
        }
        if let Some(tags) = tags {
            self.tag_group(&tags);
        }
        if clear {
            self.clear_marks();
        }
    }
}

/// The room above and below the status bar's content.
const STATUS_BAR_DOWN: f32 = 6.0;

/// Between two of the status bar's key hints, and between them and the
/// bar's other parts.
const BAR_HINTS_GAP: f32 = space::LARGE;

/// The main keys in the status bar, each with its word, as the popup's
/// hint line shows them. They are no buttons: F1 shows every key.
struct BarHints {
    /// From the reading start; the first gives way first.
    hints: Vec<(String, String)>,
}

impl BarHints {
    /// With a program to paste into, the paste key; then the copy key and
    /// F1. A key switched off in Settings is left out with its word.
    fn new(keys: &crate::config::Keys, can_paste: bool) -> Self {
        let paste = (can_paste && !keys.paste.trim().is_empty())
            .then(|| (keys.paste.clone(), t!("status-key-paste")));
        let rest = [
            (keys.copy_only.clone(), t!("status-key-copy")),
            ("F1".to_string(), t!("status-key-all")),
        ]
        .into_iter()
        .filter(|(keys, _)| !keys.trim().is_empty());
        Self {
            hints: paste.into_iter().chain(rest).collect(),
        }
    }

    /// Paints the hints on one line, centred in `line` when they fit there
    /// between the ends of `free`, else centred in `free`: all of them, or
    /// as many as fit, F1 the last to go. How many it painted.
    fn paint(&self, ui: &Ui, line: Rect, free: egui::Rangef) -> usize {
        let laid = KeyHints::new(ui, &self.hints, line.width());
        let widths = laid.widths();
        for first in 0..widths.len() {
            let shown = &widths[first..];
            let total = shown.iter().sum::<f32>() + BAR_HINTS_GAP * (shown.len() - 1) as f32;
            let centred_at =
                |middle: f32| egui::Rangef::new(middle - total / 2.0, middle + total / 2.0);
            let fits = |across: &egui::Rangef| across.min >= free.min && across.max <= free.max;
            let places = [line.center().x, free.center()].map(centred_at);
            let Some(across) = places.into_iter().find(fits) else {
                continue;
            };
            let within = Rect::from_x_y_ranges(across, line.y_range());
            let mut x = 0.0;
            for (n, width) in widths.iter().enumerate().skip(first) {
                laid.paint(ui.painter(), within, n, x, line.center().y);
                x += width + BAR_HINTS_GAP;
            }
            return shown.len();
        }
        0
    }
}

/// How big the recording button's icon is.
const RECORDING_ICON: f32 = 14.0;

/// The room at the recording button's sides.
const RECORDING_PAD: f32 = 10.0;

/// The recording button at the status bar's far end: Pause, quiet, while
/// recording; Resume, filled amber, while it is paused. Its tip and the
/// name screen readers hear say it in full: Pause recording, Resume
/// recording.
fn recording_button(ui: &mut Ui, recording: bool) -> egui::Response {
    let (name, galley, size) = recording_label(ui, recording);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    let v = ui.visuals();
    let p = ui.painter();
    let round = CornerRadius::same(radius::MEDIUM);
    let (icon, color) = if recording {
        // The bar's own text, with a fill only under the pointer.
        if resp.is_pointer_button_down_on() {
            p.rect_filled(rect, round, v.widgets.active.weak_bg_fill);
        } else if resp.hovered() {
            p.rect_filled(rect, round, v.widgets.hovered.weak_bg_fill);
        }
        (Icon::Pause, v.text_color())
    } else {
        p.rect_filled(rect, round, button_fill(AMBER));
        if resp.hovered() {
            p.rect_filled(rect, round, theme::lit(resp.is_pointer_button_down_on()));
        }
        (Icon::Play, Color32::WHITE)
    };
    let inner = rect.shrink2(Vec2::new(RECORDING_PAD, 0.0));
    icons::paint_icon_text(p, inner, icon, RECORDING_ICON, galley, color);
    tip(resp, &name)
}

/// The recording button's name in full, its short word laid out, and its
/// size: as tall as the bar's pills in both states, so the bar keeps its
/// height.
fn recording_label(ui: &Ui, recording: bool) -> (String, std::sync::Arc<egui::Galley>, Vec2) {
    let (name, word) = if recording {
        (t!("status-pause-recording"), t!("status-pause"))
    } else {
        (t!("status-resume-recording"), t!("status-resume"))
    };
    let label = txt(&word, size::SMALL, None);
    let (galley, inner) = icons::icon_text_size(ui, &label, size::SMALL, RECORDING_ICON);
    let height = icons::pill_height(galley.size().y);
    (
        name,
        galley,
        Vec2::new(inner.x + 2.0 * RECORDING_PAD, height),
    )
}

/// The count of selected items in SemiBold, set like the pills' labels so it
/// sits on their line: a plain label's letters sit a point lower in its box.
fn selected_count(ui: &Ui, text: &str, color: Color32) -> std::sync::Arc<egui::Galley> {
    let mut job = pill_job(text, size::SMALL, color, None);
    for section in &mut job.sections {
        section.format.font_id = semibold(size::SMALL);
    }
    ui.fonts_mut(|f| f.layout_job(job))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The status bar's hints painted in a bar 1000 points wide, with the
    /// room `free` between its other parts: how many were painted, and the
    /// texts drawn with where they are.
    fn bar_hints_drawn(hints: &BarHints, free: egui::Rangef) -> (usize, Vec<(String, Rect)>) {
        let ctx = egui::Context::default();
        add_fonts(&ctx);
        // The fonts apply from the next frame.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let line = Rect::from_min_size(Pos2::new(16.0, 6.0), Vec2::new(1000.0, 26.0));
        let mut painted = 0;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            painted = hints.paint(ui, line, free);
        });
        output.textures_delta.clear();
        let texts = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some((
                    text.galley.text().to_string(),
                    text.galley.rect.translate(text.pos.to_vec2()),
                )),
                _ => None,
            })
            .collect();
        (painted, texts)
    }

    /// With a program to paste into: Enter and paste, the copy key and
    /// copy, F1 and all shortcuts, centred in the bar, on one line.
    #[test]
    fn the_main_keys_sit_in_the_middle_of_the_status_bar() {
        let keys = crate::config::Keys::default();
        let hints = BarHints::new(&keys, true);
        let words: Vec<&str> = hints.hints.iter().map(|(_, w)| w.as_str()).collect();
        assert_eq!(words, ["paste", "copy", "all shortcuts"]);
        let (painted, texts) = bar_hints_drawn(&hints, egui::Rangef::new(200.0, 800.0));
        assert_eq!(painted, 3, "{texts:?}");
        let left = texts
            .iter()
            .map(|(_, r)| r.left())
            .fold(f32::INFINITY, f32::min);
        let right = texts.iter().map(|(_, r)| r.right()).fold(0.0, f32::max);
        // The texts' ends are a cap's room in from the hints' ends, at
        // most.
        let middle = (left + right) / 2.0;
        assert!(
            (middle - 516.0).abs() <= 8.0,
            "{left} to {right}: {texts:?}"
        );
        let top = texts[0].1.center().y;
        assert!(texts.iter().all(|(_, r)| (r.center().y - top).abs() <= 2.0));
        assert!(texts.iter().any(|(text, _)| text == "F1"));
        // Without a program to paste into, copy and F1 only.
        let hints = BarHints::new(&keys, false);
        let words: Vec<&str> = hints.hints.iter().map(|(_, w)| w.as_str()).collect();
        assert_eq!(words, ["copy", "all shortcuts"]);
    }

    /// Where the bar's middle isn't free, the hints go to the middle of the
    /// free room. In a narrow room the paste hint goes first, then copy, and
    /// F1 last.
    #[test]
    fn the_hints_give_way_to_the_bar_s_other_parts() {
        let hints = BarHints::new(&crate::config::Keys::default(), true);
        let (all, _) = bar_hints_drawn(&hints, egui::Rangef::new(200.0, 800.0));
        assert_eq!(all, 3);
        // All of them fit beside the bar's middle.
        let (painted, texts) = bar_hints_drawn(&hints, egui::Rangef::new(500.0, 950.0));
        assert_eq!(painted, 3, "{texts:?}");
        assert!(texts
            .iter()
            .all(|(_, r)| r.left() >= 500.0 && r.right() <= 950.0));
        // Room for copy and F1 only, then for F1.
        let (painted, texts) = bar_hints_drawn(&hints, egui::Rangef::new(410.0, 630.0));
        assert_eq!(painted, 2, "{texts:?}");
        assert!(!texts.iter().any(|(text, _)| text == "paste"), "{texts:?}");
        let (painted, texts) = bar_hints_drawn(&hints, egui::Rangef::new(410.0, 550.0));
        assert_eq!(painted, 1, "{texts:?}");
        assert!(texts.iter().any(|(text, _)| text == "F1"), "{texts:?}");
        // Room for none: an error fills the bar.
        let (painted, texts) = bar_hints_drawn(&hints, egui::Rangef::new(500.0, 540.0));
        assert_eq!(painted, 0);
        assert!(texts.is_empty(), "{texts:?}");
    }

    /// The copy key is the one set in Settings; switched off, it is left
    /// out with its word.
    #[test]
    fn the_copy_hint_follows_the_setting() {
        let mut keys = crate::config::Keys {
            copy_only: "Ctrl+Shift+C".into(),
            ..Default::default()
        };
        let hints = BarHints::new(&keys, false);
        assert_eq!(
            hints.hints[0],
            ("Ctrl+Shift+C".to_string(), t!("status-key-copy"))
        );
        let (_, texts) = bar_hints_drawn(&hints, egui::Rangef::new(200.0, 800.0));
        let drawn: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        for cap in ["Ctrl", "Shift", "C", "F1"] {
            assert!(drawn.contains(&cap), "{cap} in {drawn:?}");
        }
        keys.copy_only.clear();
        let hints = BarHints::new(&keys, false);
        assert_eq!(hints.hints, [("F1".to_string(), t!("status-key-all"))]);
    }

    /// Where each text that `add` paints has its baseline, in points from
    /// the top, at `scale` pixels per point.
    fn baselines(scale: f32, add: impl Fn(&mut Ui)) -> Vec<f32> {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(scale);
        add_fonts(&ctx);
        // The bundled fonts apply from the second frame.
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| add(ui));
        output.textures_delta.clear();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| add(ui));
        output.textures_delta.clear();
        assert_eq!(ctx.pixels_per_point(), scale);
        output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => {
                    let row = text.galley.rows.first()?;
                    let glyph = row.row.glyphs.first()?;
                    Some(text.pos.y + row.pos.y + glyph.pos.y)
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_selected_count_sits_on_the_line_of_the_buttons() {
        for scale in [1.0, 1.25] {
            let lines = baselines(scale, |ui| {
                let color = ui.visuals().text_color();
                let count = selected_count(ui, "2 selected", color);
                row_of(ui, icons::pill_height(count.size().y), |ui| {
                    ui.label(count);
                    let job = pill_job("Pin", size::SMALL, color, None);
                    icons::pill(ui, Icon::Pin, job, color, false);
                });
            });
            assert_eq!(lines.len(), 2, "two texts at {scale} pixels per point");
            assert_eq!(lines[0], lines[1], "at {scale} pixels per point");
        }
    }

    /// The recording button in one frame of `ctx` with `events`: where it
    /// is, the texts drawn, and the names screen readers hear for buttons.
    fn recording_drawn(
        ctx: &egui::Context,
        recording: bool,
        events: Vec<egui::Event>,
    ) -> (Rect, Vec<String>, Vec<String>) {
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut rect = Rect::NOTHING;
        let mut output = ctx.run_ui(input, |ui| rect = recording_button(ui, recording).rect);
        output.textures_delta.clear();
        let texts = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text.galley.text().to_string()),
                _ => None,
            })
            .collect();
        let names = output
            .platform_output
            .accesskit_update
            .iter()
            .flat_map(|update| &update.nodes)
            .filter(|(_, node)| node.role() == egui::accesskit::Role::Button)
            .filter_map(|(_, node)| node.label().map(str::to_string))
            .collect();
        (rect, texts, names)
    }

    /// The recording button shows a short word: Pause while recording,
    /// Resume while paused. Screen readers and its tip name it in full.
    fn check_the_recording_button() {
        let ctx = egui::Context::default();
        add_fonts(&ctx);
        ctx.enable_accesskit();
        ctx.all_styles_mut(|s| s.interaction.tooltip_delay = 0.0);
        // The fonts apply from the next frame.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        // A text as drawn: Arabic in display order.
        let drawn =
            |text: &str| bidi::job(text, FontId::proportional(size::SMALL), Color32::WHITE).text;
        for (recording, word, name) in [
            (true, t!("status-pause"), t!("status-pause-recording")),
            (false, t!("status-resume"), t!("status-resume-recording")),
        ] {
            let (rect, texts, names) = recording_drawn(&ctx, recording, Vec::new());
            assert_eq!(texts, [drawn(&word)], "{recording}");
            assert_eq!(names, std::slice::from_ref(&name), "{recording}");
            // The pointer on it shows its tip.
            let at = vec![egui::Event::PointerMoved(rect.center())];
            recording_drawn(&ctx, recording, at);
            let (_, texts, _) = recording_drawn(&ctx, recording, Vec::new());
            assert!(texts.contains(&drawn(&name)), "{recording}: {texts:?}");
            // The pointer goes.
            recording_drawn(&ctx, recording, vec![egui::Event::PointerGone]);
        }
    }

    crate::test_ui::arabic_test_pair!(
        the_recording_button_says_pause_and_names_itself_in_full,
        the_recording_button_says_pause_and_names_itself_in_full_right_to_left,
        the_recording_button_says_pause_and_names_itself_in_full_in_arabic,
        check_the_recording_button
    );

    #[test]
    fn a_model_file_shows_by_its_name() {
        assert_eq!(
            short_model_name(r"C:\models\embeddinggemma-2-UD-Q4_K_XL.gguf"),
            "embeddinggemma-2-UD-Q4_K_XL.gguf"
        );
        assert_eq!(short_model_name("/models/nomic.gguf"), "nomic.gguf");
        assert_eq!(
            short_model_name("openai/text-embedding-3-small"),
            "openai/text-embedding-3-small"
        );
        assert_eq!(short_model_name("bge-small-en-v1.5"), "bge-small-en-v1.5");
    }
}
