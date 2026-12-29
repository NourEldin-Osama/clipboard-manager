//! Settings, AI & Search: what searches by meaning, how search works and
//! what reads the text in images. The servers they run on have their own
//! page.

use super::*;
use crate::config::{ReadEngine, SearchEngine, Server};

/// The choices for how close a meaning match must be: a minimum similarity each.
fn strictness() -> [(f32, String); 3] {
    [
        (0.0, t!("settings-strictness-any")),
        (0.15, t!("settings-strictness-close")),
        (0.3, t!("settings-strictness-very-close")),
    ]
}

/// Search by meaning turned on and off: its state as a chip after its name,
/// in the state's color (gray while off), and what the state means in a
/// gray line under the name. Screen readers hear both with the switch.
fn meaning_switch(
    ui: &mut Ui,
    engine: &mut SearchEngine,
    (color, words, line): (Color32, String, String),
) {
    card_row(ui, false, |ui| {
        let name = t!("settings-meaning-switch");
        let help = t!("settings-search-engine-help");
        let spoken = t!(
            "settings-meaning-spoken",
            state = words.as_str(),
            line = line.as_str()
        );
        let state = StateChip { color, words };
        let weak = ui.visuals().weak_text_color();
        let under = |ui: &mut Ui| {
            super::bidi::balanced(ui, &line, FontId::proportional(size::SMALL), weak);
        };
        let _ = setting_parts(
            ui,
            &name,
            Some(&state),
            Some(under),
            &help,
            false,
            false,
            |ui| {
                let mut on = *engine == SearchEngine::Server;
                let switch = toggle(ui, &mut on);
                ui.ctx()
                    .accesskit_node_builder(switch.id, |node| node.set_description(spoken));
                if switch.changed() {
                    *engine = if on {
                        SearchEngine::Server
                    } else {
                        SearchEngine::Off
                    };
                }
            },
        );
    });
}

/// Reading's state: a chip in the state's color (gray while nothing was
/// read yet) and a line that says what it means, as a row of the card.
fn reading_state_row(ui: &mut Ui, color: Color32, words: &str, line: &str) {
    card_row(ui, false, |ui| {
        super::view::row_wrapped(ui, |ui| {
            let weak = ui.visuals().weak_text_color();
            let shade = if color == Color32::GRAY {
                weak
            } else {
                text_shade(color, ui.visuals().dark_mode)
            };
            let job = super::view::pill_job(words, size::SMALL, shade, None);
            icons::state_pill(ui, Icon::Dot, job, shade);
            lbl(ui, line, size::SMALL, weak);
        });
    });
}

