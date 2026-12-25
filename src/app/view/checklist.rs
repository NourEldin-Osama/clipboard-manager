//! The getting-started checklist for new installs (D53): steps that tick
//! themselves as they are done, some with a link that does them. It shows
//! in the empty list, then above the rows, until the steps that aren't
//! optional are done or it is closed; then it is gone for good.

use super::*;
use crate::config::SearchEngine;

/// What the link beside a step does.
#[derive(Clone, Copy, PartialEq)]
enum StepLink {
    StartAtSignIn,
    WinV,
    /// Search by meaning: turned on here when a model server was found on
    /// this PC, else set up in Settings.
    Meaning,
}

struct Step {
    is_done: bool,
    text: String,
    link: Option<StepLink>,
}

impl App {
    /// The steps in order; the last one is optional.
    fn checklist_steps(&self) -> Vec<Step> {
        let items = self.library.items();
        let paste = match self.opening_keys() {
            Some(keys) => t!("checklist-paste", keys = keys),
            None => t!("checklist-paste-no-key"),
        };
        let step = |is_done: bool, text: String, link: Option<StepLink>| Step {
            is_done,
            text,
            link,
        };
        let mut steps = vec![
            step(!items.is_empty(), t!("checklist-copy"), None),
            step(self.cfg.checklist.pasted, paste, None),
            step(items.iter().any(|it| it.pinned), t!("checklist-pin"), None),
            // Without it, nothing is recorded after a restart until the app
            // is opened by hand.
            step(
                self.cfg.start_at_login,
                t!("checklist-start-at-sign-in"),
                Some(StepLink::StartAtSignIn),
            ),
        ];
        if cfg!(windows) {
            steps.push(step(
                self.cfg.win_v,
                t!("checklist-win-v"),
                Some(StepLink::WinV),
            ));
        }
        steps.push(step(
            self.cfg.search_engine != SearchEngine::Off,
            t!("checklist-meaning"),
            Some(StepLink::Meaning),
        ));
        steps
    }

    /// The keys that open a window to paste from: the popup's, else the
    /// full window's; without either, the window is opened some other way.
    pub(super) fn opening_keys(&self) -> Option<&str> {
        [&self.cfg.popup_hotkey, &self.cfg.window_hotkey]
            .into_iter()
            .map(|keys| keys.trim())
            .find(|keys| !keys.is_empty())
    }

    /// Closes the checklist for good.
    fn close_checklist(&mut self) {
        self.cfg.checklist.closed = true;
        self.save_config();
    }

