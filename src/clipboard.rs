//! Clipboard monitoring thread and helpers for writing back to the clipboard.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::store::{fnv1a, Formats, ImageFiles, Item, Kind};

/// Formatting bigger than this (HTML and RTF together) isn't kept: the
/// copy pastes as plain text instead.
const MAX_FORMATS_BYTES: usize = 2 * 1024 * 1024;

/// A copy, with the program it came from.
pub struct Capture {
    pub content: Captured,
    /// The program's file name, as in `chrome.exe`, when Windows says.
    pub app: Option<String>,
    /// The program's whole path, for its own name and icon.
    pub program: Option<PathBuf>,
    /// The HTML and RTF versions of a text copy, if it had any.
    pub formats: Option<Formats>,
}

pub enum Captured {
    Text(String),
    Image(image::RgbaImage),
    Files(Vec<PathBuf>),
    /// A copy that was deliberately not recorded, and why.
    /// `text` is kept only when the user may still choose to save it (the
    /// secret filter can be wrong); a copy marked private by its app is not.
    Skipped {
        reason: SkipReason,
        text: Option<String>,
    },
}

/// Why a copy was not recorded.
#[derive(Clone, Copy, Debug)]
pub enum SkipReason {
    /// The app it came from marked it as private (password managers do).
    Private,
    /// It looks like a password or an API key.
    Secret,
}

impl Captured {
    pub fn hash(&self) -> u64 {
        match self {
            Captured::Text(t) => fnv1a(t.as_bytes()),
            Captured::Image(i) => {
                fnv1a(i.as_raw()) ^ ((i.width() as u64) << 32 | i.height() as u64)
            }
            Captured::Files(f) => fnv1a(join_paths(f).as_bytes()),
            Captured::Skipped { .. } => 0,
        }
    }
}

pub fn join_paths(f: &[PathBuf]) -> String {
    f.iter()
        .map(|p| p.to_string_lossy())
        .collect::<Vec<_>>()
        .join("\n")
}

#[derive(Default)]
pub struct Flags {
    /// Monitoring on/off.
    pub enabled: AtomicBool,
    /// Skip exactly one upcoming change (the "ignore next copy" hotkey).
    pub ignore_next: AtomicBool,
    /// The "ignore next copy" hotkey was pressed: the window says so.
    pub skip_asked: AtomicBool,
    /// Don't record text that looks like a password, API key or token.
    pub skip_secrets: AtomicBool,
    /// The clipboard's change number after the app's own latest write.
    own_change: Mutex<Option<u32>>,
}

impl Flags {
    /// Writes to the clipboard. The watcher skips the change this makes
    /// instead of recording it as a new copy.
    pub fn write_own(&self, write: impl FnOnce() -> anyhow::Result<()>) -> anyhow::Result<()> {
        // Held until the change is known, so the watcher waits for it.
        let mut own_change = self.own_change();
        write()?;
        end_change();
        *own_change = sequence_number();
        // Without change numbers (Linux, macOS) the next change counts as
        // the app's own.
        if own_change.is_none() {
            self.ignore_next.store(true, Ordering::SeqCst);
        }
        Ok(())
    }

    fn own_change(&self) -> MutexGuard<'_, Option<u32>> {
        self.own_change.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// How long to keep retrying a clipboard that another program holds open.
/// Browsers and Office can take well over arboard's built-in ~25 ms.
const BUSY_RETRY_FOR: Duration = Duration::from_secs(2);

/// How long to try again when the clipboard was taken from the app in the
/// middle of its work. Windows lets a program open it while another has it
/// open if neither names a window of its own, and arboard names none. After
/// that the program that copied is taken to offer something it can't give.
const TAKEN_RETRY_FOR: Duration = Duration::from_millis(300);

/// The app's threads use the clipboard one at a time. Windows lets two of
/// them have it open at once, and one that empties it frees the memory the
/// other still reads, which ends the app.
static TURN: Mutex<()> = Mutex::new(());

fn take_turn() -> MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Another program held the clipboard open for as long as the app tried
/// (`BUSY_RETRY_FOR`), so nothing was copied. An error of its own, so the
/// window can say it in the interface language.
#[derive(Debug)]
pub struct Busy;

impl std::fmt::Display for Busy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the clipboard is busy (another program is holding it open)")
    }
}

impl std::error::Error for Busy {}

