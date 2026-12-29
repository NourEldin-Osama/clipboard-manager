//! User settings, persisted as JSON in the data directory.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::i18n::t;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SearchMode {
    /// Reciprocal-rank fusion of keyword and embedding results.
    Hybrid,
    Keyword,
    Semantic,
}

/// How the panes and cards sit in the dark theme (D58): darker than the
/// window, as before 0.7.0, or lighter, as raised surfaces are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DarkPanels {
    Darker,
    #[default]
    Lighter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    System,
    Light,
    Dark,
}

/// The meaning-search model in use, as the worker needs it.
#[derive(Clone, Debug, PartialEq)]
pub enum EmbedBackend {
    /// No semantic search: keyword + OCR only.
    None,
    /// Any OpenAI-compatible `/v1/embeddings` server (llama.cpp
    /// `llama-server --embeddings`, Ollama, LM Studio, vLLM, ...).
    Server(Box<ServerConfig>),
}

/// A search model with its server, put together from a saved server and
/// one of its models (see `Config::search_backend`).
#[derive(Clone, PartialEq)]
pub struct ServerConfig {
    /// What the server is: OpenRouter gets requests of its own.
    pub server_kind: ServerKind,
    pub base_url: String,
    /// Sent as `Authorization: Bearer <key>` when not empty.
    pub api_key: String,
    pub model: String,
    pub query_prefix: String,
    pub document_prefix: String,
    /// Send images to the server (vLLM-style `messages` with a data-URI image).
    pub images: bool,
    /// Matryoshka truncation; 0 keeps the full vector.
    pub truncate_dims: usize,
    /// OpenRouter: providers that keep or train on what they get may answer
    /// too (see `Server::allows_data_collection`).
    pub allows_data_collection: bool,
}

/// What reads the text in images, as the worker needs it.
#[derive(Clone, Debug, PartialEq)]
pub enum TextReader {
    /// Images are not read.
    Off,
    /// Windows' own reader, in the languages installed in Windows.
    Windows,
    /// A vision model on a server, asked with a prompt.
    Server(ReaderServer),
}

/// A reading model whose requests get vLLM's repetition guard, which only
/// works with the model's own logits processor, told by its name
/// (`catalog::reader_kind`, see `ocr::server`). Every other model is asked
/// and answered the same way (D37).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReaderModel {
    DeepSeekOcr2,
    UnlimitedOcr2,
}

/// A reading model with its server, put together from a saved server and
/// one of its models (see `Config::text_reader`): any OpenAI-style chat
/// server with a vision model.
#[derive(Clone, PartialEq)]
pub struct ReaderServer {
    /// What the server is: OpenRouter gets requests of its own.
    pub server_kind: ServerKind,
    pub base_url: String,
    /// Sent as `Authorization: Bearer <key>` when not empty.
    pub api_key: String,
    /// Empty for the server's default model.
    pub model: String,
    /// What the model is asked, with the image.
    pub prompt: String,
    /// OpenRouter: providers that keep or train on what they get may answer
    /// too (see `Server::allows_data_collection`).
    pub allows_data_collection: bool,
}

impl ReaderServer {
    /// What every reading model is asked unless the user words it
    /// otherwise.
    pub const PROMPT: &'static str = "Read all the text in this image exactly as written, in its original language. Keep the line breaks. Output only the text, with no comments.";
}

impl Default for ReaderServer {
    fn default() -> Self {
        Self {
            server_kind: ServerKind::Other,
            base_url: "http://127.0.0.1:8080/v1".into(),
            api_key: String::new(),
            model: String::new(),
            prompt: Self::PROMPT.into(),
            allows_data_collection: false,
        }
    }
}

/// Written by hand so the API key never reaches a log.
impl std::fmt::Debug for ReaderServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReaderServer")
            .field("server_kind", &self.server_kind)
            .field("base_url", &self.base_url)
            .field("api_key", &hidden(&self.api_key))
            .field("model", &self.model)
            .field("prompt", &self.prompt)
            .field("allows_data_collection", &self.allows_data_collection)
            .finish()
    }
}

/// How a key shows in a log: whether there is one, never what it is.
fn hidden(key: &str) -> &'static str {
    if key.is_empty() {
        ""
    } else {
        "<hidden>"
    }
}

/// The choices behind the command a llama.cpp server's settings show to
/// start llama-server (see `llama::command`). Up to 0.12.5 the app started
/// llama-server itself with them; the name stays so that settings files
/// keep them both ways (D113).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LaunchConfig {
    /// llama-server's path, when it is not on PATH.
    pub llama_server: PathBuf,
    pub gguf: PathBuf,
    /// The model by its Hugging Face name, such as `ggml-org/GLM-OCR-GGUF`,
    /// instead of `gguf`: llama-server downloads it the first time.
    pub hf: String,
    /// Multimodal projector, needed for image embeddings with some GGUF models.
    pub mmproj: Option<PathBuf>,
    /// The port the app used to start it at; the server's address has it.
    pub port: u16,
    /// The user's own arguments, after the app's.
    pub extra_args: String,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self::plain("")
    }
}

/// Written by hand so the API key never reaches a log.
impl std::fmt::Debug for ServerConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServerConfig")
            .field("server_kind", &self.server_kind)
            .field("base_url", &self.base_url)
            .field("api_key", &hidden(&self.api_key))
            .field("model", &self.model)
            .field("query_prefix", &self.query_prefix)
            .field("document_prefix", &self.document_prefix)
            .field("images", &self.images)
            .field("truncate_dims", &self.truncate_dims)
            .field("allows_data_collection", &self.allows_data_collection)
            .finish()
    }
}

impl ServerConfig {
    pub fn plain(base_url: &str) -> Self {
        Self {
            server_kind: ServerKind::Other,
            base_url: base_url.into(),
            api_key: String::new(),
            model: String::new(),
            query_prefix: String::new(),
            document_prefix: String::new(),
            images: false,
            truncate_dims: 0,
            allows_data_collection: false,
        }
    }
}

/// What a saved server is: it fills in the usual address, picks the logo,
/// and tells where the server lists its embedding models.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerKind {
    LlamaCpp,
    Ollama,
    LmStudio,
    Vllm,
    Unsloth,
    OpenRouter,
    /// Any other server with an OpenAI-style API.
    #[default]
    Other,
}

impl ServerKind {
    /// In the order Settings offers them.
    pub const ALL: [ServerKind; 7] = [
        Self::LlamaCpp,
        Self::Ollama,
        Self::LmStudio,
        Self::Vllm,
        Self::Unsloth,
        Self::OpenRouter,
        Self::Other,
    ];

