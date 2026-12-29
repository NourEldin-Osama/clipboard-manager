//! Settings, Shortcuts: global and in-app keys, with the recorder.

use super::*;

/// Picks one shortcut out of the settings.
pub(super) type KeyField = fn(&mut Config) -> &mut String;

impl App {
    pub(super) fn shortcuts_page(&mut self, ui: &mut Ui, d: &mut Config, apply_keys: &mut bool) {
        let def = Config::default();
        section(ui, &t!("settings-shortcuts-global"), |ui| {
            self.global_shortcuts(ui, d, &def, apply_keys);
        });
        section(ui, &t!("settings-shortcuts-local"), |ui| {
            self.local_shortcuts(ui, d, &def);
        });
        section(ui, &t!("settings-shortcuts-fixed"), |ui| {
            short_rows(ui, fixed_keys);
        });
        section(ui, &t!("settings-pasting"), |ui| {
            setting_for(
                ui,
                &t!("settings-hide-window"),
                &t!("settings-hide-window-hint"),
                "",
                &mut d.minimize_after_copy,
                def.minimize_after_copy,
                toggle,
            );
        });
    }

    /// The shortcuts that work in every program.
    fn global_shortcuts(
        &mut self,
        ui: &mut Ui,
        d: &mut Config,
        def: &Config,
        apply_keys: &mut bool,
    ) {
        let globals: [(ShortcutField, String, String, KeyField); 4] = [
            (
                ShortcutField::Popup,
                t!("settings-shortcut-popup"),
                t!("settings-shortcut-popup-hint"),
                |c| &mut c.popup_hotkey,
            ),
            (
                ShortcutField::Window,
                t!("settings-shortcut-window"),
                t!("settings-shortcut-window-hint"),
                |c| &mut c.window_hotkey,
            ),
            (
                ShortcutField::IgnoreNext,
                t!("settings-shortcut-ignore"),
                t!("settings-shortcut-ignore-hint"),
                |c| &mut c.ignore_next_hotkey,
            ),
            (
                ShortcutField::PasteOrder,
                t!("settings-shortcut-order"),
                t!("settings-shortcut-order-hint"),
                |c| &mut c.paste_order_hotkey,
            ),
        ];
        let current: Vec<(ShortcutField, String)> = globals
            .iter()
            .map(|(id, _, _, field)| (*id, field(&mut d.clone()).clone()))
            .collect();
        for (id, label, line, field) in globals {
            let default = field(&mut def.clone()).clone();
            let value = field(d);
            let invalid = !value.trim().is_empty() && HotKey::from_str(value.trim()).is_err();
            // Two of these on the same keys: the second can't be registered,
            // which is not another app's doing.
            let twice = !value.trim().is_empty()
                && current
                    .iter()
                    .any(|(other, keys)| *other != id && same_global_keys(keys, value));
            let mut result = shortcut::Recorded::Nothing;
            let reset = setting(ui, &label, &line, "", *value != default, |ui| {
                result = shortcut::recorder(
                    ui,
                    value,
                    self.recording == Some(id),
                    true,
                    &mut self.record_problem,
                );
                if self.recording == Some(id) && std::mem::take(&mut self.scroll_to_recording) {
                    ui.scroll_to_cursor(Some(egui::Align::Center));
                }
                if invalid {
                    icons::chip(ui, Icon::Warning, &t!("settings-shortcut-not-usable"), RED);
                } else if twice {
                    chip(ui, t!("settings-shortcut-used-twice"), AMBER);
                } else if self.hotkey.conflicts.iter().any(|k| k == value.trim()) {
                    chip(ui, t!("settings-shortcut-taken"), RED);
                }
            });
            if reset {
                *value = default;
                *apply_keys = true;
            }
            match result {
                shortcut::Recorded::Started => {
                    // Off while recording, so pressing the current keys doesn't hide the window.
                    self.hotkey.hotkeys = None;
                    self.hotkey.paused = true;
                    self.recording = Some(id);
                }
                shortcut::Recorded::Changed | shortcut::Recorded::Cancelled => {
                    self.recording = None;
                    *apply_keys = true;
                }
                shortcut::Recorded::Nothing => {}
            }
        }
        #[cfg(windows)]
        self.win_v_setting(ui, d, def);
        if let Some(e) = &self.hotkey.error {
            warning(ui, e);
        }
    }

