//! The command that starts llama-server for a saved llama.cpp server. The
//! app shows it with a Copy button and the user runs it; the app never
//! starts llama-server itself (D113).

use std::path::Path;

use crate::catalog;
use crate::config::{LaunchConfig, ReaderModel};

/// What the llama-server is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    /// Makes the vectors meaning search compares: started with `--embeddings`.
    Search,
    /// Reads the text in images.
    Read,
}

/// The port llama-server listens at unless told otherwise.
pub const USUAL_PORT: u16 = 8080;

/// The model a command starts when the user chose none: EmbeddingGemma 2
/// for search, as the README sets it up, and GLM-OCR for reading, from
/// ggml-org's own GGUF (D42). llama-server downloads them the first time.
fn suggested_model(role: Role) -> &'static str {
    match role {
        Role::Search => "unsloth/embeddinggemma-2-GGUF:Q8_0",
        Role::Read => "ggml-org/GLM-OCR-GGUF",
    }
}

/// The program's name or path as a command starts it: a path with spaces
/// in quotes, after PowerShell's call operator on Windows, which a quoted
/// program needs there.
fn program_text(program: &Path) -> String {
    let text = program.to_string_lossy();
    if !text.contains(' ') {
        return text.into_owned();
    }
    if cfg!(windows) {
        format!("& \"{text}\"")
    } else {
        format!("\"{text}\"")
    }
}

/// An argument as a command line takes it: in quotes when it has spaces.
fn quoted(arg: &str) -> String {
    if arg.contains(' ') {
        format!("\"{arg}\"")
    } else {
        arg.to_string()
    }
}

/// The settings the role and the model need, each a flag with its value,
/// if it has one: a search model gets `--embeddings` with mean pooling and
/// room for an item; one that also embeds images gets llama.cpp's batch
/// big enough for a whole image; a reading model gets room for the picture
/// and its text; known reading models get what their guides add.
fn role_args(
    role: Role,
    model: &str,
    projector: bool,
) -> Vec<(&'static str, Option<&'static str>)> {
    match role {
        Role::Search if projector => vec![
            ("--embeddings", None),
            ("--pooling", Some("mean")),
            ("-ub", Some("4096")),
            ("-b", Some("4096")),
        ],
        Role::Search => vec![
            ("--embeddings", None),
            ("--pooling", Some("mean")),
            ("-c", Some("2048")),
            ("-ub", Some("2048")),
        ],
        Role::Read => {
            let mut args = vec![("-c", Some("8192"))];
            // MiniCPM-OCR's own guide for llama.cpp.
            if catalog::reader_kind(model) == Some(ReaderModel::MiniCpmOcr) {
                args.extend([
                    ("--jinja", None),
                    ("--reasoning", Some("off")),
                    ("--alias", Some("minicpm-ocr")),
                ]);
            }
            args
        }
    }
}

/// The command that starts llama-server `program` for `role` with the
/// model in `launch` (by its Hugging Face name, which llama-server
/// downloads the first time, or from its file), on this PC at `port`. The
/// user's own arguments come last, and a setting they give leaves out the
/// app's own for it.
pub fn command(role: Role, launch: &LaunchConfig, port: u16, program: &Path) -> String {
    let mut parts = vec![program_text(program)];
    let hf = launch.hf.trim();
    let file = launch.gguf.to_string_lossy();
    let model_name = if !hf.is_empty() {
        parts.extend(["-hf".to_string(), quoted(hf)]);
        hf.to_string()
    } else if !file.trim().is_empty() {
        parts.extend(["-m".to_string(), quoted(file.trim())]);
        launch
            .gguf
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    } else {
        let suggested = suggested_model(role);
        parts.extend(["-hf".to_string(), suggested.to_string()]);
        suggested.to_string()
    };
    if let Some(projector) = &launch.mmproj {
        parts.extend(["--mmproj".to_string(), quoted(&projector.to_string_lossy())]);
    }
    let own: Vec<&str> = launch.extra_args.split_whitespace().collect();
    let user_sets = |flag: &str| {
        let long = match flag {
            "-c" => "--ctx-size",
            "-ub" => "--ubatch-size",
            "-b" => "--batch-size",
            other => other,
        };
        own.contains(&flag) || own.contains(&long)
    };
    for (flag, value) in role_args(role, &model_name, launch.mmproj.is_some()) {
        if user_sets(flag) {
            continue;
        }
        parts.push(flag.to_string());
        parts.extend(value.map(str::to_string));
    }
    for (flag, value) in [("--host", "127.0.0.1"), ("--port", &port.to_string())] {
        if !user_sets(flag) {
            parts.extend([flag.to_string(), value.to_string()]);
        }
    }
    parts.extend(own.iter().map(|arg| arg.to_string()));
    parts.join(" ")
}

