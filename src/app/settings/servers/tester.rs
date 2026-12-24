//! Live connection tests and model metadata auto-fill.

use super::*;
use crate::catalog;
use crate::config::{Model, ModelJob, ModelRef, Server, ServerKind};
use crate::embed::server::SearchTest;
use crate::i18n::log_server_error;
use crate::net::ServerError;

/// A test request to a model: running, or what it found.
#[derive(Default)]
pub(super) struct Test {
    pub(super) running: Option<Receiver<Result<Tested, String>>>,
    pub(super) result: Option<Result<Tested, String>>,
}

pub(super) enum Tested {
    Search(SearchTest),
    Read { text: String, took: Duration },
}

/// Filling in a model's details: the lookup on models.dev, and what it said.
#[derive(Default)]
pub(super) struct Fill {
    pub(super) running: Option<Receiver<Result<Option<catalog::Entry>, String>>>,
    pub(super) said: Vec<String>,
}

/// The test a Use runs on the model it put in use, and where that is.
pub(in crate::app) struct UseTest {
    pub(super) at: ModelRef,
    pub(super) test: Test,
}

pub(super) fn start_test(server: &Server, model: &Model, ctx: &egui::Context) -> Test {
    let (tx, rx) = channel();
    let c = ctx.clone();
    let failed = |e: anyhow::Error| log_server_error!("error-model-test", &e);
    if let Some(cfg) = server.search_config(model) {
        std::thread::spawn(move || {
            let r = crate::embed::server::test_search(cfg)
                .map(Tested::Search)
                .map_err(failed);
            let _ = tx.send(r);
            c.request_repaint();
        });
    } else if let Some(cfg) = server.read_config(model) {
        std::thread::spawn(move || {
            let r = crate::ocr::test_read(cfg)
                .map(|(text, took)| Tested::Read { text, took })
                .map_err(failed);
            let _ = tx.send(r);
            c.request_repaint();
        });
    }
    Test {
        running: Some(rx),
        result: None,
    }
}

/// Fills in what the app itself knows about the model at once, then looks
/// it up on models.dev in the background.
pub(super) fn start_fill(
    model: &mut Model,
    name: &str,
    kind: ServerKind,
    ctx: &egui::Context,
) -> Fill {
    let mut said = Vec::new();
    match &mut model.job {
        ModelJob::Search(s) => {
            if let Some((query, document)) = catalog::known_prompts(name) {
                if s.query_prefix.is_empty() && s.document_prefix.is_empty() {
                    s.query_prefix = query.into();
                    s.document_prefix = document.into();
                    said.push(t!("settings-model-fill-prompts"));
                }
            }
        }
        // Every reading model gets the same prompt (D37).
        ModelJob::Read(_) => {}
    }
    let provider = match kind {
        ServerKind::OpenRouter => Some("openrouter"),
        ServerKind::LmStudio => Some("lmstudio"),
        _ => None,
    };
    let (tx, rx) = channel();
    let (name, c) = (name.to_string(), ctx.clone());
    std::thread::spawn(move || {
        let r = catalog::look_up(&name, provider)
            .map_err(|e| log_error!("error-models-dev", error = format!("{e:#}")));
        let _ = tx.send(r);
        c.request_repaint();
    });
    Fill {
        running: Some(rx),
        said,
    }
}

/// What models.dev said, put into the model: its name, if it has none yet.
/// For a model models.dev doesn't list, the name the server gives it
/// (`listed_name`), if any.
pub(super) fn finish_fill(
    model: &mut Model,
    found: Result<Option<catalog::Entry>, String>,
    listed_name: Option<&str>,
) -> Vec<String> {
    let mut said = Vec::new();
    match found {
        Ok(Some(entry)) => {
            if model.name.trim().is_empty() && !entry.name.trim().is_empty() {
                model.name = entry.name.trim().to_string();
            }
            said.push(if entry.limit.context > 0 {
                t!(
                    "settings-model-fill-found",
                    name = super::bidi::isolate(&entry.name),
                    tokens = thousands(entry.limit.context)
                )
            } else {
                t!(
                    "settings-model-fill-found-no-limit",
                    name = super::bidi::isolate(&entry.name)
                )
            });
            match (&model.job, entry.takes_images()) {
                (ModelJob::Search(_), true) => said.push(t!("settings-model-fill-images")),
                (ModelJob::Read(_), false) => said.push(t!("settings-model-fill-no-images")),
                _ => {}
            }
        }
        Ok(None) => match listed_name {
            Some(name) => {
                if model.name.trim().is_empty() {
                    model.name = name.to_string();
                }
                said.push(t!(
                    "settings-model-fill-server-name",
                    name = super::bidi::isolate(name)
                ));
            }
            None => said.push(t!("settings-model-fill-not-found")),
        },
        Err(e) => said.push(e),
    }
    said
}