/// A copy that crashes the watcher is skipped and the watcher goes on; this
/// many crashes within `CRASH_WINDOW` stop it, so a clipboard that keeps
/// crashing it is not read again and again. The window then offers to start
/// it again.
const CRASHES_BEFORE_STOP: usize = 3;
const CRASH_WINDOW: Duration = Duration::from_secs(60);

/// When the watcher crashed lately.
#[derive(Default)]
struct Crashes(Vec<Instant>);

impl Crashes {
    /// Notes a crash at `now`; true once too many came too close together.
    fn too_many(&mut self, now: Instant) -> bool {
        self.0.retain(|&at| now.duration_since(at) < CRASH_WINDOW);
        self.0.push(now);
        self.0.len() >= CRASHES_BEFORE_STOP
    }
}

/// What the watcher remembers between clipboard changes.
struct Seen {
    seq: Option<u32>,
    hash: Option<u64>,
}

/// Processes one clipboard change event. Returns `false` when the receiver is
/// gone or too many crashes happened close together.
fn process_change(
    cb: &mut arboard::Clipboard,
    flags: &Flags,
    seen: &mut Seen,
    crashes: &mut Crashes,
    tx: &Sender<Capture>,
    wake: &impl Fn(),
) -> bool {
    let (seq, is_own) = {
        // Waits for a write of the app's own to end.
        let own_change = flags.own_change();
        let seq = sequence_number();
        (seq, seq.is_some() && seq == *own_change)
    };
    if is_own {
        seen.seq = seq;
        return true;
    }
    if seq.is_some() && seq == seen.seq {
        return true;
    }
    let ignoring = flags.ignore_next.load(Ordering::SeqCst);
    let step = catch_unwind(AssertUnwindSafe(|| next_copy(cb, flags, seq, seen)));
    // The skipped copy ends the window's sign that one would be.
    if ignoring && !flags.ignore_next.load(Ordering::SeqCst) {
        wake();
    }
    match step {
        Ok(Some(capture)) => {
            if tx.send(capture).is_err() {
                return false;
            }
            wake();
        }
        Ok(None) => {}
        Err(_) => {
            // The panic itself is in the log. This copy is skipped.
            seen.seq = seq;
            if crashes.too_many(Instant::now()) {
                log::error!(
                    "clipboard watcher stopped: it crashed {CRASHES_BEFORE_STOP} times within {CRASH_WINDOW:?}"
                );
                wake();
                return false;
            }
        }
    }
    true
}

fn poll_loop(
    cb: &mut arboard::Clipboard,
    flags: &Flags,
    seen: &mut Seen,
    crashes: &mut Crashes,
    tx: &Sender<Capture>,
    wake: &impl Fn(),
) {
    loop {
        std::thread::sleep(Duration::from_millis(250));
        if !process_change(cb, flags, seen, crashes, tx, wake) {
            return;
        }
    }
}

/// How long after a change the clipboard is read. The program that copied
/// may open it again at once (an OLE copy does, to keep its data there),
/// and fails if the app is reading it then.
#[cfg(windows)]
const SETTLE_FOR: Duration = Duration::from_millis(100);

