//! Pasting into the program the user was in. The item is already on the
//! clipboard: that program's window comes back to the front and gets Ctrl+V,
//! as if the user pressed it.

/// A window of another program, as its Windows handle.
pub type Window = isize;

/// No window to paste into.
pub const NO_WINDOW: Window = 0;

/// The window in front, or `NO_WINDOW` when it is one of this app's own.
#[cfg(windows)]
pub fn window_in_front() -> Window {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId,
    };
    // SAFETY: plain Win32 calls; `process_id` is a local out value.
    unsafe {
        let window = GetForegroundWindow();
        let mut process_id = 0;
        GetWindowThreadProcessId(window, &mut process_id);
        if process_id == 0 || process_id == std::process::id() {
            return NO_WINDOW;
        }
        window as Window
    }
}

#[cfg(not(windows))]
pub fn window_in_front() -> Window {
    NO_WINDOW
}

/// The whole path of the program the window belongs to.
#[cfg(windows)]
pub fn program(window: Window) -> Option<std::path::PathBuf> {
    crate::clipboard::window_program(window as _)
}

#[cfg(not(windows))]
pub fn program(_window: Window) -> Option<std::path::PathBuf> {
    None
}

/// Whether the window is still open: its program may have closed since.
#[cfg(windows)]
pub fn exists(window: Window) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindow;
    // SAFETY: IsWindow accepts any value and only checks it.
    window != NO_WINDOW && unsafe { IsWindow(window as _) } != 0
}

#[cfg(not(windows))]
pub fn exists(_window: Window) -> bool {
    false
}

/// Whether Windows blocks this app from pressing keys in the window: its
/// program runs as administrator and this app doesn't. A program that
/// Windows won't even describe to this app counts as blocked too.
#[cfg(windows)]
pub fn is_out_of_reach(window: Window) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    // SAFETY: plain Win32 calls; the process handle is closed before returning.
    unsafe {
        if is_elevated(GetCurrentProcess()) == Some(true) {
            return false;
        }
        let mut process_id = 0;
        GetWindowThreadProcessId(window as _, &mut process_id);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id);
        if process.is_null() {
            return true;
        }
        let elevated = is_elevated(process);
        CloseHandle(process);
        elevated != Some(false)
    }
}

#[cfg(not(windows))]
pub fn is_out_of_reach(_window: Window) -> bool {
    false
}

/// Whether a process runs as administrator; `None` when Windows won't say.
///
/// # Safety
/// `process` must be an open process handle with query rights.
#[cfg(windows)]
unsafe fn is_elevated(process: windows_sys::Win32::Foundation::HANDLE) -> Option<bool> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows_sys::Win32::System::Threading::OpenProcessToken;
    let mut token = std::ptr::null_mut();
    if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
        return None;
    }
    let mut elevation = TOKEN_ELEVATION::default();
    let mut size = 0;
    let found = GetTokenInformation(
        token,
        TokenElevation,
        (&raw mut elevation).cast(),
        size_of::<TOKEN_ELEVATION>() as u32,
        &mut size,
    );
    CloseHandle(token);
    (found != 0).then_some(elevation.TokenIsElevated != 0)
}

/// How long to wait for the user to let go of Shift, Ctrl, Alt and the
/// Windows key: held with ours, they would make Ctrl+V another shortcut.
#[cfg(windows)]
const KEYS_UP_WITHIN: std::time::Duration = std::time::Duration::from_millis(1500);
/// How long the window may take to come to the front.
#[cfg(windows)]
const FRONT_WITHIN: std::time::Duration = std::time::Duration::from_millis(1000);

/// Brings `window` to the front and waits until modifier keys are released and
/// the window is foregrounded.
#[cfg(windows)]
fn focus_window(window: Window) -> anyhow::Result<()> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };
    // SAFETY: plain Win32 calls on a window handle; Windows checks it.
    unsafe {
        if IsIconic(window as _) != 0 {
            ShowWindow(window as _, SW_RESTORE);
        }
        SetForegroundWindow(window as _);
    }
    anyhow::ensure!(
        wait_until(KEYS_UP_WITHIN, || !modifier_held()),
        "a key such as Shift was still held"
    );
    anyhow::ensure!(
        // SAFETY: GetForegroundWindow takes nothing.
        wait_until(FRONT_WITHIN, || unsafe { GetForegroundWindow() } as Window
            == window),
        "the program didn't come to the front"
    );
    // A moment for the program to give its text field the focus back.
    std::thread::sleep(std::time::Duration::from_millis(50));
    Ok(())
}

