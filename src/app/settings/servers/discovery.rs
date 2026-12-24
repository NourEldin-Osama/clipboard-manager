//! Local model server discovery and installed program cards.

use super::*;
use crate::catalog;
use crate::config::{
    Model, ModelJob, ModelRef, ReadEngine, ReadSettings, SearchEngine, SearchSettings, Server,
    ServerKind,
};
use crate::embed::local::LocalServer;

/// A model `id` as a server's model for searching or reading, with the
/// settings it is known to need: the prompts of a known embedding model;
/// a reading model gets the prompt every model gets.
pub(super) fn found_model(model_id: u32, id: &str, search: bool) -> Model {
    let job = if search {
        let (query, document) = catalog::known_prompts(id).unwrap_or(("", ""));
        ModelJob::Search(SearchSettings {
            query_prefix: query.into(),
            document_prefix: document.into(),
            ..Default::default()
        })
    } else {
        ModelJob::Read(ReadSettings::default())
    };
    Model {
        id: model_id,
        model: id.to_string(),
        name: String::new(),
        job,
    }
}

/// A server found on this PC as a saved server, with the models it lists
/// that search or read.
pub(super) fn found_server(d: &Config, found: &LocalServer) -> Server {
    let mut models = Vec::new();
    for id in &found.models {
        let search = catalog::is_search_model(id);
        if search || catalog::is_reading_model(id) {
            models.push(found_model(models.len() as u32 + 1, id, search));
        }
    }
    Server {
        id: d.next_server_id(),
        kind: found.kind,
        name: found.kind.name().to_string(),
        base_url: found.base_url.clone(),
        api_key: String::new(),
        models,
        launch: None,
        allows_data_collection: false,
    }
}

/// Use on a server found on this PC: saves it with the model `id`, with
/// its known prompts, and searches by meaning with it, or reads the text
/// in images with it when it isn't for `search` (D66). Where the model is.
pub(in crate::app) fn use_found(
    d: &mut Config,
    found: &LocalServer,
    id: &str,
    search: bool,
) -> ModelRef {
    let mut server = found_server(d, found);
    server.models = vec![found_model(1, id, search)];
    let at = ModelRef {
        server: server.id,
        model: 1,
    };
    d.servers.push(server);
    if search {
        d.search_engine = SearchEngine::Server;
        d.search_model = Some(at);
    } else {
        d.read_engine = ReadEngine::Server;
        d.read_model = Some(at);
    }
    at
}

/// Puts `studio`, where Unsloth Studio runs now, in `server` when it is an
/// Unsloth server at `from` (D112). Whether it did.
pub(super) fn move_to_studio(server: &mut Server, from: &str, studio: &str) -> bool {
    let moves =
        server.kind == ServerKind::Unsloth && crate::net::same_place(&server.base_url, from);
    if moves {
        server.base_url = studio.to_string();
    }
    moves
}

/// How often the Servers page asks for a model program's server while it
/// waits for it to start (D113).
pub(super) const PROGRAM_WAIT: Duration = Duration::from_secs(2);

/// The switch that turns looking for the program `kind` on this PC on or
/// off (D114), named for screen readers and in its tip. Whether it was
/// switched.
pub(super) fn look_switch(ui: &mut Ui, kind: ServerKind, on: &mut bool) -> bool {
    let name = t!(
        "settings-program-look",
        server = super::bidi::isolate(kind.name())
    );
    let switch = toggle(ui, on);
    set_name(&switch, &name);
    tip(switch, &name).changed()
}

/// A model server found running on this PC: its logo, that it runs, and at
/// the far end the switch that stops looking for it and its address.
/// Whether the switch was turned off.
pub(super) fn running_heading(ui: &mut Ui, server: &LocalServer) -> bool {
    let v = ui.visuals().clone();
    let mut looks = true;
    row(ui, |ui| {
        icons::logo(ui, server.kind, 20.0, v.strong_text_color());
        let running = t!(
            "settings-found-running",
            server = super::bidi::isolate(server.kind.name())
        );
        title_lbl(ui, &running, size::BODY, v.strong_text_color());
        far(ui, |ui| {
            look_switch(ui, server.kind, &mut looks);
            let host = crate::net::host(&server.base_url);
            lbl(ui, host, size::SMALL, v.weak_text_color());
        });
    });
    !looks
}