#[cfg(windows)]
fn listen_windows(
    cb: &mut arboard::Clipboard,
    flags: &Flags,
    seen: &mut Seen,
    crashes: &mut Crashes,
    tx: &Sender<Capture>,
    wake: &impl Fn(),
) -> Result<(), &'static str> {
    use windows_sys::Win32::Foundation::{
        GetLastError, ERROR_CLASS_ALREADY_EXISTS, HWND, LPARAM, LRESULT, WPARAM,
    };
    use windows_sys::Win32::System::DataExchange::{
        AddClipboardFormatListener, RemoveClipboardFormatListener,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        RegisterClassW, TranslateMessage, HWND_MESSAGE, MSG, WM_CLIPBOARDUPDATE, WNDCLASSW,
    };

    thread_local! {
        static CHANGED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if msg == WM_CLIPBOARDUPDATE {
            CHANGED.with(|c| c.set(true));
            return 0;
        }
        // SAFETY: forwards unhandled window messages to the system default proc.
        unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
    }

    struct ListenerGuard {
        hwnd: HWND,
        registered: bool,
    }

    impl Drop for ListenerGuard {
        fn drop(&mut self) {
            // SAFETY: `self.hwnd` was created by this thread in `listen_windows`.
            unsafe {
                if self.registered {
                    RemoveClipboardFormatListener(self.hwnd);
                }
                DestroyWindow(self.hwnd);
            }
        }
    }

    let class_name: Vec<u16> = "ClipboardManagerListener\0".encode_utf16().collect();
    // SAFETY: zeroed WNDCLASSW with valid static wnd_proc and null-terminated class name.
    let wc = unsafe {
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(wnd_proc);
        wc.lpszClassName = class_name.as_ptr();
        wc.hInstance = std::ptr::null_mut();
        wc
    };
    // SAFETY: registering the local class name; ERROR_CLASS_ALREADY_EXISTS is expected on restart.
    let atom = unsafe { RegisterClassW(&wc) };
    if atom == 0 && unsafe { GetLastError() } != ERROR_CLASS_ALREADY_EXISTS {
        return Err("RegisterClassW failed");
    }
    // SAFETY: creates a message-only window owned by this thread.
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            std::ptr::null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
        )
    };
    if hwnd.is_null() {
        return Err("CreateWindowExW failed");
    }
    let mut guard = ListenerGuard {
        hwnd,
        registered: false,
    };
    // SAFETY: `hwnd` is a valid window owned by this thread.
    if unsafe { AddClipboardFormatListener(hwnd) } == 0 {
        return Err("AddClipboardFormatListener failed");
    }
    guard.registered = true;
    CHANGED.with(|c| c.set(false));

    // Catch any change that happened between initial snapshot and registering the listener.
    if !process_change(cb, flags, seen, crashes, tx, wake) {
        return Ok(());
    }

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    // SAFETY: blocking message loop for our message-only window until error or exit.
    while unsafe { GetMessageW(&mut msg, hwnd, 0, 0) } > 0 {
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if msg.message == WM_CLIPBOARDUPDATE || CHANGED.with(|c| c.replace(false)) {
            std::thread::sleep(SETTLE_FOR);
            if !process_change(cb, flags, seen, crashes, tx, wake) {
                break;
            }
        }
    }
    Ok(())
}

/// Watches the clipboard and sends each new copy. The thread ends when the
/// receiver is gone, or after repeated crashes; the receiver then sees the
/// channel closed.
pub fn spawn_watcher(flags: Arc<Flags>, tx: Sender<Capture>, wake: impl Fn() + Send + 'static) {
    std::thread::Builder::new()
        .name("clipboard".into())
        .spawn(move || {
            let mut cb = loop {
                match arboard::Clipboard::new() {
                    Ok(c) => break c,
                    Err(e) => {
                        log::warn!("clipboard unavailable: {e}");
                        std::thread::sleep(Duration::from_secs(2));
                    }
                }
            };
            let mut seen = Seen {
                seq: sequence_number(),
                // Whatever is on the clipboard at start-up is not a new copy.
                hash: read_with_retry(&mut cb).ok().flatten().map(|c| c.hash()),
            };
            let mut crashes = Crashes::default();
            #[cfg(windows)]
            if let Err(reason) =
                listen_windows(&mut cb, &flags, &mut seen, &mut crashes, &tx, &wake)
            {
                log::warn!("falling back to clipboard polling: {reason}");
                poll_loop(&mut cb, &flags, &mut seen, &mut crashes, &tx, &wake);
            }
            #[cfg(not(windows))]
            poll_loop(&mut cb, &flags, &mut seen, &mut crashes, &tx, &wake);
        })
        .expect("spawn clipboard watcher");
}