    /// Its name; empty for another server, which the app words itself.
    pub fn name(self) -> &'static str {
        match self {
            Self::LlamaCpp => "llama.cpp",
            Self::Ollama => "Ollama",
            Self::LmStudio => "LM Studio",
            Self::Vllm => "vLLM",
            Self::Unsloth => "Unsloth",
            Self::OpenRouter => "OpenRouter",
            Self::Other => "",
        }
    }

    /// The address it serves at unless told otherwise; empty for another
    /// server.
    pub fn address(self) -> &'static str {
        match self {
            Self::LlamaCpp => "http://127.0.0.1:8080/v1",
            Self::Ollama => "http://127.0.0.1:11434/v1",
            Self::LmStudio => "http://127.0.0.1:1234/v1",
            Self::Vllm => "http://127.0.0.1:8000/v1",
            Self::Unsloth => "http://127.0.0.1:8888/v1",
            Self::OpenRouter => "https://openrouter.ai/api/v1",
            Self::Other => "",
        }
    }
}

/// A saved server: where it is, its key, and the models used on it.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Server {
    /// Stays the same when the server is renamed or moved.
    pub id: u32,
    pub kind: ServerKind,
    pub name: String,
    pub base_url: String,
    /// Sent as `Authorization: Bearer <key>` when not empty. Encrypted in the
    /// settings file (see secure.rs).
    #[serde(default, with = "crate::secure::string")]
    pub api_key: String,
    pub models: Vec<Model>,
    /// The choices behind the command that starts llama-server for it
    /// (llama.cpp only).
    pub launch: Option<LaunchConfig>,
    /// OpenRouter only: whether its providers that keep or train on what
    /// they get may answer too. Off unless the user turns it on: only
    /// providers that keep no data answer, so free models, which need the
    /// others, can't.
    pub allows_data_collection: bool,
}

/// Written by hand so the API key never reaches a log.
impl std::fmt::Debug for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Server")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field("name", &self.name)
            .field("base_url", &self.base_url)
            .field("api_key", &hidden(&self.api_key))
            .field("models", &self.models)
            .field("launch", &self.launch)
            .field("allows_data_collection", &self.allows_data_collection)
            .finish()
    }
}

impl Server {
    /// What the server is called: its name, or else its address.
    pub fn label(&self) -> &str {
        match self.name.trim() {
            "" => crate::net::host(&self.base_url),
            name => name,
        }
    }

    pub fn model(&self, id: u32) -> Option<&Model> {
        self.models.iter().find(|m| m.id == id)
    }

    /// The id a new model on this server gets.
    pub fn next_model_id(&self) -> u32 {
        self.models.iter().map(|m| m.id).max().unwrap_or(0) + 1
    }

    /// One of its search models with the server, as the worker needs it.
    pub fn search_config(&self, model: &Model) -> Option<ServerConfig> {
        let ModelJob::Search(s) = &model.job else {
            return None;
        };
        Some(ServerConfig {
            server_kind: self.kind,
            base_url: self.base_url.clone(),
            api_key: self.api_key.clone(),
            model: model.model.clone(),
            query_prefix: s.query_prefix.clone(),
            document_prefix: s.document_prefix.clone(),
            images: s.images,
            truncate_dims: s.dimensions,
            allows_data_collection: self.allows_data_collection,
        })
    }

    /// One of its reading models with the server, as the worker needs it.
    pub fn read_config(&self, model: &Model) -> Option<ReaderServer> {
        let ModelJob::Read(r) = &model.job else {
            return None;
        };
        Some(ReaderServer {
            server_kind: self.kind,
            base_url: self.base_url.clone(),
            api_key: self.api_key.clone(),
            model: model.model.clone(),
            prompt: r.prompt.clone(),
            allows_data_collection: self.allows_data_collection,
        })
    }
}

/// A model used on a server, for searching or for reading text.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Model {
    /// Unique among the server's models.
    pub id: u32,
    /// The model's name on the server; empty for the server's default model.
    pub model: String,
    /// The name menus show; empty shows the model's own name.
    pub name: String,
    pub job: ModelJob,
}

impl Model {
    /// Whether it makes the vectors for search by meaning; otherwise it
    /// reads the text in images.
    pub fn is_search(&self) -> bool {
        matches!(self.job, ModelJob::Search(_))
    }
}

/// What a model does, with its settings for that.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ModelJob {
    /// Makes the vectors meaning search compares.
    Search(SearchSettings),
    /// Reads the text in images.
    Read(ReadSettings),
}

impl Default for ModelJob {
    fn default() -> Self {
        Self::Search(SearchSettings::default())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchSettings {
    /// Put before each search, as some models need (EmbeddingGemma).
    pub query_prefix: String,
    /// Put before each item's text.
    pub document_prefix: String,
    /// Send images to the server too.
    pub images: bool,
    /// How many numbers of each vector to keep (Matryoshka); 0 keeps them all.
    pub dimensions: usize,
}

impl SearchSettings {
    pub const GEMMA_QUERY: &'static str = "task: search result | query: ";
    pub const GEMMA_DOCUMENT: &'static str = "title: none | text: ";
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReadSettings {
    /// What the model is asked, with the image.
    pub prompt: String,
}

impl Default for ReadSettings {
    fn default() -> Self {
        Self {
            prompt: ReaderServer::PROMPT.into(),
        }
    }
}

/// A model on a saved server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ModelRef {
    pub server: u32,
    pub model: u32,
}

/// Where meaning search runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SearchEngine {
    /// Search by words only.
    #[default]
    Off,
    /// A model on one of the saved servers.
    Server,
}

/// What reads the text in images.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReadEngine {
    Off,
    /// Windows' own reader.
    Windows,
    /// A vision model on one of the saved servers.
    Server,
}

impl Default for ReadEngine {
    /// Only Windows has a reader of its own.
    fn default() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Off
        }
    }
}

/// Addresses that differ only in case or a trailing slash are the same server.
fn address_key(url: &str) -> String {
    url.trim().trim_end_matches('/').to_ascii_lowercase()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Density {
    Comfortable,
    Compact,
}

/// How tall the grid's cards are (D69).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CardHeight {
    /// All the same height.
    Same,
    /// As tall as their content, each row as tall as its tallest card: the
    /// default.
    Fit,
}

/// Interface language. Arabic also lays the window out right to left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    English,
    Arabic,
}

