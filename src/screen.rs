//! The text caret or the mouse pointer and the screen it is on, for placing
//! the quick popup.

use eframe::egui::{Pos2, Rect, Vec2};
#[cfg(windows)]
use windows_sys::Win32::Foundation::RECT;

/// The mouse pointer, or the place below the text caret, and its screen, in
/// physical pixels.
pub struct Pointer {
    pub at: Pos2,
    /// Where a popup above the line being written on ends; none at the
    /// mouse pointer, which has no line to keep in sight.
    pub above: Option<f32>,
    /// The screen without the taskbar.
    pub work_area: Rect,
    /// The screen's scale: 1 at 96 DPI (100 %), 1.5 at 144 DPI (150 %).
    pub scale: f32,
}

#[cfg(windows)]
fn pointer_at(at: windows_sys::Win32::Foundation::POINT) -> Option<Pointer> {
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    // SAFETY: plain Win32 calls with local out values; `cbSize` gives the
    // size of `info`, as GetMonitorInfoW requires.
    unsafe {
        let monitor = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return None;
        }
        let (mut dpi, mut dpi_y) = (96, 96);
        if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y) != 0 {
            dpi = 96;
        }
        let work = info.rcWork;
        Some(Pointer {
            at: Pos2::new(at.x as f32, at.y as f32),
            above: None,
            work_area: Rect::from_min_max(
                Pos2::new(work.left as f32, work.top as f32),
                Pos2::new(work.right as f32, work.bottom as f32),
            ),
            scale: dpi as f32 / 96.0,
        })
    }
}

/// Where the mouse pointer is, and its screen.
#[cfg(windows)]
pub fn pointer() -> Option<Pointer> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    // SAFETY: plain Win32 call with a local out value.
    unsafe {
        let mut at = POINT::default();
        if GetCursorPos(&mut at) == 0 {
            return None;
        }
        pointer_at(at)
    }
}

#[cfg(not(windows))]
pub fn pointer() -> Option<Pointer> {
    None
}

/// Room between the line being written on and the popup, in pixels.
#[cfg(windows)]
const LINE_GAP: i32 = 4;

/// How long the popup waits for a program to say where its caret is. One
/// that takes longer is busy, and the popup opens at the mouse pointer.
#[cfg(windows)]
const CARET_WAIT: std::time::Duration = std::time::Duration::from_millis(100);

/// Below the text caret of the program in front, on its screen, else the
/// mouse pointer when that program shows no caret.
#[cfg(windows)]
pub fn caret_or_pointer() -> Option<Pointer> {
    caret().or_else(pointer)
}

#[cfg(windows)]
fn caret() -> Option<Pointer> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetGUIThreadInfo, GetWindowRect, GetWindowThreadProcessId,
        GUITHREADINFO,
    };
    // SAFETY: plain Win32 calls with initialized local structs; `cbSize` is set
    // as required by GetGUIThreadInfo.
    let (gui, window, process) = unsafe {
        let front = GetForegroundWindow();
        let mut process = 0;
        let thread = GetWindowThreadProcessId(front, &mut process);
        let mut gui: GUITHREADINFO = std::mem::zeroed();
        gui.cbSize = size_of::<GUITHREADINFO>() as u32;
        // Thread 0 would mean whichever is in front by now.
        if thread == 0 || GetGUIThreadInfo(thread, &mut gui) == 0 {
            return None;
        }
        let mut window = RECT::default();
        if GetWindowRect(front, &mut window) == 0 {
            return None;
        }
        (gui, window, process)
    };
    let line = system_caret(&gui).or_else(|| {
        // This app's own window can't answer while it waits here.
        let is_own = process == std::process::id();
        let caret = (!is_own).then(|| drawn_caret(gui.hwndFocus))??;
        // One left from another place would be worse than the pointer.
        let is_in_window = (window.left..window.right).contains(&caret.left)
            && (window.top..window.bottom).contains(&caret.top);
        is_in_window.then_some(caret)
    })?;
    let below = pointer_at(POINT {
        x: line.left,
        y: line.bottom + LINE_GAP,
    })?;
    let is_on_screen = below.work_area.expand(64.0).contains(below.at);
    is_on_screen.then_some(Pointer {
        above: Some((line.top - LINE_GAP) as f32),
        ..below
    })
}

/// Where the caret Windows draws for a program is, in screen pixels.
#[cfg(windows)]
fn system_caret(gui: &windows_sys::Win32::UI::WindowsAndMessaging::GUITHREADINFO) -> Option<RECT> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    let caret = gui.rcCaret;
    if gui.hwndCaret.is_null() || (caret.right <= caret.left && caret.bottom <= caret.top) {
        return None;
    }
    let mut corner = POINT {
        x: caret.left,
        y: caret.top,
    };
    // SAFETY: a plain Win32 call with a local out value.
    let is_known = unsafe { ClientToScreen(gui.hwndCaret, &mut corner) } != 0;
    (is_known && (corner.x != 0 || corner.y != 0)).then_some(RECT {
        left: corner.x,
        top: corner.y,
        right: corner.x + caret.right - caret.left,
        bottom: corner.y + caret.bottom - caret.top,
    })
}

