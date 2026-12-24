//! Server editor page, kind tiles, model settings, and launch commands.

use super::*;
use crate::catalog;
use crate::config::{
    Model, ModelJob, ModelRef, ReadEngine, ReadSettings, SearchEngine, SearchSettings, Server,
    ServerKind,
};

/// A new type fills in its usual address and name, unless the user typed
/// others: a server on another port keeps its port.
pub(super) fn choose_kind(server: &mut Server, kind: ServerKind) {
    let was = server.kind;
    if kind == was {
        return;
    }
    let address = server.base_url.trim().trim_end_matches('/');
    if address.is_empty() || address == was.address() {
        server.base_url = kind.address().to_string();
    }
    let name = server.name.trim();
    if name.is_empty() || name == was.name() || name == kind_name(was) {
        server.name = kind.name().to_string();
    }
    server.kind = kind;
    if kind != ServerKind::LlamaCpp {
        server.launch = None;
    }
}

/// The type of server, as a row of tiles.
pub(super) fn kind_tiles(ui: &mut Ui, server: &mut Server) {
    let width = ui.available_width();
    let places = tile_places(width, ServerKind::ALL.len(), i18n::rtl());
    let height = places
        .iter()
        .map(|place| place.bottom())
        .fold(0.0, f32::max);
    let (area, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    for (index, (kind, place)) in ServerKind::ALL.into_iter().zip(places).enumerate() {
        let selected = server.kind == kind;
        let rect = place.translate(area.min.to_vec2());
        if kind_tile(ui, rect, index, kind, selected).clicked() {
            choose_kind(server, kind);
        }
    }
}

/// How narrow a type's tile can be: seven fit in one row of a card in the
/// widest settings column.
pub(super) const KIND_TILE_LEAST_WIDTH: f32 = 78.0;

/// How tall a type's tile is.
pub(super) const KIND_TILE_HEIGHT: f32 = 62.0;

/// Where `count` tiles go in a row `width` wide, from its top left corner:
/// as many to a line as fit, each as wide as the line's room shared among
/// them, so a full line's first tile starts and its last one ends on the
/// row's edges. They are placed from the reading start, from the right
/// when `rtl`.
pub(super) fn tile_places(width: f32, count: usize, rtl: bool) -> Vec<Rect> {
    let gap = space::SMALL;
    let fit = ((width + gap) / (KIND_TILE_LEAST_WIDTH + gap)).floor() as usize;
    let per_line = fit.clamp(1, count.max(1));
    let tile = ((width - gap * (per_line - 1) as f32) / per_line as f32).max(0.0);
    (0..count)
        .map(|index| {
            let (line, place) = (index / per_line, index % per_line);
            let x = place as f32 * (tile + gap);
            let x = if rtl { width - x - tile } else { x };
            let y = line as f32 * (KIND_TILE_HEIGHT + gap);
            Rect::from_min_size(Pos2::new(x, y), Vec2::new(tile, KIND_TILE_HEIGHT))
        })
        .collect()
}

/// A type's logo above its name, in `rect`, the `index`th of the tiles.
pub(super) fn kind_tile(
    ui: &mut Ui,
    rect: Rect,
    index: usize,
    kind: ServerKind,
    selected: bool,
) -> egui::Response {
    let name = kind_name(kind);
    let id = ui.scope_id().with(("server-kind", index));
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, &name));
    let v = ui.visuals();
    let (fill, stroke, color) = if selected {
        let shade = text_shade(accent(), v.dark_mode);
        (chosen_page(accent()), Stroke::new(1.5, shade), shade)
    } else if resp.hovered() {
        (
            v.widgets.hovered.weak_bg_fill,
            Stroke::NONE,
            v.strong_text_color(),
        )
    } else {
        (
            v.widgets.inactive.weak_bg_fill,
            Stroke::NONE,
            v.text_color(),
        )
    };
    let p = ui.painter();
    p.rect(
        rect,
        CornerRadius::same(radius::MEDIUM),
        fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    let logo = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + 21.0),
        Vec2::splat(24.0),
    );
    icons::paint_logo(p, logo, kind, color);
    paint_text(
        ui,
        p,
        Pos2::new(rect.center().x, rect.bottom() - 14.0),
        egui::Align2::CENTER_CENTER,
        &name,
        FontId::proportional(size::SMALL),
        color,
    );
    resp
}

