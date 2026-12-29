//! Model servers on this PC and the models a server lists (D66, D67). Only
//! `GET /models` is asked, with nothing from the history, and the servers
//! found by themselves are only ever looked for on 127.0.0.1. Unsloth
//! Studio moves to the next free port when its own is taken, so it is
//! looked for on each port it may take (D112).

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::config::ServerKind;
use crate::net::ServerError;

/// A model server that answered on this PC at its type's usual address.
#[derive(Clone, Debug, PartialEq)]
pub struct LocalServer {
    pub kind: ServerKind,
    pub base_url: String,
    /// The models it lists; empty when it wants an API key.
    pub models: Vec<String>,
    /// It answered that it needs an API key.
    pub needs_key: bool,
}

/// The server types that run on this PC, each looked for at its usual
/// address.
const LOCAL_KINDS: [ServerKind; 5] = [
    ServerKind::LlamaCpp,
    ServerKind::Ollama,
    ServerKind::LmStudio,
    ServerKind::Vllm,
    ServerKind::Unsloth,
];

/// Tests move every usual port by this much, so a stand-in server can take
/// a real one's place without the real ones on this PC being asked.
const PORT_OFFSET: &str = "CLIPBOARD_MANAGER_LOCAL_PORT_OFFSET";

/// How many ports Unsloth Studio tries, from its usual one, when that one
/// is taken (`_find_free_port` in Studio's `run.py`).
const STUDIO_PORTS: u16 = 20;

/// The name Unsloth Studio gives itself in every answer.
const STUDIO: &str = "unsloth-studio";

/// Asks each usual address on this PC which models it has, all at once. A
/// port with nothing on it answers at once, and each gets at most about a
/// second and a half. The programs the user turned `off` aren't asked
/// (D114).
pub fn find(off: &[ServerKind]) -> Vec<LocalServer> {
    let offset = port_offset();
    std::thread::scope(|scope| {
        let asks: Vec<_> = kinds_to_ask(off)
            .into_iter()
            .map(|kind| scope.spawn(move || ask(kind, offset)))
            .collect();
        asks.into_iter()
            .filter_map(|ask| ask.join().ok().flatten())
            .collect()
    })
}

/// The server types looked for on this PC, without the ones turned `off`.
fn kinds_to_ask(off: &[ServerKind]) -> Vec<ServerKind> {
    LOCAL_KINDS
        .iter()
        .copied()
        .filter(|kind| !off.contains(kind))
        .collect()
}

fn port_offset() -> u16 {
    std::env::var(PORT_OFFSET)
        .ok()
        .and_then(|v| v.trim().parse::<u16>().ok())
        .unwrap_or(0)
}

/// Where a server of type `kind` on this PC answers unless told otherwise,
/// as the app looks for it.
pub fn local_address(kind: ServerKind) -> Option<String> {
    usual_address(kind, port_offset())
}

/// A type's usual address with its port moved by `offset`.
fn usual_address(kind: ServerKind, offset: u16) -> Option<String> {
    let usual = kind.address();
    let (head, rest) = usual.rsplit_once(':')?;
    let (port, path) = rest.split_once('/').unwrap_or((rest, ""));
    let port = port.parse::<u16>().ok()?.checked_add(offset)?;
    Some(format!("{head}:{port}/{path}"))
}

/// The addresses Unsloth Studio may run at: its usual port and the ports
/// it moves to when that one is taken.
fn studio_addresses(offset: u16) -> Vec<String> {
    (0..STUDIO_PORTS)
        .filter_map(|next| usual_address(ServerKind::Unsloth, offset.checked_add(next)?))
        .collect()
}

/// Whether the name a server gives itself is Unsloth Studio's.
pub fn is_studio(program: Option<&str>) -> bool {
    program.is_some_and(|name| name.eq_ignore_ascii_case(STUDIO))
}

/// The first of `addresses` where Unsloth Studio answers, with what it
/// listed, all asked at once. Studio names itself in every answer, so
/// another program on one of its ports is passed over.
fn first_studio(addresses: &[String]) -> Option<(String, Listed)> {
    std::thread::scope(|scope| {
        let asks: Vec<_> = addresses
            .iter()
            .map(|base_url| {
                scope.spawn(move || {
                    let (listed, program) = listed_at(base_url, "", ServerKind::Unsloth);
                    is_studio(program.as_deref()).then(|| (base_url.clone(), listed))
                })
            })
            .collect();
        asks.into_iter().find_map(|ask| ask.join().ok().flatten())
    })
}