/// Brings the window to the front and presses Ctrl+V in it.
#[cfg(windows)]
pub fn paste_into(window: Window) -> anyhow::Result<()> {
    focus_window(window)?;
    press_ctrl_v()
}

/// Maximum number of characters typed by `type_into` so accidentally typing a
/// huge file never hijacks the keyboard for minutes.
pub const MAX_KEYSTROKE_CHARS: usize = 2000;

/// Brings `window` to the front and types `text` as Unicode keystrokes (for
/// forms, banking pages or remote desktops that block Ctrl+V).
#[cfg(windows)]
pub fn type_into(window: Window, text: &str) -> anyhow::Result<()> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
        VK_RETURN, VK_TAB,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    focus_window(window)?;
    let still_front = || {
        // SAFETY: GetForegroundWindow takes no arguments.
        unsafe { GetForegroundWindow() as Window == window }
    };
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut batch: Vec<INPUT> = Vec::with_capacity(64);
    let flush = |batch: &mut Vec<INPUT>| -> anyhow::Result<()> {
        if batch.is_empty() {
            return Ok(());
        }
        anyhow::ensure!(still_front(), "target window lost focus while typing");
        // SAFETY: `batch` holds `batch.len()` valid INPUT records.
        let sent = unsafe {
            SendInput(
                batch.len() as u32,
                batch.as_ptr(),
                size_of::<INPUT>() as i32,
            )
        };
        anyhow::ensure!(
            sent == batch.len() as u32,
            "Windows took {sent} of the {} keystrokes",
            batch.len()
        );
        batch.clear();
        std::thread::sleep(std::time::Duration::from_millis(2));
        Ok(())
    };
    for ch in normalized.chars().take(MAX_KEYSTROKE_CHARS) {
        match ch {
            '\n' => {
                flush(&mut batch)?;
                anyhow::ensure!(still_front(), "target window lost focus while typing");
                press(&[(VK_RETURN, false), (VK_RETURN, true)])?;
            }
            '\t' => {
                flush(&mut batch)?;
                anyhow::ensure!(still_front(), "target window lost focus while typing");
                press(&[(VK_TAB, false), (VK_TAB, true)])?;
            }
            other => {
                let mut units = [0u16; 2];
                for &mut code in other.encode_utf16(&mut units) {
                    batch.push(INPUT {
                        r#type: INPUT_KEYBOARD,
                        Anonymous: INPUT_0 {
                            ki: KEYBDINPUT {
                                wVk: 0,
                                wScan: code,
                                dwFlags: KEYEVENTF_UNICODE,
                                ..Default::default()
                            },
                        },
                    });
                    batch.push(INPUT {
                        r#type: INPUT_KEYBOARD,
                        Anonymous: INPUT_0 {
                            ki: KEYBDINPUT {
                                wVk: 0,
                                wScan: code,
                                dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                                ..Default::default()
                            },
                        },
                    });
                }
                if batch.len() >= 64 {
                    flush(&mut batch)?;
                }
            }
        }
    }
    flush(&mut batch)
}

#[cfg(not(windows))]
pub fn type_into(_window: Window, _text: &str) -> anyhow::Result<()> {
    anyhow::bail!("typing into another program works only on Windows")
}

#[cfg(not(windows))]
pub fn paste_into(_window: Window) -> anyhow::Result<()> {
    anyhow::bail!("pasting into another program works only on Windows")
}