impl App {
    /// The editor of one server, drawn in place of the Servers page.
    pub(in crate::app::settings) fn server_editor_page(&mut self, ui: &mut Ui, d: &mut Config) {
        let Some(mut editor) = self.settings.server_editor.take() else {
            return;
        };
        let ctx = ui.ctx().clone();
        // Where llama-server is on this PC, for its command.
        if editor.server.kind == ServerKind::LlamaCpp {
            self.settings.local_servers.look(&ctx, &d.programs_off);
        }
        let llama_found = self
            .settings
            .local_servers
            .programs
            .iter()
            .find(|p| p.kind == ServerKind::LlamaCpp)
            .cloned();
        let mut close = false;
        let mut save = false;
        let mut delete = false;
        // An error the user asked to copy.
        let mut copy: Option<String> = None;

        let strong = ui.visuals().strong_text_color();
        let weak = ui.visuals().weak_text_color();
        ui.add_space(space::SMALL);
        row(ui, |ui| {
            if icons::icon_button_ex(
                ui,
                Icon::Back,
                &t!("settings-server-back"),
                Vec2::splat(BACK_BUTTON),
                BACK_ARROW,
                None,
                None,
            )
            .clicked()
            {
                close = true;
            }
            let title = if editor.is_new {
                t!("settings-server-add-title")
            } else {
                t!("settings-server-edit-title")
            };
            title_lbl(ui, &title, size::LARGE, strong);
        });

        let can_save = section(ui, &t!("settings-server-kind"), |ui| {
            let ServerEditor {
                server,
                found,
                show_key,
                ..
            } = &mut editor;
            card_row(ui, false, |ui| kind_tiles(ui, server));
            plain_setting(
                ui,
                &t!("settings-server-name"),
                &t!("settings-server-name-hint"),
                "",
                |ui| {
                    let field = ui.add(
                        Field::singleline(&mut server.name)
                            .hint_text(crate::net::host(&server.base_url))
                            .desired_width(280.0),
                    );
                    set_name(&field, &row_title(ui));
                },
            );
            // The address, and under it what the server said.
            card_row(ui, false, |ui| {
                let mut check = false;
                setting_content(
                    ui,
                    &t!("settings-server-address"),
                    &t!("settings-server-address-hint"),
                    "",
                    false,
                    false,
                    |ui| {
                        if ui
                            .button(txt(
                                &t!("settings-server-test-connection"),
                                size::CONTROL,
                                None,
                            ))
                            .clicked()
                        {
                            check = true;
                        }
                        let usual = match server.kind.address() {
                            "" => "http://127.0.0.1:8080/v1",
                            usual => usual,
                        };
                        let field = ui.add(
                            Field::singleline(&mut server.base_url)
                                .hint_text(usual)
                                .desired_width(280.0),
                        );
                        set_name(&field, &row_title(ui));
                    },
                );
                found.poll();
                if check {
                    found.fetch(&server.base_url, &server.api_key, server.kind, &ctx);
                } else {
                    found.fetch_when_settled(&server.base_url, &server.api_key, server.kind, &ctx);
                }
                let said =
                    found.pending.is_some() || found.error.is_some() || !found.url.is_empty();
                let error = found.error.as_ref().filter(|_| found.pending.is_none());
                if let Some(e) = error {
                    // All of it, in the card's width, and to copy.
                    if error_note(ui, e) {
                        copy = Some(e.clone());
                    }
                    // Unsloth Studio runs at another address: one click puts
                    // it in the field, and Save keeps it.
                    if let Some(studio) = found.studio.clone() {
                        let text = t!("settings-server-use-studio-address");
                        if ui.button(txt(&text, size::CONTROL, None)).clicked() {
                            server.base_url = studio;
                        }
                    }
                } else if said {
                    super::view::row_wrapped(ui, |ui| {
                        if found.pending.is_some() {
                            super::view::slow_spinner(ui, 12.0, None);
                            lbl(ui, &t!("settings-server-checking"), size::SMALL, weak);
                        } else if !found.url.is_empty() {
                            let count = found
                                .found
                                .listed
                                .len()
                                .max(found.found.embedding.len())
                                .max(usize::from(found.found.default.is_some()));
                            icons::chip(
                                ui,
                                Icon::Check,
                                &t!("settings-server-found", count = count),
                                GREEN,
                            );
                        }
                    });
                }
            });
            // Save waits for an address; this says why.
            let can_save = !server.base_url.trim().is_empty();
            if !can_save {
                note(ui, &t!("settings-server-needs-address"));
            }
            if !server.base_url.trim().is_empty() && !crate::net::is_on_this_pc(&server.base_url) {
                let host = crate::net::host(&server.base_url);
                let text = if server
                    .base_url
                    .trim()
                    .to_ascii_lowercase()
                    .starts_with("http://")
                {
                    t!(
                        "settings-server-remote-http",
                        host = super::bidi::left_to_right(host)
                    )
                } else {
                    t!(
                        "settings-server-remote",
                        host = super::bidi::left_to_right(host)
                    )
                };
                warning(ui, &text);
            }
            plain_setting(
                ui,
                &t!("settings-server-key"),
                &t!("settings-server-key-hint"),
                &t!("settings-server-key-help"),
                |ui| {
                    let (eye, label) = if *show_key {
                        (Icon::EyeOff, t!("settings-server-hide-key"))
                    } else {
                        (Icon::Eye, t!("settings-server-show-key"))
                    };
                    if icons::icon_button_ex(ui, eye, &label, Vec2::splat(28.0), 16.0, None, None)
                        .clicked()
                    {
                        *show_key = !*show_key;
                    }
                    let hint = if server.kind == ServerKind::OpenRouter {
                        t!("settings-server-needed")
                    } else {
                        t!("settings-server-optional")
                    };
                    let field = ui.add(
                        Field::singleline(&mut server.api_key)
                            .password(!*show_key)
                            .hint_text(txt(&hint, size::BODY, None))
                            .desired_width(280.0),
                    );
                    set_name(&field, &row_title(ui));
                },
            );
            if server.kind == ServerKind::OpenRouter {
                // On unless the user lets providers that keep data answer.
                let mut private = !server.allows_data_collection;
                plain_setting(
                    ui,
                    &t!("settings-server-private"),
                    &t!("settings-server-private-hint"),
                    &t!("settings-server-private-help"),
                    |ui| {
                        toggle(ui, &mut private);
                    },
                );
                server.allows_data_collection = !private;
            }
            if server.kind == ServerKind::LlamaCpp {
                let found = llama_found.as_ref();
                if let Some(command) = launch_settings(ui, server, found) {
                    copy = Some(command);
                }
            }
            can_save
        });

        section(ui, &t!("settings-server-models-section"), |ui| {
            if editor.server.models.is_empty() {
                note(ui, &t!("settings-server-no-models"));
            }
            let mut remove = None;
            let mut test = None;
            let mut fill = None;
            let found = &editor.found.found;
            let default_name = found.default.clone().filter(|name| !name.is_empty());
            for model in editor.server.models.iter_mut() {
                let id = model.id;
                let open = editor.open == Some(id);
                ui.push_id(id, |ui| {
                    let job = if model.is_search() {
                        t!("settings-model-job-search")
                    } else {
                        t!("settings-model-job-read")
                    };
                    setting_row(ui, &model_label(model), "", "", open, false, |ui| {
                        if icons::icon_button_ex(
                            ui,
                            Icon::Delete,
                            &t!("settings-model-remove"),
                            Vec2::splat(28.0),
                            15.0,
                            None,
                            None,
                        )
                        .clicked()
                        {
                            remove = Some(id);
                        }
                        let testing = editor.tests.get(&id).is_some_and(|t| t.running.is_some());
                        if testing {
                            super::view::slow_spinner(ui, 14.0, None);
                        } else if tip(
                            ui.button(txt(&t!("settings-model-test"), size::CONTROL, None)),
                            &t!("settings-model-test-help"),
                        )
                        .clicked()
                        {
                            test = Some(id);
                        }
                        let size = Vec2::splat(28.0);
                        let toggle = if open {
                            icons::collapse_button(ui, &t!("settings-model-close"), size, 15.0)
                        } else {
                            let label = t!("settings-model-open");
                            icons::icon_button_ex(ui, Icon::Edit, &label, size, 15.0, None, None)
                        };
                        if toggle.clicked() {
                            editor.open = if open { None } else { Some(id) };
                        }
                        chip(ui, job, accent());
                    });
                    // Its settings and its test's result belong to it.
                    nested(ui, |ui| {
                        // The test's result first, near its button.
                        if let Some(t) = editor.tests.get(&id) {
                            if test_line(ui, t) {
                                copy = t.result.as_ref().and_then(|r| r.as_ref().err()).cloned();
                            }
                        }
                        if open {
                            // The server's default model is the one it embeds with.
                            let (listed, default) = if model.is_search() {
                                (found.for_search(), default_name.as_deref())
                            } else {
                                (found.listed.as_slice(), None)
                            };
                            model_settings(
                                ui,
                                model,
                                (listed, &found.names),
                                default,
                                editor.fills.get(&id),
                                &mut fill,
                            );
                        }
                    });
                });
            }
            card_row(ui, false, |ui| {
                row(ui, |ui| {
                    for (search, label) in [
                        (true, t!("settings-model-add-search")),
                        (false, t!("settings-model-add-read")),
                    ] {
                        if ui.button(txt(&label, size::CONTROL, None)).clicked() {
                            let job = if search {
                                ModelJob::Search(SearchSettings::default())
                            } else {
                                ModelJob::Read(ReadSettings::default())
                            };
                            let id = editor.server.next_model_id();
                            editor.server.models.push(Model {
                                id,
                                job,
                                ..Default::default()
                            });
                            editor.open = Some(id);
                        }
                    }
                });
            });

            // What the clicks above asked for.
            if let Some(id) = remove {
                editor.server.models.retain(|m| m.id != id);
                editor.tests.remove(&id);
                editor.fills.remove(&id);
            }
            if let Some(id) = test {
                if let Some(model) = editor.server.model(id) {
                    editor
                        .tests
                        .insert(id, start_test(&editor.server, model, &ctx));
                }
            }
            if let Some(id) = fill {
                let kind = editor.server.kind;
                if let Some(model) = editor.server.models.iter_mut().find(|m| m.id == id) {
                    let name = match model.model.trim() {
                        "" if model.is_search() => default_name.clone().unwrap_or_default(),
                        "" => String::new(),
                        name => name.to_string(),
                    };
                    let started = if name.is_empty() {
                        Fill {
                            running: None,
                            said: vec![t!("settings-model-fill-needs-name")],
                        }
                    } else {
                        start_fill(model, &name, kind, &ctx)
                    };
                    editor.fills.insert(id, started);
                }
            }
            for t in editor.tests.values_mut() {
                if let Some(result) = t.running.as_ref().and_then(|rx| rx.try_recv().ok()) {
                    t.running = None;
                    t.result = Some(result);
                }
            }
            let ServerEditor {
                server,
                fills,
                found,
                ..
            } = &mut editor;
            for (id, f) in fills.iter_mut() {
                if let Some(answer) = f.running.as_ref().and_then(|rx| rx.try_recv().ok()) {
                    f.running = None;
                    if let Some(model) = server.models.iter_mut().find(|m| m.id == *id) {
                        let listed_name = found.found.names.get(model.model.trim()).cloned();
                        f.said
                            .extend(finish_fill(model, answer, listed_name.as_deref()));
                    }
                }
            }

            // A model in use that is gone turns its job off at Save.
            let (search_gone, read_gone) = d.jobs_losing_their_model(&editor.server);
            if !editor.is_new && (search_gone || read_gone) {
                warning(ui, &t!("settings-server-in-use-removed"));
            }
        });

        let mut agreed = false;
        if let Some((search, reader)) = &editor.ask_send {
            ui.add_space(space::HUGE);
            let answer = card(ui, |ui| {
                send_question_row(ui, search, reader, &t!("settings-server-send-and-save"))
            });
            match answer {
                Some(true) => {
                    agreed = true;
                    save = true;
                }
                Some(false) => {
                    editor.ask_send = None;
                    editor.use_on_save = false;
                }
                None => {}
            }
        }

        // The jobs that are off and that this server has a model for: Save
        // and use turns them on with it.
        let (search_off, read_off) = d.jobs_server_can_start(&editor.server);
        // Save and Cancel on the page under the cards, on their edges.
        ui.add_space(space::LARGE);
        if editor.deleting {
            // What deleting turns off, above the question.
            let id = editor.server.id;
            let holds = |at: Option<ModelRef>| at.is_some_and(|at| at.server == id);
            let search_in_use = d.search_engine == SearchEngine::Server && holds(d.search_model);
            let read_in_use = d.read_engine == ReadEngine::Server && holds(d.read_model);
            let mut losses = Vec::new();
            if search_in_use {
                losses.push(t!("settings-server-delete-search-off"));
            }
            if read_in_use {
                losses.push(match ReadEngine::default() {
                    ReadEngine::Windows => t!("settings-server-delete-read-windows"),
                    _ => t!("settings-server-delete-read-off"),
                });
            }
            let color = ui.visuals().text_color();
            for loss in losses {
                let font = FontId::proportional(size::CONTROL);
                super::bidi::paragraph(ui, &loss, font, color);
            }
        }
        row(ui, |ui| {
            if !editor.is_new {
                let red = text_shade(RED, ui.visuals().dark_mode);
                if editor.deleting {
                    let question = t!(
                        "settings-server-delete-question",
                        name = server_in_sentence(&editor.server)
                    );
                    lbl(ui, &question, size::CONTROL, strong);
                    if ui
                        .button(txt(
                            &t!("settings-server-delete-confirm"),
                            size::CONTROL,
                            Some(red),
                        ))
                        .clicked()
                    {
                        delete = true;
                    }
                    if ui
                        .button(txt(&t!("common-cancel"), size::CONTROL, None))
                        .clicked()
                    {
                        editor.deleting = false;
                    }
                } else if ui
                    .add(
                        egui::Button::new(txt(
                            &t!("settings-server-delete"),
                            size::CONTROL,
                            Some(red),
                        ))
                        .frame_when_inactive(false),
                    )
                    .clicked()
                {
                    editor.deleting = true;
                }
            }
            far(ui, |ui| {
                if ui
                    .add_enabled(
                        can_save,
                        egui::Button::new(txt(
                            &t!("settings-server-save"),
                            size::BODY,
                            Some(Color32::WHITE),
                        ))
                        .fill(super::view::button_fill(accent()))
                        .min_size(Vec2::new(0.0, ACTION_HEIGHT)),
                    )
                    .react(ui)
                    .clicked()
                {
                    save = true;
                }
                if (search_off || read_off)
                    && ui
                        .add_enabled(
                            can_save,
                            egui::Button::new(txt(
                                &t!("settings-server-save-and-use"),
                                size::BODY,
                                None,
                            ))
                            .min_size(Vec2::new(0.0, ACTION_HEIGHT)),
                        )
                        .clicked()
                {
                    save = true;
                    editor.use_on_save = true;
                }
                let cancel = egui::Button::new(txt(&t!("common-cancel"), size::BODY, None))
                    .min_size(Vec2::new(0.0, ACTION_HEIGHT));
                if ui.add(cancel).clicked() {
                    close = true;
                }
            });
        });

        if let Some(text) = copy {
            self.run(Command::CopyText(text));
        }
        if delete {
            d.remove_server(editor.server.id);
            return;
        }
        if save && can_save {
            let mut candidate = d.with_server_saved(&editor.server, editor.use_on_save);
            let (search, reader) = self.unagreed(&candidate);
            if agreed {
                for url in search.iter().chain(&reader) {
                    candidate.allow_server(url);
                }
            } else if search.is_some() || reader.is_some() {
                editor.ask_send = Some((search, reader));
                self.settings.server_editor = Some(editor);
                return;
            }
            *d = candidate;
            return;
        }
        self.settings.server_editor = Some(editor);
        if close {
            self.stash_server_editor();
        }
    }
}