/// Reads the clipboard after it changed to `seq` and judges the copy:
/// `None` when there is nothing to send (nothing recordable, the same copy
/// again, an ignored copy, recording off).
fn next_copy(
    cb: &mut arboard::Clipboard,
    flags: &Flags,
    seq: Option<u32>,
    seen: &mut Seen,
) -> Option<Capture> {
    let c = match read_with_retry(cb) {
        Ok(Some(c)) => c,
        // Empty, or a format we don't record (e.g. only HTML or a custom format).
        Ok(None) => {
            seen.seq = seq;
            return None;
        }
        Err(e) => {
            log::warn!("clipboard stayed busy for {BUSY_RETRY_FOR:?}, skipping this copy: {e}");
            seen.seq = seq;
            return None;
        }
    };
    // Only mark the change as handled once it was actually read.
    seen.seq = seq;
    let h = c.hash();
    // Without a change counter (Linux, macOS) the content hash is the only
    // way to tell a new copy from the same one. With it (Windows) every copy
    // counts, so copying the same text again still moves it to the top, and a
    // copy that was skipped earlier is judged again with current settings.
    if seq.is_none() && Some(h) == seen.hash {
        return None;
    }
    seen.hash = Some(h);
    if flags.ignore_next.swap(false, Ordering::SeqCst) {
        log::debug!("skipped one copy");
        return None;
    }
    if !flags.enabled.load(Ordering::SeqCst) {
        return None;
    }
    let c = if is_sensitive() {
        Captured::Skipped {
            reason: SkipReason::Private,
            text: None,
        }
    } else {
        match c {
            Captured::Text(t)
                if flags.skip_secrets.load(Ordering::SeqCst)
                    && crate::privacy::looks_like_secret(&t) =>
            {
                Captured::Skipped {
                    reason: SkipReason::Secret,
                    text: Some(t),
                }
            }
            other => other,
        }
    };
    if let Captured::Skipped { reason, .. } = &c {
        log::info!("copy not saved: {reason:?}");
    }
    let formats = match &c {
        // Only kept when the clipboard didn't change meanwhile.
        Captured::Text(_) => read_formats().filter(|_| sequence_number() == seq),
        _ => None,
    };
    let program = source_program();
    let app = program
        .as_deref()
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().into_owned());
    Some(Capture {
        content: c,
        app,
        program,
        formats,
    })
}

/// The text on the clipboard now, read as the watcher reads it; none when it
/// holds something else.
pub fn current_text() -> Option<String> {
    let mut clipboard = arboard::Clipboard::new().ok()?;
    match read_with_retry(&mut clipboard) {
        Ok(Some(Captured::Text(text))) => Some(text),
        _ => None,
    }
}

/// Reads the clipboard, backing off while another program holds it open.
/// `Ok(None)` means there is nothing we record; `Err` means it stayed busy.
fn read_with_retry(cb: &mut arboard::Clipboard) -> Result<Option<Captured>, arboard::Error> {
    let start = std::time::Instant::now();
    let mut delay = Duration::from_millis(20);
    loop {
        let may_be_taken = start.elapsed() < TAKEN_RETRY_FOR;
        match read(cb, may_be_taken) {
            Err(arboard::Error::ClipboardOccupied) if start.elapsed() < BUSY_RETRY_FOR => {
                std::thread::sleep(delay);
                delay = (delay * 2).min(Duration::from_millis(250));
            }
            r => return r,
        }
    }
}

/// Reads the clipboard once. With `may_be_taken`, a format that is there but
/// gives nothing counts as busy: another program took the clipboard.
fn read(
    cb: &mut arboard::Clipboard,
    may_be_taken: bool,
) -> Result<Option<Captured>, arboard::Error> {
    let _turn = take_turn();
    // A busy clipboard must be told apart from "this format isn't there".
    fn check<T>(
        r: Result<T, arboard::Error>,
        was_taken: impl FnOnce() -> bool,
    ) -> Result<Option<T>, arboard::Error> {
        match r {
            Ok(v) => Ok(Some(v)),
            Err(arboard::Error::ClipboardOccupied) => Err(arboard::Error::ClipboardOccupied),
            Err(_) if was_taken() => Err(arboard::Error::ClipboardOccupied),
            Err(_) => Ok(None),
        }
    }
    let was_taken = |format| move || may_be_taken && is_offered(format);
    if let Some(files) = check(cb.get().file_list(), was_taken(Format::Files))? {
        if !files.is_empty() {
            return Ok(Some(Captured::Files(files)));
        }
    }
    if let Some(t) = check(cb.get_text(), was_taken(Format::Text))? {
        if !t.trim().is_empty() {
            return Ok(Some(Captured::Text(t)));
        }
    }
    if let Some(img) = check(cb.get_image(), was_taken(Format::Image))? {
        let (w, h) = (img.width as u32, img.height as u32);
        if let Some(buf) = image::RgbaImage::from_raw(w, h, img.bytes.into_owned()) {
            return Ok(Some(Captured::Image(buf)));
        }
    }
    Ok(None)
}

/// What the app records from the clipboard.
#[derive(Clone, Copy)]
enum Format {
    Files,
    Text,
    Image,
}