/// How clock times are shown. Items are stored in UTC either way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimeFormat {
    /// 14:30
    H24,
    /// 2:30 PM
    H12,
}

/// In-app shortcuts, spelled like "Ctrl+P".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keys {
    /// Pastes into the program the window opened over.
    pub paste: String,
    /// Pastes the text without its formatting.
    pub paste_plain: String,
    /// Only copies.
    pub copy_only: String,
    pub pin: String,
    pub delete: String,
    pub tag: String,
    pub view: String,
    /// Opens the selected item's details.
    pub details: String,
}

impl Default for Keys {
    fn default() -> Self {
        Self {
            paste: "Enter".into(),
            paste_plain: "Shift+Enter".into(),
            copy_only: "Ctrl+C".into(),
            pin: "Ctrl+P".into(),
            delete: "Shift+Delete".into(),
            tag: "Ctrl+T".into(),
            view: "Ctrl+L".into(),
            // Windows' own key for an item's properties.
            details: "Alt+Enter".into(),
        }
    }
}

/// How the list is ordered. Searching and browsing each remember their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortOrder {
    /// Closest to the query; only while searching.
    BestMatch,
    /// Last copied or used first.
    Recent,
    Oldest,
    AToZ,
    /// Copied back from the list most often.
    MostUsed,
}

impl SortOrder {
    pub const ALL: [SortOrder; 5] = [
        Self::BestMatch,
        Self::Recent,
        Self::Oldest,
        Self::AToZ,
        Self::MostUsed,
    ];

    /// Its name in the interface language.
    pub fn label(self) -> String {
        match self {
            Self::BestMatch => t!("sort-best-match"),
            Self::Recent => t!("sort-recent"),
            Self::Oldest => t!("sort-oldest"),
            Self::AToZ => t!("sort-a-to-z"),
            Self::MostUsed => t!("sort-most-used"),
        }
    }
}

/// How the main window lays out the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    /// Cards across the whole window; details open on demand.
    Grid,
    /// Rows across the whole window; details open on demand.
    List,
    /// Rows on the left, the selected item always shown on the right.
    Detail,
}

impl ViewMode {
    pub const ALL: [ViewMode; 3] = [Self::Grid, Self::List, Self::Detail];

    /// Its name in the interface language.
    pub fn label(self) -> String {
        match self {
            Self::Grid => t!("view-grid"),
            Self::List => t!("view-list"),
            Self::Detail => t!("view-detail"),
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Grid => Self::List,
            Self::List => Self::Detail,
            Self::Detail => Self::Grid,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub monitor_clipboard: bool,
    pub max_items: usize,
    /// The warning that the history is 90% full was given, and the history
    /// hasn't dropped below that since (D64).
    pub history_warned: bool,
    /// Items older than this many days are deleted; 0 is off.
    pub delete_after_days: u32,
    pub dedupe: bool,
    /// With `dedupe`, a text copy also merges with a clipboard text or link
    /// item whose text is the same once the spaces, tabs and line breaks at
    /// both ends are left out.
    pub dedupe_trimmed: bool,
    /// When the app copies or pastes an item, the spaces and blank lines
    /// around its text are left out; the history keeps the text whole.
    pub trim_copied_text: bool,
    /// When the app copies or pastes a text item, its Markdown marks are
    /// left out (see `markdown::plain`); the history keeps the text whole.
    pub remove_copied_markdown: bool,
    /// The kinds of Markdown marks `remove_copied_markdown` leaves out.
    pub markdown_marks: crate::markdown::Marks,
    /// Ctrl+V in any program pastes the newest copy cleaned in these two
    /// ways (`app::clean_paste`, D130).
    pub clean_ctrl_v: bool,
    /// What reads the text in images.
    pub read_engine: ReadEngine,
    /// The server model that reads text; kept while another reader is
    /// chosen, so choosing the server again picks it.
    pub read_model: Option<ModelRef>,
    pub search_mode: SearchMode,
    pub theme: Theme,
    pub dark_panels: DarkPanels,
    /// Opens the quick popup.
    pub popup_hotkey: String,
    /// Opens the full window.
    pub window_hotkey: String,
    pub ignore_next_hotkey: String,
    /// Pastes the next of the items waiting to be pasted in order. The app
    /// holds it only while items wait.
    pub paste_order_hotkey: String,
    /// Win+V opens the quick popup too, in place of Windows' clipboard
    /// history (D109, `win_v.rs`).
    pub win_v: bool,
    pub minimize_after_copy: bool,
    /// Don't record text that looks like a password, API key or token.
    pub skip_secrets: bool,
    /// A note at the screen's corner when a copy isn't saved, or the next
    /// one won't be (D56).
    pub screen_notes: bool,
    /// Where meaning search runs.
    pub search_engine: SearchEngine,
    /// The model meaning search uses; kept while search is off, so turning
    /// it on again picks it.
    pub search_model: Option<ModelRef>,
    /// Lowest cosine similarity a semantic-only hit needs to be listed.
    pub min_similarity: f32,
    pub density: Density,
    pub card_height: CardHeight,
    pub group_by_date: bool,
    /// Index into the accent palette.
    pub accent: usize,
    /// Code in copies shows in its colors (D95).
    pub code_colors: bool,
    pub view: ViewMode,
    /// Show a tray icon; closing or minimising the window hides it there.
    pub tray: bool,
    /// Launch (hidden) when the user signs in.
    pub start_at_login: bool,
    pub keys: Keys,
    pub language: Language,
    pub time_format: TimeFormat,
    /// Order while browsing (never `BestMatch`).
    pub sort: SortOrder,
    /// Order while searching.
    pub search_sort: SortOrder,
    /// Pinned items above the rest while browsing (not while searching).
    pub pinned_first: bool,
    /// Look for a new release on start and once a day.
    pub update_check: bool,
    /// Download a new release as soon as it's found (otherwise ask first).
    pub update_download: bool,
    /// The release "Skip this version" was used on (`version+build`).
    pub skipped_update: String,
    /// An update that never worked and was put back (`version+build`), until
    /// the version back in its place says so at its start.
    pub rolled_back_update: String,
    /// The saved servers, each with the models used on it.
    pub servers: Vec<Server>,
    /// Servers outside this PC that the user agreed to send the history to,
    /// so applying one of them asks only once.
    pub allowed_servers: Vec<String>,
    /// The model programs on this PC the user turned off: the app doesn't
    /// look for their servers by itself (D114).
    pub programs_off: Vec<ServerKind>,
    /// Copies that aren't recorded (see `rules`).
    pub rules: Vec<crate::rules::Rule>,
    /// User-saved Combine transform recipes (name + ordered stable transform IDs).
    pub combine_presets: Vec<CombinePreset>,
    /// The color of each tag, by the tag in lower case, as its place among
    /// the tag colors: picked when the tag is first seen, so it stays.
    pub tag_colors: std::collections::BTreeMap<String, usize>,
    /// The version that ran last: the first start of a newer one says what
    /// is new (D47).
    pub last_version: String,
    /// The getting-started checklist for new installs (D53).
    pub checklist: Checklist,
    /// The settings were looked at for llama-servers the app started, which
    /// it no longer does (D113): once, at the first start of this version.
    /// Remove with `Config::stop_launching` in the version after next (D33).
    pub launcher_moved: bool,
}

/// A user-saved Combine-mode transform recipe.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CombinePreset {
    pub name: String,
    pub transforms: Vec<String>,
}

/// What the getting-started checklist keeps; its other steps are read from
/// the history and the settings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Checklist {
    /// An item was pasted into another program.
    pub pasted: bool,
    /// Closed, done, or skipped because the history had items when this
    /// version first started: it never shows again.
    pub closed: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            monitor_clipboard: true,
            max_items: 5000,
            history_warned: false,
            delete_after_days: 0,
            dedupe: true,
            dedupe_trimmed: false,
            trim_copied_text: false,
            remove_copied_markdown: false,
            markdown_marks: crate::markdown::Marks::default(),
            clean_ctrl_v: false,
            read_engine: ReadEngine::default(),
            read_model: None,
            search_mode: SearchMode::Hybrid,
            theme: Theme::System,
            dark_panels: DarkPanels::default(),
            popup_hotkey: "Alt+V".into(),
            window_hotkey: "Alt+Shift+V".into(),
            ignore_next_hotkey: "Alt+C".into(),
            paste_order_hotkey: "Alt+B".into(),
            win_v: false,
            minimize_after_copy: true,
            skip_secrets: true,
            screen_notes: true,
            search_engine: SearchEngine::Off,
            search_model: None,
            min_similarity: 0.0,
            density: Density::Comfortable,
            card_height: CardHeight::Fit,
            group_by_date: true,
            accent: 0,
            code_colors: true,
            view: ViewMode::Grid,
            tray: true,
            start_at_login: false,
            keys: Keys::default(),
            language: Language::English,
            time_format: TimeFormat::H12,
            sort: SortOrder::Recent,
            search_sort: SortOrder::BestMatch,
            pinned_first: true,
            update_check: true,
            update_download: true,
            skipped_update: String::new(),
            rolled_back_update: String::new(),
            servers: Vec::new(),
            allowed_servers: Vec::new(),
            programs_off: Vec::new(),
            rules: Vec::new(),
            combine_presets: Vec::new(),
            tag_colors: Default::default(),
            last_version: String::new(),
            checklist: Checklist::default(),
            launcher_moved: false,
        }
    }
}

