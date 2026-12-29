//! The egui user interface.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Color32, CornerRadius, FontId, Key, RichText, Sense, Stroke, TextureHandle, Vec2,
};
use global_hotkey::hotkey::{HotKey, Modifiers};

use crate::clipboard::{self, Capture, Captured, Flags, SkipReason};
use crate::code_colors::CodeColors;
use crate::config::{
    Config, EmbedBackend, LaunchConfig, Paths, SearchEngine, SearchMode, ServerKind, SortOrder,
    Theme, ViewMode,
};
use crate::download::Progress;
use crate::embed::Embedding;
use crate::i18n::{self, log_error, t};
use crate::images::{ImageLoader, Size};
use crate::library::{Library, Removed};
use crate::paste;
use crate::search::{self, Filter, Hit, Searcher};
use crate::store::{text_kind, Item, Kind, Origin, Store};
use crate::tray::{Tray, TrayCmd};
use crate::update::{self, Release};
use crate::worker::{Event, Job, SearchError, Worker};

/// Thumbnail textures kept; past this the ones shown longest ago go, down
/// to `THUMBS_KEPT`, so dropping happens now and then, not every frame.
const MAX_THUMBS: usize = 300;
const THUMBS_KEPT: usize = 240;

/// The same for the pictures of cards, each with four times the pixels.
const MAX_CARD_PICTURES: usize = 100;
const CARD_PICTURES_KEPT: usize = 80;

/// Cached QR code modal state (scannable in-app QR code for links/snippets).
pub(super) struct QrModal {
    pub(super) text: String,
    pub(super) matrix: crate::qr::QrMatrix,
}

/// Inline clip editor's collapsible Find & Replace bar state (with cached
/// regex & match count so 60 fps rendering never recompiles or rescans text).
#[derive(Default)]
pub(super) struct EditFindState {
    pub(super) open: bool,
    pub(super) find: String,
    pub(super) replace: String,
    pub(super) use_regex: bool,
    pub(super) error: Option<String>,
    pub(super) cached_key: (String, bool, usize, u64),
    pub(super) cached_count: usize,
    pub(super) cached_regex: Option<regex::Regex>,
}

/// Derived from the selected item once, not every frame.
struct DetailText {
    id: u64,
    shown: String,
    monospace: bool,
    chars: usize,
    words: usize,
}

enum Preview {
    Loading,
    Missing,
    Ready(TextureHandle),
}

/// How reading the text in images went since the reader was chosen.
#[derive(Clone, Debug, PartialEq)]
enum ReadState {
    /// No image was read yet.
    NotYet,
    Works,
    /// The error the last failure showed.
    Failed(String),
}

#[derive(PartialEq)]
enum BackendState {
    Off,
    Loading,
    Ready { key: String, images: bool },
}

/// An item's menu, opened by a right-click or by Shift+F10.
struct ItemMenu {
    id: u64,
    /// Where it opens: at the pointer, or at the selected row for Shift+F10.
    at: egui::Pos2,
    /// It belongs to the popup's list, not the full window's.
    in_popup: bool,
    /// Its first entry is to take the keyboard, as after Shift+F10.
    focus_first: bool,
}

/// Everything the user can do to the history, from a row, a card, the
/// details pane, a key, a menu or a toast. The views send these to `run`
/// instead of changing the history themselves.
pub(super) enum Command {
    Select(u64),
    /// Puts the item back on the clipboard, and maybe pastes it.
    Copy(u64, Paste),
    Delete(u64),
    Pin(u64),
    /// Shows the item in the details pane.
    Open(u64),
    /// Comma-separated tags for one item.
    AddTags(u64, String),
    RemoveTag(u64, String),
    /// Removes a tag from every item that has it.
    DeleteTag(String),
    /// Puts a tag back on these items: Undo after `DeleteTag`.
    PutTagBack(Vec<u64>, String),
    /// Puts a privacy rule back at its place in the list: Undo after
    /// deleting it in Settings, Privacy.
    PutRuleBack(usize, crate::rules::Rule),
    Import(Vec<PathBuf>),
    /// Asks for a backup's file and password, and restores it.
    ImportBackup,
    ClearHistory,
    /// Brings back the items of one delete, by its number in the undo
    /// history: its message's Undo.
    UndoDelete(u64),
    /// Brings back the items of the newest delete that can still be undone:
    /// Ctrl+Z.
    UndoNewestDelete,
    /// Records a copy that the secret filter or a rule held back.
    SaveSkipped(Capture),
    /// Copies text read from an image; it is not recorded as a new copy.
    CopyText(String),
    /// Turns off Send images for the search model with this key, after its
    /// server refused an image.
    StopSendingImages(String),
    /// Opens the weaker matches below their link, under the strong ones.
    ShowWeaker,
    /// Folds the weaker matches back under their link.
    HideWeaker,
    /// Ctrl+click: adds an item to the ones selected together, or takes it
    /// out.
    ToggleMark(u64),
    /// Shift+click: selects the items from where the range starts to this one.
    MarkRange(u64),
    /// Pins the items, or unpins them all when all are pinned.
    PinGroup(Vec<u64>),
    /// Deletes the items; one Undo brings them all back.
    DeleteGroup(Vec<u64>),
    /// Puts the items' texts on the clipboard together, and maybe pastes them.
    CopyTogether(Vec<u64>, Paste),
    /// Lets these items wait, to be pasted one after another.
    PasteInOrder(Vec<u64>),
    /// Opens what is new in this version over the full window.
    ShowWhatsNew,
    /// Starts the clipboard watcher again after it stopped on crashes.
    StartRecordingAgain,
    /// Asks the search server again now, instead of at the next retry.
    TrySearchAgain,
    /// Makes the reader again and reads the images that failed again.
    TryReadingAgain,
    /// Puts the address where Unsloth Studio runs now, `studio`, in the saved
    /// Unsloth servers at `from`, and uses it (D112).
    UseStudioAddress {
        from: String,
        studio: String,
    },
    /// Reads an image's text again after it failed.
    ReadAgain(u64),
    /// Opens Settings at a page.
    OpenSettings(settings::SettingsPage),
    /// Records copies from a program again: Undo after its rule was added.
    RecordAppAgain(String),
    /// Stops recording copies from a program (its file name, and its name
    /// as shown) with a rule: Never record, the answer to the question
    /// the item's menu asks.
    IgnoreApp(String, String),
    /// Restarts Explorer, which then reads its list of turned-off Win
    /// shortcuts again (D109).
    RestartExplorer,
    /// Puts a transformed version of a text item on the clipboard, and maybe pastes it.
    CopyTransformed(u64, Paste, ClipTransform),
    /// Puts a multi-transformed version of a text item on the clipboard (Combine mode).
    CopyTransformedChain(u64, Paste, Vec<ClipTransform>),
    /// Runs an image export / transform action on an image item.
    ImageAction(u64, Paste, ImageAction),
    /// Runs an OS or text-content action on a file item.
    FileAction(u64, Paste, FileAction),
    /// Types the item's text directly as Unicode keystrokes into the target window.
    PasteAsKeystrokes(u64),
    /// Appends this item's text to the newest text item in history and copies/pastes.
    AppendToNewest(u64),
    /// Re-applies the last used transform / Combine chain (`Ctrl+Shift+R`).
    RepeatLastTransform(u64),
    /// Opens the in-app scannable QR code modal for `text`.
    ShowQrCode(String),
    /// Saves a named Combine transform recipe in settings.
    SaveCombinePreset(String, Vec<ClipTransform>),
    /// Deletes a saved Combine transform recipe by index.
    DeleteCombinePreset(usize),
    /// Saves inline edits to a text or link item.
    EditText(u64, String),
    /// Names an item; an empty name takes its name off.
    Rename(u64, String),
}

/// Whether putting an item back on the clipboard also pastes it into the
/// program the window opened over. Without such a program it only copies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Paste {
    No,
    Yes,
    /// Pastes text without its formatting, and a picture as the text in it.
    Plain,
}

impl Paste {
    /// The icon of this way to put an item back, in every menu.
    fn icon(self) -> icons::Icon {
        match self {
            Paste::Yes => icons::Icon::Clipboard,
            Paste::Plain => icons::Icon::Text,
            Paste::No => icons::Icon::Copy,
        }
    }
}

/// One way to put an item back, as a button or menu entry shows it.
pub(super) struct CopyWay {
    pub(super) text: String,
    pub(super) keys: String,
    pub(super) paste: Paste,
}

/// A destructive action in Settings waiting for its second click.
#[derive(Clone, Copy, PartialEq)]
enum Confirm {
    ClearHistory,
    ResetSettings,
}

/// The shortcuts that can be changed in Settings.
#[derive(Clone, Copy, PartialEq)]
enum ShortcutField {
    Popup,
    Window,
    IgnoreNext,
    PasteOrder,
    Paste,
    PastePlain,
    CopyOnly,
    Pin,
    Delete,
    Tag,
    View,
    Details,
}

/// How long rows and cards glide after a delete, and the time each glide
/// takes.
const GLIDE_FOR: Duration = Duration::from_millis(400);
const GLIDE_TIME: f32 = 0.2;
/// The key that undoes the newest delete, named on its message's Undo.
const UNDO_KEYS: &str = "Ctrl+Z";

/// The key that deletes while the search is empty, always on.
const DELETE_ALONE: &str = "Delete";
/// The text read in a picture, if there is any.
fn image_text(it: &Item) -> Option<&Arc<str>> {
    let read = it.ocr.as_ref().filter(|_| it.kind == Kind::Image)?;
    (!read.trim().is_empty()).then_some(read)
}

/// `it` as `paste` puts it back: as plain text, a picture with text in it
/// goes as that text.
fn as_put_back(mut it: Item, paste: Paste) -> Item {
    let read = image_text(&it).filter(|_| paste == Paste::Plain).cloned();
    if let Some(text) = read {
        it.kind = Kind::Text;
        it.text = text;
    }
    it
}

/// The text the app copies or pastes for `it`, when the Advanced settings
/// change it: without its Markdown marks (text items), without the spaces
/// and blank lines around it (text and links). None when it stays as it is,
/// or would be empty. The history keeps the item as it is.
fn copied_text(cfg: &Config, it: &Item) -> Option<String> {
    let mut text = std::borrow::Cow::Borrowed(&*it.text);
    if cfg.remove_copied_markdown && it.kind == Kind::Text {
        text = std::borrow::Cow::Owned(crate::markdown::plain(&text, &cfg.markdown_marks));
    }
    if cfg.trim_copied_text && matches!(it.kind, Kind::Text | Kind::Link) {
        let trimmed = text.trim();
        if trimmed.len() < text.len() {
            text = std::borrow::Cow::Owned(trimmed.to_string());
        }
    }
    (!text.is_empty() && *text != *it.text).then(|| text.into_owned())
}

/// `cfg` with a rule that stops recording copies from the program `app`.
fn ignoring_app(cfg: &Config, app: &str) -> Config {
    let mut d = cfg.clone();
    d.rules.push(crate::rules::Rule {
        app: app.to_string(),
        ..Default::default()
    });
    d
}

/// How long the message about a server that refused an image stays.
const IMAGES_REFUSED_FOR: Duration = Duration::from_secs(15);
/// How often deleting by age runs while it is on.
const AGE_PRUNE_EVERY: Duration = Duration::from_secs(60 * 60);

/// A search server that stopped answering is asked again after this long,
/// then twice as long each time, up to `RETRY_AT_MOST`.
const RETRY_FIRST: Duration = Duration::from_secs(30);
const RETRY_AT_MOST: Duration = Duration::from_secs(10 * 60);