    /// The checklist as a card as wide as `ui`, while it is open.
    pub(super) fn checklist(&mut self, ui: &mut Ui) {
        if self.cfg.checklist.closed {
            return;
        }
        let steps = self.checklist_steps();
        let is_optional = |step: &Step| step.link == Some(StepLink::Meaning);
        let mut needed = steps.iter().filter(|step| !is_optional(step));
        if needed.all(|step| step.is_done) {
            self.close_checklist();
            return;
        }
        let v = ui.visuals().clone();
        let (mut close, mut clicked) = (false, None);
        // A model server on this PC with a search model turns it on in one
        // click; without one, Set up opens Settings.
        let has_meaning = self.cfg.search_engine != SearchEngine::Off;
        let found = if has_meaning {
            None
        } else {
            self.settings
                .local_servers
                .look(ui.ctx(), &self.cfg.programs_off);
            self.settings.local_servers.found.iter().find_map(|server| {
                let model = server
                    .models
                    .iter()
                    .find(|m| crate::catalog::is_search_model(m))?;
                let saved = self
                    .cfg
                    .servers
                    .iter()
                    .any(|s| crate::net::same_place(&s.base_url, &server.base_url));
                (!saved).then(|| (server.clone(), model.clone()))
            })
        };
        Frame::new()
            .fill(v.extreme_bg_color)
            .corner_radius(CornerRadius::same(radius::LARGE))
            .inner_margin(Margin::symmetric(space::LARGE as i8, space::MEDIUM as i8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                row(ui, |ui| {
                    ui.label(title_txt(&t!("checklist-title"), size::BODY, None));
                });
                ui.add_space(space::TINY);
                for step in &steps {
                    step_row(ui, step.is_done, |ui| {
                        let color = if step.is_done {
                            v.weak_text_color()
                        } else {
                            v.text_color()
                        };
                        let Some(link) = step.link.filter(|_| !step.is_done) else {
                            step_text(ui, &step.text, color);
                            return;
                        };
                        let server = found.as_ref().filter(|_| link == StepLink::Meaning);
                        let text = match server {
                            Some((server, _)) => t!(
                                "checklist-meaning-found",
                                server = bidi::isolate(server.kind.name())
                            ),
                            None => step.text.clone(),
                        };
                        step_text(ui, &text, color);
                        // Search by meaning without a server found is set up
                        // in Settings.
                        let words = if link == StepLink::Meaning && server.is_none() {
                            t!("checklist-set-up")
                        } else {
                            t!("checklist-turn-on")
                        };
                        // Whole on one line, never "Turn" and "on" on two.
                        let whole_words = words.replace(' ', "\u{a0}");
                        let shown = ui.link(txt(&whole_words, size::CONTROL, None));
                        // Read out with what it turns on.
                        set_name(&shown, &format!("{words}: {text}"));
                        if shown.clicked() {
                            clicked = Some(link);
                        }
                    });
                }
                row(ui, |ui| {
                    far(ui, |ui| {
                        let link = txt(&t!("checklist-close"), size::SMALL, None);
                        close = ui.link(link).clicked();
                    });
                });
            });
        let mut cfg = self.cfg.clone();
        match (clicked, found) {
            (Some(StepLink::StartAtSignIn), _) => cfg.start_at_login = true,
            (Some(StepLink::WinV), _) => cfg.win_v = true,
            (Some(StepLink::Meaning), Some((server, model))) => {
                crate::app::settings::use_found(&mut cfg, &server, &model, true);
            }
            (Some(StepLink::Meaning), None) => self.open_settings(SettingsPage::Search),
            (None, _) => {}
        }
        if cfg != self.cfg {
            self.apply_settings(cfg, ui.ctx(), false);
            // Win+V may ask to restart Explorer, in the full window.
            if clicked == Some(StepLink::WinV) && self.win.is_popup_open() {
                self.win.show_full();
            }
        }
        if close {
            self.close_checklist();
        }
    }

    /// The checklist above the rows or cards, `offset` from the left and
    /// `width` wide, as they are, while it is open and nothing is searched.
    pub(super) fn checklist_above(&mut self, ui: &mut Ui, offset: f32, width: f32) {
        if self.cfg.checklist.closed || !self.list.query.trim().is_empty() {
            return;
        }
        ui.horizontal(|ui| {
            // No gap before the card, but the usual gaps inside it.
            let gap = ui.spacing().item_spacing.x;
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(offset);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.set_width(width);
                self.checklist(ui);
            });
        });
        ui.add_space(space::SMALL);
    }
}

/// A step: its mark, then what `add` puts in a column of its own, so a
/// second line starts under the first, not under the mark.
fn step_row(ui: &mut Ui, is_done: bool, add: impl FnOnce(&mut Ui)) {
    row(ui, |ui| {
        step_mark(ui, is_done);
        ui.add_space(space::TINY);
        row_wrapped(ui, add);
    });
}

/// What a step says, on one line with room for its link beside it, or on
/// as many as it needs, with the link under them.
fn step_text(ui: &mut Ui, text: &str, color: Color32) {
    let font = FontId::proportional(size::CONTROL);
    let line = line_galley(ui, text, font.clone(), color);
    if line.size().x <= ui.available_width() {
        lbl(ui, text, size::CONTROL, color);
    } else {
        bidi::paragraph(ui, text, font, color);
    }
}

/// A step's mark: a check in the accent color when done, an empty ring when
/// not.
fn step_mark(ui: &mut Ui, done: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
    let p = ui.painter();
    if done {
        p.circle_filled(rect.center(), 9.0, button_fill(accent()));
        let check = Rect::from_center_size(rect.center(), Vec2::splat(12.0));
        icons::paint(p, check, Icon::Check, Color32::WHITE);
    } else {
        let ring = ui.visuals().weak_text_color().gamma_multiply(0.7);
        p.circle_stroke(rect.center(), 8.0, Stroke::new(1.5, ring));
    }
}