/// A model's settings, under its row.
pub(super) fn model_settings(
    ui: &mut Ui,
    model: &mut Model,
    (listed, names): (&[String], &HashMap<String, String>),
    default_name: Option<&str>,
    fill: Option<&Fill>,
    fill_clicked: &mut Option<u32>,
) {
    let id = model.id;
    plain_setting(
        ui,
        &t!("settings-model-on-the-server"),
        &t!("settings-model-on-the-server-hint"),
        &t!("settings-model-on-the-server-help"),
        |ui| {
            let before = model.model.clone();
            let name = Some(&mut model.name);
            model_field(ui, &mut model.model, name, listed, names, default_name);
            if model.model != before {
                if let ModelJob::Search(s) = &mut model.job {
                    take_known_prompts(s, &before, &model.model);
                }
            }
        },
    );
    plain_setting(
        ui,
        &t!("settings-model-name"),
        &t!("settings-model-name-hint"),
        "",
        |ui| {
            let hint = match model.model.trim() {
                "" => t!("settings-server-default"),
                name => name.to_string(),
            };
            let field = ui.add(
                Field::singleline(&mut model.name)
                    .hint_text(txt(&hint, size::BODY, None))
                    .desired_width(280.0),
            );
            set_name(&field, &row_title(ui));
        },
    );
    card_row(ui, false, |ui| {
        row(ui, |ui| {
            let running = fill.is_some_and(|f| f.running.is_some());
            if tip(
                ui.add_enabled(
                    !running,
                    egui::Button::new(txt(&t!("settings-model-fill"), size::CONTROL, None)),
                ),
                &t!("settings-model-fill-help"),
            )
            .clicked()
            {
                *fill_clicked = Some(id);
            }
            if running {
                super::view::slow_spinner(ui, 12.0, None);
                lbl(
                    ui,
                    &t!("settings-model-fill-looking"),
                    size::SMALL,
                    ui.visuals().weak_text_color(),
                );
            }
        });
    });
    for said in fill.map(|f| f.said.as_slice()).unwrap_or_default() {
        note(ui, said);
    }
    // The prompts and the rest, which most models need left as they are.
    advanced(ui, &format!("model-{id}-advanced"), |ui| {
        match &mut model.job {
            ModelJob::Search(s) => search_settings(ui, s),
            ModelJob::Read(r) => read_settings(ui, r),
        }
    });
}