impl Config {
    /// What "Reset all settings" leaves: every setting at its default, but
    /// the saved servers (with their keys) and the rules per app kept, as
    /// they are things the user made. Agreements to send the history to a
    /// server outside this PC go, so the app asks again. The version that
    /// ran last, the tags' colors and the checklist aren't settings and stay.
    pub fn reset(&self) -> Config {
        Config {
            servers: self.servers.clone(),
            rules: self.rules.clone(),
            combine_presets: self.combine_presets.clone(),
            tag_colors: self.tag_colors.clone(),
            last_version: self.last_version.clone(),
            checklist: self.checklist.clone(),
            launcher_moved: self.launcher_moved,
            ..Config::default()
        }
    }

    /// Whether the app looks by itself for a server of the program `kind`
    /// on this PC (D114).
    pub fn looks_for(&self, kind: ServerKind) -> bool {
        !self.programs_off.contains(&kind)
    }

    /// Turns looking for a server of the program `kind` on this PC on or
    /// off. A saved server of that program stays as it is.
    pub fn set_looking_for(&mut self, kind: ServerKind, on: bool) {
        self.programs_off.retain(|off| *off != kind);
        if !on {
            self.programs_off.push(kind);
        }
    }

    /// Whether the user agreed to send the history to the server at `url`.
    pub fn is_server_allowed(&self, url: &str) -> bool {
        self.allowed_servers.contains(&address_key(url))
    }

    pub fn allow_server(&mut self, url: &str) {
        let key = address_key(url);
        if !self.allowed_servers.contains(&key) {
            self.allowed_servers.push(key);
        }
    }

    pub fn server(&self, id: u32) -> Option<&Server> {
        self.servers.iter().find(|s| s.id == id)
    }

    pub fn model(&self, at: ModelRef) -> Option<(&Server, &Model)> {
        let server = self.server(at.server)?;
        Some((server, server.model(at.model)?))
    }

    /// The id a new server gets.
    pub fn next_server_id(&self) -> u32 {
        self.servers.iter().map(|s| s.id).max().unwrap_or(0) + 1
    }

    /// Whether the model at `at` is on a saved server and does this job:
    /// searching, or reading the text in images.
    pub fn is_model_for(&self, at: Option<ModelRef>, search: bool) -> bool {
        at.and_then(|at| self.model(at))
            .is_some_and(|(_, model)| model.is_search() == search)
    }

    /// The jobs in use (searching, reading) that saving `server` would
    /// leave without their model: it was on this server, and is gone from
    /// it or does the other job now.
    pub fn jobs_losing_their_model(&self, server: &Server) -> (bool, bool) {
        let is_gone = |at: Option<ModelRef>, search: bool| {
            at.is_some_and(|at| {
                let still_there = server
                    .model(at.model)
                    .is_some_and(|model| model.is_search() == search);
                at.server == server.id && !still_there
            })
        };
        let search = self.search_engine == SearchEngine::Server && is_gone(self.search_model, true);
        let read = self.read_engine == ReadEngine::Server && is_gone(self.read_model, false);
        (search, read)
    }

    /// The jobs (searching, reading) that are off and that `server` has a
    /// model for: saving it with `use_it` turns them on.
    pub fn jobs_server_can_start(&self, server: &Server) -> (bool, bool) {
        let has_model = |search: bool| server.models.iter().any(|m| m.is_search() == search);
        let search_model_in_use = self
            .search_model
            .filter(|_| self.search_engine == SearchEngine::Server);
        let search = has_model(true) && !self.is_model_for(search_model_in_use, true);
        let read = has_model(false) && self.read_engine != ReadEngine::Server;
        (search, read)
    }

