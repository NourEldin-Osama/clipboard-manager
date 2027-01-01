//! The app's own note at the corner of the screen (D56): a message about a
//! copy while the window is not in front, in the look of the window's
//! messages and with the app icon. It never takes the keyboard: you are
//! usually about to paste somewhere else.

use super::messages::{close_all_button, lay_out, paint_content, Asked, CLOSE_ALL_H};
use super::*;

/// The note's width, as the window's messages.
const WIDTH: f32 = 356.0;
/// From the screen's edges, the taskbar left out.
const EDGE: f32 = 16.0;
/// Around Close all, which takes a row under the message while more of them
/// wait behind it.
const CLOSE_ALL_INSET: f32 = 10.0;

fn note_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("note")
}

/// Whether this window exists (it may be hidden).
pub(super) fn is_made(ctx: &egui::Context, window: egui::ViewportId) -> bool {
    ctx.input(|i| i.raw.viewports.contains_key(&window))
}

/// A small window over the other programs that leaves them the keyboard.
/// `title` tells it apart from the app's others; nothing shows it.
pub(super) fn quiet_builder(title: &str) -> egui::ViewportBuilder {
    egui::ViewportBuilder::default()
        .with_title(title)
        .with_decorations(false)
        .with_resizable(false)
        .with_taskbar(false)
        // Shown without taking the keyboard from the program in front.
        .with_active(false)
        .with_window_level(egui::WindowLevel::AlwaysOnTop)
}

impl App {
    /// While a message waits for the note and its window isn't made yet,
    /// the hidden main window keeps drawing, so it can be made. Runs from
    /// `logic`, which runs in every frame.
    pub(super) fn note_logic(&mut self, ctx: &egui::Context) {
        if self.messages.list.iter().any(|t| t.on_screen) && !is_made(ctx, note_id()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint();
        }
    }

    /// The message the note shows: the newest one meant for the screen.
    fn note_toast(&self) -> Option<&Toast> {
        self.messages.list.iter().rev().find(|t| t.on_screen)
    }

    /// Whether a message about a copy goes on the screen now: notes are on,
    /// neither window is in front, and Windows doesn't ask for quiet (a
    /// full-screen program or a presentation).
    pub(crate) fn note_wanted(&self) -> bool {
        self.cfg.screen_notes
            && !self.focused.load(Ordering::SeqCst)
            && !self.win.popup_focused.load(Ordering::SeqCst)
            && !quiet_time()
    }

    /// Draws the note's window while a message is meant for the screen. As
    /// with the popup, its window is first made empty and hidden, and drawn
    /// from the next frame on (eframe can't make it during a frame while the
    /// main window is hidden). A frame without it closes it.
    pub(super) fn note_window(&mut self, ctx: &egui::Context) {
        if self.note_toast().is_none() {
            self.note.at = None;
            self.messages.note_hovered = false;
            // A new window is made next time.
            self.note.window_handle = None;
            return;
        }
        let title = t!("note-title");
        if !is_made(ctx, note_id()) {
            let hidden = quiet_builder(&title).with_visible(false);
            ctx.show_viewport_deferred(note_id(), hidden, |_, _| {});
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint();
            return;
        }
        let size = Vec2::new(WIDTH, self.note.height);
        // Placed once, where the pointer is, so it doesn't follow the mouse.
        if self.note.at.is_none() {
            self.note.at = corner(ctx, size, self.room_for_order());
        }
        let mut builder = quiet_builder(&title)
            .with_inner_size(size)
            .with_visible(true);
        if let Some(at) = self.note.at {
            builder = builder.with_position(at);
        }
        // Before it is first drawn: the title bar has to be off by then.
        if self.note.window_handle.is_none() {
            self.note.window_handle = find_own_window(&title);
        }
        ctx.show_viewport_immediate(note_id(), builder, |ui, _| self.note_ui(ui));
        // winit writes a window's whole extended style again each time one
        // of its own flags changes, which drops the note's: it is checked in
        // every frame.
        if let Some(handle) = self.note.window_handle {
            if !keep_quiet(handle) {
                self.note.window_handle = None;
            }
        }
    }