/// A search model named `now` that was `before`: it takes the prompts the
/// new model is trained with, unless the prompts hold words of the user's
/// own, ones neither empty nor the old model's (D41).
pub(super) fn take_known_prompts(s: &mut SearchSettings, before: &str, now: &str) {
    let Some((query, document)) = catalog::known_prompts(now) else {
        return;
    };
    let empty = s.query_prefix.is_empty() && s.document_prefix.is_empty();
    let old_ones = catalog::known_prompts(before)
        .is_some_and(|(q, d)| s.query_prefix == q && s.document_prefix == d);
    if empty || old_ones {
        s.query_prefix = query.into();
        s.document_prefix = document.into();
    }
}

pub(super) fn search_settings(ui: &mut Ui, s: &mut SearchSettings) {
    setting_for(
        ui,
        &t!("settings-server-query-prompt"),
        &t!("settings-server-query-prompt-hint"),
        "",
        &mut s.query_prefix,
        String::new(),
        |ui, prefix| {
            let field = ui.add(
                Field::singleline(prefix)
                    .hint_text(txt(&t!("settings-server-none"), size::BODY, None))
                    .desired_width(280.0),
            );
            set_name(&field, &row_title(ui));
        },
    );
    setting_for(
        ui,
        &t!("settings-server-item-prompt"),
        &t!("settings-server-item-prompt-hint"),
        "",
        &mut s.document_prefix,
        String::new(),
        |ui, prefix| {
            let field = ui.add(
                Field::singleline(prefix)
                    .hint_text(txt(&t!("settings-server-none"), size::BODY, None))
                    .desired_width(280.0),
            );
            set_name(&field, &row_title(ui));
        },
    );
    setting_for(
        ui,
        &t!("settings-server-vector-size"),
        &t!("settings-server-vector-size-hint"),
        &t!("settings-server-vector-size-help"),
        &mut s.dimensions,
        0,
        |ui, dimensions| {
            let all = t!("settings-vector-all");
            let field = ui.add(
                egui::DragValue::new(dimensions)
                    .range(0..=16384)
                    .speed(8.0)
                    .custom_formatter(move |n, _| {
                        if n == 0.0 {
                            all.clone()
                        } else {
                            format!("{n:.0}")
                        }
                    })
                    .custom_parser(|text| match text.trim() {
                        "" => Some(0.0),
                        number => number.parse::<f64>().ok(),
                    }),
            );
            set_name(&field, &row_title(ui));
        },
    );
    setting_for(
        ui,
        &t!("settings-server-images"),
        &t!("settings-server-images-hint"),
        &t!("settings-server-images-help"),
        &mut s.images,
        false,
        toggle,
    );
}