    /// These settings with `server` saved: added, or in place of the saved
    /// server with its id. A job whose model the server no longer has goes
    /// off. A job with no model chosen gets the server's first one for it,
    /// which turning the job on then uses. With `use_it`, the jobs that
    /// were off and that the server has a model for go on with it.
    pub fn with_server_saved(&self, server: &Server, use_it: bool) -> Config {
        let (search_lost, read_lost) = self.jobs_losing_their_model(server);
        let (search_can_start, read_can_start) = self.jobs_server_can_start(server);
        let mut saved = self.clone();
        match saved.servers.iter_mut().find(|s| s.id == server.id) {
            Some(old) => *old = server.clone(),
            None => saved.servers.push(server.clone()),
        }
        if search_lost {
            saved.search_engine = SearchEngine::Off;
            saved.search_model = None;
        }
        if read_lost {
            saved.read_engine = ReadEngine::Off;
            saved.read_model = None;
        }
        let first_model_for = |search: bool| {
            let model = server.models.iter().find(|m| m.is_search() == search)?;
            Some(ModelRef {
                server: server.id,
                model: model.id,
            })
        };
        if !saved.is_model_for(saved.search_model, true) {
            saved.search_model = first_model_for(true);
        }
        if !saved.is_model_for(saved.read_model, false) {
            saved.read_model = first_model_for(false);
        }
        if use_it && search_can_start {
            saved.search_engine = SearchEngine::Server;
            saved.search_model = first_model_for(true);
        }
        if use_it && read_can_start {
            saved.read_engine = ReadEngine::Server;
            saved.read_model = first_model_for(false);
        }
        saved
    }

    /// Takes the saved server `id` out. A job that used one of its models
    /// goes off: search by meaning is off, and the text in images is read
    /// as on a new install (D6).
    pub fn remove_server(&mut self, id: u32) {
        self.servers.retain(|server| server.id != id);
        if self.search_model.is_some_and(|at| at.server == id) {
            self.search_engine = SearchEngine::Off;
            self.search_model = None;
        }
        if self.read_model.is_some_and(|at| at.server == id) {
            if self.read_engine == ReadEngine::Server {
                self.read_engine = ReadEngine::default();
            }
            self.read_model = None;
        }
    }

    /// The settings of the search model chosen, to change them.
    pub fn search_settings_mut(&mut self) -> Option<&mut SearchSettings> {
        let at = self.search_model?;
        let server = self.servers.iter_mut().find(|s| s.id == at.server)?;
        let model = server.models.iter_mut().find(|m| m.id == at.model)?;
        match &mut model.job {
            ModelJob::Search(search) => Some(search),
            ModelJob::Read(_) => None,
        }
    }

    /// The meaning-search model in use, put together for the worker: none
    /// while search is off or its model is gone.
    pub fn search_backend(&self) -> EmbedBackend {
        if self.search_engine == SearchEngine::Off {
            return EmbedBackend::None;
        }
        self.search_model
            .and_then(|at| self.model(at))
            .and_then(|(server, model)| server.search_config(model))
            .map_or(EmbedBackend::None, |c| EmbedBackend::Server(Box::new(c)))
    }

    /// What reads the text in images, put together for the worker: off
    /// while its model is gone.
    pub fn text_reader(&self) -> TextReader {
        match self.read_engine {
            ReadEngine::Off => TextReader::Off,
            ReadEngine::Windows if cfg!(windows) => TextReader::Windows,
            ReadEngine::Windows => TextReader::Off,
            ReadEngine::Server => self
                .read_model
                .and_then(|at| self.model(at))
                .and_then(|(server, model)| server.read_config(model))
                .map_or(TextReader::Off, TextReader::Server),
        }
    }

    /// Up to 0.12.5 the app could start llama-server for a llama.cpp server
    /// itself; now it shows the command instead (D113). Once, at the first
    /// start of this version: each such server gets the address the app
    /// started it at, and the servers whose model is in use come back, each
    /// with what its model does, for the message that says so. Remove in
    /// the version after next (D33).
    pub fn stop_launching(&mut self) -> Vec<(Server, crate::llama::Role)> {
        if self.launcher_moved {
            return Vec::new();
        }
        self.launcher_moved = true;
        for server in &mut self.servers {
            if let Some(launch) = &server.launch {
                server.base_url = format!("http://127.0.0.1:{}/v1", launch.port);
            }
        }
        let mut in_use = Vec::new();
        let jobs = [
            (
                self.search_engine == SearchEngine::Server,
                self.search_model,
                crate::llama::Role::Search,
            ),
            (
                self.read_engine == ReadEngine::Server,
                self.read_model,
                crate::llama::Role::Read,
            ),
        ];
        for (on, model, role) in jobs {
            let server = model
                .filter(|_| on)
                .and_then(|at| self.model(at))
                .map(|(server, _)| server)
                .filter(|server| server.launch.is_some());
            if let Some(server) = server {
                in_use.push((server.clone(), role));
            }
        }
        in_use
    }

    /// Whether copied images are read.
    pub fn reads_images(&self) -> bool {
        self.text_reader() != TextReader::Off
    }

    /// Reads the settings; a missing file means defaults. A file that can't be
    /// read is copied to `config.json.bad` before the defaults are used, so
    /// the next save doesn't silently destroy it, and the problem is returned
    /// for the app to show.
    pub fn load(path: &Path) -> (Self, Option<LoadProblem>) {
        let parsed = match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Self::default(), None),
            Err(e) => Err(e.into()),
        };
        match parsed {
            Ok(cfg) => (cfg, None),
            Err(e) => {
                let bad = path.with_extension("json.bad");
                let copy = std::fs::copy(path, &bad)
                    .map(|_| bad)
                    .map_err(|e| e.to_string());
                let problem = LoadProblem {
                    error: e.to_string(),
                    copy,
                };
                (Self::default(), Some(problem))
            }
        }
    }

    /// Settings as saved by this version or an earlier one: fields added
    /// since are missing from older files and take their defaults.
    fn parse(text: &str) -> anyhow::Result<Self> {
        Ok(serde_json::from_str(text)?)
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(tmp, path)?;
        Ok(())
    }
}

/// Why the settings file could not be read. The app words it, because the
/// interface language is only known once the settings are read.
#[derive(Debug, PartialEq)]
pub struct LoadProblem {
    pub error: String,
    /// Where the unreadable file was copied, or why the copy failed.
    pub copy: Result<PathBuf, String>,
}

