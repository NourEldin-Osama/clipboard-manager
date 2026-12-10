//! Win+V for the quick popup (D109). Explorer registers Win+V for Windows'
//! clipboard history when it starts, and skips the keys listed in the
//! per-user value `DisabledHotkeys`. So the app adds `V` there; once Explorer
//! restarts (or at the next sign-in) Win+V is free, and the app registers it
//! like its other shortcuts. Turning the setting off takes the `V` out again.
//!
//! Learned from the apps that did this before (WinShun, Pane, Clippi,
//! clipnest) and from their bugs:
//! - Each character of the value is a virtual-key code: only an upper-case
//!   `V` is the V key (`v` is F7), and only 22 characters count (a longer
//!   value turns off nothing), so a full value is left alone.
//! - A marker says whether the app added the `V` or found it there. It is
//!   written before the `V`, so even after a crash the clean-up knows, and a
//!   `V` someone else put there is never taken out.
//! - Every start checks the value again: a Windows update or another app
//!   may have taken the `V` out, and a marker left from a setting that is
//!   off gives the `V` back.
//! - Explorer restarts only when the user agrees, through Restart Manager
//!   and only the shell's own process (never `taskkill /IM explorer.exe`),
//!   from a helper process with the user's own environment, so the new
//!   Explorer doesn't inherit the app's variables. explorer.exe is started
//!   by hand only when no shell comes back.
//! - Asked to close, Explorer may close its taskbar and desktop and keep
//!   running (Restart Manager's error 351), which leaves the screen black.
//!   So whenever no new shell comes, that one process is ended before
//!   explorer.exe starts: a new one would only hand over to it.
//! - The uninstaller gives Win+V back to Windows through the same helper.

use std::ffi::OsString;
use std::fmt;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use windows_registry::{Key, Type, CURRENT_USER};

/// Explorer's settings, where it reads `DisabledHotkeys` when it starts.
const EXPLORER_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const DISABLED: &str = "DisabledHotkeys";
/// The app's own key, also read by the uninstaller.
const MARKER_KEY: &str = r"Software\Clipboard Manager";
/// `added` while the app put the `V` in `DisabledHotkeys`, `kept` while the
/// `V` was there before; missing while the setting is off.
const MARKER: &str = "Win+V";
const ADDED: &str = "added";
const KEPT: &str = "kept";
/// Only this many characters of `DisabledHotkeys` count; a longer value
/// turns off nothing.
const MOST_KEYS: usize = 22;

/// Runs the helper that restarts Explorer, then exits (see `run_helper`).
pub const RESTART_EXPLORER_ARG: &str = "--restart-explorer";
/// Takes out the `V` the app added, for the uninstaller (see `run_helper`).
pub const GIVE_BACK_ARG: &str = "--give-win-v-back";
/// The give-back helper's exit code when Explorer needs a restart to take
/// Win+V back.
pub const RESTART_NEEDED: i32 = 10;

/// `DisabledHotkeys` has no room for the `V`.
#[derive(Debug)]
pub struct Full;

impl fmt::Display for Full {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "DisabledHotkeys already lists {MOST_KEYS} keys")
    }
}

impl std::error::Error for Full {}

/// Why the restart helper didn't restart Explorer, by its exit code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestartRefused {
    /// The app runs as administrator; the shell it started would too.
    Elevated,
    /// Something other than Explorer is the Windows shell.
    NotExplorer,
    /// Anything else; the details are in the log.
    Failed,
}

impl RestartRefused {
    fn code(self) -> i32 {
        match self {
            Self::Failed => 1,
            Self::Elevated => 2,
            Self::NotExplorer => 3,
        }
    }

    fn from_code(code: i32) -> Self {
        match code {
            2 => Self::Elevated,
            3 => Self::NotExplorer,
            _ => Self::Failed,
        }
    }
}

/// The value with the V key added, `None` when it is there already, or
/// `Full` when it would count for nothing.
fn add_v(value: &str) -> Result<Option<String>, Full> {
    let count = value.chars().count();
    if count > MOST_KEYS {
        return Err(Full);
    }
    if value.contains('V') {
        return Ok(None);
    }
    if count == MOST_KEYS {
        return Err(Full);
    }
    Ok(Some(format!("{value}V")))
}