/// Whether the clipboard holds this now. Asking needs no opening, so it
/// works while another program has the clipboard.
#[cfg(windows)]
fn is_offered(format: Format) -> bool {
    use clipboard_win::{formats, raw};
    match format {
        Format::Files => raw::is_format_avail(formats::CF_HDROP),
        Format::Text => raw::is_format_avail(formats::CF_UNICODETEXT),
        Format::Image => raw::is_format_avail(formats::CF_DIBV5) || is_named_offered("PNG"),
    }
}

#[cfg(not(windows))]
fn is_offered(_format: Format) -> bool {
    false
}

/// Whether the clipboard holds a format that programs know by its name.
#[cfg(windows)]
fn is_named_offered(name: &str) -> bool {
    use clipboard_win::raw;
    raw::register_format(name).is_some_and(|format| raw::is_format_avail(format.get()))
}

/// Ends the app's own change for certain, which gives it its last number.
/// When another program took the clipboard before the app closed it, only
/// the next one to close it ends the change.
#[cfg(windows)]
fn end_change() {
    use clipboard_win::raw;
    let _turn = take_turn();
    let start = Instant::now();
    while start.elapsed() < TAKEN_RETRY_FOR {
        if raw::open().is_ok() && raw::close().is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[cfg(not(windows))]
fn end_change() {}

/// Cheap change counter on Windows, so we only read the clipboard when it changed.
#[cfg(windows)]
fn sequence_number() -> Option<u32> {
    clipboard_win::raw::seq_num().map(|n| n.get())
}

#[cfg(not(windows))]
fn sequence_number() -> Option<u32> {
    None
}

/// Password managers mark secrets with these formats; never record them.
#[cfg(windows)]
fn is_sensitive() -> bool {
    [
        "ExcludeClipboardContentFromMonitorProcessing",
        "Clipboard Viewer Ignore",
    ]
    .into_iter()
    .any(is_named_offered)
}

#[cfg(not(windows))]
fn is_sensitive() -> bool {
    false
}

/// The program that put the content on the clipboard: the clipboard's
/// owner, or the window in front when there is none. Apps such as Claude
/// show their window through Edge's WebView2 helper, which then owns the
/// clipboard, so for it the program in front is the one copied from.
#[cfg(windows)]
fn source_program() -> Option<PathBuf> {
    use windows_sys::Win32::System::DataExchange::GetClipboardOwner;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    // SAFETY: plain Win32 calls that take no pointers.
    let (owner, front) = unsafe { (GetClipboardOwner(), GetForegroundWindow()) };
    let window = if owner.is_null() { front } else { owner };
    let program = window_program(window)?;
    let helper = program
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("msedgewebview2.exe"));
    if helper {
        return window_program(front).or(Some(program));
    }
    Some(program)
}

/// The whole path of the program a window belongs to.
#[cfg(windows)]
pub(crate) fn window_program(window: windows_sys::Win32::Foundation::HWND) -> Option<PathBuf> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    if window.is_null() {
        return None;
    }
    // SAFETY: plain Win32 calls; the process handle is closed before returning,
    // and `name` holds `size` UTF-16 units, as QueryFullProcessImageNameW is told.
    unsafe {
        let mut process_id = 0;
        GetWindowThreadProcessId(window, &mut process_id);
        if process_id == 0 {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id);
        if process.is_null() {
            return None;
        }
        let mut name = [0u16; 1024];
        let mut size = name.len() as u32;
        let found = QueryFullProcessImageNameW(process, 0, name.as_mut_ptr(), &mut size);
        CloseHandle(process);
        if found == 0 {
            return None;
        }
        Some(PathBuf::from(String::from_utf16_lossy(
            &name[..size as usize],
        )))
    }
}

#[cfg(not(windows))]
fn source_program() -> Option<PathBuf> {
    None
}

/// The clipboard's names for the formatted versions of text.
#[cfg(windows)]
const FORMAT_NAMES: [&str; 2] = ["HTML Format", "Rich Text Format"];

/// The HTML and RTF on the clipboard, as raw bytes, if there are any and
/// they fit in `MAX_FORMATS_BYTES` together.
#[cfg(windows)]
fn read_formats() -> Option<Formats> {
    let start = Instant::now();
    loop {
        let found = read_formats_once()?;
        let was_taken = FORMAT_NAMES
            .iter()
            .zip(&found)
            .any(|(name, data)| data.is_none() && is_named_offered(name));
        if was_taken && start.elapsed() < TAKEN_RETRY_FOR {
            std::thread::sleep(Duration::from_millis(20));
            continue;
        }
        let [html, rtf] = found;
        return (html.is_some() || rtf.is_some()).then_some(Formats { html, rtf });
    }
}