/// When to ask a search server that stopped answering again.
struct Retry {
    at: Instant,
    wait: Duration,
}

impl Retry {
    fn new(now: Instant) -> Self {
        Retry {
            at: now + RETRY_FIRST,
            wait: RETRY_FIRST,
        }
    }

    /// After a try at `now`: the next one comes twice as late.
    fn again(&mut self, now: Instant) {
        self.wait = (self.wait * 2).min(RETRY_AT_MOST);
        self.at = now + self.wait;
    }
}

struct PopupState {
    /// Where the preview's fixed buttons at the bottom start, in points from
    /// the popup's top; None while there is no preview. Messages stay above.
    buttons_top: Option<f32>,
    /// Scroll offset and visible height of the list in the popup.
    list_view: (f32, f32),
    /// Where the popup last opened, in points.
    at: Option<egui::Pos2>,
    /// How tall it is there, in points: less than usual between a line in
    /// the middle of the screen and the screen's edge.
    height: f32,
    /// The popup was made hidden in the last frame; it shows in this one.
    hidden_last_frame: bool,
    /// The popup's bar is being dragged: the next frame starts moving it.
    moving: bool,
    /// Once created, the popup viewport stays warm and hidden between opens.
    warm: bool,
    /// Whether the popup was open on the previous frame (for sending Visible(false) once).
    was_open: bool,
    /// The popup's OS window handle on Windows, once DWM round corners are applied.
    #[cfg_attr(not(windows), allow(dead_code))]
    window_handle: Option<isize>,
}

struct NoteState {
    /// The note's height for its message, learned as it draws.
    height: f32,
    /// Where the note's window is, from when it appeared.
    at: Option<egui::Pos2>,
    /// The note's window, as Windows' handle for it, once found: its
    /// style is kept in every frame.
    window_handle: Option<isize>,
    /// The app icon, for the note.
    app_icon: Option<egui::TextureHandle>,
}

struct GridState {
    /// Cards per row in the grid, from the last frame, for ↑ ↓ navigation.
    cols: usize,
    /// With cards as tall as their content, or with weaker matches on rows
    /// of their own, where each card was drawn last, from the grid's top
    /// left, for the arrow keys. Empty otherwise.
    places: Vec<(u64, egui::Rect)>,
    /// The heights of cards as tall as their content, measured once for
    /// each layout of the grid.
    heights: view::CardHeights,
    layout_cache: view::GridLayoutCache,
}

struct MediaCache {
    thumbs: HashMap<u64, Option<TextureHandle>>,
    /// The frame each image item was last drawn in, for dropping thumbnails.
    thumb_seen: HashMap<u64, u64>,
    /// The sharper pictures of grid cards, and the frame each was last
    /// drawn in.
    card_pictures: HashMap<u64, Option<TextureHandle>>,
    card_seen: HashMap<u64, u64>,
    preview: Option<(u64, Option<TextureHandle>)>,
    /// The picture shown full screen, while it is.
    viewer: Option<view::Viewer>,
    loader: ImageLoader,
    /// Which paths of the item in the details pane are folders, by item.
    folders_of: Option<(u64, Vec<bool>)>,
}

impl MediaCache {
    /// Lets go of the small pictures of an item, for rows and for cards;
    /// the next time it shows, they are loaded again.
    fn forget_small(&mut self, id: u64) {
        self.thumbs.remove(&id);
        self.thumb_seen.remove(&id);
        self.loader.forget(id, Size::Thumb);
        self.card_pictures.remove(&id);
        self.card_seen.remove(&id);
        self.loader.forget(id, Size::Card);
    }
}

struct HotkeyState {
    hotkeys: Option<Hotkeys>,
    ids: Arc<HotkeyIds>,
    /// Global shortcuts are off while one is being recorded in Settings.
    paused: bool,
    error: Option<String>,
    /// Global shortcuts Windows refused because another app, or Windows
    /// itself, already uses them.
    conflicts: Vec<String>,
    /// Where Win+V for the popup stands (D109).
    win_v: WinV,
    /// The helper restarting Explorer for Win+V is running.
    #[cfg_attr(not(windows), allow(dead_code))]
    explorer_restarting: bool,
}

struct SettingsUi {
    page: SettingsPage,
    draft: Option<Config>,
    /// A text field in Settings had the keyboard when the keys were last
    /// looked at (see `keyboard`).
    typing: bool,
    /// The server being added or edited in Settings.
    server_editor: Option<ServerEditor>,
    /// Servers' editors left with changes not saved, by server id (D61):
    /// kept until Save, Discard or quitting the app.
    server_drafts: HashMap<u32, ServerEditor>,
    /// A choice that would send to a server outside this PC, waiting for
    /// the user's yes.
    pending_send: Option<PendingSend>,
    /// The test of the model the last Use on a found server put in use.
    use_test: Option<settings::UseTest>,
    /// What the search model's server offers, for the default model's name.
    model_list: ModelList,
    /// Model servers found on this PC (D66).
    local_servers: LocalServers,
    /// What the saved servers list, for the model menus (D67).
    server_lists: ServerLists,
}

pub struct App {
    paths: Paths,
    cfg: Config,
    worker: Worker,
    events: Receiver<Event>,
    captures: Receiver<Capture>,
    /// The clipboard watcher stopped after crashing again and again; the
    /// status bar offers to start it again.
    recording_stopped: bool,
    /// `cfg.rules`, ready to match copies.
    rules: crate::rules::Rules,
    flags: Arc<Flags>,

    /// The clipboard history and every change to it.
    library: Library,
    backend: BackendState,
    queue: usize,
    /// Items in the current indexing run, for its progress bar (`run_total`).
    queue_total: usize,
    status: String,
    error: Option<(String, Instant)>,
    /// The messages showing, the oldest first.
    messages: Messages,
    /// The message whose Show is held down: its copy's whole text shows.
    toast_showing: Option<u64>,
    note: NoteState,
    /// The items waiting to be pasted in order.
    order: Option<PasteOrder>,
    /// The newest copy, while Ctrl+V pastes it cleaned (D130).
    clean_copy: Option<CleanCopy>,
    /// Alt+C was pressed and its copy hasn't come yet.
    skip_next_armed: bool,
    /// Until when rows and cards glide to their new places: after a delete
    /// or its Undo, so the gap closes instead of jumping.
    glide_until: Option<Instant>,
    /// The deletes that can still be undone, with their items.
    undo_history: UndoHistory,
    /// When deleting by age runs next; `None` runs it at the next frame.
    next_age_prune: Option<Instant>,
    /// The search server stopped answering: when the app asks it again.
    search_retry: Option<Retry>,
    /// Images whose text couldn't be read; they offer Try again.
    ocr_failed: HashSet<u64>,
    /// The last error of search by meaning, until it works again.
    search_error: Option<SearchError>,
    /// How reading the text in images went since the reader was chosen.
    read_state: ReadState,

    /// What the list shows and what is selected in it; the popup has its
    /// own while it is open (`main_list`).
    list: ListState,
    query_changed: Option<Instant>,
    query_seq: u64,
    results: Vec<Hit>,
    /// How many results each filter, tag and program would show if chosen;
    /// none until the first search is back.
    filter_counts: Option<search::Counts>,
    /// Weaker matches, folded under their link below the results.
    weaker: Vec<Hit>,
    /// The history or the query changed: search again.
    dirty: bool,
    searcher: Searcher,
    /// The colors of the code in copies, colored on a thread of its own.
    code_colors: CodeColors,
    /// The newest search sent, and whether its results are still to come.
    search_seq: u64,
    searching: bool,
    scroll_to_selected: bool,
    /// The item the list or the grid keeps in its place when the view
    /// changes, and how far its top is below the top of what shows: the
    /// selected item while it shows, else the first item that shows.
    view_anchor: Option<(u64, f32)>,
    /// The view changed: the new one puts `view_anchor` where it was.
    place_anchor: bool,
    focus_search: Arc<AtomicBool>,
    focused: Arc<AtomicBool>,

    media: MediaCache,
    /// Tab moved the focus last, so the focused control is outlined; a
    /// click hides the outline again.
    keyboard_focus: bool,
    /// How wide the top bar's buttons were in the last frame, so the
    /// search field takes the rest.
    top_actions_w: f32,
    /// How wide Sort by and the result count were in the last frame, so
    /// the filter chips wrap in the rest of the row.
    filter_end_w: f32,
    /// The names and icons of the programs copies came from.
    programs: programs::Programs,
    /// The window pasting goes to and its program, read once per window.
    paste_program: (paste::Window, Option<PathBuf>),
    /// The window's place and size as eframe last saved them while it was
    /// not minimized (see `keep_window_state`).
    window_state: Option<String>,
    /// The window's size at start was looked at.
    start_size_checked: bool,
    detail: Option<DetailText>,
    /// Cached contextual menu actions and quick pills for the selected item.
    shapes: Option<Arc<ItemActions>>,
    /// Last applied transform or Combine pipeline for `Ctrl+Shift+R` repeat.
    last_transform: Option<Vec<ClipTransform>>,
    /// In-app QR code modal while open.
    qr_modal: Option<QrModal>,
    /// Inline editor Find & Replace bar state.
    edit_find: EditFindState,
    research_pending: bool,
    last_search: Instant,
    hotkey: HotkeyState,
    settings: SettingsUi,
    confirm: Option<Confirm>,
    /// Scroll offset and visible height of the list, from the last frame.
    list_view: (f32, f32),
    popup: PopupState,
    /// Inline text editor state for a text or link clip: `(item_id, buffer)`.
    editing_clip: Option<(u64, String)>,
    /// Moves focus into the inline clip editor on its first frame.
    edit_focus: bool,
    /// The name being typed for an item, over its content.
    name_input: Option<(u64, String)>,
    /// Whether naming opened the details pane: Enter or Esc closes it again.
    naming_opened_details: bool,
    /// Give the name field focus on its next frame (it was just opened).
    name_focus: bool,
    /// Last `(item_id, parsed_query)` scrolled to in the details/preview pane.
    details_scroll_key: Option<(u64, String)>,
    /// The full window's search, filters and selection, set aside while
    /// the popup is open with its own.
    main_list: Option<ListState>,
    /// The text being edited in the full window, set aside with its list.
    main_edit: Option<(u64, String)>,
    /// Grid and List views show the details pane only after "Open details".
    details_open: bool,
    grid: GridState,
    /// Generation bumped whenever `results` or item group membership changes.
    results_gen: u64,
    list_layout_cache: view::ListLayoutCache,
    /// Touchpad scrolling between frames: when it last came, and a step
    /// that may be a swipe's late coasting.
    touchpad: view::Touchpad,
    win: WindowCtl,
    /// Marks this as the running copy; another start shows this window.
    instance: crate::single_instance::Guard,
    tray: Option<Tray>,
    tray_tx: std::sync::mpsc::Sender<TrayCmd>,
    tray_rx: Receiver<TrayCmd>,
    /// "Quit" from the tray: let the close through instead of hiding.
    quitting: bool,
    was_minimized: bool,
    /// Frames left in which to hide a window started by sign-in.
    start_hidden: u8,
    /// The hidden window has been seen off the screen since it was hidden:
    /// from then on, Windows showing it means something else showed it.
    hide_took_effect: bool,
    /// The shortcut field listening for keys in Settings, and why the last try was refused.
    recording: Option<ShortcutField>,
    /// The recording shortcut's row scrolls into view in the next frame:
    /// Change, beside the key in Settings, Privacy, started it.
    scroll_to_recording: bool,
    record_problem: Option<String>,
    update: UpdateState,
    update_rx: Option<Receiver<UpdateMsg>>,
    /// The close button hides the update's message until the update's next
    /// step.
    update_hidden: bool,
    next_update_check: Instant,
    /// When this version, just installed by an update, counts as working:
    /// `update::WORKING_AFTER` after its window was made. A frame then (the
    /// first one has drawn by then) removes the previous version.
    update_works_at: Option<Instant>,
    /// The tag being typed in the details pane, for that item.
    tag_input: Option<(u64, String)>,
    /// The open menu of an item.
    item_menu: Option<ItemMenu>,
    /// The field for a tag for every item selected together, while open.
    group_tag: Option<String>,
    /// Shift+F10 was pressed: the selected row or card opens its menu the
    /// next time it is drawn.
    menu_by_key: bool,
    /// The sheet of every key is open, over the popup (`true`) or the full
    /// window (`false`).
    keys_sheet: Option<bool>,
    /// This is the first start of a newer version: the first window that
    /// shows says so.
    whats_new_pending: bool,
    /// What is new in this version is open over the full window.
    whats_new_open: bool,
    /// The languages' licenses are open over the window (Settings, About).
    licenses_open: bool,
    /// The command being run came from a key, so its message doesn't name it.
    by_key: bool,
    /// Keys a message has named in this run: each is named once.
    taught: HashSet<String>,
    /// The key to name when the copy in progress, done with the mouse, says
    /// "Copied".
    copy_hint: Option<String>,
    /// Give the tag field focus on its next frame (it was just opened).
    tag_focus: bool,
    /// Image saving, copying back and imports, off the UI thread.
    background: Background,
    /// Imports still reading files, and the files they added so far.
    imports_running: usize,
    /// The items the running imports added so far, for the Undo of their
    /// message.
    imported: Vec<u64>,
    /// The items the running restore added so far, for the same.
    restored: Vec<u64>,
    /// The backup being written or restored, while it runs.
    backup_job: Option<BackupJob>,
    /// The window that asks for a backup's password, while it is open.
    backup_dialog: Option<BackupDialog>,
    /// The window for a text the user writes, and its words so far.
    new_text: view::NewText,
}

