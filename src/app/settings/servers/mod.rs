//! Settings, Servers: the saved servers, the editor of a server and its
//! models, and the menus on AI & Search that pick the models in use.

mod discovery;
mod editor;
mod picker;
mod tester;

pub(in crate::app) use discovery::use_found;
use discovery::*;
pub(in crate::app) use editor::llama_command;
#[cfg(test)]
use editor::*;
use picker::*;
pub(in crate::app) use tester::UseTest;
use tester::*;

use super::*;
use crate::config::{Model, ModelRef, ReadEngine, SearchEngine, Server};

/// A server being added or edited: a copy, which Save puts in the settings.
pub(in crate::app) struct ServerEditor {
    pub(super) server: Server,
    /// Not in the settings yet.
    pub(super) is_new: bool,
    /// The model whose settings are open.
    pub(super) open: Option<u32>,
    /// What the server offers, checked while the address and key are typed.
    pub(super) found: ModelList,
    pub(super) show_key: bool,
    pub(in crate::app::settings::servers) tests: HashMap<u32, Test>,
    pub(in crate::app::settings::servers) fills: HashMap<u32, Fill>,
    /// "Delete server" was clicked once.
    pub(super) deleting: bool,
    /// Saving would start sending to servers outside this PC: the search
    /// server's and the reader's addresses, asked about first.
    pub(super) ask_send: Option<(Option<String>, Option<String>)>,
    /// "Save and use" was clicked: saving also turns on the jobs that are
    /// off with this server's models.
    pub(super) use_on_save: bool,
}

impl ServerEditor {
    pub(super) fn new(server: Server, is_new: bool) -> Self {
        Self {
            server,
            is_new,
            open: None,
            found: ModelList::default(),
            show_key: false,
            tests: HashMap::new(),
            fills: HashMap::new(),
            deleting: false,
            ask_send: None,
            use_on_save: false,
        }
    }
}

/// A change that would start sending to a server outside this PC, held back
/// until the user agrees: the settings with it, and the addresses.
pub(in crate::app) struct PendingSend {
    pub(super) config: Config,
    /// The server the history would go to.
    pub(super) search: Option<String>,
    /// The server the copied images would go to.
    pub(super) reader: Option<String>,
}

/// What a model is called in menus: the name given to it, its name on the
/// server, or "Server default".
pub(in crate::app) fn model_label(model: &Model) -> String {
    match (model.name.trim(), model.model.trim()) {
        ("", "") => t!("settings-server-default"),
        ("", model) => model.to_string(),
        (name, _) => name.to_string(),
    }
}

/// What a server is called inside a sentence: its name in its own
/// direction, or for a server without a name its address, left to right.
pub(in crate::app) fn server_in_sentence(server: &Server) -> String {
    if server.name.trim().is_empty() {
        super::bidi::left_to_right(server.label())
    } else {
        super::bidi::isolate(server.label())
    }
}

/// Adds the model `id` a saved server lists to it, for searching or
/// reading (D67), named in menus with the server's `name` for it, and says
/// where it is.
pub(super) fn add_model(
    d: &mut Config,
    server: u32,
    id: &str,
    name: &str,
    search: bool,
) -> Option<ModelRef> {
    let server = d.servers.iter_mut().find(|s| s.id == server)?;
    let mut model = found_model(server.next_model_id(), id, search);
    model.name = name.to_string();
    let at = ModelRef {
        server: server.id,
        model: model.id,
    };
    server.models.push(model);
    Some(at)
}

pub(super) fn kind_name(kind: ServerKind) -> String {
    match kind {
        ServerKind::Other => t!("server-kind-other"),
        kind => kind.name().to_string(),
    }
}

/// The chip of a saved server that gave `answer`: red only when a job in
/// use needs it and it is silent, so red always means something is broken,
/// and then the words say it is in use.
fn state_chip(answer: Answer, is_in_use: bool) -> StateChip {
    let (color, words) = match answer {
        Answer::Answers => (GREEN, t!("settings-server-connected")),
        Answer::NeedsKey => (AMBER, t!("settings-server-needs-key")),
        Answer::Silent if is_in_use => (RED, t!("settings-server-silent-in-use")),
        Answer::Silent => (Color32::GRAY, t!("settings-server-silent")),
    };
    StateChip { color, words }
}