/// Where everything lives: `%APPDATA%\clipboard-manager\data` on Windows.
#[derive(Clone, Debug)]
pub struct Paths {
    pub root: PathBuf,
    pub config: PathBuf,
    pub db: PathBuf,
    pub images: PathBuf,
}

impl Paths {
    pub fn new() -> anyhow::Result<Self> {
        let root = match std::env::var_os("CLIPBOARD_MANAGER_HOME") {
            Some(p) => PathBuf::from(p),
            None => default_root().ok_or_else(|| anyhow::anyhow!("no home directory"))?,
        };
        Self::at(root)
    }

    pub fn at(root: PathBuf) -> anyhow::Result<Self> {
        let p = Self {
            config: root.join("config.json"),
            db: root.join("history.redb"),
            images: root.join("images"),
            root,
        };
        std::fs::create_dir_all(&p.images)?;
        Ok(p)
    }
}

/// The data folder when CLIPBOARD_MANAGER_HOME is not set.
fn default_root() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "clipboard-manager").map(|d| d.data_dir().to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window's size and place are kept in the data folder. Without
    /// CLIPBOARD_MANAGER_HOME that is the folder eframe used before, so an
    /// installed app keeps its window.
    #[test]
    fn the_default_data_folder_is_where_eframe_kept_the_window() {
        assert_eq!(default_root(), eframe::storage_dir("clipboard-manager"));
    }

    fn unsloth() -> Server {
        Server {
            id: 1,
            kind: ServerKind::Unsloth,
            name: "Unsloth".into(),
            base_url: "http://127.0.0.1:8888/v1".into(),
            api_key: "unsloth-key".into(),
            models: vec![
                Model {
                    id: 1,
                    model: "embed-a".into(),
                    name: "Embed A".into(),
                    job: ModelJob::Search(SearchSettings {
                        query_prefix: "q: ".into(),
                        dimensions: 256,
                        ..Default::default()
                    }),
                },
                Model {
                    id: 2,
                    model: "vision".into(),
                    job: ModelJob::Read(ReadSettings {
                        prompt: "Text Recognition:".into(),
                    }),
                    ..Default::default()
                },
            ],
            launch: None,
            allows_data_collection: false,
        }
    }

    fn with_unsloth() -> Config {
        Config {
            servers: vec![unsloth()],
            search_engine: SearchEngine::Server,
            search_model: Some(ModelRef {
                server: 1,
                model: 1,
            }),
            read_engine: ReadEngine::Server,
            read_model: Some(ModelRef {
                server: 1,
                model: 2,
            }),
            ..Config::default()
        }
    }

    /// A second server with one search model and one reading model.
    fn other_server() -> Server {
        let mut server = unsloth();
        server.id = 2;
        server.name = "Other".into();
        server.base_url = "http://127.0.0.1:8080/v1".into();
        server
    }

    /// The app looks for every model program until the user turns one off;
    /// turning it on again looks for it again. Settings saved by an older
    /// version have no such list and look for all of them.
    #[test]
    fn a_program_turned_off_is_not_looked_for_until_turned_on() {
        let mut config: Config = serde_json::from_str("{}").expect("empty settings");
        assert!(config.looks_for(ServerKind::LlamaCpp));

        config.set_looking_for(ServerKind::LlamaCpp, false);
        config.set_looking_for(ServerKind::LlamaCpp, false);
        assert_eq!(config.programs_off, [ServerKind::LlamaCpp]);
        assert!(!config.looks_for(ServerKind::LlamaCpp));
        assert!(config.looks_for(ServerKind::Ollama));

        let saved = serde_json::to_string(&config).expect("settings as text");
        let read: Config = serde_json::from_str(&saved).expect("the saved settings");
        assert!(!read.looks_for(ServerKind::LlamaCpp));

        config.set_looking_for(ServerKind::LlamaCpp, true);
        assert!(config.programs_off.is_empty());
    }

    #[test]
    fn deleting_a_server_turns_off_the_jobs_that_used_it() {
        let mut cfg = with_unsloth();
        cfg.servers.push(other_server());
        cfg.remove_server(2);
        assert_eq!(cfg, with_unsloth(), "a server not in use just goes");

        cfg.remove_server(1);
        assert!(cfg.servers.is_empty());
        assert_eq!(cfg.search_engine, SearchEngine::Off);
        assert_eq!(cfg.search_model, None);
        assert_eq!(
            cfg.read_engine,
            ReadEngine::default(),
            "as on a new install"
        );
        assert_eq!(cfg.read_model, None);
    }

    #[test]
    fn deleting_a_server_keeps_a_reader_that_is_not_a_server() {
        let mut cfg = with_unsloth();
        cfg.read_engine = ReadEngine::Off;
        cfg.remove_server(1);
        assert_eq!(cfg.read_engine, ReadEngine::Off);
        assert_eq!(cfg.read_model, None);
    }

    #[test]
    fn a_saved_server_offers_its_first_models_without_turning_jobs_on() {
        let saved = Config::default().with_server_saved(&unsloth(), false);
        assert_eq!(saved.servers, vec![unsloth()]);
        assert_eq!(saved.search_engine, SearchEngine::Off);
        assert_eq!(saved.read_engine, Config::default().read_engine);
        let first = |model| Some(ModelRef { server: 1, model });
        assert_eq!(saved.search_model, first(1));
        assert_eq!(saved.read_model, first(2));
    }

    #[test]
    fn save_and_use_turns_on_the_jobs_that_were_off() {
        let before = Config::default();
        assert_eq!(before.jobs_server_can_start(&unsloth()), (true, true));
        let saved = before.with_server_saved(&unsloth(), true);
        assert_eq!(saved.search_engine, SearchEngine::Server);
        assert_eq!(saved.read_engine, ReadEngine::Server);
        assert_eq!(saved, with_unsloth());

        // Jobs already running on another server keep their models.
        let saved = with_unsloth().with_server_saved(&other_server(), true);
        assert_eq!(
            with_unsloth().jobs_server_can_start(&other_server()),
            (false, false)
        );
        assert_eq!(saved.search_model, with_unsloth().search_model);
        assert_eq!(saved.read_model, with_unsloth().read_model);
        assert_eq!(saved.servers.len(), 2);
    }

    #[test]
    fn saving_a_server_without_a_model_in_use_turns_its_job_off() {
        let cfg = with_unsloth();
        let mut edited = unsloth();
        edited.models.remove(0);
        assert_eq!(cfg.jobs_losing_their_model(&edited), (true, false));
        let saved = cfg.with_server_saved(&edited, false);
        assert_eq!(saved.search_engine, SearchEngine::Off);
        assert_eq!(saved.search_model, None);
        assert_eq!(saved.read_engine, ReadEngine::Server);
        assert_eq!(saved.read_model, cfg.read_model);
        assert_eq!(saved.servers, vec![edited]);
    }

    #[test]
    fn a_model_that_changed_its_job_counts_as_gone() {
        let cfg = with_unsloth();
        let mut edited = unsloth();
        edited.models[0].job = ModelJob::Read(ReadSettings::default());
        assert_eq!(cfg.jobs_losing_their_model(&edited), (true, false));
        // An edit that keeps both models loses nothing.
        let mut renamed = unsloth();
        renamed.name = "Renamed".into();
        assert_eq!(cfg.jobs_losing_their_model(&renamed), (false, false));
        assert_eq!(
            cfg.with_server_saved(&renamed, false).servers[0].name,
            "Renamed"
        );
    }

    #[test]
    fn the_models_in_use_are_put_together_with_their_server() {
        let cfg = with_unsloth();
        assert_eq!(
            cfg.search_backend(),
            EmbedBackend::Server(Box::new(ServerConfig {
                server_kind: ServerKind::Unsloth,
                api_key: "unsloth-key".into(),
                model: "embed-a".into(),
                query_prefix: "q: ".into(),
                truncate_dims: 256,
                ..ServerConfig::plain("http://127.0.0.1:8888/v1")
            }))
        );
        assert_eq!(
            cfg.text_reader(),
            TextReader::Server(ReaderServer {
                server_kind: ServerKind::Unsloth,
                base_url: "http://127.0.0.1:8888/v1".into(),
                api_key: "unsloth-key".into(),
                model: "vision".into(),
                prompt: "Text Recognition:".into(),
                allows_data_collection: false,
            })
        );
        assert!(cfg.reads_images());
    }

    #[test]
    fn search_is_off_without_its_model() {
        let mut cfg = with_unsloth();
        cfg.search_engine = SearchEngine::Off;
        assert_eq!(cfg.search_backend(), EmbedBackend::None);
        assert!(cfg.search_model.is_some(), "the choice is kept for later");

        let mut cfg = with_unsloth();
        cfg.servers[0].models.remove(0);
        assert_eq!(cfg.search_backend(), EmbedBackend::None, "a model gone");

        // A reading model can't search, and a search model can't read.
        let mut cfg = with_unsloth();
        cfg.search_model = cfg.read_model;
        cfg.read_model = Some(ModelRef {
            server: 1,
            model: 1,
        });
        assert_eq!(cfg.search_backend(), EmbedBackend::None);
        assert_eq!(cfg.text_reader(), TextReader::Off);

        let mut cfg = with_unsloth();
        cfg.read_engine = ReadEngine::Windows;
        let windows = if cfg!(windows) {
            TextReader::Windows
        } else {
            TextReader::Off
        };
        assert_eq!(cfg.text_reader(), windows);
    }

    #[test]
    fn a_reset_keeps_servers_and_rules() {
        let mut cfg = with_unsloth();
        cfg.rules = vec![crate::rules::Rule {
            app: "keepass.exe".into(),
            ..Default::default()
        }];
        cfg.allow_server("http://192.0.2.1:8080/v1");
        cfg.max_items = 100;
        cfg.last_version = "0.6.0".into();
        cfg.checklist.closed = true;
        cfg.tag_colors.insert("work".into(), 3);
        let reset = cfg.reset();
        assert_eq!(reset.servers, cfg.servers);
        assert_eq!(reset.rules, cfg.rules);
        // Not settings: a reset neither says what is new again nor brings
        // back a closed checklist.
        assert_eq!(reset.last_version, "0.6.0");
        assert!(reset.checklist.closed);
        assert_eq!(reset.tag_colors, cfg.tag_colors);
        assert!(!reset.is_server_allowed("http://192.0.2.1:8080/v1"));
        assert_eq!(reset.max_items, Config::default().max_items);
        assert_eq!(reset.search_engine, SearchEngine::Off);
        // Reset again, nothing changes.
        assert!(reset.reset() == reset);
    }

    #[test]
    fn settings_without_tag_colors_load_and_the_colors_survive_a_save() {
        let mut old = serde_json::to_value(Config::default()).unwrap();
        assert!(old.as_object_mut().unwrap().remove("tag_colors").is_some());
        let mut cfg: Config = serde_json::from_value(old).unwrap();
        assert!(cfg.tag_colors.is_empty());
        cfg.tag_colors.insert("work".into(), 3);
        let saved = serde_json::to_string(&cfg).unwrap();
        let read: Config = serde_json::from_str(&saved).unwrap();
        assert_eq!(read.tag_colors, cfg.tag_colors);
    }

    #[test]
    fn servers_survive_a_save() {
        let cfg = with_unsloth();
        let json = serde_json::to_string(&cfg).unwrap();
        let back = Config::parse(&json).unwrap();
        assert_eq!(back, cfg);
        if cfg!(windows) {
            assert!(!json.contains("unsloth-key"), "the key is encrypted");
        }
        // Fields a later version adds are missing from older files.
        let cfg = Config::parse(r#"{"servers":[{"id":4,"base_url":"http://x/v1"}]}"#).unwrap();
        assert_eq!(cfg.servers[0].kind, ServerKind::Other);
        assert!(cfg.servers[0].models.is_empty());
    }

    #[test]
    fn a_damaged_settings_file_is_kept_and_reported() {
        let dir = std::env::temp_dir().join(format!("cbm-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");

        let (cfg, problem) = Config::load(&path);
        assert_eq!(cfg, Config::default());
        assert!(problem.is_none(), "a missing file is not a problem");

        std::fs::write(&path, r#"{"max_items": "not a number"}"#).unwrap();
        let (cfg, problem) = Config::load(&path);
        assert_eq!(cfg, Config::default());
        let problem = problem.expect("a damaged file is a problem");
        assert_eq!(problem.copy, Ok(dir.join("config.json.bad")));
        let kept = std::fs::read_to_string(dir.join("config.json.bad")).unwrap();
        assert_eq!(kept, r#"{"max_items": "not a number"}"#);

        std::fs::write(&path, r#"{"max_items": 7}"#).unwrap();
        let (cfg, problem) = Config::load(&path);
        assert_eq!((cfg.max_items, problem), (7, None));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn debug_output_hides_the_api_key() {
        let cfg = with_unsloth();
        assert!(!format!("{:?}", cfg.servers[0]).contains("unsloth-key"));
        assert!(!format!("{:?}", cfg.search_backend()).contains("unsloth-key"));
        assert!(!format!("{:?}", cfg.text_reader()).contains("unsloth-key"));
    }

    /// Settings as 0.12.5 saved them, with the app starting llama-server
    /// for the search model in use, and a second llama.cpp server that
    /// isn't in use.
    const LAUNCHER_SETTINGS: &str = r#"{
        "search_engine": "Server",
        "search_model": { "server": 1, "model": 1 },
        "servers": [
            {
                "id": 1, "kind": "LlamaCpp", "name": "llama.cpp",
                "base_url": "http://127.0.0.1:8080/v1", "api_key": "",
                "models": [{ "id": 1, "model": "", "name": "",
                    "job": { "Search": { "query_prefix": "", "document_prefix": "",
                        "images": false, "dimensions": 0 } } }],
                "launch": { "llama_server": "llama-server.exe",
                    "gguf": "C:\\Models\\gemma.gguf", "hf": "", "mmproj": null,
                    "port": 8765, "extra_args": "--pooling mean -c 2048 -ub 2048" },
                "allows_data_collection": false
            },
            {
                "id": 2, "kind": "LlamaCpp", "base_url": "http://127.0.0.1:8090/v1",
                "launch": { "llama_server": "llama-server.exe", "hf": "ggml-org/GLM-OCR-GGUF",
                    "port": 8766, "extra_args": "-c 8192" }
            }
        ]
    }"#;

    #[test]
    fn settings_with_the_launcher_load_and_say_it_is_gone_once() {
        let mut cfg = Config::parse(LAUNCHER_SETTINGS).expect("old settings load");
        let launch = cfg.servers[0]
            .launch
            .clone()
            .expect("the launcher's choices stay");
        assert_eq!(launch.port, 8765);
        assert_eq!(launch.extra_args, "--pooling mean -c 2048 -ub 2048");
        assert!(!cfg.launcher_moved);

        let in_use = cfg.stop_launching();
        assert_eq!(in_use.len(), 1, "only the server in use");
        assert_eq!(in_use[0].0.id, 1);
        assert_eq!(in_use[0].1, crate::llama::Role::Search);
        // Each server is asked where the app started it.
        assert_eq!(cfg.servers[0].base_url, "http://127.0.0.1:8765/v1");
        assert_eq!(cfg.servers[1].base_url, "http://127.0.0.1:8766/v1");
        assert!(cfg.launcher_moved);
        assert!(cfg.stop_launching().is_empty(), "said once");

        // Saved and read again, the choices and the mark stay.
        let mut back = Config::parse(&serde_json::to_string(&cfg).unwrap()).unwrap();
        assert_eq!(back, cfg);
        assert!(back.stop_launching().is_empty());
    }

    /// A reading model as 0.12.5 saved it, with the Model type menu's
    /// choice, loads with its prompt as it was; a version before 0.13
    /// reads the model this one saves, which has no type, as another model.
    #[test]
    fn reading_models_with_a_type_load_and_older_versions_read_them() {
        let old = r#"{"servers": [{"id": 1, "kind": "Vllm",
            "base_url": "http://127.0.0.1:8000/v1",
            "models": [{"id": 3, "model": "deepseek-ai/DeepSeek-OCR-2", "name": "",
                "job": {"Read": {"kind": "DeepSeekOcr2", "prompt": "Free OCR."}}}]}],
            "read_engine": "Server", "read_model": {"server": 1, "model": 3}}"#;
        let cfg = Config::parse(old).expect("old settings load");
        let (_, model) = cfg.model(cfg.read_model.unwrap()).unwrap();
        assert_eq!(
            model.job,
            ModelJob::Read(ReadSettings {
                prompt: "Free OCR.".into()
            })
        );
        let saved = serde_json::to_value(&cfg).unwrap();
        let job = &saved["servers"][0]["models"][0]["job"]["Read"];
        assert_eq!(job["prompt"], "Free OCR.");
        // 0.12.5's settings for a reading model: a type that defaults to
        // Other, and the prompt.
        #[derive(Deserialize)]
        #[serde(default)]
        #[allow(dead_code)]
        struct OldRead {
            kind: String,
            prompt: String,
        }
        impl Default for OldRead {
            fn default() -> Self {
                Self {
                    kind: "Other".into(),
                    prompt: String::new(),
                }
            }
        }
        let old: OldRead = serde_json::from_value(job.clone()).unwrap();
        assert_eq!(
            (old.kind.as_str(), old.prompt.as_str()),
            ("Other", "Free OCR.")
        );
    }

    /// A version before 0.13 reads what this one saves: the launcher's
    /// choices keep their names and fields, and the new mark is a field it
    /// passes over.
    #[test]
    fn older_versions_read_the_launcher_choices_this_one_saves() {
        let mut cfg = Config::parse(LAUNCHER_SETTINGS).unwrap();
        cfg.stop_launching();
        let saved: serde_json::Value = serde_json::to_value(&cfg).unwrap();
        let launch = &saved["servers"][0]["launch"];
        for field in ["llama_server", "gguf", "hf", "mmproj", "port", "extra_args"] {
            assert!(launch.get(field).is_some(), "{field}");
        }
        assert_eq!(saved["launcher_moved"], true);
        // As 0.12.5's settings, which have no such field.
        #[derive(Deserialize)]
        #[allow(dead_code)]
        struct OldLaunch {
            llama_server: PathBuf,
            gguf: PathBuf,
            hf: String,
            mmproj: Option<PathBuf>,
            port: u16,
            extra_args: String,
        }
        let old: OldLaunch = serde_json::from_value(launch.clone()).unwrap();
        assert_eq!(old.port, 8765);
    }

    #[test]
    fn an_agreed_server_is_remembered_by_its_address() {
        let mut cfg = Config::default();
        assert!(!cfg.is_server_allowed("https://api.example.com/v1"));
        cfg.allow_server("https://API.example.com/v1/");
        assert!(cfg.is_server_allowed("https://api.example.com/v1"));
        assert!(!cfg.is_server_allowed("https://other.example.com/v1"));
        cfg.allow_server("https://api.example.com/v1");
        assert_eq!(cfg.allowed_servers.len(), 1);
    }
}