/// Where the caret a program draws itself is, in screen pixels: browsers,
/// programs built on them, Word and Visual Studio don't use Windows' caret,
/// but tell screen readers and magnifiers where theirs is. Asked on a
/// thread of its own, as a busy program answers late or never. Only the
/// caret is asked for: a question about the window would switch on a
/// browser's support for screen readers, which slows it.
#[cfg(windows)]
fn drawn_caret(focused: windows_sys::Win32::Foundation::HWND) -> Option<RECT> {
    use std::sync::atomic::{AtomicBool, Ordering};
    // A program that hasn't answered the last time isn't asked again.
    static IS_ASKING: AtomicBool = AtomicBool::new(false);
    if focused.is_null() || IS_ASKING.swap(true, Ordering::AcqRel) {
        return None;
    }
    let (answer, answered) = std::sync::mpsc::channel();
    // A window's handle is a number, which any thread can use.
    let focused = focused as isize;
    let asked = std::thread::Builder::new()
        .name("caret".into())
        .spawn(move || {
            let caret = ask_for_caret(focused as _);
            IS_ASKING.store(false, Ordering::Release);
            let _ = answer.send(caret);
        });
    if asked.is_err() {
        IS_ASKING.store(false, Ordering::Release);
        return None;
    }
    answered.recv_timeout(CARET_WAIT).ok().flatten()
}

/// Asks the window for its caret through Active Accessibility, the way
/// Windows' own Magnifier follows the caret.
#[cfg(windows)]
fn ask_for_caret(focused: windows_sys::Win32::Foundation::HWND) -> Option<RECT> {
    use windows::core::Interface;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{AccessibleObjectFromWindow, IAccessible};
    use windows_sys::Win32::UI::WindowsAndMessaging::{CHILDID_SELF, OBJID_CARET};
    let ask = || {
        let mut found = std::ptr::null_mut();
        let window = HWND(focused);
        // SAFETY: `found` takes an IAccessible, which the id asks for, and
        // owns it from then on.
        let caret = unsafe {
            AccessibleObjectFromWindow(window, OBJID_CARET as u32, &IAccessible::IID, &mut found)
                .ok()?;
            if found.is_null() {
                return None;
            }
            IAccessible::from_raw(found)
        };
        let (mut left, mut top, mut width, mut height) = (0, 0, 0, 0);
        let itself = VARIANT::from(CHILDID_SELF as i32);
        // SAFETY: the out values are local.
        unsafe { caret.accLocation(&mut left, &mut top, &mut width, &mut height, &itself) }.ok()?;
        // A caret that isn't shown has no width or no height.
        (width > 0 && height > 0).then_some(RECT {
            left,
            top,
            right: left + width,
            bottom: top + height,
        })
    };
    // SAFETY: this thread's own; what `ask` holds is let go before the end.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
        let caret = ask();
        CoUninitialize();
        caret
    }
}

#[cfg(not(windows))]
pub fn caret_or_pointer() -> Option<Pointer> {
    None
}

/// Whether Windows' "Animation effects" is on (Settings, Accessibility,
/// Visual effects). Off, the app moves nothing either.
#[cfg(windows)]
pub fn animations_on() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION,
    };
    let mut on = 1i32;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL to the pointer.
    let asked = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut on as *mut i32).cast(),
            0,
        )
    };
    asked == 0 || on != 0
}

#[cfg(not(windows))]
pub fn animations_on() -> bool {
    true
}