/// The models for one job, as references, in the order of the servers.
pub(in crate::app::settings) fn models_for(d: &Config, search: bool) -> Vec<ModelRef> {
    d.servers
        .iter()
        .flat_map(|server| {
            server
                .models
                .iter()
                .filter(move |m| m.is_search() == search)
                .map(|m| ModelRef {
                    server: server.id,
                    model: m.id,
                })
        })
        .collect()
}

impl App {
    /// Settings, Servers: the saved ones and the ones found on this PC, or
    /// the editor of one (D68).
    pub(in crate::app::settings) fn servers_page(&mut self, ui: &mut Ui, d: &mut Config) {
        if self.settings.server_editor.is_some() {
            self.server_editor_page(ui, d);
            return;
        }
        self.settings.local_servers.look(ui.ctx(), &d.programs_off);
        // Whether each saved one answers, for its state.
        self.settings.server_lists.ask(&d.servers, ui.ctx());
        // The saved servers first; with none yet, a program found on this
        // PC is the way to start.
        if d.servers.is_empty() {
            self.programs_section(ui, d);
            self.servers_section(ui, d);
        } else {
            self.servers_section(ui, d);
            self.programs_section(ui, d);
        }
    }

    pub(in crate::app::settings) fn servers_section(&mut self, ui: &mut Ui, d: &Config) {
        let mut edit = None;
        let mut discard = None;
        let weak = ui.visuals().weak_text_color();
        let strong = ui.visuals().strong_text_color();
        // A server added and left before its first Save shows too.
        let new: Vec<Server> = self
            .settings
            .server_drafts
            .values()
            .filter(|e| !d.servers.iter().any(|s| s.id == e.server.id))
            .map(|e| e.server.clone())
            .collect();
        section(ui, &t!("settings-servers-section"), |ui| {
            if d.servers.is_empty() {
                note(ui, &t!("settings-servers-none"));
            }
            for server in d.servers.iter().chain(&new) {
                let drafted = self.settings.server_drafts.contains_key(&server.id);
                ui.push_id(server.id, |ui| {
                    card_row(ui, false, |ui| {
                        row(ui, |ui| {
                            ui.set_min_height(30.0);
                            icons::logo(ui, server.kind, 20.0, strong);
                            ui.add_space(space::TINY);
                            let name = if server.label().trim().is_empty() {
                                t!("settings-server-add-title")
                            } else {
                                server.label().to_string()
                            };
                            lbl(ui, &name, size::BODY, strong);
                            if let Some(state) = self.server_state(d, server) {
                                state.add_to(ui);
                            }
                            far(ui, |ui| {
                                if ui
                                    .button(txt(&t!("settings-server-edit"), size::CONTROL, None))
                                    .clicked()
                                {
                                    edit = Some(server.clone());
                                }
                                // Left with changes: they wait here (D61).
                                if drafted {
                                    if ui
                                        .button(txt(
                                            &t!("settings-server-discard"),
                                            size::CONTROL,
                                            None,
                                        ))
                                        .clicked()
                                    {
                                        discard = Some(server.id);
                                    }
                                    chip(ui, t!("settings-server-not-saved"), AMBER);
                                }
                                let count = server.models.len();
                                lbl(
                                    ui,
                                    &t!("settings-server-models-count", count = count),
                                    size::SMALL,
                                    weak,
                                );
                                lbl(ui, crate::net::host(&server.base_url), size::SMALL, weak);
                            });
                        });
                    });
                    // The test of a model a Use put in use, under its server.
                    let tested = self.settings.use_test.as_ref().map(|used| used.at);
                    let tested = tested.filter(|at| at.server == server.id);
                    if tested.is_some() {
                        self.use_test_line(ui, tested);
                    }
                });
            }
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
        });
        if let Some(id) = discard {
            self.settings.server_drafts.remove(&id);
        }
        if let Some(server) = edit {
            self.edit_server(server);
        }
    }

    /// Opens the editor of a saved `server`, with the changes left in it
    /// before, if any.
    pub(in crate::app::settings) fn edit_server(&mut self, server: Server) {
        let editor = self
            .settings
            .server_drafts
            .remove(&server.id)
            .unwrap_or_else(|| ServerEditor::new(server, false));
        self.settings.server_editor = Some(editor);
        self.settings.page = SettingsPage::Servers;
    }