/// A model program the user turned off: its logo and name, that the app
/// doesn't look for its server, and the switch that turns it on again.
/// Whether it was turned on.
pub(super) fn off_row(ui: &mut Ui, kind: ServerKind) -> bool {
    let weak = ui.visuals().weak_text_color();
    let mut looks = false;
    row(ui, |ui| {
        ui.set_min_height(30.0);
        icons::logo(ui, kind, 20.0, weak);
        ui.add_space(space::TINY);
        lbl(ui, kind.name(), size::BODY, ui.visuals().text_color());
        lbl(ui, &t!("settings-program-off-note"), size::SMALL, weak);
        far(ui, |ui| look_switch(ui, kind, &mut looks));
    });
    looks
}

/// The `models` a found server lists for searching, or for reading when
/// not `search`, a row each with Use. The model whose Use was clicked.
pub(super) fn found_model_rows(ui: &mut Ui, models: &[&String], search: bool) -> Option<String> {
    let jobs = vec![search; models.len()];
    found_model_rows_of_both(ui, models, &jobs).map(|(model, _)| model)
}

/// The `models` a found server lists, each with what it does (`jobs`: true
/// for searching) as a chip, and Use; the first one's Use is the main
/// button. The model whose Use was clicked, with its job.
pub(super) fn found_model_rows_of_both(
    ui: &mut Ui,
    models: &[&String],
    jobs: &[bool],
) -> Option<(String, bool)> {
    let text_color = ui.visuals().text_color();
    let mut used = None;
    for (i, (model, search)) in models.iter().zip(jobs).enumerate() {
        row(ui, |ui| {
            ui.set_min_height(34.0);
            // Under the server's name, past its logo.
            ui.add_space(space::HUGE + space::TINY);
            lbl(ui, model, size::BODY, text_color);
            let job = if *search {
                t!("settings-found-search")
            } else {
                t!("settings-model-job-read")
            };
            chip(ui, job, accent());
            far(ui, |ui| {
                let text = t!("settings-found-use");
                let r = if i == 0 {
                    primary_button(ui, &text)
                } else {
                    ui.button(txt(&text, size::CONTROL, None))
                };
                if r.clicked() {
                    used = Some(((*model).clone(), *search));
                }
            });
        });
    }
    used
}

/// A model program installed on this PC whose server doesn't answer yet:
/// that it is installed, that the app waits for its port, and how to start
/// it: the command, to copy, or opening the app. The command, when its
/// Copy button was clicked.
pub(super) fn installed_card(
    ui: &mut Ui,
    kind: ServerKind,
    program: &crate::embed::programs::Program,
    role: crate::llama::Role,
    looks: &mut bool,
) -> Option<String> {
    let strong = ui.visuals().strong_text_color();
    let weak = ui.visuals().weak_text_color();
    let name = super::bidi::isolate(kind.name());
    let port = crate::embed::local::local_address(kind)
        .map(|address| crate::llama::port_of(&address))
        .unwrap_or(crate::llama::USUAL_PORT);
    row_of(ui, 30.0, |ui| {
        far(ui, |ui| {
            look_switch(ui, kind, looks);
            // The words take the rest of the line and wrap in it.
            let rest = Vec2::new(ui.available_width(), 30.0);
            let wrapped = super::view::row_layout().with_main_wrap(true);
            ui.allocate_ui_with_layout(rest, wrapped, |ui| {
                icons::logo(ui, kind, 20.0, strong);
                let installed = t!("settings-program-installed", server = name.as_str());
                title_lbl(ui, &installed, size::BODY, strong);
                // In the color of the gray words beside it.
                super::view::slow_spinner(ui, 12.0, Some(weak));
                lbl(
                    ui,
                    &t!("settings-program-waiting", port = port),
                    size::SMALL,
                    weak,
                );
            });
        });
    });
    let command = match kind {
        ServerKind::LlamaCpp => {
            let launch = LaunchConfig::default();
            let program = program.command_name();
            Some(crate::llama::command(role, &launch, port, &program))
        }
        _ => crate::embed::programs::start_command(program),
    };
    let Some(command) = command else {
        let open = t!("settings-program-open", server = name.as_str());
        super::bidi::paragraph(ui, &open, FontId::proportional(size::SMALL), weak);
        return None;
    };
    let line = if kind == ServerKind::LlamaCpp && role == crate::llama::Role::Read {
        t!("settings-program-llama-command-read")
    } else if kind == ServerKind::LlamaCpp {
        t!("settings-program-llama-command")
    } else {
        t!("settings-program-command")
    };
    super::bidi::paragraph(ui, &line, FontId::proportional(size::SMALL), weak);
    command_box(ui, &command).then_some(command)
}