/// The formats in the order of `FORMAT_NAMES`; none when they are too big.
#[cfg(windows)]
fn read_formats_once() -> Option<[Option<Vec<u8>>; 2]> {
    use clipboard_win::raw;
    let _turn = take_turn();
    let _open = clipboard_win::Clipboard::new_attempts(10).ok()?;
    let mut found = [None, None];
    let mut total = 0;
    for (name, slot) in FORMAT_NAMES.iter().zip(&mut found) {
        let Some(format) = raw::register_format(name) else {
            continue;
        };
        let Some(size) = raw::size(format.get()) else {
            continue;
        };
        total += size.get();
        if total > MAX_FORMATS_BYTES {
            return None;
        }
        let mut data = Vec::new();
        if raw::get_vec(format.get(), &mut data).is_ok() {
            *slot = Some(data);
        }
    }
    Some(found)
}

#[cfg(not(windows))]
fn read_formats() -> Option<Formats> {
    None
}

/// Puts text and its formatted versions on the clipboard together, so the
/// app pasted into picks the richest one it understands.
#[cfg(windows)]
fn copy_formatted(text: &str, formats: &Formats) -> anyhow::Result<()> {
    let _turn = take_turn();
    let start = Instant::now();
    loop {
        let waited = start.elapsed();
        match clipboard_win::Clipboard::new_attempts(10) {
            Ok(_open) => match put_formatted(text, formats) {
                Ok(()) => return Ok(()),
                Err(e) if waited >= TAKEN_RETRY_FOR => {
                    anyhow::bail!("writing to the clipboard: {e}")
                }
                Err(_) => {}
            },
            Err(_) if waited >= BUSY_RETRY_FOR => return Err(Busy.into()),
            Err(_) => {}
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Fills the clipboard, which the app has open.
#[cfg(windows)]
fn put_formatted(text: &str, formats: &Formats) -> clipboard_win::SysResult<()> {
    use clipboard_win::{options::NoClear, raw};
    raw::empty()?;
    raw::set_string_with(text, NoClear)?;
    for (name, data) in FORMAT_NAMES.iter().zip([&formats.html, &formats.rtf]) {
        if let (Some(format), Some(data)) = (raw::register_format(name), data) {
            raw::set_without_clear(format.get(), data)?;
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn copy_formatted(text: &str, _formats: &Formats) -> anyhow::Result<()> {
    copy_text(text)
}

/// One long-lived handle for writing. On Linux the copied data is served by
/// this handle, so dropping it right after a copy would make the data vanish.
static WRITER: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);

/// Writes to the clipboard, retrying while another program holds it open.
fn write(f: impl Fn(&mut arboard::Clipboard) -> Result<(), arboard::Error>) -> anyhow::Result<()> {
    let _turn = take_turn();
    let mut guard = WRITER.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Some(arboard::Clipboard::new()?);
    }
    let cb = guard.as_mut().unwrap();
    let start = std::time::Instant::now();
    let mut delay = Duration::from_millis(20);
    loop {
        match f(cb) {
            Ok(()) => return Ok(()),
            Err(arboard::Error::ClipboardOccupied) if start.elapsed() < BUSY_RETRY_FOR => {
                std::thread::sleep(delay);
                delay = (delay * 2).min(Duration::from_millis(250));
            }
            Err(arboard::Error::ClipboardOccupied) => {
                return Err(Busy.into());
            }
            Err(_) if start.elapsed() < TAKEN_RETRY_FOR => std::thread::sleep(delay),
            Err(e) => return Err(e.into()),
        }
    }
}

/// Puts an item from the history back on the clipboard. Slow for a big image
/// (it is read from its file), and it waits while another program holds
/// the clipboard open, so the window calls it from a background thread.
/// `formats` are the text's formatted versions, if it goes back with them.
pub fn copy_item(
    item: &Item,
    images: &ImageFiles,
    formats: Option<&Formats>,
) -> anyhow::Result<()> {
    match item.kind {
        Kind::Text | Kind::Link => match formats {
            Some(formats) => copy_formatted(&item.text, formats),
            None => copy_text(&item.text),
        },
        Kind::Files => copy_files(&item.text.lines().map(PathBuf::from).collect::<Vec<_>>()),
        Kind::Image => {
            let path = item
                .image
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("missing image"))?;
            copy_image(&images.open(item.id, path)?.into_rgba8())
        }
    }
}

pub fn copy_text(text: &str) -> anyhow::Result<()> {
    write(|cb| cb.set_text(text))
}

pub fn copy_image(img: &image::RgbaImage) -> anyhow::Result<()> {
    write(|cb| {
        cb.set_image(arboard::ImageData {
            width: img.width() as usize,
            height: img.height() as usize,
            bytes: std::borrow::Cow::Borrowed(img.as_raw()),
        })
    })
}

pub fn copy_files(files: &[PathBuf]) -> anyhow::Result<()> {
    write(|cb| cb.set().file_list(files))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_watcher_stops_only_after_crashes_close_together() {
        let start = Instant::now();
        let mut crashes = Crashes::default();
        // Crashes a minute or more apart never add up.
        for minute in 0..5 {
            assert!(!crashes.too_many(start + CRASH_WINDOW * minute));
        }
        let later = start + CRASH_WINDOW * 10;
        assert!(!crashes.too_many(later));
        assert!(!crashes.too_many(later + Duration::from_secs(1)));
        assert!(crashes.too_many(later + Duration::from_secs(2)));
    }

    /// Gives the test process a clipboard of its own, so the user's is never
    /// touched. It holds for the whole process.
    #[cfg(windows)]
    fn use_own_clipboard() {
        use std::ffi::c_void;
        #[link(name = "user32")]
        extern "system" {
            fn CreateWindowStationW(
                name: *const u16,
                flags: u32,
                access: u32,
                security: *const c_void,
            ) -> *mut c_void;
            fn SetProcessWindowStation(station: *mut c_void) -> i32;
        }
        const ALL_ACCESS: u32 = 0x37F;
        // SAFETY: Windows makes up the name when there is none, and checks
        // the handle. The station stays open until the process ends.
        let is_own = unsafe {
            let station = CreateWindowStationW(std::ptr::null(), 0, ALL_ACCESS, std::ptr::null());
            !station.is_null() && SetProcessWindowStation(station) != 0
        };
        assert!(is_own, "no clipboard of its own");
    }

    /// The other program of the test below, in a process of its own.
    #[cfg(windows)]
    #[test]
    #[ignore = "a part of every_copy_arrives_while_another_program_reads"]
    fn another_program_reads() {
        use_own_clipboard();
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            for _ in 0..50 {
                drop(clipboard_win::Clipboard::new());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Another program that opens the clipboard without a window takes it
    /// from the app in the middle of a read or a write, and the app itself
    /// reads it on two threads.
    #[cfg(windows)]
    #[test]
    #[ignore = "needs its own process: it leaves the user's clipboard for its own"]
    fn every_copy_arrives_while_another_program_reads() {
        use_own_clipboard();
        let flags = Arc::new(Flags::default());
        flags.enabled.store(true, Ordering::SeqCst);
        let (tx, copies) = std::sync::mpsc::channel();
        spawn_watcher(flags.clone(), tx, || {});
        let mut other_program = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact"])
            .arg("clipboard::tests::another_program_reads")
            .spawn()
            .unwrap();
        std::thread::spawn(|| loop {
            current_text();
            std::thread::sleep(Duration::from_millis(1));
        });
        std::thread::sleep(Duration::from_millis(300));
        for number in 0..20 {
            let text = format!("copy {number}");
            copy_text(&text).unwrap();
            let copy = copies.recv_timeout(Duration::from_secs(3));
            let found = copy.map(|copy| match copy.content {
                Captured::Text(found) => found,
                _ => "no text".into(),
            });
            assert_eq!(found, Ok(text));
            // The app's own write is no copy, whether it is read before the
            // next one or not.
            flags.write_own(|| copy_text("the app's own")).unwrap();
            if number % 2 == 0 {
                std::thread::sleep(SETTLE_FOR * 2);
            }
        }
        flags.ignore_next.store(true, Ordering::SeqCst);
        flags.write_own(|| copy_text("the app's own")).unwrap();
        std::thread::sleep(SETTLE_FOR * 3);
        other_program.kill().unwrap();
        other_program.wait().unwrap();
        assert!(copies.try_recv().is_err(), "an own write was recorded");
        assert!(
            flags.ignore_next.load(Ordering::SeqCst),
            "the user's skip is for their own next copy"
        );
    }
}