/// Where Unsloth Studio runs on this PC, looked for again after a few
/// seconds at most: a server that stopped fails every item sent to it, and
/// each failure asks.
fn studio_now() -> Option<String> {
    const FRESH: Duration = Duration::from_secs(15);
    static SEEN: Mutex<Option<(Instant, Option<String>)>> = Mutex::new(None);
    let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((asked, studio)) = seen.as_ref() {
        if asked.elapsed() < FRESH {
            return studio.clone();
        }
    }
    let studio = first_studio(&studio_addresses(port_offset())).map(|(base_url, _)| base_url);
    *seen = Some((Instant::now(), studio.clone()));
    studio
}

/// An Unsloth server's error, when its address is on this PC and what
/// answered there isn't Unsloth Studio: it then says that another program
/// answered, or that nothing did, and where Studio runs instead (D112).
/// Other errors stay as they are. `program` is the name the answer gave.
pub fn explain(kind: ServerKind, error: ServerError, program: Option<&str>) -> ServerError {
    let on_this_pc = crate::net::is_on_this_pc(error.url());
    if kind != ServerKind::Unsloth || !on_this_pc || is_studio(program) {
        return error;
    }
    let studio = studio_now().filter(|studio| !crate::net::same_place(studio, error.url()));
    explained(error, program, studio)
}

/// `error` told again: `program` answered at its address, or nothing did,
/// and Unsloth Studio runs at `studio`.
fn explained(error: ServerError, program: Option<&str>, studio: Option<String>) -> ServerError {
    let url = error.url().to_string();
    let answered = error.to_string();
    match (error, studio) {
        (error @ ServerError::Unreachable { .. }, None) => error,
        (ServerError::Unreachable { .. }, Some(studio)) => ServerError::StudioMoved {
            url,
            studio,
            answered,
        },
        (_, studio) => ServerError::OtherProgram {
            url,
            program: program.map(str::to_string),
            studio,
            answered,
        },
    }
}

fn ask(kind: ServerKind, offset: u16) -> Option<LocalServer> {
    let (base_url, listed) = if kind == ServerKind::Unsloth {
        first_studio(&studio_addresses(offset))?
    } else {
        let base_url = usual_address(kind, offset)?;
        let listed = models_at(&base_url, "", kind);
        (base_url, listed)
    };
    match listed {
        Listed::Models(models, _) if !models.is_empty() => Some(LocalServer {
            kind,
            base_url,
            models,
            needs_key: false,
        }),
        Listed::NeedsKey => Some(LocalServer {
            kind,
            base_url,
            models: Vec::new(),
            needs_key: true,
        }),
        _ => None,
    }
}

/// What a server answered when asked for its models.
#[derive(Debug, PartialEq)]
pub enum Listed {
    /// Their ids, and the names it gives some of them besides (see
    /// `model_names`).
    Models(Vec<String>, HashMap<String, String>),
    NeedsKey,
    /// It answers as a model server, but has no models yet.
    NoModels,
    /// Nothing answered, or not as a model server does.
    Nothing,
}

/// The models the server at `base_url` lists, asked quickly: `/models`,
/// Ollama's `/api/tags` when that has none, and OpenRouter's embedding
/// models, which it lists apart.
pub fn models_at(base_url: &str, api_key: &str, kind: ServerKind) -> Listed {
    listed_at(base_url, api_key, kind).0
}

/// What `models_at` finds, and the name the server gives itself in its
/// first answer.
fn listed_at(base_url: &str, api_key: &str, kind: ServerKind) -> (Listed, Option<String>) {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_millis(500)))
        .timeout_global(Some(Duration::from_millis(1500)))
        .http_status_as_error(false)
        .build()
        .into();
    let base = base_url.trim().trim_end_matches('/');
    let key = api_key.trim();
    let get = |url: &str| {
        let mut request = agent.get(url);
        if !key.is_empty() {
            request = request.header("Authorization", format!("Bearer {key}"));
        }
        let mut response = request.call().ok()?;
        let status = response.status().as_u16();
        let program = crate::net::program(response.headers());
        let text = response
            .body_mut()
            .read_to_string()
            .ok()
            .unwrap_or_default();
        Some((status, program, text))
    };
    let lists = if kind == ServerKind::OpenRouter {
        vec![format!("{base}/embeddings/models")]
    } else {
        vec![
            format!("{base}/models"),
            format!("{}/api/tags", base.trim_end_matches("/v1")),
        ]
    };
    let mut name = None;
    let mut has_list = false;
    for (i, url) in lists.iter().enumerate() {
        let Some((status, program, text)) = get(url) else {
            return (Listed::Nothing, name);
        };
        if i == 0 {
            name = program;
        }
        match status {
            // Only the list every model server has says whether it wants a key.
            401 | 403 if i == 0 => return (Listed::NeedsKey, name),
            200..=299 => {
                let models = model_ids(&text);
                if !models.is_empty() {
                    return (Listed::Models(models, model_names(&text)), name);
                }
                has_list |= is_model_list(&text);
            }
            _ => {}
        }
    }
    let listed = if has_list {
        Listed::NoModels
    } else {
        Listed::Nothing
    };
    (listed, name)
}