    fn note_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let Some(at) = self.messages.list.iter().rposition(|t| t.on_screen) else {
            return;
        };
        let icon = self.app_icon(&ctx);
        let card = ctx.content_rect();
        let v = ui.visuals().clone();
        let fill = if v.dark_mode {
            v.window_fill
        } else {
            Color32::WHITE
        };
        ui.painter().rect(
            card,
            CornerRadius::ZERO,
            fill,
            Stroke::new(1.0, theme::line_color(v.dark_mode)),
            egui::StrokeKind::Inside,
        );
        let toast = &self.messages.list[at];
        let laid = lay_out(ui, toast, card.width(), false, Some(&icon));
        // The messages behind it show one after another, as it closes.
        let waiting = self.messages.list.iter().filter(|t| t.on_screen).count();
        let height = if waiting > 1 {
            laid.height + CLOSE_ALL_H + CLOSE_ALL_INSET
        } else {
            laid.height
        };
        // Its window takes the height the message needs, from the next
        // frame, placed again so its bottom stays above the taskbar.
        if (height - self.note.height).abs() > 0.5 {
            self.note.height = height;
            self.note.at = None;
            ctx.request_repaint();
        }
        let body = ui.interact(card, egui::Id::unique("note-body"), Sense::click());
        let mut asked = Asked::default();
        let message = card.with_max_y(card.top() + laid.height);
        paint_content(ui, message, toast, &laid, &mut asked, Some(&icon));
        self.messages.note_hovered = ui.rect_contains_pointer(card);
        let id = toast.id;
        if waiting > 1 {
            let place = card.shrink(CLOSE_ALL_INSET);
            let button_id = egui::Id::unique("note-close-all");
            if close_all_button(ui, place, waiting, button_id, false).clicked() {
                self.close_screen_messages();
                return;
            }
        }
        // The close button, or a right-click anywhere on it, closes it.
        if asked.close == Some(id) || body.secondary_clicked() {
            self.messages.list.remove(at);
        } else if asked.action.is_some() {
            let toast = self.messages.list.remove(at);
            if let Some((_, command)) = toast.action {
                self.run(command);
            }
        } else if body.clicked() {
            // The window opens with the same message, where Show works.
            if let Some(toast) = self.messages.list.iter_mut().find(|t| t.id == id) {
                toast.on_screen = false;
                toast.shown_for = Duration::ZERO;
            }
            self.win.show_full();
        }
    }

    /// The app icon as a texture, made once.
    pub(super) fn app_icon(&mut self, ctx: &egui::Context) -> egui::TextureHandle {
        self.note
            .app_icon
            .get_or_insert_with(|| {
                let (rgba, size) = crate::icon_rgba();
                let size = size as usize;
                let image = egui::ColorImage::from_rgba_unmultiplied([size, size], &rgba);
                ctx.load_texture("app-icon", image, egui::TextureOptions::LINEAR)
            })
            .clone()
    }
}

/// The top-left corner in points of a window `size` big at the bottom right
/// of the screen with the mouse pointer, or bottom left in Arabic: above the
/// taskbar, and `lifted` over another window there.
pub(super) fn corner(ctx: &egui::Context, size: Vec2, lifted: f32) -> Option<Pos2> {
    let pointer = crate::screen::pointer()?;
    let zoom = ctx.zoom_factor();
    let pixels = size * pointer.scale * zoom;
    let edge = EDGE * pointer.scale * zoom;
    let lifted = lifted * pointer.scale * zoom;
    let area = pointer.work_area;
    let x = if i18n::rtl() {
        area.left() + edge
    } else {
        area.right() - edge - pixels.x
    };
    let corner = Pos2::new(x, area.bottom() - edge - lifted - pixels.y);
    Some((corner.to_vec2() / (pointer.scale * zoom)).to_pos2())
}

/// Whether Windows asks for quiet: a full-screen program, a game or a
/// presentation is in front.
#[cfg(windows)]
fn quiet_time() -> bool {
    use windows_sys::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE,
        QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    let mut state = 0;
    // SAFETY: a plain call with a local out value.
    let asked = unsafe { SHQueryUserNotificationState(&mut state) };
    asked == 0
        && [
            QUNS_BUSY,
            QUNS_RUNNING_D3D_FULL_SCREEN,
            QUNS_PRESENTATION_MODE,
        ]
        .contains(&state)
}