/// Where a popup of `size` goes at `pointer`: right of and below it, or left
/// of it in right-to-left languages, moved to fit inside its work area.
/// Without room below the line being written on it goes above that line. With
/// room on neither side it takes the side with more room and is as tall as
/// that room, unless that is less than `least_height`.
pub fn popup_place(pointer: &Pointer, size: Vec2, least_height: f32, rtl: bool) -> Rect {
    let (at, area) = (pointer.at, pointer.work_area);
    let x = if rtl { at.x - size.x } else { at.x };
    let room_below = area.bottom() - at.y;
    let room_above = pointer.above.map_or(0.0, |end| end - area.top());
    let most_room = room_below.max(room_above);
    let has_line = pointer.above.is_some();
    let (y, height) = if size.y <= room_below {
        (at.y, size.y)
    } else if size.y <= room_above {
        (area.top() + room_above - size.y, size.y)
    } else if has_line && most_room >= least_height {
        let is_below = room_below >= room_above;
        (if is_below { at.y } else { area.top() }, most_room)
    } else {
        (at.y, size.y)
    };
    // Pushed in from the far edge, then from the near one, which wins when
    // the popup is bigger than the area.
    let fit = |start: f32, low: f32, high: f32, length: f32| start.min(high - length).max(low);
    let corner = Pos2::new(
        fit(x, area.left(), area.right(), size.x),
        fit(y, area.top(), area.bottom(), height),
    );
    Rect::from_min_size(corner, Vec2::new(size.x, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Vec2 = Vec2::new(440.0, 520.0);
    const LEAST_HEIGHT: f32 = 300.0;

    fn area(left: f32, top: f32, right: f32, bottom: f32) -> Rect {
        Rect::from_min_max(Pos2::new(left, top), Pos2::new(right, bottom))
    }

    /// The corner of a popup at the mouse pointer.
    fn popup_corner(at: Pos2, work_area: Rect, size: Vec2, rtl: bool) -> Pos2 {
        let pointer = Pointer {
            at,
            above: None,
            work_area,
            scale: 1.0,
        };
        let place = popup_place(&pointer, size, LEAST_HEIGHT, rtl);
        assert_eq!(place.size(), size, "only a line makes it shorter");
        place.min
    }

    /// A line near the bottom of the screen, as in a chat, stays in sight:
    /// the popup opens above it. With no room for all of it on either side,
    /// it gets shorter on the side with more room; on a screen too small
    /// even for that, it is moved to fit as it is at the mouse pointer.
    #[test]
    fn the_popup_keeps_off_the_line_being_written_on() {
        let place = |line: (f32, f32), bottom: f32| {
            let caret = Pointer {
                at: Pos2::new(300.0, line.1),
                above: Some(line.0),
                work_area: area(0.0, 0.0, 1920.0, bottom),
                scale: 1.0,
            };
            let place = popup_place(&caret, SIZE, LEAST_HEIGHT, false);
            assert_eq!((place.left(), place.width()), (300.0, SIZE.x));
            (place.top(), place.bottom())
        };
        assert_eq!(place((90.0, 120.0), 1040.0), (120.0, 640.0));
        assert_eq!(place((950.0, 980.0), 1040.0), (430.0, 950.0));
        assert_eq!(place((480.0, 510.0), 980.0), (0.0, 480.0), "above");
        assert_eq!(place((450.0, 480.0), 960.0), (480.0, 960.0), "below");
        assert_eq!(place((250.0, 280.0), 560.0), (40.0, 560.0), "no room");
    }

    /// Asking a window without a caret, or no window, comes back at once
    /// with nothing, and the next question is asked again.
    #[cfg(windows)]
    #[test]
    fn a_window_without_a_caret_has_none() {
        use windows_sys::Win32::UI::WindowsAndMessaging::GetDesktopWindow;
        assert!(drawn_caret(std::ptr::null_mut()).is_none());
        for _ in 0..2 {
            // SAFETY: a plain Win32 call.
            let desktop = unsafe { GetDesktopWindow() };
            assert!(drawn_caret(desktop).is_none());
        }
    }

    #[test]
    fn the_popup_opens_at_the_pointer_when_it_fits() {
        let screen = area(0.0, 0.0, 1920.0, 1040.0);
        let at = Pos2::new(100.0, 100.0);
        assert_eq!(popup_corner(at, screen, SIZE, false), at);
        let at = Pos2::new(1000.0, 100.0);
        assert_eq!(
            popup_corner(at, screen, SIZE, true),
            Pos2::new(560.0, 100.0),
            "right to left: left of the pointer"
        );
    }

    #[test]
    fn the_popup_stays_inside_the_work_area() {
        let screen = area(0.0, 0.0, 1920.0, 1040.0);
        let near_corner = Pos2::new(1900.0, 1000.0);
        assert_eq!(
            popup_corner(near_corner, screen, SIZE, false),
            Pos2::new(1480.0, 520.0)
        );
        let near_left = Pos2::new(100.0, 100.0);
        assert_eq!(
            popup_corner(near_left, screen, SIZE, true),
            Pos2::new(0.0, 100.0)
        );
        let left_screen = area(-1920.0, 0.0, 0.0, 1040.0);
        assert_eq!(
            popup_corner(Pos2::new(-100.0, 50.0), left_screen, SIZE, false),
            Pos2::new(-440.0, 50.0),
            "a screen left of the main one"
        );
        let tiny = area(0.0, 0.0, 400.0, 300.0);
        assert_eq!(
            popup_corner(Pos2::new(200.0, 200.0), tiny, SIZE, false),
            Pos2::new(0.0, 0.0),
            "bigger than the screen: from its top-left corner"
        );
    }

    #[test]
    fn the_split_popup_stays_inside_the_work_area() {
        let split = Vec2::new(760.0, 520.0);
        let screen = area(0.0, 0.0, 1920.0, 1040.0);
        assert_eq!(
            popup_corner(Pos2::new(1500.0, 800.0), screen, split, false),
            Pos2::new(1160.0, 520.0)
        );
        assert_eq!(
            popup_corner(Pos2::new(400.0, 100.0), screen, split, true),
            Pos2::new(0.0, 100.0)
        );
        let narrow = area(0.0, 0.0, 700.0, 600.0);
        assert_eq!(
            popup_corner(Pos2::new(100.0, 100.0), narrow, split, false),
            Pos2::new(0.0, 80.0)
        );
    }
}