/// Whether a server's answer is a list of models, also an empty one, as
/// `model_ids` reads it.
fn is_model_list(text: &str) -> bool {
    serde_json::from_str::<Value>(text)
        .is_ok_and(|v| ["data", "models"].iter().any(|k| v[k].is_array()))
}

/// The model names in a server's list of models: OpenAI's `data`, or
/// Ollama's `models`, by `id`, `name` or `model`.
pub fn model_ids(text: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    let mut ids: Vec<String> = Vec::new();
    for k in ["data", "models"] {
        for m in v[k].as_array().into_iter().flatten() {
            if let Some(id) = m["id"]
                .as_str()
                .or(m["name"].as_str())
                .or(m["model"].as_str())
            {
                if !ids.iter().any(|i| i == id) {
                    ids.push(id.to_string());
                }
            }
        }
    }
    ids
}

/// The names a server's list of models gives besides their ids, by id, as
/// OpenRouter's does: "NVIDIA: Nemotron 3.5 Embed 8B (free)" for
/// `nvidia/nemotron-3.5-embed-8b:free`.
pub fn model_names(text: &str) -> HashMap<String, String> {
    let Ok(v) = serde_json::from_str::<Value>(text) else {
        return HashMap::new();
    };
    ["data", "models"]
        .iter()
        .flat_map(|k| v[k].as_array().into_iter().flatten())
        .filter_map(name_of)
        .collect()
}

