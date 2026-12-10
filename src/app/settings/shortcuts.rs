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
        let globals: [(ShortcutField, String, String, KeyField); 3] = [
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
        ];
        for (id, label, line, field) in globals {
            let default = field(&mut def.clone()).clone();
            let value = field(d);
            let invalid = !value.trim().is_empty() && HotKey::from_str(value.trim()).is_err();
            let mut result = shortcut::Recorded::Nothing;
            let reset = setting(ui, &label, &line, "", *value != default, |ui| {
                result = shortcut::recorder(
                    ui,
                    value,
                    self.recording == Some(id),
                    true,
                    &mut self.record_problem,
                );
                if invalid {
                    icons::chip(ui, Icon::Warning, &t!("settings-shortcut-not-usable"), RED);
                } else if self.hotkey_conflicts.iter().any(|k| k == value.trim()) {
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
                    self.hotkeys = None;
                    self.hotkeys_paused = true;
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
        if let Some(e) = &self.hotkey_error {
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
        match &self.win_v {
            WinV::Waiting { .. } => nested(ui, |ui| {
                plain_setting(ui, &t!("settings-win-v-waiting"), "", "", |ui| {
                    let text = txt(&t!("settings-win-v-restart"), size::CONTROL, None);
                    let button = egui::Button::new(text);
                    restart = ui.add_enabled(!self.explorer_restarting, button).clicked();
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

    /// The shortcuts in this window, then the built-in keys.
    fn local_shortcuts(&mut self, ui: &mut Ui, d: &mut Config, def: &Config) {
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
                    .any(|(other, v)| *other != id && v.eq_ignore_ascii_case(value));
            let mut result = shortcut::Recorded::Nothing;
            let reset = setting(ui, &label, &line, &details, *value != default, |ui| {
                result = shortcut::recorder(
                    ui,
                    value,
                    self.recording == Some(id),
                    false,
                    &mut self.record_problem,
                );
                if clash {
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
        let quick = t!("quick-paste-keys");
        for (label, keys) in [
            (t!("settings-shortcut-move"), "Up+Down"),
            (t!("settings-shortcut-move-grid"), "Left+Right"),
            (t!("settings-shortcut-quick-paste"), quick.as_str()),
            (t!("settings-shortcut-menu"), "Shift+F10"),
            (t!("settings-shortcut-full-screen"), "F11"),
            (t!("settings-shortcut-keys"), "F1"),
            (t!("settings-shortcut-escape"), "Escape"),
        ] {
            plain_setting(ui, &label, &t!("settings-shortcut-built-in"), "", |ui| {
                shortcut::fixed(ui, keys)
            });
        }
        note(ui, &t!("settings-shortcuts-note"));
    }
}