impl App {
    /// `is_update_pending`: this version was just installed by an update and
    /// hasn't counted as working yet (`update::check_pending`).
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        paths: Paths,
        instance: crate::single_instance::Guard,
        is_update_pending: bool,
    ) -> anyhow::Result<Self> {
        let ctx = cc.egui_ctx.clone();
        // No settings yet means a new install, which has nothing new to hear.
        let had_settings = paths.config.exists();
        let (cfg, settings_problem) = Config::load(&paths.config);
        i18n::set(cfg.language, cfg.time_format);
        add_fonts(&ctx);
        icons::register(&ctx);
        set_accent(cfg.accent);
        set_tag_colors(cfg.tag_colors.clone());
        style(&ctx, cfg.dark_panels);
        apply_theme(&ctx, cfg.theme);

        let store = Arc::new(Store::open(&paths.db, &paths.images)?);
        let library = Library::open(store)?;
        let image_files = library.store().images.clone();

        let (ev_tx, events) = channel();
        let c = ctx.clone();
        let worker = Worker::spawn(
            library.store().clone(),
            cfg.text_reader(),
            ev_tx,
            move || c.request_repaint(),
        );

        let flags = Arc::new(Flags::default());
        flags.enabled.store(cfg.monitor_clipboard, Ordering::SeqCst);
        flags.skip_secrets.store(cfg.skip_secrets, Ordering::SeqCst);
        let captures = watch_clipboard(&ctx, &flags);

        let focus_search = Arc::new(AtomicBool::new(true));
        let win = WindowCtl {
            ctx: ctx.clone(),
            tray: Arc::new(AtomicBool::new(false)),
            hidden: Arc::new(AtomicBool::new(false)),
            focus_search: focus_search.clone(),
            opened: Arc::new(AtomicBool::new(false)),
            previous: Arc::new(AtomicIsize::new(paste::NO_WINDOW)),
            popup: Arc::new(AtomicBool::new(false)),
            popup_focused: Arc::new(AtomicBool::new(false)),
            popup_placing: Arc::new(AtomicBool::new(false)),
            show_wanted: Arc::new(AtomicBool::new(false)),
            continued: Arc::new(AtomicBool::new(false)),
        };
        let (tray_tx, tray_rx) = channel();
        let mut app = Self {
            win,
            instance,
            tray: None,
            tray_tx,
            tray_rx,
            quitting: false,
            was_minimized: false,
            hide_took_effect: false,
            start_hidden: if crate::autostart::launched_minimized() {
                3
            } else {
                0
            },
            paths,
            worker,
            events,
            captures,
            recording_stopped: false,
            rules: crate::rules::Rules::new(&cfg.rules),
            flags,
            library,
            backend: BackendState::Off,
            queue: 0,
            queue_total: 0,
            status: String::new(),
            error: None,
            messages: Messages::default(),
            toast_showing: None,
            note: NoteState {
                height: 64.0,
                at: None,
                window_handle: None,
                app_icon: None,
            },
            order: None,
            clean_copy: None,
            skip_next_armed: false,
            glide_until: None,
            undo_history: UndoHistory::default(),
            next_age_prune: None,
            search_retry: None,
            ocr_failed: HashSet::new(),
            search_error: None,
            read_state: ReadState::NotYet,
            list: ListState::fresh(),
            query_changed: None,
            query_seq: 0,
            results: Vec::new(),
            filter_counts: None,
            weaker: Vec::new(),
            dirty: true,
            searcher: {
                let c = ctx.clone();
                Searcher::spawn(move || c.request_repaint())
            },
            code_colors: {
                let c = ctx.clone();
                CodeColors::spawn(move || c.request_repaint())
            },
            search_seq: 0,
            searching: false,
            scroll_to_selected: false,
            view_anchor: None,
            place_anchor: false,
            focus_search,
            focused: Arc::new(AtomicBool::new(true)),
            media: MediaCache {
                thumbs: HashMap::new(),
                thumb_seen: HashMap::new(),
                card_pictures: HashMap::new(),
                card_seen: HashMap::new(),
                preview: None,
                viewer: None,
                loader: {
                    let c = ctx.clone();
                    ImageLoader::new(image_files, move || c.request_repaint())
                },
                folders_of: None,
            },
            keyboard_focus: false,
            top_actions_w: 300.0,
            filter_end_w: 120.0,
            programs: programs::Programs::new(ctx.clone()),
            paste_program: (paste::NO_WINDOW, None),
            window_state: cc.storage.and_then(|s| s.get_string(WINDOW_KEY)),
            start_size_checked: false,
            detail: None,
            shapes: None,
            last_transform: None,
            qr_modal: None,
            edit_find: EditFindState::default(),
            research_pending: false,
            last_search: Instant::now(),
            hotkey: HotkeyState {
                hotkeys: None,
                ids: Arc::default(),
                paused: false,
                error: None,
                conflicts: Vec::new(),
                win_v: WinV::Off,
                explorer_restarting: false,
            },
            settings: SettingsUi {
                page: SettingsPage::Search,
                draft: None,
                typing: false,
                server_editor: None,
                server_drafts: HashMap::new(),
                pending_send: None,
                use_test: None,
                model_list: ModelList::default(),
                local_servers: LocalServers::default(),
                server_lists: ServerLists::default(),
            },
            confirm: None,
            list_view: (0.0, 0.0),
            popup: PopupState {
                buttons_top: None,
                list_view: (0.0, 0.0),
                at: None,
                height: view::POPUP_SIZE.y,
                hidden_last_frame: false,
                moving: false,
                warm: false,
                was_open: false,
                window_handle: None,
            },
            editing_clip: None,
            edit_focus: false,
            name_input: None,
            naming_opened_details: false,
            name_focus: false,
            details_scroll_key: None,
            main_list: None,
            main_edit: None,
            details_open: false,
            grid: GridState {
                cols: 1,
                places: Vec::new(),
                heights: view::CardHeights::default(),
                layout_cache: view::GridLayoutCache::default(),
            },
            results_gen: 0,
            list_layout_cache: view::ListLayoutCache::default(),
            touchpad: view::Touchpad::default(),
            update: UpdateState::Idle,
            update_rx: None,
            update_hidden: false,
            // A little after start, so launching stays quick.
            next_update_check: Instant::now() + Duration::from_secs(10),
            update_works_at: is_update_pending.then(|| Instant::now() + update::WORKING_AFTER),
            tag_input: None,
            item_menu: None,
            group_tag: None,
            menu_by_key: false,
            keys_sheet: None,
            whats_new_pending: false,
            whats_new_open: false,
            licenses_open: false,
            by_key: false,
            taught: HashSet::new(),
            copy_hint: None,
            tag_focus: false,
            background: Background::spawn(ctx.clone()),
            imports_running: 0,
            imported: Vec::new(),
            restored: Vec::new(),
            backup_job: None,
            backup_dialog: None,
            new_text: Default::default(),
            recording: None,
            scroll_to_recording: false,
            record_problem: None,
            cfg,
        };
        app.set_backend(app.cfg.search_backend());
        if app.cfg.reads_images() {
            for id in app.library.images_without_ocr() {
                app.worker.send_backfill(Job::Ocr(id));
            }
        }
        #[cfg(windows)]
        app.check_win_v();
        app.register_hotkeys(&ctx);
        // Win+V is on, but Explorer still holds it (another app or a
        // Windows update took the V out of its list): say what helps.
        if matches!(app.hotkey.win_v, WinV::Waiting { .. }) {
            app.ask_to_restart_explorer(true, false);
        }
        if app.cfg.tray {
            app.set_tray(true);
        }
        // Only a release build fixes the entry's path at start: a dev build
        // would otherwise point the installed app's entry at itself.
        if app.cfg.start_at_login && update::build().is_some() {
            if let Err(e) = crate::autostart::refresh() {
                log::warn!("{e:#}");
            }
        }
        if let Err(e) = crate::installed::refresh_version() {
            log::warn!("updating the version in Installed apps: {e:#}");
        }
        if let Some(problem) = settings_problem {
            let message = match problem.copy {
                Ok(copy) => log_error!(
                    "error-settings-unreadable",
                    error = problem.error,
                    copy = copy.display().to_string()
                ),
                Err(reason) => log_error!(
                    "error-settings-unreadable-no-copy",
                    error = problem.error,
                    reason = reason
                ),
            };
            app.set_error(message);
        }
        // The first start of a newer version says what is new (D47); settings
        // without a version come from a version before 0.6.
        let last = app.cfg.last_version.clone();
        if last != update::VERSION {
            app.whats_new_pending = had_settings && (last.is_empty() || update::newer_than(&last));
            // The checklist is for new installs (D53): a history that already
            // has items when it first could show skips it.
            if last.is_empty() && !app.library.items().is_empty() {
                app.cfg.checklist.closed = true;
            }
            app.cfg.last_version = update::VERSION.to_string();
            app.save_config();
        }
        if let Some(aside) = app.library.store().moved_aside.clone() {
            // The log gets the whole path.
            log_error!(
                "error-history-moved-aside",
                file = aside.display().to_string()
            );
            let toast = app.toast_with(String::new(), Duration::MAX);
            backup::history_moved_aside(toast, &aside);
        }
        // An update that never worked was put back: the version back in its
        // place says so, once.
        if !app.cfg.rolled_back_update.is_empty() {
            let rolled_back = std::mem::take(&mut app.cfg.rolled_back_update);
            app.save_config();
            if let Some(version) = update::rolled_back_version(&rolled_back) {
                let toast = app.toast_with(String::new(), Duration::MAX);
                update_rolled_back(toast, version);
            }
        }
        // Remove in the version after next (D33, D113).
        let moved_before = app.cfg.launcher_moved;
        let launched = app.cfg.stop_launching();
        if !moved_before {
            app.save_config();
        }
        if !launched.is_empty() {
            let toast = app.toast_with(String::new(), Duration::MAX);
            launcher_gone(toast, &launched);
        }
        #[cfg(windows)]
        photos::delete_old_copies();
        let win = app.win.clone();
        app.instance.on_show_request(move || win.show());
        Ok(app)
    }

    // ----- state changes -------------------------------------------------

    fn set_backend(&mut self, b: EmbedBackend) {
        self.library.clear_embeddings();
        self.list.query_vec = None;
        // A new choice starts fresh; the worker says if this one fails too.
        self.search_retry = None;
        self.search_error = None;
        self.backend = if b == EmbedBackend::None {
            BackendState::Off
        } else {
            BackendState::Loading
        };
        self.worker.send(Job::SetBackend(b));
        self.dirty = true;
    }

    /// Adds or removes the tray icon. Without a tray, hiding falls back to minimising.
    fn set_tray(&mut self, on: bool) {
        self.tray = None;
        if on {
            let (rgba, size) = crate::icon_rgba();
            let paused = !self.flags.enabled.load(Ordering::SeqCst);
            let c = self.win.ctx.clone();
            match Tray::new(rgba, size, paused, self.tray_tx.clone(), move || {
                c.request_repaint()
            }) {
                Ok(t) => self.tray = Some(t),
                Err(e) => self.set_error(log_error!(
                    "error-tray-unavailable",
                    error = format!("{e:#}")
                )),
            }
        }
        self.win.tray.store(self.tray.is_some(), Ordering::SeqCst);
        if self.tray.is_none() && self.win.hidden.swap(false, Ordering::SeqCst) {
            self.win.show();
        }
    }

    fn set_recording(&mut self, on: bool) {
        self.cfg.monitor_clipboard = on;
        // Open Settings applies its draft every frame, which would undo this.
        if let Some(draft) = &mut self.settings.draft {
            draft.monitor_clipboard = on;
        }
        self.flags.enabled.store(on, Ordering::SeqCst);
        self.save_config();
    }

    // ----- updates -------------------------------------------------------

    fn save_config(&mut self) {
        if let Err(e) = self.cfg.save(&self.paths.config) {
            self.set_error(log_error!("error-saving-settings", error = e.to_string()));
        }
    }

    /// Says that a copy failed: in the interface language when another
    /// program held the clipboard open, else with the error as it came.
    fn copy_failed(&mut self, error: CopyError) {
        let text = match error {
            CopyError::Busy => log_error!("error-clipboard-busy"),
            CopyError::Other(error) => log_error!("error-copying", error = error),
        };
        self.set_error(text);
    }

    /// Shows `e` in the status bar. Make it with `log_error!`, which also
    /// writes it to the log.
    fn set_error(&mut self, e: String) {
        self.error = Some((e, Instant::now()));
    }

    /// Turns off Send images for the search model in use, unless another
    /// model is in use by now.
    fn stop_sending_images(&mut self, key: &str) {
        if self.ready_key() != Some(key) {
            return;
        }
        let mut d = self.cfg.clone();
        if let Some(search) = d.search_settings_mut() {
            search.images = false;
        }
        // Open Settings applies its draft every frame, which would undo this.
        if let Some(search) = self
            .settings
            .draft
            .as_mut()
            .and_then(Config::search_settings_mut)
        {
            search.images = false;
        }
        let ctx = self.win.ctx.clone();
        self.apply_settings(d, &ctx, false);
        self.toast(t!("toast-images-turned-off"));
    }

    /// `run` for a key press: its message doesn't name the key.
    fn run_by_key(&mut self, command: Command) {
        self.by_key = true;
        self.run(command);
        self.by_key = false;
    }

    /// The keys that delete the selected item now: Delete alone is enough
    /// while the search is empty.
    fn delete_keys(&self) -> &str {
        if self.list.query.is_empty() {
            DELETE_ALONE
        } else {
            &self.cfg.keys.delete
        }
    }

    /// The key to name in the message after a mouse action, the first time
    /// in this run; `None` after a key press, once it was named, or when
    /// the action has no key.
    fn key_to_teach(&mut self, keys: &str) -> Option<String> {
        let first = !self.by_key && !keys.trim().is_empty() && self.taught.insert(keys.to_string());
        first.then(|| keys.to_string())
    }

    /// Carries out what the user asked for.
    fn run(&mut self, command: Command) {
        match command {
            Command::Select(id) => {
                self.list.selected = Some(id);
                self.list.anchor = Some(id);
                self.clear_marks();
            }
            Command::ToggleMark(id) => self.toggle_mark(id),
            Command::MarkRange(id) => self.mark_range(id),
            Command::PinGroup(ids) => self.pin_group(&ids),
            Command::DeleteGroup(ids) => self.delete_group(&ids),
            Command::CopyTogether(ids, paste) => self.copy_together(&ids, paste),
            Command::PasteInOrder(ids) => self.start_paste_order(ids),
            Command::Copy(id, paste) => {
                self.list.selected = Some(id);
                let k = &self.cfg.keys;
                let keys = match paste {
                    Paste::Yes => &k.paste,
                    Paste::Plain => &k.paste_plain,
                    Paste::No => &k.copy_only,
                };
                self.copy_hint = (!self.by_key).then(|| keys.clone());
                self.copy(id, paste);
            }
            Command::Delete(id) => self.delete(id),
            Command::Pin(id) => {
                self.toggle_pin(id);
                // Pinning has no message of its own; this one teaches the key.
                let keys = self.cfg.keys.pin.clone();
                if let Some(keys) = self.key_to_teach(&keys) {
                    if self.library.get(id).is_some_and(|it| it.pinned) {
                        let text = t!("toast-pinned-key", keys = keys);
                        self.toast_icon(icons::Icon::PinFilled, text);
                    } else {
                        let text = t!("toast-unpinned-key", keys = keys);
                        self.toast_icon(icons::Icon::Pin, text);
                    }
                }
            }
            Command::Open(id) => {
                self.list.selected = Some(id);
                self.details_open = true;
            }
            Command::AddTags(id, tags) => self.add_tags(id, &tags),
            Command::RemoveTag(id, tag) => self.remove_tag(id, &tag),
            Command::DeleteTag(tag) => self.delete_tag(&tag),
            Command::PutTagBack(ids, tag) => self.put_tag_back(&ids, &tag),
            Command::PutRuleBack(index, rule) => self.put_rule_back(index, rule),
            Command::Import(paths) => self.import(paths),
            Command::ImportBackup => self.ask_backup_file(),
            Command::ClearHistory => self.clear_history(),
            Command::UndoDelete(number) => self.undo_delete(number),
            Command::UndoNewestDelete => {
                if let Some(number) = self.undo_history.newest() {
                    self.undo_delete(number);
                }
            }
            Command::RecordAppAgain(app) => {
                let mut d = self.cfg.clone();
                d.rules.retain(|r| !r.skips_app(&app));
                let ctx = self.win.ctx.clone();
                self.apply_settings(d, &ctx, false);
            }
            Command::IgnoreApp(app, name) => self.ignore_app(&app, &name),
            Command::SaveSkipped(capture) => {
                // Said first, so a warning the copy brings (the history 90%
                // full) comes in front of it.
                self.toast_icon(icons::Icon::Check, t!("toast-saved"));
                self.record(capture);
            }
            Command::StopSendingImages(key) => self.stop_sending_images(&key),
            Command::ShowWeaker => self.show_weaker(),
            Command::HideWeaker => self.hide_weaker(),
            Command::ShowWhatsNew => {
                self.win.show_full();
                self.whats_new_open = true;
            }
            Command::StartRecordingAgain => {
                log::info!("starting the clipboard watcher again");
                self.captures = watch_clipboard(&self.win.ctx, &self.flags);
                self.recording_stopped = false;
            }
            Command::UseStudioAddress { from, studio } => self.use_studio_address(&from, &studio),
            Command::TrySearchAgain => {
                // Asked now; if it still fails, the waits start over.
                self.worker.send(Job::Probe);
                self.search_retry = Some(Retry::new(Instant::now()));
            }
            Command::TryReadingAgain => {
                self.read_state = ReadState::NotYet;
                self.worker.send(Job::SetTextReader(self.cfg.text_reader()));
                for id in std::mem::take(&mut self.ocr_failed) {
                    self.worker.send(Job::OcrAgain(id));
                }
                self.dirty = true;
            }
            Command::RestartExplorer => {
                #[cfg(windows)]
                self.restart_explorer();
            }
            Command::OpenSettings(page) => {
                self.win.show_full();
                self.open_settings(page);
            }
            Command::ReadAgain(id) => {
                self.ocr_failed.remove(&id);
                self.worker.send(Job::OcrAgain(id));
                self.dirty = true;
            }
            Command::CopyText(text) => {
                let flags = self.flags.clone();
                self.background.run(move || {
                    Done::TextCopied(write_clipboard(&flags, || clipboard::copy_text(&text)))
                });
            }
            Command::CopyTransformed(id, paste, transform) => {
                self.copy_transformed(id, paste, transform);
            }
            Command::CopyTransformedChain(id, paste, transforms) => {
                self.copy_transformed_chain(id, paste, &transforms);
            }
            Command::ImageAction(id, paste, action) => {
                self.run_image_action(id, paste, action);
            }
            Command::FileAction(id, paste, action) => {
                self.run_file_action(id, paste, action);
            }
            Command::PasteAsKeystrokes(id) => {
                self.paste_as_keystrokes(id);
            }
            Command::AppendToNewest(id) => {
                self.append_to_newest(id);
            }
            Command::RepeatLastTransform(id) => {
                self.repeat_last_transform(id);
            }
            Command::ShowQrCode(text) => {
                let trimmed = text.trim().to_string();
                if let Some(matrix) = crate::qr::encode(&trimmed) {
                    self.qr_modal = Some(QrModal {
                        text: trimmed,
                        matrix,
                    });
                }
            }
            Command::SaveCombinePreset(name, transforms) => {
                let clean = name.trim().to_string();
                if !clean.is_empty() && !transforms.is_empty() {
                    let ids: Vec<String> = transforms
                        .iter()
                        .map(|t| t.stable_id().to_string())
                        .collect();
                    if let Some(existing) = self
                        .cfg
                        .combine_presets
                        .iter_mut()
                        .find(|p| p.name.eq_ignore_ascii_case(&clean))
                    {
                        existing.transforms = ids;
                    } else {
                        self.cfg.combine_presets.push(crate::config::CombinePreset {
                            name: clean,
                            transforms: ids,
                        });
                    }
                    self.save_config();
                    self.toast_icon(icons::Icon::Check, t!("toast-preset-saved"));
                }
            }
            Command::DeleteCombinePreset(idx) => {
                if idx < self.cfg.combine_presets.len() {
                    self.cfg.combine_presets.remove(idx);
                    self.save_config();
                }
            }
            Command::Rename(id, name) => self.rename(id, &name),
            Command::EditText(id, text) => {
                self.edit_item_text(id, text);
            }
        }
    }

    fn ready_key(&self) -> Option<&str> {
        match &self.backend {
            BackendState::Ready { key, .. } => Some(key),
            _ => None,
        }
    }

    /// Whether it was saved; an error is shown when it wasn't.
    fn add_item(&mut self, item: Item) -> bool {
        let (id, kind) = (item.id, item.kind);
        // Saved before the jobs go out: the worker reads the item from the disk.
        if let Err(e) = self.library.add(item) {
            self.set_error(log_error!("error-saving-item", error = e.to_string()));
            return false;
        }
        for job in self.indexing_jobs(id, kind) {
            self.worker.send(job);
        }
        self.dirty = true;
        true
    }

    /// What the worker does for a new item: read the text in an image, and
    /// make the item's vector.
    fn indexing_jobs(&self, id: u64, kind: Kind) -> Vec<Job> {
        let mut jobs = Vec::new();
        if kind == Kind::Image && self.cfg.reads_images() {
            jobs.push(Job::Ocr(id));
        }
        if self.ready_key().is_some() {
            jobs.push(Job::Embed(id));
        }
        jobs
    }

    /// A copy from the clipboard: recorded, unless the secret filter or a
    /// rule holds it back.
    fn on_capture(&mut self, capture: Capture) {
        // What Ctrl+V was held for is not on the clipboard any more.
        self.leave_ctrl_v();
        let Capture {
            content,
            app,
            program,
            formats,
        } = capture;
        if let Captured::Skipped { reason, text } = content {
            let from = self.program_name(app.as_deref(), program.as_deref());
            let found = text.as_deref().and_then(crate::privacy::find_secret);
            let (title, from) = match (reason, &found) {
                // Its program asked for it not to be kept: only its name.
                (SkipReason::Private, _) => (
                    t!("toast-skipped-private"),
                    from.map(|p| t!("toast-skipped-by", program = bidi::isolate(&p))),
                ),
                (SkipReason::Secret, Some(secret)) => (
                    secret_title(secret.kind),
                    from.map(|p| t!("toast-skipped-from", program = bidi::isolate(&p))),
                ),
                (SkipReason::Secret, None) => (
                    secret_title(crate::privacy::SecretKind::Key),
                    from.map(|p| t!("toast-skipped-from", program = bidi::isolate(&p))),
                ),
            };
            let hint = found.map(|s| hint_text(&s.hint));
            let detail = [from, hint].into_iter().flatten().collect::<Vec<_>>();
            let kept = text.map(|t| Capture {
                content: Captured::Text(t),
                app,
                program,
                formats,
            });
            self.skipped(title, detail, kept);
            return;
        }
        let text = match &content {
            Captured::Text(t) => Some(t.as_str()),
            _ => None,
        };
        if self.rules.skips(app.as_deref(), text) {
            log::info!("copy not saved: a rule matched");
            let from = self.program_name(app.as_deref(), program.as_deref());
            let detail = from
                .map(|p| t!("toast-skipped-from", program = bidi::isolate(&p)))
                .into_iter()
                .collect();
            let kept = Capture {
                content,
                app,
                program,
                formats,
            };
            self.skipped(t!("toast-skipped-rule"), detail, Some(kept));
            return;
        }
        self.clean_next_paste(&content, formats.is_some());
        self.record(Capture {
            content,
            app,
            program,
            formats,
        });
    }

    /// Stops recording copies from `app`, shown as `name`, with a rule; the
    /// message offers Undo, and the rule stays in Settings, Privacy.
    fn ignore_app(&mut self, app: &str, name: &str) {
        let d = ignoring_app(&self.cfg, app);
        let ctx = self.win.ctx.clone();
        self.apply_settings(d, &ctx, false);
        let toast = self.toast_with(
            t!("toast-app-ignored", app = bidi::isolate(name)),
            Duration::from_secs(8),
        );
        toast.action = Some((t!("toast-undo"), Command::RecordAppAgain(app.to_string())));
    }

    /// The ways to put an item back, the main one first: paste into the
    /// program the window opened over, or only copy when there is none.
    /// The plain-text way is there for text with formatting to leave out and
    /// for a picture with text in it.
    fn ways_to_copy(&mut self, it: &Item) -> Vec<CopyWay> {
        let keys = self.cfg.keys.clone();
        let way = |text: String, keys: String, paste: Paste| CopyWay { text, keys, paste };
        let has_image_text = image_text(it).is_some();
        let window = self.win.previous.load(Ordering::SeqCst);
        if !paste::exists(window) {
            let mut ways = vec![way(t!("item-copy"), keys.copy_only, Paste::No)];
            if has_image_text {
                let text = t!("item-copy-image-text");
                ways.push(way(text, keys.paste_plain, Paste::Plain));
            } else if it.formatted {
                ways.push(way(t!("item-copy-plain"), keys.paste_plain, Paste::Plain));
            }
            return ways;
        }
        let paste = match self.paste_target_name(window) {
            Some(name) => t!("item-paste-into", app = bidi::isolate(&name)),
            None => t!("item-paste"),
        };
        let mut ways = vec![way(paste, keys.paste, Paste::Yes)];
        if has_image_text {
            let text = t!("item-paste-image-text");
            ways.push(way(text, keys.paste_plain, Paste::Plain));
        } else if it.formatted {
            ways.push(way(t!("item-paste-plain"), keys.paste_plain, Paste::Plain));
        }
        ways.push(way(t!("item-copy-only"), keys.copy_only, Paste::No));
        ways
    }

    /// The own name of the program `window` belongs to, once it is known.
    fn paste_target_name(&mut self, window: paste::Window) -> Option<String> {
        if self.paste_program.0 != window {
            self.paste_program = (window, paste::program(window));
        }
        let path = self.paste_program.1.clone()?;
        self.programs.get(&path).map(|p| p.name.clone())
    }

    /// The target program's display name and icon texture (if known) for `window`.
    pub(super) fn paste_target(
        &mut self,
        window: paste::Window,
    ) -> Option<(String, Option<TextureHandle>)> {
        if self.paste_program.0 != window {
            self.paste_program = (window, paste::program(window));
        }
        let path = self.paste_program.1.clone()?;
        if let Some(p) = self.programs.get(&path) {
            return Some((p.name.clone(), p.icon.clone()));
        }
        let file = path.file_name()?.to_string_lossy();
        Some((programs::tidy(&file), None))
    }

    /// Pasting goes nowhere once the user is in another program: until a
    /// shortcut opens this app again, pasting only copies.
    fn left_for_another_program(&self) {
        if paste::window_in_front() != paste::NO_WINDOW {
            self.win.previous.store(paste::NO_WINDOW, Ordering::SeqCst);
        }
    }

    /// Says a copy wasn't recorded. `kept` is offered back with "Save anyway".
    /// Says a copy wasn't recorded (D57): what it was, where it came from
    /// and a hint (`detail`). `kept` is offered back with "Save anyway"; a
    /// text also shows whole while Show is held. Both leave memory with the
    /// message.
    fn skipped(&mut self, title: String, detail: Vec<String>, kept: Option<Capture>) {
        // Longer when there is a button to reach.
        let how_long = Duration::from_secs(if kept.is_some() { 8 } else { 4 });
        let secret = kept.as_ref().and_then(|c| match &c.content {
            Captured::Text(t) => Some(t.clone()),
            _ => None,
        });
        let toast = self.toast_with(title, how_long);
        toast.icon = Some(icons::Icon::Lock);
        // Each part in its own direction, so in Arabic a program's name
        // and a hint after it don't run together.
        let parts: Vec<String> = detail.iter().map(|part| bidi::isolate(part)).collect();
        toast.detail = (!parts.is_empty()).then(|| parts.join(" · "));
        toast.secret = secret;
        toast.action = kept.map(|c| (t!("toast-save-anyway"), Command::SaveSkipped(c)));
        let on_screen = self.note_wanted();
        if let Some(toast) = self.messages.list.last_mut() {
            toast.on_screen = on_screen;
        }
    }

    /// The program a copy came from: its own name once it is known, else
    /// its file name.
    fn program_name(&mut self, app: Option<&str>, program: Option<&Path>) -> Option<String> {
        self.programs
            .get_for(app, program)
            .map(|p| p.name.clone())
            .or_else(|| app.map(programs::tidy))
    }

    /// Adds a copy to the history, or moves its duplicate to the top.
    fn record(&mut self, capture: Capture) {
        let Capture {
            content: c,
            app,
            program,
            formats,
        } = capture;
        let hash = c.hash();
        if self.cfg.dedupe {
            let trimmed = match &c {
                Captured::Text(text) if self.cfg.dedupe_trimmed => Some(text.trim()),
                _ => None,
            };
            let found = match self.library.touch_duplicate(hash, trimmed) {
                Ok(found) => found,
                // Only saving the time of the item found can fail.
                Err(e) => {
                    self.set_error(log_error!("error-saving-item", error = e.to_string()));
                    true
                }
            };
            if found {
                self.dirty = true;
                return;
            }
        }
        let id = self.library.new_id();
        let mut item = Item::new(id, Kind::Text, Origin::Clipboard, "".into());
        // The capture's own hash, which also covers image pixels and file lists.
        item.hash = hash;
        item.app = app;
        item.program = program;
        match c {
            Captured::Text(t) => {
                // Saved before the item, which then says it has them.
                if let Some(formats) = &formats {
                    match self.library.store().put_formats(id, formats) {
                        Ok(()) => item.formatted = true,
                        Err(e) => log::warn!("keeping the formatting failed: {e:#}"),
                    }
                }
                item.kind = text_kind(&t);
                item.text = t.into();
            }
            Captured::Files(f) => {
                item.kind = Kind::Files;
                item.text = clipboard::join_paths(&f).into();
            }
            Captured::Skipped { .. } => return,
            Captured::Image(img) => {
                item.kind = Kind::Image;
                item.width = img.width();
                item.height = img.height();
                // Writing the PNG takes a while for a big image: the item joins
                // the history once the file is saved (`Done::ImageSaved`).
                let store = self.library.store().clone();
                self.background.run(move || {
                    let saved = store.images.save(id, &img).map_err(|e| format!("{e:#}"));
                    Done::ImageSaved {
                        item: Box::new(item),
                        saved,
                    }
                });
                return;
            }
        }
        self.add_item(item);
        self.prune(false);
    }

    /// Deletes what the history limit and delete by age remove, then warns
    /// when the history is 90% full (D64).
    fn prune(&mut self, report: bool) {
        self.prune_now(report);
        self.check_history_fill();
    }

    /// Deletes what is over the history size and, when it is on, what is
    /// older than the chosen number of days. With `report`, it says so,
    /// with Undo, and the items wait for the undo history's time (D60). A new
    /// copy pushing the oldest item out of a full history is not reported.
    fn prune_now(&mut self, report: bool) {
        let days = i64::from(self.cfg.delete_after_days);
        let cutoff = crate::store::now() - days * 24 * 60 * 60;
        if !report {
            let pruned = self.library.prune(self.cfg.max_items).and_then(|mut ids| {
                if days > 0 {
                    ids.extend(self.library.prune_older_than(cutoff)?);
                }
                Ok(ids)
            });
            match pruned {
                Ok(removed) => self.drop_removed(&removed),
                Err(e) => self.set_error(log_error!("error-deleting", error = e.to_string())),
            }
            return;
        }
        let mut ids = self.library.over_limit(self.cfg.max_items);
        let over_limit = ids.len();
        if days > 0 {
            let more: Vec<u64> = self
                .library
                .older_than(cutoff)
                .into_iter()
                .filter(|id| !ids.contains(id))
                .collect();
            ids.extend(more);
        }
        if ids.is_empty() {
            return;
        }
        let removed = self.take_items(&ids);
        self.drop_stale_tag_filter();
        self.drop_stale_program_filter();
        self.drop_removed(&ids);
        let count = removed.len();
        log::info!("deleted {count} items by age or the history limit");
        let text = if count == over_limit {
            t!("toast-pruned-limit", count = count)
        } else {
            let age = t!("settings-age-days", count = days);
            t!("toast-pruned-age", count = count, age = age)
        };
        self.keep_for_undo(text, removed);
        self.dirty = true;
    }

    /// Warns once when the items the history limit counts reach 90% of it
    /// (D64), and again only after they drop below that: a higher limit,
    /// or items deleted.
    fn check_history_fill(&mut self) {
        let (used, limit) = (self.library.clearable_count(), self.cfg.max_items);
        let full = limit > 0 && used * 10 >= limit * 9;
        if full == self.cfg.history_warned {
            return;
        }
        self.cfg.history_warned = full;
        self.save_config();
        if !full {
            return;
        }
        log::info!("the history is 90% full: {used} of {limit} items");
        let text = t!(
            "toast-history-almost-full",
            used = thousands(used as u64),
            limit = t!("settings-history-items", size = thousands(limit as u64))
        );
        let toast = self.toast_with(text, Duration::from_secs(10));
        toast.icon = Some(icons::Icon::Warning);
        toast.action = Some((
            t!("toast-history-change-limit"),
            Command::OpenSettings(settings::SettingsPage::Clipboard),
        ));
    }

    /// Reads the files in the background; `finish` saves them as they come.
    fn import(&mut self, paths: Vec<PathBuf>) {
        self.imports_running += 1;
        self.background.import(paths);
    }

    /// Takes in what the background threads finished.
    fn finish(&mut self, done: Done) {
        if matches!(
            done,
            Done::Copied { .. } | Done::CopiedTogether { .. } | Done::TextCopied(_)
        ) {
            // The app put something else on the clipboard, and may press
            // Ctrl+V itself now.
            self.leave_ctrl_v();
        }
        match done {
            Done::ImageSaved {
                mut item,
                saved: Ok(path),
            } => {
                item.image = Some(path);
                self.add_item(*item);
                self.prune(false);
            }
            Done::ImageSaved { saved: Err(e), .. } => {
                self.set_error(log_error!("error-saving-image", error = e.to_string()))
            }
            Done::Copied {
                id,
                paste: how,
                result: Ok(()),
            } => {
                if let Err(e) = self.library.record_use(id) {
                    self.set_error(log_error!("error-saving-item", error = e.to_string()));
                }
                self.dirty = true;
                let target = self.win.previous.load(Ordering::SeqCst);
                let hint = self.copy_hint.take();
                if (how == Paste::No || !paste::exists(target)) && self.cfg.minimize_after_copy {
                    // No message: it would wait for the window and show,
                    // old, the next time it opens.
                    self.win.hide();
                } else if how == Paste::No || !paste::exists(target) {
                    let hint = hint
                        .filter(|keys| !keys.trim().is_empty() && self.taught.insert(keys.clone()));
                    let text = match hint {
                        Some(keys) => t!("toast-copied-key", keys = keys),
                        None => t!("toast-copied"),
                    };
                    self.toast_icon(icons::Icon::Check, text);
                } else if paste::is_out_of_reach(target) {
                    // Windows doesn't let this app press keys there: the
                    // window stays to say so, and the user pastes.
                    let toast = self.toast_with(t!("toast-copied-admin"), Duration::from_secs(8));
                    toast.icon = Some(icons::Icon::Check);
                } else {
                    self.win.hide();
                    self.tick_pasted();
                    self.background.paste_into(target);
                }
            }
            Done::PasteFailed => {
                // On the screen while notes are on; otherwise in the window
                // when it next shows (D56).
                let on_screen = self.note_wanted();
                let toast = self.toast_with(t!("toast-paste-failed"), Duration::from_secs(8));
                toast.on_screen = on_screen;
            }
            Done::PastedClean { is_blocked: false } => {}
            Done::PastedClean { is_blocked: true } => {
                let on_screen = self.note_wanted();
                let toast = self.toast_with(t!("toast-copied-admin"), Duration::from_secs(8));
                toast.on_screen = on_screen;
            }
            Done::Typed => {
                self.tick_pasted();
            }
            Done::TypeFailed => {
                let on_screen = self.note_wanted();
                let toast = self.toast_with(t!("toast-type-failed"), Duration::from_secs(8));
                toast.on_screen = on_screen;
            }
            Done::Copied { result: Err(e), .. } => self.copy_failed(e),
            Done::CopiedInOrder { id, outcome } => self.finish_in_order(id, outcome),
            Done::TextCopied(Ok(())) => {
                self.toast_icon(icons::Icon::Check, t!("toast-copied-text"));
            }
            Done::CopiedTogether {
                count,
                pictures,
                paste: how,
                result: Ok(()),
            } => {
                let target = self.win.previous.load(Ordering::SeqCst);
                if how != Paste::No && paste::exists(target) && !paste::is_out_of_reach(target) {
                    self.win.hide();
                    self.tick_pasted();
                    self.background.paste_into(target);
                } else {
                    let text = if pictures > 0 {
                        t!(
                            "toast-copied-group-pictures",
                            count = count,
                            pictures = pictures
                        )
                    } else {
                        t!("toast-copied-group", count = count)
                    };
                    let toast = self.toast_with(text, Duration::from_secs(4));
                    toast.icon = Some(icons::Icon::Check);
                }
            }
            Done::CopiedTogether { result: Err(e), .. } => self.copy_failed(e),
            Done::TextCopied(Err(e)) => self.copy_failed(e),
            #[cfg(windows)]
            Done::CopiedForPhotos(copy) => {
                // Started from the window's thread, which has COM set up, as
                // ShellExecuteExW needs.
                let shown = copy.and_then(|path| photos::show(&path).map_err(|e| e.to_string()));
                if let Err(e) = shown {
                    self.set_error(log_error!("error-opening-in-photos", error = e));
                }
            }
            Done::Imported(batch) => match self.library.add_imported(batch) {
                Ok(added) => {
                    // Files added in bulk wait behind new copies.
                    for (id, kind) in &added {
                        for job in self.indexing_jobs(*id, *kind) {
                            self.worker.send_backfill(job);
                        }
                    }
                    self.imported.extend(added.iter().map(|(id, _)| *id));
                    self.dirty = true;
                }
                Err(e) => self.set_error(log_error!("error-saving-item", error = e.to_string())),
            },
            Done::ImportFinished => {
                self.imports_running = self.imports_running.saturating_sub(1);
                if self.imports_running == 0 {
                    let ids = std::mem::take(&mut self.imported);
                    self.say_added(t!("toast-imported", count = ids.len()), ids);
                }
            }
            Done::BackupSaved(saved) => self.backup_saved(saved),
            Done::BackupStopped => self.backup_stopped(),
            Done::BackupOpened => self.backup_opened(),
            Done::Restored(items) => self.add_restored(items),
            Done::RestoreFinished(finished) => self.restore_finished(finished),
            Done::Crashed => self.set_error(log_error!("error-background-crash")),
            #[cfg(windows)]
            Done::ExplorerRestarted(result) => {
                self.hotkey.explorer_restarting = false;
                use crate::win_v::RestartRefused;
                let refused = match result {
                    // Turned on, `win_v_logic` says when Win+V works.
                    Ok(()) if self.cfg.win_v => return,
                    Ok(()) => return self.toast_for(t!("toast-win-v-given-back"), WIN_V_NEWS_FOR),
                    Err(refused) => refused,
                };
                let text = match refused {
                    RestartRefused::Elevated => log_error!("error-win-v-restart-elevated"),
                    RestartRefused::NotExplorer => log_error!("error-win-v-restart-shell"),
                    RestartRefused::Failed => log_error!("error-win-v-restart"),
                };
                self.set_error(text);
            }
        }
    }

    fn index_missing(&mut self) {
        for id in self.library.missing_embeddings() {
            self.worker.send_backfill(Job::Embed(id));
        }
    }

    fn handle_events(&mut self, ctx: &egui::Context) {
        self.settings.model_list.poll();
        self.settings.local_servers.poll();
        self.settings.server_lists.poll();
        loop {
            match self.captures.try_recv() {
                Ok(c) => self.on_capture(c),
                Err(TryRecvError::Empty) => break,
                // The watcher gave up after crashing again and again.
                Err(TryRecvError::Disconnected) => {
                    self.recording_stopped = true;
                    break;
                }
            }
        }
        while let Ok(done) = self.background.done.try_recv() {
            self.finish(done);
        }
        // Also the tags of a backup, or of the history at the first start.
        self.color_new_tags();
        while let Ok(e) = self.events.try_recv() {
            match e {
                Event::Status(s) => self.status = s,
                Event::Error(s) => self.set_error(s),
                Event::SearchFailed(s) => self.search_error = Some(s),
                Event::ReadFailed(s) => self.read_state = ReadState::Failed(s),
                Event::ReadWorks => self.read_state = ReadState::Works,
                Event::StudioElsewhere { from, studio } => self.offer_studio(from, studio),
                Event::Queue(n) => {
                    self.queue_total = run_total(self.queue_total, self.queue, n);
                    self.queue = n;
                }
                Event::BackendOff => {
                    self.backend = BackendState::Off;
                    self.status.clear();
                }
                Event::ImagesRefused { key } => {
                    // Images get vectors of their text from now on, so text
                    // read later is indexed too.
                    let current = match &mut self.backend {
                        BackendState::Ready { key: ready, images } if *ready == key => {
                            *images = false;
                            true
                        }
                        _ => false,
                    };
                    if current {
                        self.toast_with(t!("toast-images-refused"), IMAGES_REFUSED_FOR)
                            .action =
                            Some((t!("toast-images-off"), Command::StopSendingImages(key)));
                    }
                }
                Event::BackendReady {
                    key,
                    images,
                    stored,
                } => {
                    // Learn the server's default model name for the status bar.
                    if let EmbedBackend::Server(sc) = self.cfg.search_backend() {
                        if sc.model.trim().is_empty()
                            && self.settings.model_list.pending.is_none()
                            && self.settings.model_list.url
                                != ModelList::key(&sc.base_url, &sc.api_key)
                        {
                            self.settings.model_list.fetch(
                                &sc.base_url,
                                &sc.api_key,
                                sc.server_kind,
                                ctx,
                            );
                        }
                    }
                    self.library.set_embeddings(stored);
                    self.status.clear();
                    self.search_error = None;
                    self.backend = BackendState::Ready { key, images };
                    // Loaded on a retry: this already sends what is missing.
                    self.search_retry = None;
                    self.index_missing();
                    self.query_changed = Some(Instant::now() - QUERY_DEBOUNCE);
                    self.dirty = true;
                }
                Event::OcrFailed { id } => {
                    self.ocr_failed.insert(id);
                    self.dirty = true;
                }
                Event::SearchServer { answering: false } => {
                    if self.search_retry.is_none() {
                        self.search_retry = Some(Retry::new(Instant::now()));
                    }
                }
                Event::SearchServer { answering: true } => {
                    self.search_error = None;
                    // Items that failed or waited meanwhile go again.
                    if self.search_retry.take().is_some() {
                        self.index_missing();
                    }
                }
                Event::Ocr { id, text } => {
                    self.ocr_failed.remove(&id);
                    let reembed = matches!(self.backend, BackendState::Ready { images: false, .. })
                        && !text.is_empty();
                    self.library.set_ocr(id, &text);
                    if self.detail.as_ref().map(|d| d.id) == Some(id) {
                        self.detail = None;
                    }
                    if reembed {
                        self.worker.send(Job::Embed(id));
                    }
                    self.dirty = true;
                }
                Event::Embedded { id, key, embedding } => {
                    if self.ready_key() == Some(key.as_str()) {
                        if let Some(e) = embedding {
                            self.library.set_embedding(id, e);
                            self.research_pending |= !self.list.query.trim().is_empty();
                        }
                    }
                }
                Event::QueryVector {
                    seq,
                    key,
                    embedding,
                } => {
                    if seq == self.query_seq && self.ready_key() == Some(key.as_str()) {
                        let text = search::parse_query(&self.list.query).text;
                        self.list.query_vec = Some((text, Arc::new(embedding)));
                        self.dirty = true;
                    }
                }
            }
        }
        let loaded: Vec<_> = self.media.loader.finished().collect();
        let max_side = ctx.input(|i| i.max_texture_side);
        for l in loaded {
            if l.skipped {
                self.media.loader.forget(l.id, l.size);
                continue;
            }
            // Mipmaps keep thumbnails smooth when shrunk into a list row, and
            // a picture full screen when shrunk to fit the screen.
            let opts = if l.size == Size::Preview {
                egui::TextureOptions::LINEAR
            } else {
                egui::TextureOptions {
                    mipmap_mode: Some(egui::TextureFilter::Linear),
                    ..egui::TextureOptions::LINEAR
                }
            };
            let name = match l.size {
                Size::Thumb => "thumb",
                Size::Card => "card",
                Size::Preview => "preview",
                Size::Full => "full",
            };
            // A picture bigger than the graphics card takes can't be a
            // texture: full screen, its preview stands in.
            let image = l
                .image
                .filter(|image| image.width().max(image.height()) <= max_side);
            let tex = image.map(|ci| ctx.load_texture(format!("{name}{}", l.id), ci, opts));
            match l.size {
                Size::Thumb => {
                    self.media.thumbs.insert(l.id, tex);
                }
                Size::Card => {
                    self.media.card_pictures.insert(l.id, tex);
                }
                Size::Preview => {
                    // A preview for an item the user already moved past is dropped.
                    if self.list.selected == Some(l.id) {
                        self.media.preview = Some((l.id, tex));
                    }
                    self.media.loader.forget(l.id, Size::Preview);
                }
                Size::Full => {
                    if let Some(viewer) = &mut self.media.viewer {
                        viewer.picture_came(l.id, tex);
                    }
                    self.media.loader.forget(l.id, Size::Full);
                }
            }
        }
    }

    /// The checklist's step for the first paste is done.
    fn tick_pasted(&mut self) {
        if !self.cfg.checklist.pasted {
            self.cfg.checklist.pasted = true;
            self.save_config();
        }
    }

    /// Puts the item on the clipboard in the background; `finish` reports it
    /// and pastes it.
    fn copy(&mut self, id: u64, paste: Paste) {
        if let Some(write) = self.write_item(id, paste) {
            self.background.run(move || {
                let result = write();
                Done::Copied { id, paste, result }
            });
        }
    }

    /// The work that puts an item on the clipboard, for the background
    /// thread; `None` when the item is gone.
    fn write_item(
        &self,
        id: u64,
        paste: Paste,
    ) -> Option<impl FnOnce() -> Result<(), CopyError> + Send + 'static> {
        let mut item = as_put_back(self.library.get(id)?.clone(), paste);
        // Cleaned as the user asked; its formatted versions would bring the
        // old text back, so then it goes as plain text.
        let cleaned = copied_text(&self.cfg, &item);
        let plain = cleaned.is_some();
        if let Some(text) = cleaned {
            item.text = text.into();
        }
        let flags = self.flags.clone();
        let store = self.library.store().clone();
        Some(move || {
            let formats = if item.formatted && paste != Paste::Plain && !plain {
                store.formats(id).unwrap_or_else(|e| {
                    log::warn!("reading the formatting failed: {e:#}");
                    None
                })
            } else {
                None
            };
            write_clipboard(&flags, || {
                clipboard::copy_item(&item, &store.images, formats.as_ref())
            })
        })
    }

    /// Persists inline edits made to a text or link item.
    fn edit_item_text(&mut self, id: u64, text: String) {
        match self.library.update_text(id, text) {
            Ok(true) => {
                self.detail = None;
                self.code_colors.forget(&[id]);
                self.grid.heights.forget_item(id);
                if self.ready_key().is_some() {
                    self.worker.send(Job::Embed(id));
                }
                self.editing_clip = None;
                self.results_gen = self.results_gen.wrapping_add(1);
                self.dirty = true;
                self.toast_icon(icons::Icon::Check, t!("toast-clip-saved"));
            }
            Ok(false) => {
                self.editing_clip = None;
            }
            Err(e) => self.set_error(log_error!("error-saving-item", error = e.to_string())),
        }
    }

    /// Keeps the name being typed, as clicking away from its field does.
    fn keep_typed_name(&mut self) {
        if let Some((id, name)) = self.name_input.take() {
            self.rename(id, &name);
        }
    }

    fn rename(&mut self, id: u64, name: &str) {
        match self.library.set_name(id, name) {
            Ok(true) => {
                // Its card is taller or shorter by the name's line.
                self.grid.heights.forget_item(id);
                self.results_gen = self.results_gen.wrapping_add(1);
                self.dirty = true;
            }
            Ok(false) => {}
            Err(e) => self.set_error(log_error!("error-saving-item", error = e.to_string())),
        }
    }

    fn toggle_pin(&mut self, id: u64) {
        if let Err(e) = self.library.toggle_pin(id) {
            self.set_error(log_error!("error-saving-item", error = e.to_string()));
        }
        self.results_gen = self.results_gen.wrapping_add(1);
        self.dirty = true;
    }

    /// Gives each tag without a color one, and keeps it in the settings.
    fn color_new_tags(&mut self) {
        let tags = self.library.all_tags();
        let has_color = |tag: &str| self.cfg.tag_colors.contains_key(&tag.to_lowercase());
        if tags.iter().all(|(tag, _)| has_color(tag)) {
            return;
        }
        let oldest_first = self.library.tags_oldest_first();
        self.cfg.tag_colors = with_tag_colors(&self.cfg.tag_colors, &oldest_first);
        set_tag_colors(self.cfg.tag_colors.clone());
        self.save_config();
    }

    fn add_tags(&mut self, id: u64, input: &str) {
        if let Err(e) = self.library.add_tags(id, input) {
            self.set_error(log_error!("error-saving-item", error = e.to_string()));
        }
        self.color_new_tags();
        self.dirty = true;
    }

    fn remove_tag(&mut self, id: u64, tag: &str) {
        if let Err(e) = self.library.remove_tag(id, tag) {
            self.set_error(log_error!("error-saving-item", error = e.to_string()));
        }
        self.dirty = true;
        self.drop_stale_tag_filter();
    }

    /// Removes a tag from every item that has it; Undo puts it back on them.
    fn delete_tag(&mut self, tag: &str) {
        let removed = self.library.delete_tag(tag);
        self.dirty = true;
        self.drop_stale_tag_filter();
        match removed {
            Ok(ids) => {
                let text = t!("toast-tag-removed", tag = tag, count = ids.len());
                let toast = self.toast_with(text, DELETED_MESSAGE_FOR);
                toast.icon = Some(icons::Icon::Tag);
                toast.icon_color = Some(view::tag_color(tag));
                let undo = Command::PutTagBack(ids, tag.to_string());
                toast.action = Some((t!("toast-undo"), undo));
            }
            Err(e) => self.set_error(log_error!("error-saving-item", error = e.to_string())),
        }
    }

    /// Says that `ids` were just added (files, or a backup's items), with
    /// an Undo that deletes them again, as a delete of its own that can be
    /// undone in turn. Only the ids wait in the message.
    fn say_added(&mut self, text: String, ids: Vec<u64>) {
        let toast = self.toast_with(text, DELETED_MESSAGE_FOR);
        toast.icon = Some(icons::Icon::Check);
        if !ids.is_empty() {
            toast.action = Some((t!("toast-undo"), Command::DeleteGroup(ids)));
        }
    }

    /// Puts `tag` back on the items of `ids` that are still in the history:
    /// Undo after removing it from every item.
    fn put_tag_back(&mut self, ids: &[u64], tag: &str) {
        for &id in ids {
            if let Err(e) = self.library.add_tags(id, tag) {
                self.set_error(log_error!("error-saving-item", error = e.to_string()));
                break;
            }
        }
        self.dirty = true;
    }

    /// Takes the item out of the list at once; the database follows when the
    /// delete can no longer be undone (see `finish_expired_deletes`).
    fn delete(&mut self, id: u64) {
        let Some(removed) = self.library.take(id) else {
            return;
        };
        self.glide();
        self.media.forget_small(id);
        self.drop_stale_tag_filter();
        self.drop_stale_program_filter();
        // Keep the selection on a neighbour: the row that takes its place.
        let row = self.results.iter().position(|h| h.id == id);
        self.drop_removed(&[id]);
        if let Some(i) = row {
            self.list.selected = self
                .results
                .get(i.min(self.results.len().saturating_sub(1)))
                .map(|h| h.id);
        }
        let keys = self.delete_keys().to_string();
        let text = match self.key_to_teach(&keys) {
            // The key's name is the word for the action too: say it is a key.
            Some(keys) if keys == DELETE_ALONE => t!("toast-deleted-key-alone"),
            Some(keys) => t!("toast-deleted-key", keys = keys),
            None => t!("toast-deleted"),
        };
        self.keep_for_undo(text, vec![removed]);
    }

    /// Keeps the items of a delete in the undo history, and says `text` in
    /// a message with Undo; the message of one item names it.
    fn keep_for_undo(&mut self, text: String, removed: Vec<Removed>) {
        let title = match &removed[..] {
            [only] => title_without_secret(&only.item),
            _ => None,
        };
        let number = self.undo_history.add(removed);
        let toast = self.toast_with(text, DELETED_MESSAGE_FOR);
        toast.icon = Some(icons::Icon::Delete);
        toast.detail = title;
        toast.action = Some((t!("toast-undo"), Command::UndoDelete(number)));
        self.name_undo_keys();
    }

    /// Names Ctrl+Z only on the Undo of the delete it would undo: the
    /// newest that can still be undone.
    fn name_undo_keys(&mut self) {
        let newest = self.undo_history.newest();
        for toast in &mut self.messages.list {
            if let Some(number) = toast.undoes() {
                toast.keys = (Some(number) == newest).then(|| UNDO_KEYS.to_string());
            }
        }
    }

    /// Makes the deletes whose time to undo is over final, and takes their
    /// messages away.
    fn finish_expired_deletes(&mut self) {
        let (numbers, removed) = self.undo_history.take_expired();
        if numbers.is_empty() {
            return;
        }
        self.messages
            .list
            .retain(|t| t.undoes().is_none_or(|number| !numbers.contains(&number)));
        self.forget(removed);
    }

    /// Makes every delete final, as the app quits.
    pub(super) fn finish_deletes(&mut self) {
        let removed = self.undo_history.take_all();
        self.forget(removed);
    }

    /// Deletes taken items from the disk: database rows, vectors and image
    /// files.
    fn forget(&mut self, removed: Vec<Removed>) {
        if let Err(e) = self.library.forget_many(removed) {
            self.set_error(log_error!("error-deleting", error = e.to_string()));
        }
    }

    /// Brings back the items of the delete `number`, while it can still be
    /// undone.
    fn undo_delete(&mut self, number: u64) {
        self.messages.list.retain(|t| t.undoes() != Some(number));
        let Some(ids) = self.undo_history.undo(number, &mut self.library) else {
            return;
        };
        self.glide();
        // The first in the list was taken last, so it went back first.
        self.list.selected = ids.first().copied();
        self.name_undo_keys();
        self.dirty = true;
    }

    /// Rows and cards glide to their new places for a moment.
    fn glide(&mut self) {
        self.glide_until = Some(Instant::now() + GLIDE_FOR);
    }

    fn preview(&mut self, it: &Item) -> Preview {
        match &self.media.preview {
            Some((id, Some(t))) if *id == it.id => return Preview::Ready(t.clone()),
            Some((id, None)) if *id == it.id => return Preview::Missing,
            _ => {}
        }
        match &it.image {
            Some(p) => {
                self.media.loader.request(it.id, p, Size::Preview);
                Preview::Loading
            }
            None => Preview::Missing,
        }
    }

    fn detail_text(&mut self, it: &Item) -> &DetailText {
        if self.detail.as_ref().map(|d| d.id) != Some(it.id) {
            let shown: String = it.text.chars().take(100_000).collect();
            self.detail = Some(DetailText {
                id: it.id,
                monospace: looks_like_code(&shown),
                chars: it.text.chars().count(),
                words: it.text.split_whitespace().count(),
                shown,
            });
        }
        self.detail.as_ref().unwrap()
    }

    /// Deletes clipboard items; pinned, tagged and imported items stay. One
    /// Undo brings them all back while the undo history keeps them (D55).
    fn clear_history(&mut self) {
        let ids = self.library.clearable();
        if ids.is_empty() {
            return;
        }
        let removed = self.take_items(&ids);
        self.drop_stale_tag_filter();
        self.drop_stale_program_filter();
        self.drop_removed(&ids);
        self.clear_marks();
        self.list.selected = self.results.first().map(|h| h.id);
        let count = removed.len();
        self.keep_for_undo(t!("toast-cleared", count = count), removed);
        self.dirty = true;
    }
}