    /// Win+V for the popup (D109): the row, and under it what it still
    /// needs.
    #[cfg(windows)]
    fn win_v_setting(&mut self, ui: &mut Ui, d: &mut Config, def: &Config) {
        setting_for(
            ui,
            &t!("settings-shortcut-win-v"),
            &t!("settings-shortcut-win-v-hint"),
            &t!("settings-shortcut-win-v-help"),
            &mut d.win_v,
            def.win_v,
            toggle,
        );
        // Switched in this frame: it applies at the end of it.
        if !d.win_v || !self.cfg.win_v {
            return;
        }
        let mut restart = false;
        match &self.hotkey.win_v {
            WinV::Waiting { .. } => nested(ui, |ui| {
                plain_setting(ui, &t!("settings-win-v-waiting"), "", "", |ui| {
                    let text = txt(&t!("settings-win-v-restart"), size::CONTROL, None);
                    let button = egui::Button::new(text);
                    restart = ui
                        .add_enabled(!self.hotkey.explorer_restarting, button)
                        .clicked();
                });
            }),
            WinV::Failed(e) => warning(ui, e),
            WinV::Off | WinV::Ready => {}
        }
        // Win+V opens nothing while the app isn't running.
        if !d.start_at_login {
            note(ui, &t!("settings-win-v-start-at-sign-in"));
        }
        if restart {
            self.run(Command::RestartExplorer);
        }
    }

    /// The shortcuts in this window that can be changed, after how to
    /// change one.
    fn local_shortcuts(&mut self, ui: &mut Ui, d: &mut Config, def: &Config) {
        note(ui, &t!("settings-shortcuts-note"));
        let locals: [(ShortcutField, String, String, String, KeyField); 8] = [
            (
                ShortcutField::Paste,
                t!("settings-shortcut-paste"),
                t!("settings-shortcut-paste-hint"),
                t!("settings-shortcut-paste-help"),
                |c| &mut c.keys.paste,
            ),
            (
                ShortcutField::PastePlain,
                t!("settings-shortcut-paste-plain"),
                String::new(),
                String::new(),
                |c| &mut c.keys.paste_plain,
            ),
            (
                ShortcutField::CopyOnly,
                t!("settings-shortcut-copy-only"),
                String::new(),
                String::new(),
                |c| &mut c.keys.copy_only,
            ),
            (
                ShortcutField::Pin,
                t!("settings-shortcut-pin"),
                String::new(),
                String::new(),
                |c| &mut c.keys.pin,
            ),
            (
                ShortcutField::Delete,
                t!("settings-shortcut-delete"),
                String::new(),
                String::new(),
                |c| &mut c.keys.delete,
            ),
            (
                ShortcutField::Tag,
                t!("settings-shortcut-tag"),
                String::new(),
                String::new(),
                |c| &mut c.keys.tag,
            ),
            (
                ShortcutField::View,
                t!("settings-shortcut-view"),
                String::new(),
                String::new(),
                |c| &mut c.keys.view,
            ),
            (
                ShortcutField::Details,
                t!("settings-shortcut-details"),
                String::new(),
                String::new(),
                |c| &mut c.keys.details,
            ),
        ];
        let current: Vec<(ShortcutField, String)> = locals
            .iter()
            .map(|(id, _, _, _, f)| (*id, f(&mut d.clone()).clone()))
            .collect();
        for (id, label, line, details, field) in locals {
            let default = field(&mut def.clone()).clone();
            let value = field(d);
            let clash = !value.is_empty()
                && current
                    .iter()
                    .any(|(other, v)| *other != id && same_keys(v, value));
            let built_in = !value.is_empty() && is_built_in(value);
            let mut result = shortcut::Recorded::Nothing;
            let reset = setting(ui, &label, &line, &details, *value != default, |ui| {
                result = shortcut::recorder(
                    ui,
                    value,
                    self.recording == Some(id),
                    false,
                    &mut self.record_problem,
                );
                if built_in {
                    chip(ui, t!("settings-shortcut-built-in-clash"), AMBER);
                } else if clash {
                    chip(ui, t!("settings-shortcut-used-twice"), AMBER);
                }
            });
            if reset {
                *value = default;
            }
            match result {
                shortcut::Recorded::Started => self.recording = Some(id),
                shortcut::Recorded::Changed | shortcut::Recorded::Cancelled => {
                    self.recording = None
                }
                shortcut::Recorded::Nothing => {}
            }
        }
    }
}

/// The keys built into the window: a short row each, with nothing to
/// change. Neighbours that do the same share a row.
fn fixed_keys(ui: &mut Ui) {
    let built_in = [
        (t!("settings-shortcut-move"), "Up+Down".to_string()),
        (t!("settings-shortcut-move-grid"), "Left+Right".to_string()),
        (
            t!("settings-shortcut-popup-kinds"),
            "Left+Right".to_string(),
        ),
        (t!("settings-shortcut-quick-paste"), t!("quick-paste-keys")),
        (t!("settings-shortcut-delete-plain"), "Delete".to_string()),
        (t!("settings-shortcut-undo-delete"), "Ctrl+Z".to_string()),
        (t!("settings-shortcut-name"), "F2".to_string()),
        (t!("settings-shortcut-new-text"), "Ctrl+N".to_string()),
    ]
    .into_iter()
    .chain(crate::app::view::select_rows())
    .chain([
        (t!("settings-shortcut-menu"), "Shift+F10".to_string()),
        (t!("settings-shortcut-full-screen"), "F11".to_string()),
        (t!("settings-shortcut-keys"), "F1".to_string()),
        (t!("settings-shortcut-escape"), "Escape".to_string()),
    ]);
    for (label, keys) in joined(built_in) {
        plain_setting(ui, &label, "", "", |ui| {
            shortcut::fixed_short(ui, &keys, &t!("settings-shortcut-built-in"))
        });
    }
}