/// What sending to servers outside this PC means, before the user agrees,
/// and the answers: a row of the card. `answer` is the main button's text;
/// the answer clicked comes back.
pub(super) fn send_question_row(
    ui: &mut Ui,
    search: &Option<String>,
    reader: &Option<String>,
    answer: &str,
) -> Option<bool> {
    card_row(ui, false, |ui| {
        let strong = ui.visuals().strong_text_color();
        let font = FontId::proportional(size::CONTROL);
        if let Some(url) = search {
            let host = crate::net::host(url);
            let question = t!(
                "settings-server-send-question",
                host = super::bidi::left_to_right(host)
            );
            super::bidi::paragraph(ui, &question, font.clone(), strong);
        }
        if let Some(url) = reader {
            let host = crate::net::host(url);
            let question = t!(
                "settings-reader-send-question",
                host = super::bidi::left_to_right(host)
            );
            super::bidi::paragraph(ui, &question, font, strong);
        }
        row(ui, |ui| {
            let send = primary_button(ui, answer).clicked();
            let cancel_text = txt(&t!("settings-server-send-cancel"), size::CONTROL, None);
            let cancel = egui::Button::new(cancel_text).min_size(Vec2::new(0.0, ACTION_HEIGHT));
            let cancel = ui.add(cancel).clicked();
            if send {
                Some(true)
            } else if cancel {
                Some(false)
            } else {
                None
            }
        })
    })
}

/// A test's result, in a row under the model's. True when the user asked
/// to copy the error it failed with.
pub(super) fn test_line(ui: &mut Ui, test: &Test) -> bool {
    let Some(result) = &test.result else {
        return false;
    };
    card_row(ui, false, |ui| match result {
        // All of it, in the card's width, and to copy.
        Err(e) => error_note(ui, e),
        Ok(_) => {
            test_result(ui, result);
            false
        }
    })
}

pub(super) fn test_result(ui: &mut Ui, result: &Result<Tested, String>) {
    let seconds = |took: &Duration| format!("{:.1}", took.as_secs_f32());
    super::view::row_wrapped(ui, |ui| {
        match result {
            Ok(Tested::Search(t)) => {
                let works = if t.vectors > 1 {
                    t!(
                        "settings-model-test-multi",
                        vectors = t.vectors,
                        size = t.size,
                        seconds = seconds(&t.took)
                    )
                } else {
                    t!(
                        "settings-model-test-search",
                        size = t.size,
                        seconds = seconds(&t.took)
                    )
                };
                icons::chip(ui, Icon::Check, &works, GREEN)
            }
            Ok(Tested::Read { text, took }) => {
                let shown: String = text
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .chars()
                    .take(70)
                    .collect();
                // The test image says "Clipboard Manager".
                let read = text.to_lowercase().contains("clipboard");
                icons::chip(
                    ui,
                    if read { Icon::Check } else { Icon::Warning },
                    // The text read in its own direction, so its words don't
                    // run into the seconds after it.
                    &t!(
                        "settings-model-test-read",
                        text = super::bidi::isolate(&shown),
                        seconds = seconds(took)
                    ),
                    if read { GREEN } else { AMBER },
                )
            }
            Err(e) => icons::chip(ui, Icon::Warning, e, RED),
        };
    });
    // Whether images work, on a line of its own.
    let Ok(Tested::Search(SearchTest {
        images: Some(images),
        ..
    })) = result
    else {
        return;
    };
    super::view::row_wrapped(ui, |ui| {
        match images {
            Ok(()) => icons::chip(ui, Icon::Check, &t!("settings-model-test-images"), GREEN),
            Err(e) => {
                let text = match e.downcast_ref::<ServerError>() {
                    Some(ServerError::NoImages { said, .. }) => {
                        t!("settings-model-test-no-images", said = said.as_str())
                    }
                    _ => t!(
                        "settings-model-test-images-failed",
                        error = crate::net::error_text(e)
                    ),
                };
                icons::chip(ui, Icon::Warning, &text, AMBER)
            }
        };
    });
}
