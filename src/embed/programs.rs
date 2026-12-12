//! Which model programs are installed on this PC, for the Servers page's
//! cards (D113). Only whether a file or folder is at a fixed place, or a
//! program on PATH, is looked at: no list of installed apps, no running
//! programs, nothing sent anywhere. vLLM runs in Linux or WSL, which the
//! app doesn't look into, so it is never found.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::config::ServerKind;

/// Where the programs are looked for: PATH and the user's folders, read
/// from the environment, or given by a test.
#[derive(Clone, Debug, Default)]
pub struct Places {
    pub path: Option<OsString>,
    /// `%USERPROFILE%` (`$HOME` elsewhere).
    pub home: Option<PathBuf>,
    /// `%LOCALAPPDATA%`.
    pub local_app_data: Option<PathBuf>,
}

impl Places {
    pub fn from_env() -> Self {
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
        Self {
            path: std::env::var_os("PATH"),
            home: home.map(PathBuf::from),
            local_app_data: std::env::var_os("LOCALAPPDATA").map(PathBuf::from),
        }
    }

    /// The program `name` (without `.exe`) in a folder on PATH.
    fn on_path(&self, name: &str) -> Option<PathBuf> {
        let file = if cfg!(windows) {
            format!("{name}.exe")
        } else {
            name.to_string()
        };
        let path = self.path.as_ref()?;
        std::env::split_paths(path)
            .map(|folder| folder.join(&file))
            .find(|candidate| candidate.is_file())
    }

    /// `parts` under the folder `base`, when it is there.
    fn under(base: &Option<PathBuf>, parts: &[&str]) -> Option<PathBuf> {
        let mut place = base.clone()?;
        place.extend(parts);
        place.exists().then_some(place)
    }
}

/// A model program found on this PC.
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub kind: ServerKind,
    /// The program's file, or its folder when the app only knows that.
    pub place: PathBuf,
    /// Found on PATH, so a command names it without its folder.
    pub on_path: bool,
}

impl Program {
    /// What a command starts it with: its name alone when PATH finds it.
    pub fn command_name(&self) -> PathBuf {
        if self.on_path {
            let name = self.place.file_stem().unwrap_or_default();
            PathBuf::from(name)
        } else {
            self.place.clone()
        }
    }
}

/// The programs that may run a model server on this PC, in the order the
/// Servers page shows them.
pub const KINDS: [ServerKind; 5] = [
    ServerKind::LlamaCpp,
    ServerKind::Ollama,
    ServerKind::LmStudio,
    ServerKind::Unsloth,
    ServerKind::Vllm,
];

/// Each program found in `places`.
pub fn find(places: &Places) -> Vec<Program> {
    KINDS
        .iter()
        .filter_map(|&kind| find_one(kind, places))
        .collect()
}

fn find_one(kind: ServerKind, places: &Places) -> Option<Program> {
    let on_path = |name: &str| {
        places.on_path(name).map(|place| Program {
            kind,
            place,
            on_path: true,
        })
    };
    let at = |base: &Option<PathBuf>, parts: &[&str]| {
        Places::under(base, parts).map(|place| Program {
            kind,
            place,
            on_path: false,
        })
    };
    match kind {
        // Unsloth Studio keeps its own llama.cpp build here.
        ServerKind::LlamaCpp => on_path("llama-server").or_else(|| {
            let file = if cfg!(windows) {
                "llama-server.exe"
            } else {
                "llama-server"
            };
            at(
                &places.home,
                &[".unsloth", "llama.cpp", "build", "bin", "Release", file],
            )
        }),
        ServerKind::Ollama => at(
            &places.local_app_data,
            &["Programs", "Ollama", "ollama.exe"],
        )
        .or_else(|| on_path("ollama")),
        // Its command-line tool first, which starts the server.
        ServerKind::LmStudio => at(&places.home, &[".lmstudio", "bin", "lms.exe"])
            .or_else(|| on_path("lms"))
            .or_else(|| at(&places.local_app_data, &["Programs", "LM Studio"])),
        ServerKind::Unsloth => at(&places.home, &[".unsloth", "studio"]),
        ServerKind::Vllm | ServerKind::OpenRouter | ServerKind::Other => None,
    }
}

/// Where each program is downloaded from: its makers' own page.
pub fn download_page(kind: ServerKind) -> Option<&'static str> {
    match kind {
        ServerKind::LlamaCpp => Some("https://github.com/ggml-org/llama.cpp/releases"),
        ServerKind::Ollama => Some("https://ollama.com/download"),
        ServerKind::LmStudio => Some("https://lmstudio.ai"),
        ServerKind::Unsloth => Some("https://docs.unsloth.ai"),
        ServerKind::Vllm => Some("https://docs.vllm.ai"),
        ServerKind::OpenRouter | ServerKind::Other => None,
    }
}