/// How a model program on this PC stands, for its card.
pub(super) enum Stands {
    Running(LocalServer),
    Installed(crate::embed::programs::Program),
    Missing,
    /// The user turned it off: the app doesn't look for its server (D114).
    Off,
}

impl App {
    /// Offers the address where Unsloth Studio runs now, in a message with a
    /// button, when a saved Unsloth server is at `from` and the message isn't
    /// showing already (D112).
    pub(in crate::app) fn offer_studio(&mut self, from: String, studio: String) {
        let saved = self.cfg.servers.iter().any(|server| {
            server.kind == ServerKind::Unsloth && crate::net::same_place(&server.base_url, &from)
        });
        let showing = self.messages.list.iter().any(|toast| {
            matches!(
                &toast.action,
                Some((_, Command::UseStudioAddress { studio: offered, .. })) if *offered == studio
            )
        });
        if !saved || showing {
            return;
        }
        let text = t!(
            "toast-studio-elsewhere",
            address = super::bidi::left_to_right(&studio)
        );
        let button = t!("toast-use-studio-address");
        self.toast_with(text, Duration::from_secs(20)).action =
            Some((button, Command::UseStudioAddress { from, studio }));
    }

    /// The button on that message: the saved Unsloth servers at `from`, and
    /// those being edited, get Studio's address, which is used at once.
    pub(in crate::app) fn use_studio_address(&mut self, from: &str, studio: &str) {
        let mut d = self.cfg.clone();
        let mut moved = false;
        for server in &mut d.servers {
            moved |= move_to_studio(server, from, studio);
        }
        if !moved {
            return;
        }
        // Settings being edited get it too, so closing them keeps it.
        if let Some(draft) = &mut self.settings.draft {
            for server in &mut draft.servers {
                move_to_studio(server, from, studio);
            }
        }
        let editors = self
            .settings
            .server_editor
            .iter_mut()
            .chain(self.settings.server_drafts.values_mut());
        for editor in editors {
            move_to_studio(&mut editor.server, from, studio);
        }
        let ctx = self.win.ctx.clone();
        self.apply_settings(d, &ctx, false);
        self.error = None;
        let text = t!(
            "toast-studio-address-used",
            address = super::bidi::left_to_right(studio)
        );
        self.toast_for(text, Duration::from_secs(4));
    }

    /// The servers, below the engines: one row each, then "Add server".
    /// The model servers found on this PC that aren't saved yet.
    fn unsaved_local(&self, d: &Config) -> Vec<LocalServer> {
        self.settings
            .local_servers
            .found
            .iter()
            .filter(|f| {
                !d.servers
                    .iter()
                    .any(|s| crate::net::same_place(&s.base_url, &f.base_url))
            })
            .cloned()
            .collect()
    }

    /// Use on a found server's model: saves the server and puts the model
    /// in use (see `use_found`), then tests it; the result shows where the
    /// model shows.
    fn use_found_model(
        &mut self,
        d: &mut Config,
        (found, id): (&LocalServer, &str),
        search: bool,
        ctx: &egui::Context,
    ) {
        let at = use_found(d, found, id, search);
        if let Some((server, model)) = d.model(at) {
            let test = start_test(server, model, ctx);
            self.settings.use_test = Some(UseTest { at, test });
        }
    }

    /// The result of the test a Use started on the model at `at`, if it was
    /// that one, as a row of the card: a spinner while it runs.
    pub(in crate::app::settings) fn use_test_line(&mut self, ui: &mut Ui, at: Option<ModelRef>) {
        let Some(used) = self
            .settings
            .use_test
            .as_mut()
            .filter(|used| Some(used.at) == at)
        else {
            return;
        };
        if let Some(result) = used.test.running.as_ref().and_then(|rx| rx.try_recv().ok()) {
            used.test.running = None;
            used.test.result = Some(result);
        }
        if used.test.running.is_some() {
            card_row(ui, false, |ui| {
                row(ui, |ui| {
                    let weak = ui.visuals().weak_text_color();
                    super::view::slow_spinner(ui, 12.0, Some(weak));
                    lbl(ui, &t!("settings-model-testing"), size::SMALL, weak);
                });
            });
            return;
        }
        if test_line(ui, &used.test) {
            let error = used.test.result.as_ref().and_then(|r| r.as_ref().err());
            if let Some(error) = error.cloned() {
                self.run(Command::CopyText(error));
            }
        }
    }