    /// How the saved `server` stands, as a chip after its name; none while
    /// its answer is on its way.
    fn server_state(&self, d: &Config, server: &Server) -> Option<StateChip> {
        let answer = self.settings.server_lists.answer(server)?;
        let on_this_server = |model: Option<ModelRef>| model.is_some_and(|m| m.server == server.id);
        let searches = d.search_engine == SearchEngine::Server && on_this_server(d.search_model);
        let reads = d.read_engine == ReadEngine::Server && on_this_server(d.read_model);
        // A job that works, or the look for servers on this PC, may know of
        // an answer newer than the one the list keeps.
        let search_works =
            matches!(self.backend, BackendState::Ready { .. }) && self.search_retry.is_none();
        let works = (searches && search_works)
            || (reads && matches!(self.read_state, ReadState::Works))
            || self.settings.local_servers.found.iter().any(|found| {
                !found.needs_key && crate::net::same_place(&found.base_url, &server.base_url)
            });
        let answer = if works { Answer::Answers } else { answer };
        Some(state_chip(answer, searches || reads))
    }

    /// Puts the open server editor away. Changes not saved stay as a draft,
    /// shown on the server's row until Save or Discard (D61). True if an
    /// editor was open.
    pub(in crate::app) fn stash_server_editor(&mut self) -> bool {
        let Some(editor) = self.settings.server_editor.take() else {
            return false;
        };
        let config = self.settings.draft.as_ref().unwrap_or(&self.cfg);
        let changed = match config.servers.iter().find(|s| s.id == editor.server.id) {
            Some(saved) => *saved != editor.server,
            None => {
                editor.server
                    != Server {
                        id: editor.server.id,
                        ..Default::default()
                    }
            }
        };
        if changed {
            self.settings.server_drafts.insert(editor.server.id, editor);
        }
        true
    }

    pub(in crate::app::settings) fn add_server(&mut self, d: &Config) {
        let server = Server {
            id: d.next_server_id(),
            ..Default::default()
        };
        self.settings.server_editor = Some(ServerEditor::new(server, true));
        // The editor is part of the Servers page.
        self.settings.page = SettingsPage::Servers;
    }

    /// The question before anything goes to a server outside this PC, in
    /// the section it is about: search by meaning's when the history would
    /// go (`for_search`), else the reading section's.
    pub(in crate::app::settings) fn send_question(
        &mut self,
        ui: &mut Ui,
        d: &mut Config,
        for_search: bool,
    ) {
        let Some(pending) = &self.settings.pending_send else {
            return;
        };
        if pending.search.is_some() != for_search {
            return;
        }
        let answer = send_question_row(
            ui,
            &pending.search,
            &pending.reader,
            &t!("settings-server-send"),
        );
        if let Some(agreed) = answer {
            let pending = self
                .settings
                .pending_send
                .take()
                .expect("a question is showing");
            if agreed {
                for url in pending.search.iter().chain(&pending.reader) {
                    d.allow_server(url);
                }
                d.search_engine = pending.config.search_engine;
                d.search_model = pending.config.search_model;
                d.read_engine = pending.config.read_engine;
                d.read_model = pending.config.read_model;
            }
        }
    }

    /// What applying `d` would start sending to servers outside this PC that
    /// What applying `d` would start sending to servers outside this PC that
    /// the user hasn't agreed to yet: the history to the search server, and
    /// the copied images to the reader. Their addresses.
    pub(in crate::app::settings) fn unagreed(
        &self,
        d: &Config,
    ) -> (Option<String>, Option<String>) {
        let outside = |url: &str| !crate::net::is_on_this_pc(url) && !d.is_server_allowed(url);
        let backend = d.search_backend();
        let search = match &backend {
            EmbedBackend::Server(s)
                if backend != self.cfg.search_backend() && outside(&s.base_url) =>
            {
                Some(s.base_url.clone())
            }
            _ => None,
        };
        let reader = d.text_reader();
        let reader = match &reader {
            TextReader::Server(r) if reader != self.cfg.text_reader() && outside(&r.base_url) => {
                Some(r.base_url.clone())
            }
            _ => None,
        };
        (search, reader)
    }