/// `rows` of an action and its keys, neighbours with the same action joined
/// into one with the keys of each.
fn joined(rows: impl Iterator<Item = (String, String)>) -> Vec<(String, Vec<String>)> {
    let mut all: Vec<(String, Vec<String>)> = Vec::new();
    for (label, keys) in rows {
        match all.last_mut() {
            Some((last, shortcuts)) if *last == label => shortcuts.push(keys),
            _ => all.push((label, vec![keys])),
        }
    }
    all
}

/// Whether two of the window's shortcuts are the same keys, however they
/// are written ("shift+ctrl+p" is "Ctrl+Shift+P").
fn same_keys(a: &str, b: &str) -> bool {
    match (shortcut::parse(a), shortcut::parse(b)) {
        (Some(a), Some(b)) => a == b,
        _ => a.trim().eq_ignore_ascii_case(b.trim()),
    }
}

/// `same_keys` for the shortcuts that work in every program.
fn same_global_keys(a: &str, b: &str) -> bool {
    match (HotKey::from_str(a.trim()), HotKey::from_str(b.trim())) {
        (Ok(a), Ok(b)) => a == b,
        _ => a.trim().eq_ignore_ascii_case(b.trim()),
    }
}

/// The keys built into the window, which can't be changed: a shortcut on
/// one of them would never work.
const BUILT_IN_KEYS: [&str; 16] = [
    "Up",
    "Down",
    "Left",
    "Right",
    "Shift+Up",
    "Shift+Down",
    "Shift+Left",
    "Shift+Right",
    "Ctrl+A",
    "Ctrl+N",
    "Ctrl+Z",
    "Shift+F10",
    "F11",
    "F1",
    "F2",
    "Escape",
];

/// Whether `keys` are one of the window's built-in keys, Ctrl+1 to 9
/// included.
fn is_built_in(keys: &str) -> bool {
    let digits = (1..=9).map(|digit| format!("Ctrl+{digit}"));
    BUILT_IN_KEYS
        .iter()
        .map(|keys| keys.to_string())
        .chain(digits)
        .any(|built_in| same_keys(&built_in, keys))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_on_a_built_in_key_is_found() {
        for keys in ["Ctrl+A", "ctrl+z", "F1", "Escape", "Ctrl+5", "Shift+Up"] {
            assert!(is_built_in(keys), "{keys}");
        }
        for keys in [
            "Ctrl+P",
            "Shift+Delete",
            "Alt+Enter",
            "Enter",
            "Ctrl+Shift+A",
        ] {
            assert!(!is_built_in(keys), "{keys}");
        }
    }

    /// Neighbours that do the same share a row, and no key is lost.
    #[test]
    fn neighbours_that_do_the_same_share_a_row() {
        let row = |what: &str, keys: &str| (what.to_string(), keys.to_string());
        let rows = [
            row("one", "Ctrl+A"),
            row("two", "Ctrl+B"),
            row("two", "Ctrl+D"),
            row("three", "Ctrl+E"),
        ];
        let all = joined(rows.clone().into_iter());
        let keys: Vec<String> = all.iter().flat_map(|(_, keys)| keys.clone()).collect();
        assert_eq!(keys, rows.map(|(_, keys)| keys));
        let how_many: Vec<usize> = all.iter().map(|(_, keys)| keys.len()).collect();
        assert_eq!(how_many, [1, 2, 1]);
    }

    /// Each fixed key's row is short, and screen readers hear that its keys
    /// can't be changed.
    #[test]
    fn fixed_keys_are_short_rows_that_say_they_stay() {
        let ctx = crate::test_ui::window();
        let mut card_rect = Rect::NOTHING;
        let mut draw = |ui: &mut Ui| {
            card(ui, |ui| {
                short_rows(ui, fixed_keys);
                card_rect = ui.min_rect();
            });
        };
        let input = egui::RawInput::default();
        crate::test_ui::settings_frame(&ctx, input.clone(), &mut draw);
        let output = crate::test_ui::settings_frame(&ctx, input, &mut draw);
        let update = output.platform_output.accesskit_update.expect("a tree");
        let stays = t!("settings-shortcut-built-in");
        let rows = update
            .nodes
            .iter()
            .filter(|(_, node)| node.value() == Some(stays.as_str()))
            .count();
        assert_eq!(rows, 16);
        assert!(
            (card_rect.height() - 40.0 * rows as f32).abs() < 1.0,
            "{card_rect:?}"
        );
    }

    #[test]
    fn the_same_keys_written_two_ways_are_the_same() {
        assert!(same_keys("Shift+Ctrl+P", "Ctrl+Shift+P"));
        assert!(!same_keys("Ctrl+P", "Ctrl+Shift+P"));
        assert!(same_global_keys("Alt+Shift+V", "shift+alt+v"));
        assert!(!same_global_keys("Alt+V", "Alt+Shift+V"));
    }
}