/// The size of an indexing run when the worker reports `left` items to go
/// (it reported `before` last time). Work added meanwhile adds to the
/// run, so its progress bar never goes back; an empty queue ends it.
fn run_total(total: usize, before: usize, left: usize) -> usize {
    if left == 0 {
        0
    } else {
        total + left.saturating_sub(before)
    }
}

/// A whole number with commas between its thousands: "5,000".
fn thousands(n: u64) -> String {
    n.to_string()
        .as_bytes()
        .rchunks(3)
        .rev()
        .map(|c| std::str::from_utf8(c).expect("digits"))
        .collect::<Vec<_>>()
        .join(",")
}

/// The title of an item as rows show it, for a message about it; none when
/// it shows, or comes from, a text the secret rules would hold back,
/// whether they are on or not: a message can come up in front of others.
fn title_without_secret(it: &Item) -> Option<String> {
    let title = view::row_title(it);
    // A name shows nothing of the content.
    let source = match &it.name {
        Some(_) => None,
        None if it.kind == Kind::Image => it.ocr.as_deref(),
        None => Some(it.text.as_ref()),
    };
    let shows_secret = [Some(title.as_str()), source]
        .into_iter()
        .flatten()
        .any(crate::privacy::looks_like_secret);
    (!shows_secret && !title.trim().is_empty()).then_some(title)
}