impl App {
    pub(super) fn search_page(&mut self, ui: &mut Ui, d: &mut Config) {
        let def = Config::default();
        // The models each saved server has, for the model menus (D67).
        self.settings.server_lists.ask(&d.servers, ui.ctx());
        let state = self.meaning_state();
        // Without a search model in use, the ones found on this PC come first.
        let in_use =
            d.search_engine == SearchEngine::Server && d.is_model_for(d.search_model, true);
        self.settings.local_servers.look(ui.ctx(), &d.programs_off);
        let failing = state.0 == RED;
        // The model programs show in one section only: search's first.
        let mut programs_shown = false;
        section(ui, &t!("settings-meaning-section"), |ui| {
            let engine = d.search_engine;
            meaning_switch(ui, &mut d.search_engine, state);
            // Why it doesn't work, unless the line above says it all, then
            // Try again and the way to the server's settings.
            if failing && d.search_engine == SearchEngine::Server {
                let error = self.search_error.as_ref();
                let reason = error
                    .filter(|error| !error.is_unreachable)
                    .map(|error| error.reason.clone());
                let server = d
                    .search_model
                    .and_then(|at| d.model(at))
                    .map(|(server, _)| server.clone());
                self.failure_row(ui, reason, Command::TrySearchAgain, server);
            }
            // Turned on with no model picked yet: the first one there is.
            if d.search_engine != engine && !d.is_model_for(d.search_model, true) {
                d.search_model = models_for(d, true).first().copied();
            }
            if !in_use {
                self.found_rows(ui, d, true);
            }
            // While it is on: how close its matches must be, then the model
            // in use under Advanced, as most people keep the model they set
            // up once. A model still to choose comes first, as its menu did.
            let model_in_use =
                d.search_engine == SearchEngine::Server && d.is_model_for(d.search_model, true);
            if d.search_engine != SearchEngine::Off {
                if models_for(d, true).is_empty() && !self.servers_list_models(d) {
                    // The state under the switch already says there is no
                    // model yet.
                    programs_shown = self.no_models(ui, d, None, (true, true));
                } else if !model_in_use {
                    self.model_menu(ui, d, true);
                }
                setting_for(
                    ui,
                    &t!("settings-strictness"),
                    &t!("settings-strictness-hint"),
                    "",
                    &mut d.min_similarity,
                    def.min_similarity,
                    |ui, min_similarity| {
                        let choices = strictness();
                        let current = choices
                            .iter()
                            .find(|(v, _)| (*v - *min_similarity).abs() < 1e-4)
                            .map(|(_, l)| l.clone())
                            .unwrap_or_else(|| {
                                t!(
                                    "settings-strictness-custom",
                                    value = format!("{:.2}", min_similarity)
                                )
                            });
                        let menu = setting_menu(ui, "strict", MENU_WIDTH, &current, None).show_ui(
                            ui,
                            |ui| {
                                menu_options(ui, |ui| {
                                    for (v, l) in choices {
                                        let words = txt(&l, size::BODY, None);
                                        ui.selectable_value(min_similarity, v, words);
                                    }
                                });
                            },
                        );
                        set_choice_name(&menu.response, &row_title(ui), &current);
                    },
                );
                if model_in_use {
                    advanced(ui, "search-model", |ui| self.model_menu(ui, d, true));
                    self.use_test_line(ui, d.search_model);
                }
            }
            self.send_question(ui, d, true);
        });

        section(ui, &t!("settings-search"), |ui| {
            // What the chosen way does, in a few words; without search by
            // meaning, every way finds the words only.
            let is_meaning_off = d.search_engine == SearchEngine::Off;
            let line = match (d.search_engine, d.search_mode) {
                (SearchEngine::Off, _) => t!("settings-search-mode-meaning-off"),
                (_, SearchMode::Hybrid) => t!("search-mode-smart-help"),
                (_, SearchMode::Semantic) => t!("search-mode-meaning-help"),
                (_, SearchMode::Keyword) => t!("search-mode-words-help"),
            };
            setting_for(
                ui,
                &t!("settings-search-mode"),
                &line,
                &t!("settings-search-mode-help"),
                &mut d.search_mode,
                def.search_mode,
                |ui, mode| {
                    // Without search by meaning a small typo is fine, so the
                    // words are not exact, as the search field says too.
                    let by_words = if is_meaning_off {
                        t!("search-mode-words-fuzzy")
                    } else {
                        t!("search-mode-words")
                    };
                    let modes = [
                        (SearchMode::Hybrid, t!("search-mode-smart")),
                        (SearchMode::Semantic, t!("search-mode-meaning")),
                        (SearchMode::Keyword, by_words),
                    ];
                    if is_meaning_off {
                        // What search does now; the saved choice comes back
                        // with search by meaning.
                        let mut in_use = SearchMode::Keyword;
                        let why = t!("settings-search-mode-needs-meaning");
                        ui.add_enabled_ui(false, |ui| {
                            segmented_or_why(ui, &mut in_use, &modes, Some(&why))
                        });
                    } else {
                        segmented(ui, mode, &modes);
                    }
                },
            );
        });

        section(ui, &t!("settings-read-section"), |ui| {
            let engine = d.read_engine;
            let mut engines = vec![(ReadEngine::Off, t!("settings-engine-off"))];
            if cfg!(windows) {
                engines.push((ReadEngine::Windows, t!("settings-engine-windows")));
            }
            engines.push((ReadEngine::Server, t!("settings-engine-server")));
            plain_setting(
                ui,
                &t!("settings-read-engine"),
                &t!("settings-read-engine-hint"),
                &t!("settings-read-engine-help"),
                |ui| {
                    segmented(ui, &mut d.read_engine, &engines);
                },
            );
            if d.read_engine != engine && !d.is_model_for(d.read_model, false) {
                d.read_model = models_for(d, false).first().copied();
            }
            // How reading goes with the reader in use, and why it fails.
            let reading = self.reading_state().filter(|_| d.read_engine == engine);
            if let Some((color, words, line)) = reading {
                reading_state_row(ui, color, &words, &line);
                if let ReadState::Failed(error) = self.read_state.clone() {
                    self.failure_row(ui, Some(error), Command::TryReadingAgain, None);
                }
            }
            let model_in_use = d.is_model_for(d.read_model, false);
            if d.read_engine == ReadEngine::Server && !model_in_use {
                self.found_rows(ui, d, false);
            }
            match d.read_engine {
                ReadEngine::Off => note(ui, &t!("settings-read-off-note")),
                ReadEngine::Windows => note(ui, &t!("settings-read-windows-note")),
                ReadEngine::Server
                    if models_for(d, false).is_empty() && !self.servers_list_models(d) =>
                {
                    let note = t!("settings-model-none-read");
                    self.no_models(ui, d, Some(&note), (!programs_shown, false));
                }
                ReadEngine::Server => {
                    self.model_menu(ui, d, false);
                    self.use_test_line(ui, d.read_model);
                }
            }
            self.send_question(ui, d, false);
        });
    }