pub(super) fn read_settings(ui: &mut Ui, r: &mut ReadSettings) {
    read_prompt(ui, r);
}

/// What a reading model is asked, in a box of several lines.
pub(super) fn read_prompt(ui: &mut Ui, r: &mut ReadSettings) {
    plain_setting(
        ui,
        &t!("settings-reader-prompt"),
        &t!("settings-reader-prompt-hint"),
        &t!("settings-reader-prompt-help"),
        |ui| {
            let field = ui.add(
                Field::multiline(&mut r.prompt)
                    .desired_rows(2)
                    .desired_width(280.0),
            );
            set_name(&field, &row_title(ui));
        },
    );
}

/// What a llama.cpp server's models do, for the command that starts it:
/// the job of its first model, and whether it has models for both jobs,
/// which one llama-server can't run.
pub(super) fn llama_role(server: &Server) -> (crate::llama::Role, bool) {
    let has = |search: bool| server.models.iter().any(|m| m.is_search() == search);
    let role = match server.models.first() {
        Some(m) if !m.is_search() => crate::llama::Role::Read,
        _ => crate::llama::Role::Search,
    };
    (role, has(true) && has(false))
}

/// The command that starts llama-server for a saved llama.cpp server: the
/// program from its settings, else the one `found` on this PC, else by its
/// name.
pub(in crate::app) fn llama_command(
    server: &Server,
    role: crate::llama::Role,
    found: Option<&crate::embed::programs::Program>,
) -> String {
    let launch = server.launch.clone().unwrap_or_default();
    let chosen = &launch.llama_server;
    let program = if !chosen.as_os_str().is_empty() && !is_bare_program(chosen) {
        chosen.clone()
    } else {
        found.map_or_else(|| PathBuf::from("llama-server"), |p| p.command_name())
    };
    let port = crate::llama::port_of(&server.base_url);
    crate::llama::command(role, &launch, port, &program)
}