/// A listed model's id and the name the server gives it, when that is
/// another name than its id.
pub fn name_of(model: &Value) -> Option<(String, String)> {
    let id = model["id"].as_str()?;
    let name = model["name"].as_str()?.trim();
    (!name.is_empty() && name != id).then(|| (id.to_string(), name.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openrouter_names_its_models() {
        let list = r#"{"data":[
            {"id":"nvidia/nemotron-3.5-embed-8b:free","name":"NVIDIA: Nemotron 3.5 Embed 8B (free)"},
            {"id":"glm-ocr","name":"glm-ocr"},
            {"id":"plain"}]}"#;
        let names = model_names(list);
        assert_eq!(names.len(), 1);
        assert_eq!(
            names["nvidia/nemotron-3.5-embed-8b:free"],
            "NVIDIA: Nemotron 3.5 Embed 8B (free)"
        );
    }

    /// A program the user turned off is not asked; the others still are.
    #[test]
    fn a_program_turned_off_is_not_asked() {
        assert_eq!(kinds_to_ask(&[]), LOCAL_KINDS);
        let asked = kinds_to_ask(&[ServerKind::LlamaCpp, ServerKind::Unsloth]);
        assert_eq!(
            asked,
            [ServerKind::Ollama, ServerKind::LmStudio, ServerKind::Vllm]
        );
        assert!(kinds_to_ask(&LOCAL_KINDS).is_empty());
    }

    #[test]
    fn usual_addresses_move_by_the_offset() {
        assert_eq!(
            usual_address(ServerKind::LlamaCpp, 0).as_deref(),
            Some("http://127.0.0.1:8080/v1")
        );
        assert_eq!(
            usual_address(ServerKind::Ollama, 10000).as_deref(),
            Some("http://127.0.0.1:21434/v1")
        );
        assert_eq!(usual_address(ServerKind::Other, 0), None);
    }

    #[test]
    fn model_lists_of_every_kind_are_read() {
        let openai = r#"{"data":[{"id":"embeddinggemma-300m"},{"id":"glm-ocr"}]}"#;
        assert_eq!(model_ids(openai), ["embeddinggemma-300m", "glm-ocr"]);
        let ollama =
            r#"{"models":[{"name":"nomic-embed-text:latest"},{"name":"nomic-embed-text:latest"}]}"#;
        assert_eq!(model_ids(ollama), ["nomic-embed-text:latest"]);
        assert!(model_ids("not json").is_empty());
    }

    /// A stand-in program on this PC that answers every request with
    /// `status`, naming itself `name` when given. Its address ends with
    /// `/v1`; it runs until the tests end.
    fn program(status: &'static str, name: Option<&'static str>) -> String {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut request = Vec::new();
                let mut buf = [0u8; 1024];
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    match stream.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => request.extend_from_slice(&buf[..n]),
                    }
                }
                let named = name.map_or(String::new(), |name| format!("Server: {name}\r\n"));
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\n{named}Content-Length: 0\r\nConnection: close\r\n\r\n"
                );
            }
        });
        url
    }

    /// An address on this PC that nothing listens on.
    fn closed() -> String {
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = free.local_addr().unwrap().port();
        format!("http://127.0.0.1:{port}/v1")
    }

    #[test]
    fn studio_is_looked_for_on_each_port_it_may_take() {
        let addresses = studio_addresses(0);
        assert_eq!(addresses.len(), 20);
        assert_eq!(addresses[0], "http://127.0.0.1:8888/v1");
        assert_eq!(addresses[19], "http://127.0.0.1:8907/v1");
        assert_eq!(studio_addresses(10000)[3], "http://127.0.0.1:18891/v1");
    }

    #[test]
    fn studio_is_known_by_its_name() {
        let other = program("404 Not Found", Some("mediamtx"));
        let unnamed = program("404 Not Found", None);
        let studio = program("401 Unauthorized", Some("unsloth-studio"));
        assert_eq!(
            listed_at(&other, "", ServerKind::Unsloth),
            (Listed::Nothing, Some("mediamtx".to_string()))
        );
        let ports = [other.clone(), closed(), unnamed.clone(), studio.clone()];
        assert_eq!(first_studio(&ports), Some((studio, Listed::NeedsKey)));
        assert_eq!(first_studio(&[other, closed(), unnamed]), None);
    }

    #[test]
    fn an_error_says_what_uses_the_address_and_where_studio_runs() {
        let url = "http://127.0.0.1:8888/v1/embeddings";
        let studio = "http://127.0.0.1:8891/v1".to_string();
        let not_found = || ServerError::NotFound {
            url: url.into(),
            said: "404 page not found".into(),
        };
        let unreachable = || ServerError::Unreachable {
            url: url.into(),
            reason: "refused".into(),
        };
        let told = explained(not_found(), Some("mediamtx"), Some(studio.clone()));
        let text = told.text();
        for part in ["mediamtx", "127.0.0.1:8888", "http://127.0.0.1:8891/v1"] {
            assert!(text.contains(part), "{part} in {text}");
        }
        assert!(told.to_string().contains("404 page not found"), "{told}");
        // The window offers Studio's address, with the address that failed.
        assert_eq!(
            crate::net::studio_elsewhere(&anyhow::Error::from(told)),
            Some((url.to_string(), studio.clone()))
        );
        let plain = anyhow::Error::from(not_found());
        assert_eq!(crate::net::studio_elsewhere(&plain), None);
        assert!(matches!(
            explained(not_found(), None, None),
            ServerError::OtherProgram {
                program: None,
                studio: None,
                ..
            }
        ));
        assert!(matches!(
            explained(unreachable(), None, Some(studio)),
            ServerError::StudioMoved { .. }
        ));
        assert!(matches!(
            explained(unreachable(), None, None),
            ServerError::Unreachable { .. }
        ));
        // Studio's own errors, other servers' and those of a server on
        // another machine stay as they are, without looking for Studio.
        let elsewhere = ServerError::NotFound {
            url: "http://192.168.1.20:8888/v1/embeddings".into(),
            said: String::new(),
        };
        let kept = [
            explain(ServerKind::Unsloth, not_found(), Some("unsloth-studio")),
            explain(ServerKind::LlamaCpp, not_found(), Some("mediamtx")),
            explain(ServerKind::Unsloth, elsewhere, Some("nginx")),
        ];
        for error in kept {
            assert!(matches!(error, ServerError::NotFound { .. }), "{error}");
        }
    }

    #[test]
    fn an_empty_list_of_models_is_still_an_answer() {
        assert!(is_model_list(r#"{"models":[]}"#));
        assert!(is_model_list(r#"{"object":"list","data":[]}"#));
        for other in ["", "404 page not found", "{}", r#"{"data":"none"}"#] {
            assert!(!is_model_list(other), "{other}");
        }
    }

    #[test]
    fn nothing_on_a_port_is_nothing() {
        // A port nothing listens on refuses at once.
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = free.local_addr().unwrap().port();
        drop(free);
        let url = format!("http://127.0.0.1:{port}/v1");
        assert_eq!(models_at(&url, "", ServerKind::LlamaCpp), Listed::Nothing);
    }
}