#[cfg(not(windows))]
fn quiet_time() -> bool {
    false
}

#[cfg(windows)]
pub(super) fn is_window_alive(handle: isize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindow;
    let hwnd = handle as windows_sys::Win32::Foundation::HWND;
    // SAFETY: IsWindow safely probes whether a window handle is still valid.
    unsafe { IsWindow(hwnd) != 0 }
}

/// This app's own small window with this title, as Windows' handle for it,
/// given Windows 11's round corners and with its hidden title bar taken
/// off. The style changes in `keep_quiet` leave both as they are.
#[cfg(windows)]
pub(super) fn find_own_window(title: &str) -> Option<isize> {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextW, GetWindowThreadProcessId,
    };

    struct Search {
        title: Vec<u16>,
        found: HWND,
    }
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> i32 {
        // SAFETY: `data` is the `Search` below, alive for the whole call to
        // EnumWindows; the buffers are as long as the lengths passed.
        let search = unsafe { &mut *(data as *mut Search) };
        let mut process = 0;
        unsafe { GetWindowThreadProcessId(hwnd, &mut process) };
        if process != unsafe { GetCurrentProcessId() } {
            return 1;
        }
        let mut text = [0u16; 256];
        let n = unsafe { GetWindowTextW(hwnd, text.as_mut_ptr(), text.len() as i32) };
        if n > 0 && text[..n as usize] == search.title[..] {
            search.found = hwnd;
            return 0;
        }
        1
    }
    let mut search = Search {
        title: title.encode_utf16().collect(),
        found: std::ptr::null_mut(),
    };
    // SAFETY: the callback only reads and writes `search` through the
    // pointer passed here, and only during this call.
    unsafe { EnumWindows(Some(each), &mut search as *mut Search as LPARAM) };
    if search.found.is_null() {
        return None;
    }
    let round = DWMWCP_ROUND;
    // SAFETY: `search.found` is this app's own window, found just now.
    unsafe {
        DwmSetWindowAttribute(
            search.found,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&round as *const i32).cast(),
            size_of::<i32>() as u32,
        );
    }
    take_title_bar_off(search.found);
    Some(search.found as isize)
}

/// Names `keep_title_bar_off` among the procedures a window may have.
#[cfg(windows)]
const TITLE_BAR_OFF: usize = 1;

/// A window style without the title bar, as Windows' own popups have it.
#[cfg(windows)]
fn without_title_bar(style: u32) -> u32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::{WS_CAPTION, WS_POPUP};
    (style & !WS_CAPTION) | WS_POPUP
}

/// Takes the title bar out of a window's style and keeps it out. winit only
/// hides it, and with some graphics drivers OpenGL still leaves room for
/// it: the window's content lands lower and further right than its buttons
/// are, beside a black band (D132).
#[cfg(windows)]
fn take_title_bar_off(hwnd: windows_sys::Win32::Foundation::HWND) {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMNCRP_ENABLED, DWMWA_NCRENDERING_POLICY,
    };
    use windows_sys::Win32::UI::Shell::SetWindowSubclass;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_STYLE, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    };
    let policy = DWMNCRP_ENABLED;
    // SAFETY: plain Win32 calls on this app's own window, on the thread that
    // made it; `policy` is alive for the whole call that reads it.
    unsafe {
        // Windows gives a window without a title bar no shadow by itself.
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY as u32,
            (&policy as *const i32).cast(),
            size_of::<i32>() as u32,
        );
        SetWindowSubclass(hwnd, Some(keep_title_bar_off), TITLE_BAR_OFF, 0);
        let style = without_title_bar(GetWindowLongPtrW(hwnd, GWL_STYLE) as u32);
        SetWindowLongPtrW(hwnd, GWL_STYLE, style as isize);
        // Windows works out the window's frame again only when told to.
        let only_the_frame =
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
        SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, 0, 0, only_the_frame);
    }
}