/// Checks `done` every few milliseconds until it is true or `within` ends.
#[cfg(windows)]
fn wait_until(within: std::time::Duration, mut done: impl FnMut() -> bool) -> bool {
    let start = std::time::Instant::now();
    while !done() {
        if start.elapsed() > within {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    true
}

#[cfg(windows)]
fn modifier_held() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
    };
    [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
        .into_iter()
        // SAFETY: GetAsyncKeyState only reads the key's state. The top bit
        // (a negative value) means the key is down.
        .any(|key| unsafe { GetAsyncKeyState(key.into()) } < 0)
}

/// Called while a shortcut's keys are still down. The program in front saw
/// only its Alt go down: let go, that alone opens the program's menu, and
/// the paste would land there. A key that means nothing, pressed before
/// Alt comes up, keeps the menu shut.
#[cfg(windows)]
pub fn keep_menu_closed() {
    /// A key code Windows leaves unassigned.
    const NO_KEY: u16 = 0xE8;
    if !modifier_held() {
        return;
    }
    if let Err(e) = press(&[(NO_KEY, false), (NO_KEY, true)]) {
        log::warn!("keeping the program's menu shut failed: {e:#}");
    }
}

#[cfg(not(windows))]
pub fn keep_menu_closed() {}

#[cfg(windows)]
fn press_ctrl_v() -> anyhow::Result<()> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_V};
    press(&[
        (VK_CONTROL, false),
        (VK_V, false),
        (VK_V, true),
        (VK_CONTROL, true),
    ])
}

/// Pastes for a user whose own Ctrl+V the app took as a shortcut: they may
/// still hold both keys. V comes up first, so the program sees a new press
/// of it. The Ctrl is the one on the other side of the keyboard: they can
/// let go of theirs at any moment, and a V without Ctrl types a letter, while
/// letting go of theirs for them would turn their next V into one.
#[cfg(windows)]
pub fn press_ctrl_v_again() -> anyhow::Result<()> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_LCONTROL, VK_RCONTROL, VK_V,
    };
    // SAFETY: GetAsyncKeyState only reads the key's state; a negative value
    // means the key is down.
    let is_left_held = unsafe { GetAsyncKeyState(VK_LCONTROL.into()) } < 0;
    let ctrl = if is_left_held {
        VK_RCONTROL
    } else {
        VK_LCONTROL
    };
    press(&[
        (VK_V, true),
        (ctrl, false),
        (VK_V, false),
        (VK_V, true),
        (ctrl, true),
    ])
}

#[cfg(not(windows))]
pub fn press_ctrl_v_again() -> anyhow::Result<()> {
    anyhow::bail!("pasting into another program works only on Windows")
}

/// Presses keys in the program in front: each key code, and whether it
/// comes up.
#[cfg(windows)]
fn press(keys: &[(u16, bool)]) -> anyhow::Result<()> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
        KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, VK_RCONTROL,
    };
    // Both Ctrl keys have the same scan code: this tells the right one.
    let side = |key| match key {
        VK_RCONTROL => KEYEVENTF_EXTENDEDKEY,
        _ => 0,
    };
    let input = |&(key, up): &(u16, bool)| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                // SAFETY: MapVirtualKeyW only translates a key code.
                wScan: unsafe { MapVirtualKeyW(key.into(), MAPVK_VK_TO_VSC) } as u16,
                dwFlags: side(key) | if up { KEYEVENTF_KEYUP } else { 0 },
                ..Default::default()
            },
        },
    };
    let presses: Vec<INPUT> = keys.iter().map(input).collect();
    // SAFETY: `presses` holds `presses.len()` INPUT values of the size given.
    let sent = unsafe {
        SendInput(
            presses.len() as u32,
            presses.as_ptr(),
            size_of::<INPUT>() as i32,
        )
    };
    anyhow::ensure!(
        sent == presses.len() as u32,
        "Windows took {sent} of the {} key presses",
        presses.len()
    );
    Ok(())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn this_app_can_tell_whether_it_runs_as_administrator() {
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        // SAFETY: the pseudo handle of this process needs no closing.
        assert!(unsafe { is_elevated(GetCurrentProcess()) }.is_some());
    }

    #[test]
    fn a_closed_or_missing_window_does_not_exist() {
        assert!(!exists(NO_WINDOW));
        assert!(!exists(0x7fff_fff0), "a handle no window has");
    }
}