/// "Not saved: an API key" and the like.
fn secret_title(kind: crate::privacy::SecretKind) -> String {
    use crate::privacy::SecretKind;
    match kind {
        SecretKind::Password => t!("toast-skipped-password"),
        SecretKind::ApiKey => t!("toast-skipped-api-key"),
        SecretKind::SignIn => t!("toast-skipped-sign-in"),
        SecretKind::PrivateKey => t!("toast-skipped-private-key"),
        SecretKind::Link => t!("toast-skipped-link"),
        SecretKind::Key => t!("toast-skipped-key"),
    }
}

/// A hint that tells one secret from another without showing it.
fn hint_text(hint: &crate::privacy::Hint) -> String {
    use crate::privacy::Hint;
    match hint {
        Hint::Ends(start, end) => format!("{start}…{end}"),
        Hint::Host(host) => host.clone(),
        Hint::Length(n) => t!("toast-hint-characters", count = *n),
    }
}

/// Starts the clipboard watcher; its copies arrive on the receiver, which
/// closes if the watcher stops.
fn watch_clipboard(ctx: &egui::Context, flags: &Arc<Flags>) -> Receiver<Capture> {
    let (tx, captures) = channel();
    let ctx = ctx.clone();
    clipboard::spawn_watcher(flags.clone(), tx, move || ctx.request_repaint());
    captures
}