    /// Each model server found on this PC with its models for searching, or
    /// for reading when not `search`, and Use beside each, which saves the
    /// server with that model and uses it (D66): a row of the card each.
    pub(in crate::app::settings) fn found_rows(
        &mut self,
        ui: &mut Ui,
        d: &mut Config,
        search: bool,
    ) {
        let fits = |id: &String| {
            if search {
                catalog::is_search_model(id)
            } else {
                catalog::is_reading_model(id)
            }
        };
        let found: Vec<LocalServer> = self
            .unsaved_local(d)
            .into_iter()
            .filter(|f| f.models.iter().any(fits))
            .collect();
        let mut used = None;
        let mut turned_off = None;
        for server in &found {
            card_row(ui, false, |ui| {
                if running_heading(ui, server) {
                    turned_off = Some(server.kind);
                }
                let models: Vec<&String> = server.models.iter().filter(|id| fits(id)).collect();
                if let Some(model) = found_model_rows(ui, &models, search) {
                    used = Some((server.clone(), model));
                }
            });
        }
        if let Some((server, model)) = used {
            self.use_found_model(d, (&server, &model), search, ui.ctx());
        }
        if let Some(kind) = turned_off {
            self.look_for_program(d, kind, false);
        }
    }

    /// Turns looking for the program `kind` on this PC on or off (D114):
    /// off, its server found by itself leaves the screens at once; on, the
    /// app looks for it in the next frame.
    fn look_for_program(&mut self, d: &mut Config, kind: ServerKind, on: bool) {
        d.set_looking_for(kind, on);
        self.settings.local_servers.switched(kind);
    }

    /// Settings, Servers: the model programs on this PC that aren't saved
    /// yet, each as it stands (D113): running, with its models to use and
    /// Add, which opens the editor filled in with it; installed, with the
    /// command that starts it, while the app asks its port every 2 seconds;
    /// turned off, in one line with the switch that turns it on again
    /// (D114); or not installed, with where to get it, in a closed row.
    pub(super) fn programs_section(&mut self, ui: &mut Ui, d: &mut Config) {
        let cards = self.program_stands(d, None);
        if cards.is_empty() {
            return;
        }
        section(ui, &t!("settings-found-title"), |ui| {
            self.program_cards(ui, d, &cards, crate::llama::Role::Search);
        });
    }

    /// Where AI & Search has no model for a job: the model programs on
    /// this PC as Settings, Servers shows them, installed or to download,
    /// so the way on is there too, llama.cpp's command for searching or
    /// for reading when not `search`. A running one with a model for the
    /// job is left out: the found servers' rows above offer its models.
    /// Whether any showed.
    pub(in crate::app::settings) fn program_cards_for_a_job(
        &mut self,
        ui: &mut Ui,
        d: &mut Config,
        search: bool,
    ) -> bool {
        let cards = self.program_stands(d, Some(search));
        if cards.is_empty() {
            return false;
        }
        let role = if search {
            crate::llama::Role::Search
        } else {
            crate::llama::Role::Read
        };
        self.program_cards(ui, d, &cards, role);
        true
    }

    /// The model programs on this PC that aren't saved yet, as each stands.
    /// For a `job`, searching when true, a running one with a model for it
    /// is left out, as `found_rows` shows it, and so is one the user
    /// turned off: it waits on the Servers page only.
    fn program_stands(&self, d: &Config, job: Option<bool>) -> Vec<(ServerKind, Stands)> {
        let unsaved = self.unsaved_local(d);
        let fits = |id: &String| match job {
            Some(true) => catalog::is_search_model(id),
            Some(false) => catalog::is_reading_model(id),
            None => false,
        };
        crate::embed::programs::KINDS
            .iter()
            .filter_map(|&kind| {
                let saved = d
                    .servers
                    .iter()
                    .any(|s| s.kind == kind && crate::net::is_on_this_pc(&s.base_url));
                if !d.looks_for(kind) {
                    return (job.is_none() && !saved).then_some((kind, Stands::Off));
                }
                if let Some(found) = unsaved.iter().find(|f| f.kind == kind) {
                    let shown_above = found.models.iter().any(fits);
                    return (!shown_above).then(|| (kind, Stands::Running(found.clone())));
                }
                // A saved one has its own row below.
                let running = self
                    .settings
                    .local_servers
                    .found
                    .iter()
                    .any(|f| f.kind == kind);
                if running || saved {
                    return None;
                }
                let installed = self
                    .settings
                    .local_servers
                    .programs
                    .iter()
                    .find(|p| p.kind == kind);
                Some(match installed {
                    Some(program) => (kind, Stands::Installed(program.clone())),
                    None => (kind, Stands::Missing),
                })
            })
            .collect()
    }