/// The port in a server's address, or llama-server's usual one.
pub fn port_of(base_url: &str) -> u16 {
    let host = crate::net::host(base_url);
    host.rsplit_once(':')
        .and_then(|(_, port)| port.parse().ok())
        .unwrap_or(USUAL_PORT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_model_gets_embeddings_and_a_reading_model_does_not() {
        let file = LaunchConfig {
            gguf: "embeddinggemma.gguf".into(),
            ..Default::default()
        };
        assert_eq!(
            command(Role::Search, &file, 8765, Path::new("llama-server")),
            "llama-server -m embeddinggemma.gguf --embeddings --pooling mean -c 2048 -ub 2048 --host 127.0.0.1 --port 8765"
        );
        let by_name = LaunchConfig {
            hf: " ggml-org/GLM-OCR-GGUF ".into(),
            gguf: "left over.gguf".into(),
            mmproj: Some("mmproj.gguf".into()),
            ..Default::default()
        };
        // The name wins over a file, and a reading model gets no --embeddings.
        assert_eq!(
            command(Role::Read, &by_name, 8766, Path::new("llama-server")),
            "llama-server -hf ggml-org/GLM-OCR-GGUF --mmproj mmproj.gguf -c 8192 --host 127.0.0.1 --port 8766"
        );
    }

    #[test]
    fn without_a_model_the_command_suggests_one() {
        let none = LaunchConfig::default();
        let program = Path::new("llama-server");
        assert!(command(Role::Search, &none, 8080, program)
            .starts_with("llama-server -hf unsloth/embeddinggemma-2-GGUF:Q8_0 --embeddings"));
        assert!(command(Role::Read, &none, 8080, program)
            .starts_with("llama-server -hf ggml-org/GLM-OCR-GGUF -c 8192"));
    }

    #[test]
    fn known_models_and_images_get_their_own_settings() {
        let images = LaunchConfig {
            gguf: "embeddinggemma-2-Q8_0.gguf".into(),
            mmproj: Some("mmproj-F16.gguf".into()),
            ..Default::default()
        };
        assert_eq!(
            command(Role::Search, &images, 8080, Path::new("llama-server")),
            "llama-server -m embeddinggemma-2-Q8_0.gguf --mmproj mmproj-F16.gguf --embeddings --pooling mean -ub 4096 -b 4096 --host 127.0.0.1 --port 8080"
        );
        let minicpm = LaunchConfig {
            gguf: "MiniCPM-OCR-1_0-Q8_0.gguf".into(),
            ..Default::default()
        };
        assert!(
            command(Role::Read, &minicpm, 8080, Path::new("llama-server"))
                .contains("-c 8192 --jinja --reasoning off --alias minicpm-ocr")
        );
    }

    #[test]
    fn the_users_own_arguments_win_and_paths_with_spaces_are_quoted() {
        // As the launcher's settings saved them before 0.13.
        let saved = LaunchConfig {
            gguf: r"C:\My Models\gemma.gguf".into(),
            port: 8765,
            extra_args: "--pooling mean -c 2048 -ub 2048 --port 9000".into(),
            ..Default::default()
        };
        let program = Path::new(r"C:\Program Files\llama\llama-server.exe");
        let start = if cfg!(windows) {
            r#"& "C:\Program Files\llama\llama-server.exe""#
        } else {
            r#""C:\Program Files\llama\llama-server.exe""#
        };
        assert_eq!(
            command(Role::Search, &saved, 8765, program),
            format!(
                r#"{start} -m "C:\My Models\gemma.gguf" --embeddings --host 127.0.0.1 --pooling mean -c 2048 -ub 2048 --port 9000"#
            )
        );
    }

    #[test]
    fn the_port_comes_from_the_address() {
        assert_eq!(port_of("http://127.0.0.1:8765/v1"), 8765);
        assert_eq!(port_of("http://localhost/v1"), USUAL_PORT);
        assert_eq!(port_of(""), USUAL_PORT);
    }
}