/// Writes to the clipboard from the background thread. The watcher skips
/// the change this makes instead of recording it as a new copy.
fn write_clipboard(
    flags: &Flags,
    write: impl FnOnce() -> anyhow::Result<()>,
) -> Result<(), CopyError> {
    flags.ignore_next.store(true, Ordering::SeqCst);
    let result = write();
    if result.is_err() {
        flags.ignore_next.store(false, Ordering::SeqCst);
    }
    result.map_err(CopyError::from)
}

/// The message for the llama.cpp servers in use that the app started
/// itself before (D113): the commands that start them now, to copy. It
/// stays until closed. Remove in the version after next (D33).
fn launcher_gone(toast: &mut Toast, launched: &[(crate::config::Server, crate::llama::Role)]) {
    let commands: Vec<String> = launched
        .iter()
        .map(|(server, role)| settings::llama_command(server, *role, None))
        .collect();
    let commands = commands.join("\n");
    toast.text = t!("toast-launcher-gone");
    toast.detail = Some(commands.clone());
    toast.icon = Some(icons::Icon::Info);
    toast.how_long = Duration::MAX;
    toast.action = Some((t!("toast-copy-command"), Command::CopyText(commands)));
}

mod background;
mod backup;
pub(crate) mod bidi;
mod clean_paste;
mod hotkeys;
mod icons;
mod paste_order;
#[cfg(windows)]
mod photos;
mod programs;
mod results;
mod selection;
mod server_lists;
mod settings;
mod shortcut;
mod text_shapes;
mod toasts;
mod undo;
mod updating;
mod view;
mod window;