/// The command that starts the server of `program`, when it has one:
/// llama.cpp's comes from `llama::command`, and Unsloth Studio and LM
/// Studio without its command-line tool are opened as apps.
pub fn start_command(program: &Program) -> Option<String> {
    let name = program.command_name();
    let is_file = program.on_path || program.place.extension().is_some();
    let quoted = quoted_program(&name);
    match program.kind {
        ServerKind::Ollama => Some(format!("{quoted} serve")),
        ServerKind::LmStudio if is_file => Some(format!("{quoted} server start")),
        _ => None,
    }
}

/// A program as a command starts it: a path with spaces in quotes, after
/// PowerShell's call operator on Windows.
pub fn quoted_program(program: &Path) -> String {
    let text = program.to_string_lossy();
    if !text.contains(' ') {
        text.into_owned()
    } else if cfg!(windows) {
        format!("& \"{text}\"")
    } else {
        format!("\"{text}\"")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up user folder and a PATH folder, emptied first.
    fn folders(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("cbm-programs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let home = root.join("home");
        let local = root.join("local");
        let bin = root.join("bin");
        for folder in [&home, &local, &bin] {
            std::fs::create_dir_all(folder).unwrap();
        }
        (home, local, bin)
    }

    fn touch(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"").unwrap();
    }

    fn exe(name: &str) -> String {
        if cfg!(windows) {
            format!("{name}.exe")
        } else {
            name.to_string()
        }
    }

    #[test]
    fn nothing_is_found_where_nothing_is() {
        let (home, local, bin) = folders("none");
        let places = Places {
            path: Some(bin.clone().into_os_string()),
            home: Some(home),
            local_app_data: Some(local),
        };
        assert!(find(&places).is_empty());
        assert!(find(&Places::default()).is_empty());
    }

    #[test]
    fn programs_are_found_on_path_and_at_their_usual_places() {
        let (home, local, bin) = folders("found");
        let places = Places {
            path: Some(std::env::join_paths([&bin]).unwrap()),
            home: Some(home.clone()),
            local_app_data: Some(local.clone()),
        };
        // llama.cpp as Unsloth Studio installs it.
        let unsloth_llama = home.join(format!(
            ".unsloth/llama.cpp/build/bin/Release/{}",
            exe("llama-server")
        ));
        touch(&unsloth_llama);
        std::fs::create_dir_all(home.join(".unsloth/studio")).unwrap();
        std::fs::create_dir_all(local.join("Programs/LM Studio")).unwrap();
        let found = find(&places);
        let kinds: Vec<ServerKind> = found.iter().map(|p| p.kind).collect();
        assert_eq!(
            kinds,
            [
                ServerKind::LlamaCpp,
                ServerKind::LmStudio,
                ServerKind::Unsloth
            ]
        );
        assert_eq!(found[0].place, unsloth_llama);
        assert!(!found[0].on_path);
        // LM Studio's folder alone: it is opened as an app.
        assert_eq!(start_command(&found[1]), None);

        // On PATH, llama-server wins and is named without its folder.
        touch(&bin.join(exe("llama-server")));
        touch(&bin.join(exe("ollama")));
        let found = find(&places);
        let llama = found
            .iter()
            .find(|p| p.kind == ServerKind::LlamaCpp)
            .unwrap();
        assert!(llama.on_path);
        assert_eq!(llama.command_name(), PathBuf::from("llama-server"));
        let ollama = found.iter().find(|p| p.kind == ServerKind::Ollama).unwrap();
        assert_eq!(start_command(ollama).as_deref(), Some("ollama serve"));
        // vLLM is never looked for.
        assert!(!found.iter().any(|p| p.kind == ServerKind::Vllm));
    }

    #[test]
    fn a_program_in_a_folder_with_spaces_is_quoted() {
        let lms = Program {
            kind: ServerKind::LmStudio,
            place: PathBuf::from(r"C:\Users\Ann Lee\.lmstudio\bin\lms.exe"),
            on_path: false,
        };
        let expected = if cfg!(windows) {
            r#"& "C:\Users\Ann Lee\.lmstudio\bin\lms.exe" server start"#
        } else {
            r#""C:\Users\Ann Lee\.lmstudio\bin\lms.exe" server start"#
        };
        assert_eq!(start_command(&lms).as_deref(), Some(expected));
    }

    #[test]
    fn every_program_has_its_download_page() {
        for kind in KINDS {
            let page = download_page(kind).unwrap();
            assert!(page.starts_with("https://"), "{page}");
        }
    }
}