    /// What went wrong, all of it and to copy, and Try again, which runs
    /// `again`: a row of the card. With a `server`, a button that opens its
    /// settings too.
    fn failure_row(
        &mut self,
        ui: &mut Ui,
        error: Option<String>,
        again: Command,
        server: Option<Server>,
    ) {
        let mut copy = false;
        let mut retry = false;
        let mut open = false;
        card_row_joined(ui, |ui| {
            if let Some(error) = &error {
                copy = error_note(ui, error);
            }
            row(ui, |ui| {
                let text = t!("settings-try-again");
                retry = ui.button(txt(&text, size::CONTROL, None)).clicked();
                if server.is_some() {
                    let text = t!("settings-meaning-server-settings");
                    open = ui.button(txt(&text, size::CONTROL, None)).clicked();
                }
            });
        });
        if let Some(error) = error.filter(|_| copy) {
            self.run(Command::CopyText(error));
        }
        if retry {
            self.run(again);
        }
        if let Some(server) = server.filter(|_| open) {
            self.edit_server(server);
        }
    }

    /// The engine is a server, but no server has a model for it yet: the
    /// `text` that says so, the model programs on this PC `with_programs`,
    /// for searching or for reading when not `search`, and Add server.
    /// Whether the programs showed.
    fn no_models(
        &mut self,
        ui: &mut Ui,
        d: &mut Config,
        text: Option<&str>,
        (with_programs, search): (bool, bool),
    ) -> bool {
        if let Some(text) = text {
            note(ui, text);
        }
        let shown = with_programs && self.program_cards_for_a_job(ui, d, search);
        card_row(ui, false, |ui| {
            row(ui, |ui| {
                if ui
                    .button(txt(&t!("settings-server-add"), size::CONTROL, None))
                    .clicked()
                {
                    self.add_server(d);
                }
            });
        });
        shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What one frame of the switch's row shows: the card's inside, the
    /// name's lines, the chip and its words and dot, the gray line's lines,
    /// the info button, and the switch with what screen readers hear of it.
    struct Row {
        inside: Rect,
        name: Vec<Rect>,
        chip: Rect,
        chip_corners: CornerRadius,
        words: Rect,
        dot: Pos2,
        line: Vec<Rect>,
        info: Rect,
        switch: Rect,
        switch_label: Option<String>,
        switch_description: Option<String>,
        chip_spoken_as: Option<egui::accesskit::Role>,
    }

    /// One frame of the switch with `events`, in `state`, in a column `width`
    /// wide in a window with the app's fonts and style.
    fn switch_frame(
        ctx: &egui::Context,
        engine: &mut SearchEngine,
        state: &(Color32, String, String),
        width: f32,
        events: Vec<egui::Event>,
    ) -> Row {
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let (mut inside, mut fill) = (Rect::NOTHING, Color32::TRANSPARENT);
        let mut output = ctx.run_ui(input, |ui| {
            let column = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(width, 300.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(column), |ui| {
                card(ui, |ui| {
                    meaning_switch(ui, engine, state.clone());
                    inside = ui.min_rect();
                });
            });
            // The chip's tint, of the rows' gray for a state without a color.
            let (color, ..) = state;
            let tint = if *color == Color32::GRAY {
                ui.visuals().weak_text_color()
            } else {
                *color
            };
            fill = faint_tint(tint);
        });
        // The font atlas upload no renderer takes here.
        output.textures_delta.clear();
        let mut texts = Vec::new();
        let (mut chip, mut chip_corners) = (Rect::NOTHING, CornerRadius::ZERO);
        let mut dots = Vec::new();
        for clipped in &output.shapes {
            match &clipped.shape {
                egui::Shape::Text(text) => {
                    let size = text.galley.job.sections[0].format.font_id.size;
                    texts.push((size, text.galley.rect.translate(text.pos.to_vec2())));
                }
                egui::Shape::Rect(rect) if rect.fill == fill => {
                    chip = rect.rect;
                    chip_corners = rect.corner_radius;
                }
                egui::Shape::Circle(circle) => dots.push(circle.center),
                _ => {}
            }
        }
        let name: Vec<Rect> = texts
            .iter()
            .filter(|(size, _)| *size == size::BODY)
            .map(|(_, at)| *at)
            .collect();
        let words = texts
            .iter()
            .find(|(_, at)| chip.contains(at.center()))
            .map(|(_, at)| *at)
            .expect("the chip's words");
        let line: Vec<Rect> = texts
            .iter()
            .filter(|(size, at)| *size == size::SMALL && !chip.contains(at.center()))
            .map(|(_, at)| *at)
            .collect();
        let dot = dots
            .into_iter()
            .find(|dot| chip.contains(*dot))
            .expect("a dot in the chip");
        let update = output.platform_output.accesskit_update.expect("a tree");
        let place = |node: &egui::accesskit::Node| {
            let bounds = node.bounds().expect("a place");
            Rect::from_min_max(
                Pos2::new(bounds.x0 as f32, bounds.y0 as f32),
                Pos2::new(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        let nodes: Vec<&egui::accesskit::Node> =
            update.nodes.iter().map(|(_, node)| node).collect();
        let switch = nodes
            .iter()
            .find(|node| node.role() == egui::accesskit::Role::Switch)
            .expect("a switch");
        let help = t!("settings-search-engine-help");
        let info = nodes
            .iter()
            .find(|node| node.label() == Some(help.as_str()))
            .expect("the info button");
        // A label's text is its value.
        let chip_spoken_as = nodes
            .iter()
            .find(|node| node.value() == Some(state.1.as_str()))
            .map(|node| node.role());
        Row {
            inside,
            name,
            chip,
            chip_corners,
            words,
            dot,
            line,
            info: place(info),
            switch: place(switch),
            switch_label: switch.label().map(str::to_string),
            switch_description: switch.description().map(str::to_string),
            chip_spoken_as,
        }
    }

    use crate::test_ui::{arabic_test_pair, far_edge, start_edge, window};

    /// How far `a` comes before `b` in reading order.
    fn before(a: f32, b: f32) -> f32 {
        if i18n::rtl() {
            a - b
        } else {
            b - a
        }
    }

    /// Where the row's controls end: its far edge, past the rows' room at
    /// their sides.
    fn controls_end(row: &Row) -> f32 {
        far_edge(row.inside.shrink2(Vec2::new(space::LARGE, 0.0)))
    }

    /// The switch's row with search by meaning off: the chip sits on the
    /// name's line after the name and its info button, as tall as a tag's
    /// chip with its corners, its dot first; the gray line starts under the
    /// name where a gray line starts; the switch is at the row's far end,
    /// carries the section's name for screen readers with the state said
    /// with it, and turns search by meaning on.
    fn check_switch_and_state() {
        let ctx = window();
        let mut engine = SearchEngine::Off;
        let state = (
            Color32::GRAY,
            t!("settings-meaning-chip-off"),
            t!("settings-meaning-off"),
        );
        let row = switch_frame(&ctx, &mut engine, &state, 600.0, Vec::new());
        assert_eq!(row.name.len(), 1, "the name on one line: {:?}", row.name);
        let title = row.name[0];
        // On the name's line, after the name and the info button.
        let off = row.chip.center().y - title.center().y;
        assert!(off.abs() <= 0.5, "{:?} on {title:?}", row.chip);
        assert!(before(far_edge(title), start_edge(row.info)) >= 0.0);
        assert!(before(far_edge(row.info), start_edge(row.chip)) >= 0.0);
        let height = row.words.height() + 2.0 * CARD_CHIP_PADDING;
        assert!((row.chip.height() - height).abs() <= 0.5, "{:?}", row.chip);
        assert_eq!(row.chip_corners, CornerRadius::same(radius::MEDIUM));
        let dot_first = before(row.dot.x, start_edge(row.words));
        assert!(dot_first > 0.0, "{:?} before {:?}", row.dot, row.words);
        // Where a gray line starts.
        let line = row.line[0];
        let gap = line.top() - title.bottom();
        assert!((gap - space::TINY).abs() <= 0.5, "{line:?} under {title:?}");
        let along = start_edge(line) - start_edge(title);
        assert!(along.abs() <= 0.5, "{line:?} under {title:?}");
        let end = far_edge(row.switch) - controls_end(&row);
        assert!(end.abs() <= 0.5, "{:?} in {:?}", row.switch, row.inside);
        // Centred on the name and the gray line together.
        let text = row.line.iter().fold(title, |text, line| text.union(*line));
        let off = row.switch.center().y - text.center().y;
        assert!(off.abs() <= 0.5, "{:?} on {text:?}", row.switch);
        let name = t!("settings-meaning-switch");
        assert_eq!(row.switch_label.as_deref(), Some(name.as_str()));
        let spoken = t!(
            "settings-meaning-spoken",
            state = state.1.as_str(),
            line = state.2.as_str()
        );
        assert_eq!(row.switch_description, Some(spoken));
        assert_eq!(row.chip_spoken_as, Some(egui::accesskit::Role::Label));
        let at = row.switch.center();
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let events = vec![egui::Event::PointerMoved(at), press(true)];
        switch_frame(&ctx, &mut engine, &state, 600.0, events);
        switch_frame(&ctx, &mut engine, &state, 600.0, vec![press(false)]);
        assert_eq!(engine, SearchEngine::Server);
    }

    arabic_test_pair!(
        search_by_meaning_is_a_switch_with_its_state_under_its_name,
        search_by_meaning_is_a_switch_with_its_state_under_its_name_right_to_left,
        search_by_meaning_is_a_switch_with_its_state_under_its_name_in_arabic,
        check_switch_and_state
    );

    /// The switch's row in each state in a column just wide enough for the
    /// switch beside its text: the switch stays there, at the row's far
    /// end, nothing comes nearer to it than a setting's text does, and the
    /// name wraps where its line with the info button and the chip would
    /// not fit.
    fn check_narrow_row() {
        let ctx = window();
        let gap = ctx.global_style().spacing.item_spacing.x;
        let states = [
            (
                GREEN,
                "settings-meaning-chip-ready",
                "settings-meaning-ready",
            ),
            (
                Color32::GRAY,
                "settings-meaning-chip-off",
                "settings-meaning-off",
            ),
            (
                AMBER,
                "settings-meaning-chip-loading",
                "settings-meaning-loading",
            ),
            (
                Color32::GRAY,
                "settings-meaning-chip-not-set-up",
                "settings-meaning-none",
            ),
            (
                RED,
                "settings-meaning-chip-not-working",
                "settings-meaning-failing",
            ),
        ];
        for (color, words, line) in states {
            let state = (
                color,
                crate::i18n::text(words, None),
                crate::i18n::text(line, None),
            );
            let mut engine = SearchEngine::Server;
            // Laid out by the sizes of the frame before.
            let mut draw = |width: f32| {
                let mut row = switch_frame(&ctx, &mut engine, &state, width, Vec::new());
                for _ in 0..3 {
                    row = switch_frame(&ctx, &mut engine, &state, width, Vec::new());
                }
                row
            };
            let wide = draw(600.0);
            let one_line = wide.name[0].width() + gap + wide.info.width() + gap + wide.chip.width();
            let row = draw(360.0);
            let end = far_edge(row.switch) - controls_end(&row);
            assert!(
                end.abs() <= 0.5,
                "{words}: {:?} in {:?}",
                row.switch,
                row.inside
            );
            let text = row
                .name
                .iter()
                .chain(&row.line)
                .fold(row.chip, |text, part| text.union(*part));
            let middle = row.switch.center().y;
            assert!(
                text.y_range().contains(middle),
                "{words}: {:?} beside {text:?}",
                row.switch
            );
            let room = before(far_edge(text), start_edge(row.switch));
            assert!(
                room >= space::HUGE - 0.5,
                "{words}: {room}: {text:?} before {:?}",
                row.switch
            );
            let start = start_edge(row.inside.shrink2(Vec2::new(space::LARGE, 0.0)));
            let text_room = before(start, start_edge(row.switch)) - space::HUGE;
            let wraps = one_line > text_room;
            assert_eq!(
                row.name.len() > 1,
                wraps,
                "{words}: {one_line} in {text_room}"
            );
        }
    }

    arabic_test_pair!(
        a_narrow_row_wraps_the_name_before_the_switch_moves,
        a_narrow_row_wraps_the_name_before_the_switch_moves_right_to_left,
        a_narrow_row_wraps_the_name_before_the_switch_moves_in_arabic,
        check_narrow_row
    );
}