/// The value with one V key taken out; `None` when it has none.
fn remove_v(value: &str) -> Option<String> {
    let at = value.find('V')?;
    let mut rest = value.to_string();
    rest.remove(at);
    Some(rest)
}

/// Where the values live: the real places in the current user's part of
/// the registry, or a test's own key.
struct Places<'a> {
    root: &'a Key,
    explorer: &'a str,
    marker: &'a str,
}

const REAL: Places<'static> = Places {
    root: CURRENT_USER,
    explorer: EXPLORER_KEY,
    marker: MARKER_KEY,
};

/// ERROR_FILE_NOT_FOUND as an HRESULT: a value or key that isn't there.
const NOT_FOUND: u32 = 0x8007_0002;

impl Places<'_> {
    /// `DisabledHotkeys` and whether it expands variables; empty when
    /// missing. Another type is refused rather than overwritten.
    fn disabled(&self) -> Result<(String, bool)> {
        let key = match self.root.open(self.explorer) {
            Ok(key) => key,
            Err(e) if e.code().0 as u32 == NOT_FOUND => return Ok((String::new(), false)),
            Err(e) => return Err(e).context("opening Explorer's settings"),
        };
        let expands = match key.get_type(DISABLED) {
            Ok(Type::String) => false,
            Ok(Type::ExpandString) => true,
            Ok(other) => bail!("DisabledHotkeys is a {other:?}, not a string"),
            Err(e) if e.code().0 as u32 == NOT_FOUND => return Ok((String::new(), false)),
            Err(e) => return Err(e).context("reading DisabledHotkeys"),
        };
        let value = key
            .get_string(DISABLED)
            .context("reading DisabledHotkeys")?;
        Ok((value, expands))
    }

    /// Writes `DisabledHotkeys` with the same type; an empty one goes.
    fn set_disabled(&self, value: &str, expands: bool) -> Result<()> {
        let key = self
            .root
            .create(self.explorer)
            .context("opening Explorer's settings")?;
        let written = if value.is_empty() {
            match key.remove_value(DISABLED) {
                Err(e) if e.code().0 as u32 == NOT_FOUND => Ok(()),
                other => other,
            }
        } else if expands {
            key.set_expand_string(DISABLED, value)
        } else {
            key.set_string(DISABLED, value)
        };
        written.context("writing DisabledHotkeys")
    }

    fn marker(&self) -> Option<String> {
        let key = self.root.open(self.marker).ok()?;
        key.get_string(MARKER).ok()
    }

    fn set_marker(&self, value: &str) -> Result<()> {
        let key = self
            .root
            .create(self.marker)
            .context("opening the app's key")?;
        key.set_string(MARKER, value)
            .context("writing the Win+V marker")
    }

    fn remove_marker(&self) -> Result<()> {
        let key = match self.root.options().read().write().open(self.marker) {
            Ok(key) => key,
            Err(e) if e.code().0 as u32 == NOT_FOUND => return Ok(()),
            Err(e) => return Err(e).context("opening the app's key"),
        };
        match key.remove_value(MARKER) {
            Err(e) if e.code().0 as u32 != NOT_FOUND => {
                return Err(e).context("removing the Win+V marker");
            }
            _ => {}
        }
        // The app's key holds only the marker: once empty, it goes too.
        let is_empty = key.values().is_ok_and(|mut v| v.next().is_none())
            && key.keys().is_ok_and(|mut k| k.next().is_none());
        drop(key);
        if is_empty {
            let _ = self.root.remove_tree(self.marker);
        }
        Ok(())
    }

    /// Puts the V key in `DisabledHotkeys`, noting first whether the app
    /// added it or found it there.
    fn claim(&self) -> Result<()> {
        let (value, expands) = self.disabled()?;
        match add_v(&value)? {
            // Someone else's V stays theirs; the app's own stays the app's.
            None => {
                if self.marker().is_none() {
                    self.set_marker(KEPT)?;
                }
            }
            Some(with_v) => {
                self.set_marker(ADDED)?;
                if let Err(e) = self.set_disabled(&with_v, expands) {
                    let _ = self.remove_marker();
                    return Err(e);
                }
            }
        }
        Ok(())
    }

    /// Takes out the V the app added and forgets the marker. True when a
    /// V went, so Explorer needs a restart to take Win+V back.
    fn give_back(&self) -> Result<bool> {
        let mut removed = false;
        if self.marker().as_deref() == Some(ADDED) {
            let (value, expands) = self.disabled()?;
            if let Some(without) = remove_v(&value) {
                self.set_disabled(&without, expands)?;
                removed = true;
            }
        }
        self.remove_marker()?;
        Ok(removed)
    }
}