/// Whether `path` is llama-server by its name alone, as the app's own
/// launcher saved it, which PATH finds.
pub(super) fn is_bare_program(path: &std::path::Path) -> bool {
    path.parent()
        .is_none_or(|folder| folder.as_os_str().is_empty())
}

/// llama.cpp only, closed until opened: the command that starts
/// llama-server with the server's model (D113), and the choices behind it.
/// The command, when its Copy button was clicked.
pub(super) fn launch_settings(
    ui: &mut Ui,
    server: &mut Server,
    found: Option<&crate::embed::programs::Program>,
) -> Option<String> {
    let (role, both) = llama_role(server);
    let mut copied = None;
    let name = t!("settings-server-command");
    fold(ui, &format!("llama-command-{}", server.id), &name, |ui| {
        if both {
            warning(ui, &t!("settings-server-one-model"));
        }
        let mut l = server.launch.clone().unwrap_or_default();
        // PATH finds it: the command names it alone.
        let on_path = found.is_some_and(|p| p.on_path);
        if !on_path || !is_bare_program(&l.llama_server) {
            plain_setting(
                ui,
                &t!("settings-server-program"),
                &t!("settings-server-program-hint"),
                "",
                |ui| path_field(ui, &mut l.llama_server, &["exe"]),
            );
        }
        plain_setting(ui, &t!("settings-server-model-file"), "", "", |ui| {
            path_field(ui, &mut l.gguf, &["gguf"])
        });
        plain_setting(
            ui,
            &t!("settings-server-hf"),
            &t!("settings-server-hf-hint"),
            "",
            |ui| {
                let field = ui.add(
                    Field::singleline(&mut l.hf)
                        .hint_text("ggml-org/GLM-OCR-GGUF")
                        .desired_width(280.0),
                );
                set_name(&field, &row_title(ui));
            },
        );
        plain_setting(
            ui,
            &t!("settings-server-projector"),
            &t!("settings-server-projector-hint"),
            "",
            |ui| {
                let mut p = l.mmproj.clone().unwrap_or_default();
                path_field(ui, &mut p, &["gguf"]);
                l.mmproj = if p.as_os_str().is_empty() {
                    None
                } else {
                    Some(p)
                };
            },
        );
        plain_setting(
            ui,
            &t!("settings-server-extra-args"),
            &t!("settings-server-extra-args-hint"),
            &t!("settings-server-extra-args-help"),
            |ui| {
                let field = ui.add(Field::singleline(&mut l.extra_args).desired_width(280.0));
                set_name(&field, &row_title(ui));
            },
        );
        // Kept only once something is chosen: a version before 0.13 would
        // start llama-server for a server that has them (D113).
        let port = crate::llama::port_of(&server.base_url);
        let chosen = LaunchConfig {
            port: 0,
            ..l.clone()
        } != LaunchConfig::default();
        server.launch = chosen.then_some(LaunchConfig { port, ..l });
        note(ui, &t!("settings-server-command-note"));
        card_row(ui, false, |ui| {
            let command = llama_command(server, role, found);
            if command_box(ui, &command) {
                copied = Some(command);
            }
        });
    });
    copied
}