    /// The `cards` of `program_stands`, a row of the card each, the
    /// programs to download in a closed row at the end; llama.cpp's
    /// command starts a model for `role`.
    fn program_cards(
        &mut self,
        ui: &mut Ui,
        d: &mut Config,
        cards: &[(ServerKind, Stands)],
        role: crate::llama::Role,
    ) {
        use crate::embed::programs;
        let mut add = None;
        let mut used = None;
        let mut copy = None;
        let mut waiting = false;
        // The program whose switch was clicked, and what it is now.
        let mut switched = None;
        let strong = ui.visuals().strong_text_color();
        let weak = ui.visuals().weak_text_color();
        for (kind, stands) in cards {
            match stands {
                Stands::Running(server) => card_row(ui, false, |ui| {
                    if running_heading(ui, server) {
                        switched = Some((*kind, false));
                    }
                    let models: Vec<&String> = server
                        .models
                        .iter()
                        .filter(|id| catalog::is_search_model(id))
                        .chain(
                            server
                                .models
                                .iter()
                                .filter(|id| !catalog::is_search_model(id))
                                .filter(|id| catalog::is_reading_model(id)),
                        )
                        .collect();
                    let search = models.iter().map(|id| catalog::is_search_model(id));
                    let jobs: Vec<bool> = search.collect();
                    if let Some(model) = found_model_rows_of_both(ui, &models, &jobs) {
                        used = Some((server.clone(), model));
                    }
                    row(ui, |ui| {
                        ui.add_space(space::HUGE + space::TINY);
                        let what = if server.needs_key {
                            t!("settings-found-needs-key")
                        } else {
                            t!("settings-server-models-count", count = server.models.len())
                        };
                        lbl(ui, &what, size::SMALL, weak);
                        far(ui, |ui| {
                            let text = t!("settings-found-add");
                            if ui.button(txt(&text, size::CONTROL, None)).clicked() {
                                add = Some(server.clone());
                            }
                        });
                    });
                }),
                Stands::Installed(program) => {
                    waiting = true;
                    card_row(ui, false, |ui| {
                        let mut looks = true;
                        if let Some(command) = installed_card(ui, *kind, program, role, &mut looks)
                        {
                            copy = Some(command);
                        }
                        if !looks {
                            switched = Some((*kind, false));
                        }
                    });
                }
                Stands::Missing | Stands::Off => {}
            }
        }
        // The ones turned off wait in a line each, after the ones in use.
        for (kind, stands) in cards {
            if matches!(stands, Stands::Off) && card_row(ui, false, |ui| off_row(ui, *kind)) {
                switched = Some((*kind, true));
            }
        }
        let missing: Vec<ServerKind> = cards
            .iter()
            .filter(|(_, stands)| matches!(stands, Stands::Missing))
            .map(|(kind, _)| *kind)
            .collect();
        if !missing.is_empty() {
            fold(
                ui,
                "programs-to-download",
                &t!("settings-programs-to-download"),
                |ui| {
                    for kind in missing {
                        card_row(ui, false, |ui| {
                            row(ui, |ui| {
                                ui.set_min_height(30.0);
                                icons::logo(ui, kind, 20.0, strong);
                                ui.add_space(space::TINY);
                                lbl(ui, kind.name(), size::BODY, strong);
                                far(ui, |ui| {
                                    let Some(page) = programs::download_page(kind) else {
                                        return;
                                    };
                                    let link = if kind == ServerKind::Vllm {
                                        t!("settings-program-guide")
                                    } else {
                                        t!("settings-program-download")
                                    };
                                    let r = ui.link(txt(&link, size::CONTROL, None));
                                    if tip(r, page).clicked() {
                                        ui.ctx().open_url(egui::OpenUrl::new_tab(page));
                                    }
                                    if kind == ServerKind::Vllm {
                                        lbl(ui, &t!("settings-program-vllm"), size::SMALL, weak);
                                    }
                                });
                            });
                        });
                    }
                },
            );
        }
        if let Some((kind, on)) = switched {
            self.look_for_program(d, kind, on);
        }
        if waiting {
            self.settings
                .local_servers
                .look_every(ui.ctx(), PROGRAM_WAIT, &d.programs_off);
        }
        if let Some(text) = copy {
            self.run(Command::CopyText(text));
        }
        if let Some((server, (model, search))) = used {
            self.use_found_model(d, (&server, &model), search, ui.ctx());
        }
        if let Some(found) = add {
            // Its models for both jobs; the editor adds the others.
            let server = found_server(d, &found);
            self.settings.server_editor = Some(ServerEditor::new(server, true));
            self.settings.page = SettingsPage::Servers;
        }
    }
}