/// Puts the V key in Explorer's `DisabledHotkeys`, unless it is there.
/// Fails with `Full` when the value has no room for it.
pub fn claim() -> Result<()> {
    REAL.claim()
}

/// Takes out the V key the app put in `DisabledHotkeys`. True when Explorer
/// needs a restart to take Win+V back.
pub fn give_back() -> Result<bool> {
    REAL.give_back()
}

/// Whether a marker says the app holds the V key (or found it there).
pub fn has_marker() -> bool {
    REAL.marker().is_some()
}

/// Runs a helper when the app was started for one: restarting Explorer, or
/// giving Win+V back for the uninstaller. Returns the exit code then, and
/// `None` for a normal start.
pub fn run_helper(mut args: impl Iterator<Item = String>) -> Option<i32> {
    match args.nth(1)?.as_str() {
        RESTART_EXPLORER_ARG => Some(match restart_explorer() {
            Ok(()) => 0,
            Err(refused) => refused.code(),
        }),
        GIVE_BACK_ARG => Some(match give_back() {
            Ok(true) => RESTART_NEEDED,
            Ok(false) => 0,
            Err(e) => {
                eprintln!("giving Win+V back failed: {e:#}");
                1
            }
        }),
        _ => None,
    }
}

/// Restarts Explorer in the helper process and waits for it, from a thread
/// other than the window's.
pub fn restart_in_helper() -> Result<(), RestartRefused> {
    let exe = std::env::current_exe().map_err(|e| {
        log::error!("restarting Explorer: finding the app's exe failed: {e}");
        RestartRefused::Failed
    })?;
    let out = std::process::Command::new(exe)
        .arg(RESTART_EXPLORER_ARG)
        .output()
        .map_err(|e| {
            log::error!("restarting Explorer: starting the helper failed: {e}");
            RestartRefused::Failed
        })?;
    let told = String::from_utf8_lossy(&out.stderr);
    match out.status.code() {
        Some(0) => Ok(()),
        code => {
            log::error!("restarting Explorer failed ({code:?}): {}", told.trim());
            Err(RestartRefused::from_code(code.unwrap_or(1)))
        }
    }
}

/// The helper: restarts the Windows shell when it is Explorer and the app
/// isn't running as administrator. Errors go to stderr for the app's log.
fn restart_explorer() -> Result<(), RestartRefused> {
    let fail = |what: &str| {
        eprintln!("{what}");
        RestartRefused::Failed
    };
    if shell::is_elevated() {
        eprintln!("the app runs as administrator");
        return Err(RestartRefused::Elevated);
    }
    let old = shell::process().ok_or_else(|| fail("no shell window"))?;
    if !old.is_explorer() {
        eprintln!("the shell is not explorer.exe: {:?}", old.image);
        return Err(RestartRefused::NotExplorer);
    }
    // The new Explorer starts with the user's own variables, not the ones
    // this process got from the app (a test's data folder, say).
    if let Err(e) = shell::use_own_environment() {
        eprintln!("the user's own environment: {e:#} (keeping this one)");
    }
    // Restart Manager starts the shell again when it closed it and Explorer
    // was registered for that.
    let closed = match shell::restart(&old) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("{e:#}");
            false
        }
    };
    if closed && wait_for_new_shell(old.pid, Duration::from_secs(10)) {
        return Ok(());
    }
    // No new shell. The old Explorer may have closed its taskbar and
    // desktop and kept running: it is ended, or a new one would only hand
    // over to it.
    if !shell::end(&old) {
        eprintln!("the old Explorer kept running");
    }
    // A second start in case the first handed over to an Explorer that was
    // still closing.
    for _ in 0..2 {
        if let Err(e) = start_explorer() {
            eprintln!("starting explorer.exe: {e}");
        }
        if wait_for_new_shell(old.pid, Duration::from_secs(15)) {
            return Ok(());
        }
    }
    Err(fail("no new shell came"))
}