use background::{Background, CopyError, Done};
use backup::{BackupDialog, BackupJob, BackupStage};
use clean_paste::CleanCopy;
use hotkeys::*;
use paste_order::PasteOrder;
#[cfg(test)]
pub(crate) fn test_register_icons(ctx: &egui::Context) {
    icons::register(ctx);
}
use results::*;
use server_lists::*;
use settings::{PendingSend, ServerEditor, SettingsPage};
use text_shapes::{
    apply_chain, ClipTransform, FileAction, ImageAction, ItemActions, MenuAction, QuickPill,
    TextShape,
};
use toasts::*;
use undo::UndoHistory;
use updating::*;
use view::{
    add_fonts, apply_theme, looks_like_code, set_accent, set_tag_colors, style, with_tag_colors,
};
#[cfg(test)]
pub(crate) use view::{add_fonts as test_add_fonts, style as test_style};
use window::*;
pub(crate) use window::{SMALLEST_WINDOW, WINDOW_SIZE};

#[cfg(test)]
mod tests {
    use super::*;

    /// The message after a delete names the item, but never with a text the
    /// secret rules hold back; the name the user gave such an item shows.
    #[test]
    fn a_deleted_secret_is_not_named() {
        let item = |text: &str| Item::new(1, Kind::Text, Origin::Clipboard, text.into());
        let lunch = title_without_secret(&item("Lunch at noon\nRoom 4B"));
        assert_eq!(lunch.as_deref(), Some("Lunch at noon"));
        for text in [
            "password: hunter2secret",
            "Keys\npassword: hunter2secret\ntoken ghp_0123456789abcdefghijABCDEFGHIJ456789",
        ] {
            let mut secret = item(text);
            assert_eq!(title_without_secret(&secret), None, "{text}");
            secret.name = Some("Work login".into());
            let named = title_without_secret(&secret);
            assert_eq!(named.as_deref(), Some("Work login"));
        }
    }