    /// Holds back a change that would start sending to a server outside
    /// this PC: `d` goes back to `before`, and the question shows.
    pub(in crate::app::settings) fn hold_unagreed(&mut self, d: &mut Config, before: Config) {
        let (search, reader) = self.unagreed(d);
        if search.is_none() && reader.is_none() {
            return;
        }
        let config = std::mem::replace(d, before);
        self.settings.pending_send = Some(PendingSend {
            config,
            search,
            reader,
        });
        self.settings.page = SettingsPage::Search;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::view::search_words;
    use crate::catalog;
    use crate::config::{ModelJob, ReadSettings, SearchSettings};
    use crate::embed::local::LocalServer;

    #[test]
    fn studio_address_goes_only_to_unsloth_servers_at_the_old_one() {
        let server = |kind, base_url: &str| Server {
            kind,
            base_url: base_url.into(),
            ..Server::default()
        };
        let from = "http://127.0.0.1:8888/v1/embeddings";
        let studio = "http://127.0.0.1:8891/v1";
        let mut servers = [
            server(ServerKind::Unsloth, "http://localhost:8888/v1"),
            server(ServerKind::Unsloth, "http://127.0.0.1:9000/v1"),
            server(ServerKind::LlamaCpp, "http://127.0.0.1:8888/v1"),
        ];
        let moved: Vec<bool> = servers
            .iter_mut()
            .map(|s| move_to_studio(s, from, studio))
            .collect();
        assert_eq!(moved, [true, false, false]);
        let addresses: Vec<&str> = servers.iter().map(|s| s.base_url.as_str()).collect();
        assert_eq!(
            addresses,
            [
                studio,
                "http://127.0.0.1:9000/v1",
                "http://127.0.0.1:8888/v1"
            ]
        );
    }

    /// Red means something is broken now: a silent server no job uses is
    /// gray, and only the red one says it is in use.
    #[test]
    fn only_a_silent_server_in_use_is_red() {
        let color = |answer, is_in_use| state_chip(answer, is_in_use).color;
        assert_eq!(color(Answer::Silent, true), RED);
        assert_eq!(color(Answer::Silent, false), Color32::GRAY);
        for is_in_use in [false, true] {
            assert_eq!(color(Answer::Answers, is_in_use), GREEN);
            assert_eq!(color(Answer::NeedsKey, is_in_use), AMBER);
        }
        let words = |is_in_use| state_chip(Answer::Silent, is_in_use).words;
        assert_ne!(words(true), words(false));
    }

    #[test]
    fn a_new_type_keeps_an_address_the_user_typed() {
        let mut server = Server::default();
        choose_kind(&mut server, ServerKind::Unsloth);
        assert_eq!(
            (server.base_url.as_str(), server.name.as_str()),
            ("http://127.0.0.1:8888/v1", "Unsloth")
        );
        // Unsloth on another port, then another type: the port stays.
        server.base_url = "http://127.0.0.1:3333/v1".into();
        choose_kind(&mut server, ServerKind::Vllm);
        assert_eq!(server.base_url, "http://127.0.0.1:3333/v1");
        assert_eq!(server.name, "vLLM", "the usual name follows the type");
        server.name = "Work PC".into();
        choose_kind(&mut server, ServerKind::Ollama);
        assert_eq!(server.name, "Work PC", "a name the user gave stays");
    }

    #[test]
    fn models_are_called_by_their_name_then_their_id() {
        let mut model = Model::default();
        assert_eq!(model_label(&model), t!("settings-server-default"));
        model.model = "qwen3-embedding-0.6b".into();
        assert_eq!(model_label(&model), "qwen3-embedding-0.6b");
        model.name = "Qwen3 Embedding".into();
        assert_eq!(model_label(&model), "Qwen3 Embedding");
    }

    /// In a sentence, a server without a name goes by its address, which
    /// reads left to right; a name keeps its own direction.
    #[test]
    fn a_server_in_a_sentence_reads_in_its_own_direction() {
        let mut server = Server {
            base_url: "http://[::1]:8080/v1".into(),
            ..Default::default()
        };
        assert_eq!(
            server_in_sentence(&server),
            super::bidi::left_to_right("[::1]:8080")
        );
        server.name = "خادم العمل".into();
        assert_eq!(
            server_in_sentence(&server),
            super::bidi::isolate("خادم العمل")
        );
    }

    #[test]
    fn filling_in_takes_the_name_and_keeps_what_was_given() {
        let entry = catalog::Entry {
            id: "nomic-embed-text-v1.5".into(),
            name: "Nomic Embed v1.5".into(),
            ..Default::default()
        };
        let mut model = Model::default();
        finish_fill(&mut model, Ok(Some(entry.clone())), None);
        assert_eq!(model.name, "Nomic Embed v1.5");
        model.name = "Mine".into();
        finish_fill(&mut model, Ok(Some(entry)), None);
        assert_eq!(model.name, "Mine");
        assert_eq!(finish_fill(&mut model, Ok(None), None).len(), 1);
        // A model models.dev doesn't list takes the server's name for it.
        let mut model = Model::default();
        let said = finish_fill(&mut model, Ok(None), Some("NVIDIA: Nemotron 3.5 Embed 8B"));
        assert_eq!(model.name, "NVIDIA: Nemotron 3.5 Embed 8B");
        assert_eq!(said.len(), 1);
    }

    /// The search finds a model by any words of its id or its name, and a
    /// model picked from the list takes the server's name for it, but not
    /// over a name of the user's own.
    #[test]
    fn the_model_list_is_searched_and_names_the_model_picked() {
        let listed: Vec<String> = ["nvidia/nemotron-3.5-embed-8b:free", "cohere/embed-5-fast"]
            .map(String::from)
            .into();
        let names = HashMap::from([(
            "nvidia/nemotron-3.5-embed-8b:free".to_string(),
            "NVIDIA: Nemotron 3.5 Embed 8B (free)".to_string(),
        )]);
        let found = |search: &str| models_matching(&listed, &names, &search_words(search)).count();
        assert_eq!(found(""), 2);
        assert_eq!(found("cohere"), 1);
        assert_eq!(found("nemotron FREE"), 1);
        assert_eq!(found("NVIDIA: Nemotron"), 1);
        assert_eq!(found("mistral"), 0);
        let (mut model, mut name) = ("cohere/embed-5-fast".to_string(), String::new());
        pick_model(&mut model, Some(&mut name), &names, &listed[0]);
        assert_eq!(
            (model.as_str(), name.as_str()),
            (listed[0].as_str(), "NVIDIA: Nemotron 3.5 Embed 8B (free)")
        );
        // Back to a model without a name: the server's name for the other goes.
        pick_model(&mut model, Some(&mut name), &names, &listed[1]);
        assert_eq!(name, "");
        name = "My search model".into();
        pick_model(&mut model, Some(&mut name), &names, &listed[0]);
        assert_eq!(name, "My search model");
    }

    /// The model menu's search finds a server's models by their name, their
    /// id, the server's name for them or the server's own name, and leaves
    /// out the servers it finds nothing on.
    #[test]
    fn the_model_menu_is_searched_by_model_and_server() {
        let model = |model: &str, name: &str| Model {
            id: 1,
            model: model.into(),
            name: name.into(),
            job: ModelJob::Search(Default::default()),
        };
        let servers = [
            Server {
                id: 1,
                kind: ServerKind::OpenRouter,
                name: "OpenRouter".into(),
                models: vec![model("nvidia/nemotron-3.5-embed-8b:free", "")],
                ..Default::default()
            },
            Server {
                id: 2,
                kind: ServerKind::LlamaCpp,
                name: "llama.cpp".into(),
                models: vec![model("embeddinggemma-300m", "Gemma")],
                ..Default::default()
            },
        ];
        let names = HashMap::from([
            (
                "nvidia/nemotron-3.5-embed-8b:free".to_string(),
                "NVIDIA: Nemotron 3.5 Embed 8B (free)".to_string(),
            ),
            (
                "cohere/embed-5-fast".to_string(),
                "Cohere: Embed 5 Fast".to_string(),
            ),
        ]);
        let no_names = HashMap::new();
        let others = [
            (1, vec!["cohere/embed-5-fast".to_string()], &names),
            (2, Vec::new(), &no_names),
        ];
        // By server: how many models it has and how many it lists besides.
        let found = |search: &str| -> Vec<(u32, usize, usize)> {
            models_found(&servers, &others, true, &search_words(search))
                .iter()
                .map(|(server, models, more, _)| (server.id, models.len(), more.len()))
                .collect()
        };
        assert_eq!(found(""), [(1, 1, 1), (2, 1, 0)]);
        assert_eq!(found("OPENROUTER"), [(1, 1, 1)]);
        assert_eq!(found("nemotron free"), [(1, 1, 0)]);
        assert_eq!(found("cohere fast"), [(1, 0, 1)]);
        assert_eq!(found("gemma"), [(2, 1, 0)]);
        assert_eq!(found("mistral"), Vec::<(u32, usize, usize)>::new());
    }

    /// A model's name too long for its row is cut to fit and says so; a
    /// short one stays whole with the words searched for in it.
    #[test]
    fn a_long_model_name_is_cut_to_its_row() {
        let ctx = egui::Context::default();
        crate::app::view::add_fonts(&ctx);
        crate::app::view::style(&ctx, DarkPanels::Lighter);
        // The fonts take effect from the next frame; the font atlas uploads
        // no renderer takes here are dropped.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let font = FontId::proportional(size::BODY);
            let color = ui.visuals().text_color();
            let long = "VoyageAI by MongoDB: voyage-multimodal-3.5, a long name for a row";
            let (line, cut) = model_line(ui, long, &[], font.clone(), color, 200.0);
            assert!(cut, "cut");
            assert!(line.size().x <= 200.0, "{} wide", line.size().x);
            let short = "Cohere: Embed 5 Fast";
            let (line, cut) = model_line(ui, short, &search_words("embed"), font, color, 200.0);
            assert!(!cut, "whole");
            assert_eq!(line.text(), short);
        });
        output.textures_delta.clear();
    }

    /// In a card of the widest settings column, the seven types of server
    /// fit in one row of tiles, which reaches from the row's start to its
    /// end.
    #[test]
    fn the_server_types_fit_in_one_row() {
        let ctx = egui::Context::default();
        crate::app::view::add_fonts(&ctx);
        crate::app::view::style(&ctx, DarkPanels::Lighter);
        ctx.enable_accesskit();
        // The fonts take effect from the next frame; the font atlas uploads
        // no renderer takes here are dropped.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let mut server = Server::default();
        let mut row = Rect::NOTHING;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let column = Rect::from_min_size(
                ui.max_rect().min,
                Vec2::new(super::super::COLUMN_WIDTH, 400.0),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(column), |ui| {
                card(ui, |ui| {
                    row = card_row(ui, false, |ui| {
                        kind_tiles(ui, &mut server);
                        ui.max_rect()
                    });
                });
            });
        });
        output.textures_delta.clear();
        let update = output.platform_output.accesskit_update.expect("a tree");
        let tops: Vec<f64> = update
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == egui::accesskit::Role::RadioButton)
            .filter_map(|(_, node)| node.bounds().map(|bounds| bounds.y0))
            .collect();
        assert_eq!(tops.len(), ServerKind::ALL.len());
        assert!(tops.iter().all(|top| *top == tops[0]), "{tops:?}");
        let tiles = update
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == egui::accesskit::Role::RadioButton)
            .filter_map(|(_, node)| node.bounds());
        let (start, end) = tiles.fold((f64::INFINITY, f64::NEG_INFINITY), |(start, end), b| {
            (start.min(b.x0), end.max(b.x1))
        });
        assert!((start as f32 - row.left()).abs() <= 0.5, "{start} {row:?}");
        assert!((end as f32 - row.right()).abs() <= 0.5, "{end} {row:?}");
    }

    /// The Model on the server row of a model's settings, set in under its
    /// model in the widest column, with the models the server lists, drawn
    /// in a new window until a frame needs no pass again: the row's rect,
    /// its control's, and whether the list's button shows.
    fn settled_model_row(listed: &[String]) -> (Rect, Rect, bool) {
        let ctx = egui::Context::default();
        crate::app::view::add_fonts(&ctx);
        crate::app::view::style(&ctx, DarkPanels::Lighter);
        ctx.enable_accesskit();
        let mut model = String::new();
        let (mut row, mut control) = (Rect::NOTHING, Rect::NOTHING);
        let mut draw = |ui: &mut Ui| {
            // As in the settings' column, where the pages set their gaps.
            ui.spacing_mut().item_spacing.y = 0.0;
            let column = Rect::from_min_size(
                ui.max_rect().min,
                Vec2::new(super::super::COLUMN_WIDTH, 400.0),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(column), |ui| {
                card(ui, |ui| {
                    nested(ui, |ui| {
                        row = card_row(ui, false, |ui| {
                            let _ = setting_content(
                                ui,
                                &t!("settings-model-on-the-server"),
                                &t!("settings-model-on-the-server-hint"),
                                &t!("settings-model-on-the-server-help"),
                                false,
                                false,
                                |ui| {
                                    model_field(
                                        ui,
                                        &mut model,
                                        None,
                                        listed,
                                        &HashMap::new(),
                                        None,
                                    );
                                    control = ui.min_rect();
                                },
                            );
                            ui.min_rect()
                        });
                    });
                });
            });
        };
        // The fonts take effect from the next frame; the font atlas uploads
        // no renderer takes here are dropped.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let mut output = ctx.run_ui(egui::RawInput::default(), &mut draw);
        for _ in 0..3 {
            if !output.platform_output.requested_discard() {
                break;
            }
            output = ctx.run_ui(egui::RawInput::default(), &mut draw);
        }
        assert!(
            !output.platform_output.requested_discard(),
            "the row settles"
        );
        output.textures_delta.clear();
        let update = output.platform_output.accesskit_update.expect("a tree");
        let button = t!("settings-server-models");
        let has_button = update
            .nodes
            .iter()
            .any(|(_, node)| node.label() == Some(button.as_str()));
        (row, control, has_button)
    }

    /// The model's name field without and with the list's button: the
    /// control is as wide either way, and stays beside its text, centred
    /// on it, in the room a model's settings have.
    fn check_model_field_keeps_its_width() {
        let (row, alone, has_button) = settled_model_row(&[]);
        assert!(!has_button, "no list yet");
        let listed = ["embeddinggemma-300m".to_string(), "nomic-embed-text".into()];
        let (listed_row, with_button, has_button) = settled_model_row(&listed);
        assert!(has_button, "the list's button");
        assert!(
            (with_button.width() - alone.width()).abs() <= 0.5,
            "{with_button:?} with the button, {alone:?} without"
        );
        for (row, control) in [(row, alone), (listed_row, with_button)] {
            let off = control.center().y - row.center().y;
            assert!(off.abs() <= 0.5, "{control:?} beside its text in {row:?}");
        }
    }

    crate::test_ui::arabic_test_pair!(
        the_model_field_keeps_its_width,
        the_model_field_keeps_its_width_right_to_left,
        the_model_field_keeps_its_width_in_arabic,
        check_model_field_keeps_its_width
    );

    use crate::test_ui::window as light_window;

    /// `frames` frames of a reading model's settings in a server's editor,
    /// its prompt `prompt`, set in under the model in the widest column:
    /// the height of the prompt's row, the last of the card, from the line
    /// above it.
    fn prompt_row_height(ctx: &egui::Context, prompt: &str, frames: usize) -> f32 {
        let mut settings = ReadSettings {
            prompt: prompt.to_string(),
        };
        let mut inside = Rect::NOTHING;
        let mut lines = Vec::new();
        for _ in 0..frames {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                // As in the settings' column, where the pages set their gaps.
                ui.spacing_mut().item_spacing.y = 0.0;
                let column = Rect::from_min_size(
                    ui.max_rect().min,
                    Vec2::new(super::super::COLUMN_WIDTH, 600.0),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(column), |ui| {
                    card(ui, |ui| {
                        nested(ui, |ui| {
                            // The row before it in the editor.
                            plain_setting(ui, &t!("settings-model-name"), "", "", |_| {});
                            read_prompt(ui, &mut settings);
                        });
                        inside = ui.min_rect();
                    });
                });
            });
            output.textures_delta.clear();
            let color = line_color(false);
            lines = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::LineSegment { points, stroke } if stroke.color == color => {
                        Some(points[0].y)
                    }
                    _ => None,
                })
                .collect();
        }
        assert_eq!(lines.len(), 1, "a line between the two rows: {lines:?}");
        inside.bottom() - lines[0]
    }

    /// A reading model's prompt of four lines cut back to one, and back to
    /// four: in the frame it changes in, the prompt's row takes the height
    /// of one that started with that prompt.
    #[test]
    fn a_prompt_rows_height_follows_its_box() {
        let four = "Read the text.\nKeep its layout.\nKeep its tables.\nAdd nothing.";
        let one = "Read the text.";
        let fresh_four = prompt_row_height(&light_window(), four, 4);
        let fresh_one = prompt_row_height(&light_window(), one, 4);
        assert!(
            fresh_four > fresh_one,
            "{fresh_four} for four lines, {fresh_one} for one"
        );
        let ctx = light_window();
        prompt_row_height(&ctx, four, 4);
        let cut = prompt_row_height(&ctx, one, 1);
        assert!(
            (cut - fresh_one).abs() <= 0.5,
            "{cut} after the cut, {fresh_one} from the start"
        );
        let grown = prompt_row_height(&ctx, four, 1);
        assert!(
            (grown - fresh_four).abs() <= 0.5,
            "{grown} grown again, {fresh_four} from the start"
        );
    }

    #[test]
    fn type_tiles_share_their_lines_from_the_reading_start() {
        let lines = |places: &[Rect]| {
            let mut tops: Vec<f32> = places.iter().map(|place| place.top()).collect();
            tops.dedup();
            tops.len()
        };
        for rtl in [false, true] {
            let places = tile_places(606.0, 7, rtl);
            assert_eq!(lines(&places), 1);
            let (first, last) = (places[0], places[6]);
            let (start, end) = if rtl {
                (606.0 - first.right(), last.left())
            } else {
                (first.left(), 606.0 - last.right())
            };
            assert!(start.abs() < 0.01 && end.abs() < 0.01, "{places:?}");
            // In a narrow column, two to a line, the last alone.
            let places = tile_places(242.0, 7, rtl);
            assert_eq!(lines(&places), 4);
            assert!((places[1].width() - (242.0 - space::SMALL) / 2.0).abs() < 0.01);
        }
    }

    #[test]
    fn naming_a_known_model_takes_its_prompts_unless_the_user_wrote_some() {
        let gemma = "unsloth/embeddinggemma-300m-GGUF";
        let mut s = SearchSettings::default();
        take_known_prompts(&mut s, "", gemma);
        assert_eq!(s.query_prefix, SearchSettings::GEMMA_QUERY);
        // Another known model takes its own in place of the old model's.
        take_known_prompts(&mut s, gemma, "nomic-embed-text");
        assert_eq!(s.query_prefix, "search_query: ");
        // The user's own words stay.
        s.query_prefix = "mine: ".into();
        take_known_prompts(&mut s, "nomic-embed-text", gemma);
        assert_eq!(s.query_prefix, "mine: ");
    }

    #[test]
    fn a_found_server_keeps_its_reading_models_and_use_turns_reading_on() {
        let found = LocalServer {
            kind: ServerKind::LlamaCpp,
            base_url: "http://127.0.0.1:8080/v1".into(),
            models: vec![
                "embeddinggemma-300m".into(),
                "ggml-org/GLM-OCR-GGUF".into(),
                "llama-3-8b".into(),
            ],
            needs_key: false,
        };
        let mut d = Config::default();
        let server = found_server(&d, &found);
        let jobs: Vec<bool> = server.models.iter().map(Model::is_search).collect();
        assert_eq!(jobs, [true, false], "{:?}", server.models);
        let ModelJob::Read(read) = &server.models[1].job else {
            panic!("a reading model");
        };
        assert_eq!(read.prompt, crate::config::ReaderServer::PROMPT);

        let at = use_found(&mut d, &found, "ggml-org/GLM-OCR-GGUF", false);
        assert_eq!(d.read_engine, ReadEngine::Server);
        assert_eq!(d.read_model, Some(at));
        assert_eq!(d.search_engine, SearchEngine::Off);
    }
}