/// Starts explorer.exe, which becomes the shell when none is running. It
/// leaves any job the app runs in (a terminal's, say) when the job allows
/// that, so the shell doesn't end with it.
fn start_explorer() -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::System::Threading::CREATE_BREAKAWAY_FROM_JOB;
    let windows =
        std::env::var_os("WINDIR").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    let explorer = windows.join("explorer.exe");
    let outside_job = std::process::Command::new(&explorer)
        .creation_flags(CREATE_BREAKAWAY_FROM_JOB)
        .spawn();
    match outside_job {
        Ok(_) => Ok(()),
        // The job doesn't allow leaving it.
        Err(_) => std::process::Command::new(&explorer).spawn().map(|_| ()),
    }
}

/// Waits up to `limit` for a shell window of a process other than `old`.
fn wait_for_new_shell(old: u32, limit: Duration) -> bool {
    let until = Instant::now() + limit;
    while Instant::now() < until {
        if shell::process().is_some_and(|p| p.pid != old) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    false
}

/// The Windows calls behind the helper.
mod shell {
    use super::*;
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, WAIT_OBJECT_0};
    use windows_sys::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows_sys::Win32::System::Environment::{
        CreateEnvironmentBlock, DestroyEnvironmentBlock,
    };
    use windows_sys::Win32::System::RestartManager::{
        RmEndSession, RmRegisterResources, RmRestart, RmShutdown, RmStartSession,
        CCH_RM_SESSION_KEY, RM_UNIQUE_PROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetProcessTimes, OpenProcess, OpenProcessToken,
        QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};

    /// Closes a handle when dropped.
    struct Owned(HANDLE);

    impl Drop for Owned {
        fn drop(&mut self) {
            // SAFETY: the handle came from a successful open and is closed once.
            unsafe { CloseHandle(self.0) };
        }
    }

    /// The process behind the shell window: its id, when it started, and
    /// its exe.
    pub(super) struct Shell {
        pub(super) pid: u32,
        started: FILETIME,
        pub(super) image: PathBuf,
    }

    impl Shell {
        pub(super) fn is_explorer(&self) -> bool {
            self.image
                .file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("explorer.exe"))
        }
    }

    /// The process behind the shell window.
    pub(super) fn process() -> Option<Shell> {
        // SAFETY: plain calls; the out pointer points at a live local.
        unsafe {
            let window = GetShellWindow();
            if window.is_null() {
                return None;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(window, &mut pid);
            describe(pid)
        }
    }

    /// When a process started, which tells it apart from a later one that
    /// got the same id.
    fn started(handle: HANDLE) -> Option<FILETIME> {
        let zero = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let (mut started, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
        // SAFETY: the out pointers point at live locals.
        let ok =
            unsafe { GetProcessTimes(handle, &mut started, &mut exited, &mut kernel, &mut user) };
        (ok != 0).then_some(started)
    }

    /// The process `pid`: when it started, and its exe.
    pub(super) fn describe(pid: u32) -> Option<Shell> {
        if pid == 0 {
            return None;
        }
        // SAFETY: plain calls; the handle is closed by `Owned`, and the
        // buffer's size is passed with it.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return None;
            }
            let handle = Owned(handle);
            let started = started(handle.0)?;
            let mut name = [0u16; 1024];
            let mut len = name.len() as u32;
            if QueryFullProcessImageNameW(handle.0, PROCESS_NAME_WIN32, name.as_mut_ptr(), &mut len)
                == 0
            {
                return None;
            }
            let image = PathBuf::from(OsString::from_wide(&name[..len as usize]));
            Some(Shell {
                pid,
                started,
                image,
            })
        }
    }

    pub(super) fn is_elevated() -> bool {
        // SAFETY: the token handle is closed by `Owned`; the out pointers
        // point at live locals with their sizes passed.
        unsafe {
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return false;
            }
            let token = Owned(token);
            let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
            let mut len = 0u32;
            let ok = GetTokenInformation(
                token.0,
                TokenElevation,
                (&mut elevation as *mut TOKEN_ELEVATION).cast::<c_void>(),
                size_of::<TOKEN_ELEVATION>() as u32,
                &mut len,
            );
            ok != 0 && elevation.TokenIsElevated != 0
        }
    }

    /// Replaces this process's variables with the user's own, as a new
    /// sign-in has them. Only for the helper, before any thread starts.
    pub(super) fn use_own_environment() -> Result<()> {
        let fresh = own_environment()?;
        for (name, _) in std::env::vars_os() {
            // Hidden per-drive entries ("=C:") stay; std refuses such names.
            if !name.to_string_lossy().starts_with('=') {
                std::env::remove_var(&name);
            }
        }
        for (name, value) in fresh {
            std::env::set_var(name, value);
        }
        Ok(())
    }

    /// The user's own variables, from Windows' environment block for the
    /// user without this process's.
    pub(super) fn own_environment() -> Result<Vec<(OsString, OsString)>> {
        // SAFETY: the token is closed by `Owned`; the block Windows makes
        // is read up to its double NUL and destroyed once.
        unsafe {
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                bail!(
                    "opening the process token: {}",
                    std::io::Error::last_os_error()
                );
            }
            let token = Owned(token);
            let mut block: *mut c_void = std::ptr::null_mut();
            if CreateEnvironmentBlock(&mut block, token.0, 0) == 0 {
                bail!(
                    "making the user's environment: {}",
                    std::io::Error::last_os_error()
                );
            }
            let mut vars = Vec::new();
            let mut at = block.cast::<u16>();
            loop {
                let mut len = 0;
                while *at.add(len) != 0 {
                    len += 1;
                }
                if len == 0 {
                    break;
                }
                let entry = std::slice::from_raw_parts(at, len);
                // The name ends at the first "=" after its first character.
                if let Some(eq) = entry.iter().skip(1).position(|&c| c == u16::from(b'=')) {
                    let (name, value) = entry.split_at(eq + 1);
                    let name = OsString::from_wide(name);
                    let value = OsString::from_wide(&value[1..]);
                    if !name.to_string_lossy().starts_with('=') {
                        vars.push((name, value));
                    }
                }
                at = at.add(len + 1);
            }
            DestroyEnvironmentBlock(block);
            Ok(vars)
        }
    }

    fn same_start(a: &FILETIME, b: &FILETIME) -> bool {
        a.dwLowDateTime == b.dwLowDateTime && a.dwHighDateTime == b.dwHighDateTime
    }

    /// Ends `old` if it still runs, and only that process: one with the
    /// same id but another start time is a later one. True once it is gone.
    pub(super) fn end(old: &Shell) -> bool {
        // SAFETY: plain calls on a handle closed by `Owned`.
        unsafe {
            let access =
                PROCESS_TERMINATE | PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION;
            let handle = OpenProcess(access, 0, old.pid);
            if handle.is_null() {
                // Gone, unless the same process still runs and refused.
                return describe(old.pid).is_none_or(|now| !same_start(&now.started, &old.started));
            }
            let handle = Owned(handle);
            let same = started(handle.0).is_some_and(|now| same_start(&now, &old.started));
            if !same || WaitForSingleObject(handle.0, 0) == WAIT_OBJECT_0 {
                return true;
            }
            TerminateProcess(handle.0, 1);
            WaitForSingleObject(handle.0, 5_000) == WAIT_OBJECT_0
        }
    }

    /// Asks Restart Manager to close the shell's process, the way Windows
    /// closes Explorer for an update, then to start it again.
    pub(super) fn restart(old: &Shell) -> Result<()> {
        // SAFETY: the session key buffer has the size Restart Manager asks
        // for, and the process record lives across the calls.
        unsafe {
            let mut session = 0u32;
            let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
            let started = RmStartSession(&mut session, 0, key.as_mut_ptr());
            if started != 0 {
                bail!("Restart Manager didn't start: error {started}");
            }
            let shell = RM_UNIQUE_PROCESS {
                dwProcessId: old.pid,
                ProcessStartTime: old.started,
            };
            let result = (|| {
                let registered = RmRegisterResources(
                    session,
                    0,
                    std::ptr::null(),
                    1,
                    &shell,
                    0,
                    std::ptr::null(),
                );
                if registered != 0 {
                    bail!("Restart Manager didn't take the shell: error {registered}");
                }
                // Not forced: Explorer closes the way it does for an update.
                let shut = RmShutdown(session, 0, None);
                if shut != 0 {
                    bail!("Explorer didn't close: error {shut}");
                }
                let restarted = RmRestart(session, 0, None);
                if restarted != 0 {
                    // The shell may still come back; the caller waits for it
                    // and starts explorer.exe if it doesn't.
                    eprintln!("Restart Manager didn't restart Explorer: error {restarted}");
                }
                Ok(())
            })();
            RmEndSession(session);
            result
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// A process of the test's own, ended however the test ends.
        struct Child(std::process::Child);

        impl Drop for Child {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }

        #[test]
        fn ending_the_old_shell_ends_only_that_process() {
            let mut child = Child(
                std::process::Command::new("ping")
                    .args(["-n", "30", "127.0.0.1"])
                    .stdout(std::process::Stdio::null())
                    .spawn()
                    .unwrap(),
            );
            let old = describe(child.0.id()).unwrap();
            // A later process that got the same id.
            let later = Shell {
                pid: old.pid,
                started: FILETIME {
                    dwLowDateTime: old.started.dwLowDateTime ^ 1,
                    dwHighDateTime: old.started.dwHighDateTime,
                },
                image: old.image.clone(),
            };
            assert!(end(&later), "the process it stands for is gone");
            assert!(
                child.0.try_wait().unwrap().is_none(),
                "and this one runs on"
            );
            assert!(end(&old));
            assert!(child.0.try_wait().unwrap().is_some());
            assert!(end(&old), "ending it again is no error");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_v_key_goes_in_upper_case_and_only_once() {
        assert_eq!(add_v("").unwrap(), Some("V".to_string()));
        assert_eq!(add_v("AB").unwrap(), Some("ABV".to_string()));
        // A lower-case v is the F7 key: it stays, and the V key is added.
        assert_eq!(add_v("v").unwrap(), Some("vV".to_string()));
        assert_eq!(add_v("XVY").unwrap(), None);
    }

    #[test]
    fn a_full_value_takes_no_v_key() {
        let full = "ABCDEFGHIJKLMNOPQRSTUW";
        assert_eq!(full.len(), MOST_KEYS);
        assert!(add_v(full).is_err());
        // One with the V among its 22 keys works already.
        assert_eq!(add_v("ABCDEFGHIJKLMNOPQRSTUV").unwrap(), None);
        // Past 22 keys the value turns off nothing, so a V there doesn't count.
        assert!(add_v("ABCDEFGHIJKLMNOPQRSTUVW").is_err());
    }

    #[test]
    fn taking_the_v_key_out_leaves_the_rest() {
        assert_eq!(remove_v("V"), Some(String::new()));
        assert_eq!(remove_v("AVB"), Some("AB".to_string()));
        assert_eq!(remove_v("VV"), Some("V".to_string()));
        assert_eq!(remove_v("vA"), None);
    }

    #[test]
    fn the_helpers_answer_only_their_own_arguments() {
        let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(run_helper(args(&["app.exe"]).into_iter()), None);
        assert_eq!(
            run_helper(args(&["app.exe", "--after-update"]).into_iter()),
            None
        );
    }

    /// A key of this test's own under the current user, removed after.
    struct TestKey(String);

    impl TestKey {
        fn new(name: &str) -> Self {
            let path = format!(
                r"Software\clipboard-manager-test-win-v-{name}-{}",
                std::process::id()
            );
            let _ = CURRENT_USER.remove_tree(&path);
            Self(path)
        }

        fn explorer(&self) -> String {
            format!(r"{}\Explorer", self.0)
        }

        fn app(&self) -> String {
            format!(r"{}\App", self.0)
        }

        fn places(&self) -> (String, String) {
            (self.explorer(), self.app())
        }
    }

    impl Drop for TestKey {
        fn drop(&mut self) {
            let _ = CURRENT_USER.remove_tree(&self.0);
        }
    }

    fn places<'a>(paths: &'a (String, String)) -> Places<'a> {
        Places {
            root: CURRENT_USER,
            explorer: &paths.0,
            marker: &paths.1,
        }
    }

    #[test]
    fn claiming_adds_the_v_and_giving_back_takes_it_out() {
        let key = TestKey::new("missing");
        let paths = key.places();
        let p = places(&paths);
        p.claim().unwrap();
        assert_eq!(p.disabled().unwrap(), ("V".to_string(), false));
        assert_eq!(p.marker().as_deref(), Some(ADDED));
        // Claimed again at the next start: nothing changes.
        p.claim().unwrap();
        assert_eq!(p.disabled().unwrap(), ("V".to_string(), false));
        assert!(p.give_back().unwrap());
        // The value had only the V: it goes, as it wasn't there before.
        let explorer = CURRENT_USER.open(key.explorer()).unwrap();
        assert!(explorer.get_type(DISABLED).is_err());
        assert_eq!(p.marker(), None);
        // The app's key, empty now, is gone too.
        assert!(CURRENT_USER.open(key.app()).is_err());
        assert!(!p.give_back().unwrap());
    }

    #[test]
    fn the_other_keys_and_the_values_type_stay() {
        let key = TestKey::new("expand");
        let paths = key.places();
        let p = places(&paths);
        CURRENT_USER
            .create(key.explorer())
            .unwrap()
            .set_expand_string(DISABLED, "Ap")
            .unwrap();
        p.claim().unwrap();
        assert_eq!(p.disabled().unwrap(), ("ApV".to_string(), true));
        assert!(p.give_back().unwrap());
        assert_eq!(p.disabled().unwrap(), ("Ap".to_string(), true));
    }

    #[test]
    fn a_v_someone_else_put_there_stays() {
        let key = TestKey::new("kept");
        let paths = key.places();
        let p = places(&paths);
        CURRENT_USER
            .create(key.explorer())
            .unwrap()
            .set_string(DISABLED, "SV")
            .unwrap();
        p.claim().unwrap();
        assert_eq!(p.marker().as_deref(), Some(KEPT));
        assert!(!p.give_back().unwrap());
        assert_eq!(p.disabled().unwrap(), ("SV".to_string(), false));
        assert_eq!(p.marker(), None);
    }

    #[test]
    fn a_v_taken_out_by_someone_else_comes_back() {
        let key = TestKey::new("again");
        let paths = key.places();
        let p = places(&paths);
        p.claim().unwrap();
        // A Windows update, say, empties the value.
        p.set_disabled("", false).unwrap();
        p.claim().unwrap();
        assert_eq!(p.disabled().unwrap(), ("V".to_string(), false));
        assert_eq!(p.marker().as_deref(), Some(ADDED));
    }

    #[test]
    fn a_full_value_is_left_alone() {
        let key = TestKey::new("full");
        let paths = key.places();
        let p = places(&paths);
        let full = "ABCDEFGHIJKLMNOPQRSTUW";
        CURRENT_USER
            .create(key.explorer())
            .unwrap()
            .set_string(DISABLED, full)
            .unwrap();
        let e = p.claim().unwrap_err();
        assert!(e.downcast_ref::<Full>().is_some(), "{e:#}");
        assert_eq!(p.disabled().unwrap(), (full.to_string(), false));
        assert_eq!(p.marker(), None);
    }

    #[test]
    fn another_type_of_value_is_refused() {
        let key = TestKey::new("type");
        let paths = key.places();
        let p = places(&paths);
        CURRENT_USER
            .create(key.explorer())
            .unwrap()
            .set_u32(DISABLED, 5)
            .unwrap();
        assert!(p.claim().is_err());
        assert_eq!(p.marker(), None);
    }

    #[test]
    fn the_users_own_environment_has_their_folders() {
        let vars = shell::own_environment().unwrap();
        let has = |name: &str| vars.iter().any(|(n, _)| n.eq_ignore_ascii_case(name));
        assert!(has("USERPROFILE") && has("PATH"), "{vars:?}");
    }
}