    #[test]
    fn an_indexing_run_grows_with_new_work_and_ends_when_empty() {
        let (mut total, mut left) = (0, 0);
        let mut seen = Vec::new();
        for next in [500, 400, 450, 10, 0, 3] {
            total = run_total(total, left, next);
            left = next;
            seen.push((total - left, total));
        }
        // (done, total) after each report: new work never takes "done" back.
        assert_eq!(
            seen,
            [(0, 500), (100, 500), (100, 550), (540, 550), (0, 0), (0, 3)]
        );
    }

    /// As plain text, a picture goes as the text read in it. Without text
    /// it stays a picture, and so does every other way to put it back.
    #[test]
    fn a_picture_goes_as_its_text_when_plain() {
        let picture = |read: Option<&str>| {
            let mut item = Item::new(1, Kind::Image, Origin::Clipboard, "".into());
            item.ocr = read.map(Into::into);
            item
        };
        let with_text = picture(Some("Orders per month"));
        let sent = as_put_back(with_text.clone(), Paste::Plain);
        assert_eq!((sent.kind, &*sent.text), (Kind::Text, "Orders per month"));
        for paste in [Paste::Yes, Paste::No] {
            let sent = as_put_back(with_text.clone(), paste);
            assert_eq!(sent.kind, Kind::Image);
        }
        for read in [None, Some(" \n")] {
            let sent = as_put_back(picture(read), Paste::Plain);
            assert_eq!(sent.kind, Kind::Image, "nothing was read: {read:?}");
        }
        let text = Item::new(2, Kind::Text, Origin::Clipboard, "Hello".into());
        assert_eq!(&*as_put_back(text, Paste::Plain).text, "Hello");
    }

    #[test]
    fn copied_text_is_cleaned_as_the_settings_say() {
        let item = |kind: Kind, text: &str| Item::new(1, kind, Origin::Clipboard, text.into());
        let text = item(Kind::Text, "  **Note:** see [docs](https://x.com)\n\n");
        let link = item(Kind::Link, " https://example.com/a_b \n");
        let mut cfg = Config::default();
        assert_eq!(copied_text(&cfg, &text), None, "both are off at first");
        cfg.trim_copied_text = true;
        let trimmed = copied_text(&cfg, &text);
        assert_eq!(
            trimmed.as_deref(),
            Some("**Note:** see [docs](https://x.com)")
        );
        assert_eq!(
            copied_text(&cfg, &link).as_deref(),
            Some("https://example.com/a_b")
        );
        cfg.remove_copied_markdown = true;
        assert_eq!(copied_text(&cfg, &text).as_deref(), Some("Note: see docs"));
        // A link keeps its marks; text that would be empty goes as it is.
        assert_eq!(
            copied_text(&cfg, &link).as_deref(),
            Some("https://example.com/a_b")
        );
        assert_eq!(copied_text(&cfg, &item(Kind::Text, "   ")), None);
        cfg.trim_copied_text = false;
        let marks_only = copied_text(&cfg, &text);
        assert_eq!(marks_only.as_deref(), Some("  Note: see docs\n\n"));
    }

    #[test]
    fn big_numbers_get_commas() {
        assert_eq!(thousands(7), "7");
        assert_eq!(thousands(32768), "32,768");
        assert_eq!(thousands(1_048_576), "1,048,576");
    }
}