/// winit writes a window's whole style again each time one of its flags
/// changes, such as when it shows: the title bar is taken out of each new
/// style before Windows uses it, so no frame is drawn with it.
#[cfg(windows)]
unsafe extern "system" fn keep_title_bar_off(
    hwnd: windows_sys::Win32::Foundation::HWND,
    message: u32,
    which: usize,
    data: isize,
    id: usize,
    _: usize,
) -> isize {
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, STYLESTRUCT, WM_NCDESTROY, WM_STYLECHANGING,
    };
    if message == WM_STYLECHANGING && which as i32 == GWL_STYLE {
        // SAFETY: with this message `data` points to the new style, which the
        // window may change.
        let styles = unsafe { &mut *(data as *mut STYLESTRUCT) };
        styles.styleNew = without_title_bar(styles.styleNew);
    }
    // SAFETY: the message goes on unchanged to the window's own procedure,
    // and this one is removed with the window's last message.
    unsafe {
        if message == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(keep_title_bar_off), id);
        }
        DefSubclassProc(hwnd, message, which, data)
    }
}

/// Makes a window of the app one that a click doesn't bring to the front, so
/// the keyboard stays with the program you were in, and keeps it off the
/// taskbar and Alt+Tab. False when the window is gone.
#[cfg(windows)]
pub(super) fn keep_quiet(handle: isize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, IsWindow, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_APPWINDOW,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };
    let hwnd = handle as windows_sys::Win32::Foundation::HWND;
    // SAFETY: plain Win32 calls on a window handle; IsWindow checks first
    // that it still names a window.
    unsafe {
        if IsWindow(hwnd) == 0 {
            return false;
        }
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let quiet =
            (style | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize) & !(WS_EX_APPWINDOW as isize);
        if quiet != style {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, quiet);
        }
    }
    true
}

#[cfg(not(windows))]
pub(super) fn find_own_window(_title: &str) -> Option<isize> {
    None
}

#[cfg(not(windows))]
pub(super) fn keep_quiet(_handle: isize) -> bool {
    true
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GetWindowLongPtrW, GetWindowRect, SetWindowLongPtrW,
        SetWindowPos, GWL_STYLE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SWP_NOZORDER, WS_CAPTION, WS_CLIPSIBLINGS, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_SYSMENU,
    };

    /// The room Windows keeps for the frame, at the left and on top.
    fn frame_room(hwnd: HWND) -> (i32, i32) {
        let mut window = RECT::default();
        let mut content = POINT::default();
        // SAFETY: plain calls with local out values on the test's own window.
        unsafe {
            assert_ne!(GetWindowRect(hwnd, &mut window), 0);
            assert_ne!(ClientToScreen(hwnd, &mut content), 0);
        }
        (content.x - window.left, content.y - window.top)
    }

    /// winit's style for a window without a title bar still has one, and
    /// winit writes it again whenever the window shows or hides.
    #[test]
    fn the_hidden_title_bar_stays_off_when_the_style_is_written_again() {
        let winit_style = WS_CAPTION | WS_CLIPSIBLINGS | WS_SYSMENU | WS_MINIMIZEBOX;
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let nothing = std::ptr::null_mut();
        let style_of = |hwnd| unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) as u32 };
        // SAFETY: a window of the test's own, never shown, used only on this
        // thread and destroyed at the end.
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                std::ptr::null(),
                winit_style,
                100,
                100,
                400,
                300,
                nothing,
                nothing,
                nothing,
                std::ptr::null(),
            );
            assert!(!hwnd.is_null());
            let (left, top) = frame_room(hwnd);
            assert!(left > 0 && top > 20, "a title bar to begin with");

            take_title_bar_off(hwnd);
            assert_eq!(style_of(hwnd) & WS_CAPTION, 0);
            assert_eq!(frame_room(hwnd), (0, 0));

            let again = winit_style | WS_MAXIMIZEBOX;
            SetWindowLongPtrW(hwnd, GWL_STYLE, again as isize);
            let flags = SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
            SetWindowPos(hwnd, nothing, 0, 0, 0, 0, flags);
            assert_eq!(style_of(hwnd), without_title_bar(again));
            assert_eq!(frame_room(hwnd), (0, 0));
            assert_ne!(DestroyWindow(hwnd), 0);
        }
    }
}
