//! The main window: showing and hiding it from any thread, keeping its place
//! and size, and noticing when something outside the app shows it (D107).

use crate::tray::TrayLook;

use super::*;

/// Shows and hides the main window and the quick popup from any thread:
/// hotkeys, the tray, the UI. With the tray on, hiding takes the window off
/// the taskbar; otherwise it minimises. The commands name the main window,
/// because one may come while the popup is being drawn.
#[derive(Clone)]
pub(super) struct WindowCtl {
    pub(super) ctx: egui::Context,
    pub(super) tray: Arc<AtomicBool>,
    pub(super) hidden: Arc<AtomicBool>,
    pub(super) focus_search: Arc<AtomicBool>,
    /// Set by `show_over` and `show_popup`: the next frame selects the top item.
    pub(super) opened: Arc<AtomicBool>,
    /// The other program's window that was in front when a shortcut opened
    /// this app: where pasting goes. `paste::NO_WINDOW` otherwise.
    pub(super) previous: Arc<AtomicIsize>,
    /// The quick popup is open.
    pub(super) popup: Arc<AtomicBool>,
    /// The popup has the keyboard.
    pub(super) popup_focused: Arc<AtomicBool>,
    /// Set by `show_popup`: the next frame places the popup at the mouse
    /// pointer and gives it the keyboard.
    pub(super) popup_placing: Arc<AtomicBool>,
    /// Set by `show_full` on any thread: the next frame shows the full
    /// window from the app's own thread, as the tray's Show does.
    pub(super) show_wanted: Arc<AtomicBool>,
    /// Set by `continue_in_full`: the full window goes on with the popup's
    /// search instead of getting its own back.
    pub(super) continued: Arc<AtomicBool>,
}

impl WindowCtl {
    /// Shows the full window; with no program to go back to, pasting only copies.
    pub(super) fn show(&self) {
        self.show_over(paste::NO_WINDOW);
    }

    /// Shows the full window over `previous`, the window pasting goes to.
    pub(super) fn show_over(&self, previous: paste::Window) {
        self.previous.store(previous, Ordering::SeqCst);
        self.opened.store(true, Ordering::SeqCst);
        self.show_full();
    }

    /// Shows the full window and closes the popup; pasting still goes
    /// where it went.
    pub(super) fn show_full(&self) {
        self.popup.store(false, Ordering::SeqCst);
        self.hidden.store(false, Ordering::SeqCst);
        // Shown by the next frame's `window_logic`, on the app's own thread:
        // shown straight from another thread (a second start, a shortcut),
        // the window sometimes stayed black until the tray's Show.
        self.show_wanted.store(true, Ordering::SeqCst);
        self.focus_search.store(true, Ordering::SeqCst);
        self.ctx.request_repaint();
    }

    /// Closes the popup and shows the full window with the popup's search,
    /// filters and selection, for more room.
    pub(super) fn continue_in_full(&self) {
        // Before the popup closes: a frame that sees it closed sees this too.
        self.continued.store(true, Ordering::SeqCst);
        self.show_full();
    }

    /// Shows the full window now; only on the app's own thread, in a frame.
    fn show_now(&self) {
        self.main_window(egui::ViewportCommand::Visible(true));
        self.main_window(egui::ViewportCommand::Minimized(false));
        self.main_window(egui::ViewportCommand::Focus);
        self.ctx.request_repaint();
    }

    /// Opens the quick popup at the mouse pointer, over `previous`, the
    /// window pasting goes to.
    pub(super) fn show_popup(&self, previous: paste::Window) {
        self.previous.store(previous, Ordering::SeqCst);
        self.popup_focused.store(false, Ordering::SeqCst);
        self.popup_placing.store(true, Ordering::SeqCst);
        self.popup.store(true, Ordering::SeqCst);
        // After `popup`: a frame that sees this sees the popup open too, so
        // the full window's selection is set aside before this clears it.
        self.opened.store(true, Ordering::SeqCst);
        self.focus_search.store(true, Ordering::SeqCst);
        self.ctx.request_repaint();
    }

    pub(super) fn is_popup_open(&self) -> bool {
        self.popup.load(Ordering::SeqCst)
    }

    /// Closes the popup if it is open, else hides the full window.
    pub(super) fn hide(&self) {
        if self.popup.swap(false, Ordering::SeqCst) {
            self.ctx.request_repaint();
        } else if self.tray.load(Ordering::SeqCst) {
            self.hidden.store(true, Ordering::SeqCst);
            // A picture full screen ends first: ended later, while hidden,
            // winit puts the window back in place with SetWindowPlacement,
            // which also shows it.
            self.main_window(egui::ViewportCommand::Fullscreen(false));
            self.main_window(egui::ViewportCommand::Visible(false));
        } else {
            self.main_window(egui::ViewportCommand::Minimized(true));
        }
    }

    pub(super) fn main_window(&self, command: egui::ViewportCommand) {
        self.ctx
            .send_viewport_cmd_to(egui::ViewportId::ROOT, command);
    }
}

/// eframe's entry for the window's place and size in app.ron.
pub(super) const WINDOW_KEY: &str = "window";

/// The window's size at the first start, in points.
pub const WINDOW_SIZE: [f32; 2] = [1040.0, 680.0];

/// The smallest the window can be made, in points.
pub const SMALLEST_WINDOW: [f32; 2] = [560.0, 380.0];

/// eframe saves the window's place and size just before the app's own
/// `save`, every 30 seconds and when the app quits. A minimized window has
/// neither: Windows puts it at -32000 with no size, and the next start would
/// open it tiny, in a corner of the screen. A window showing a picture full
/// screen would start full screen. So while the window's state is one of
/// these temporary ones, the entry saved before goes back in; otherwise the
/// new entry is kept.
pub(super) fn keep_window_state(
    storage: &mut dyn eframe::Storage,
    is_temporary: bool,
    kept: &mut Option<String>,
) {
    if !is_temporary {
        *kept = storage.get_string(WINDOW_KEY);
    } else if let Some(entry) = kept {
        storage.set_string(WINDOW_KEY, entry.clone());
    }
}

/// Whether the window is on the screen although the app hid it: something
/// outside the app showed it. `is_hidden` is what the app did, `is_shown`
/// what Windows says (shown and not minimised; `None` where the system
/// can't tell). A show counts only once the window has been seen off the
/// screen (`hide_took_effect`): a hide takes effect at the end of a frame,
/// so the window is still shown in the frame that hides it.
fn is_outside_show(hide_took_effect: &mut bool, is_hidden: bool, is_shown: Option<bool>) -> bool {
    if !is_hidden {
        *hide_took_effect = false;
        return false;
    }
    match is_shown {
        Some(false) => {
            *hide_took_effect = true;
            false
        }
        Some(true) => std::mem::take(hide_took_effect),
        None => false,
    }
}

impl App {
    /// Shows the full window when asked, from the app's own thread.
    fn show_logic(&mut self) {
        if self.win.show_wanted.swap(false, Ordering::SeqCst) {
            self.win.show_now();
        }
    }

    /// Something outside the app can show the hidden window: another
    /// program, or Windows itself. The app then drew nothing in it, a black
    /// window, and couldn't hide it either: winit still took it for hidden.
    /// Such a show now counts as a show, as the tray's Show does.
    pub(super) fn notice_outside_show(&mut self, frame: &eframe::Frame) {
        let is_shown = frame.winit_window().and_then(|window| {
            let is_visible = window.is_visible()?;
            Some(is_visible && window.is_minimized() != Some(true))
        });
        // A window started by sign-in is hidden in its first frames, while
        // eframe shows it once after the first.
        let is_hidden = self.win.hidden.load(Ordering::SeqCst) && self.start_hidden == 0;
        if is_outside_show(&mut self.hide_took_effect, is_hidden, is_shown) {
            log::info!("the hidden window was shown from outside the app; showing it");
            self.win.show();
        }
    }

    /// Hides to the tray on close or minimise, and handles tray commands.
    /// Runs every frame, including while the window is hidden.
    pub(super) fn window_logic(&mut self, ctx: &egui::Context) {
        self.update_logic(ctx);
        self.pending_update_logic(ctx);
        self.sync_update_message();
        // Versions before 0.6 saved a minimized window with no size, and
        // Windows then makes it tiny at start: it gets the first size back.
        if !self.start_size_checked {
            if let Some(inner) = ctx.input(|i| i.viewport().inner_rect) {
                self.start_size_checked = true;
                let [width, height] = SMALLEST_WINDOW;
                if inner.width() < width || inner.height() < height {
                    let size = Vec2::from(WINDOW_SIZE);
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                }
            }
        }
        self.show_logic();
        // Hiding ended full screen (`WindowCtl::hide`): the picture closes
        // with it, so the window comes back with the list.
        if self.win.hidden.load(Ordering::SeqCst) {
            self.close_viewer();
        }
        while let Ok(cmd) = self.tray_rx.try_recv() {
            match cmd {
                TrayCmd::Show => self.win.show(),
                TrayCmd::TogglePause => {
                    let on = !self.flags.enabled.load(Ordering::SeqCst);
                    self.set_recording(on);
                }
                TrayCmd::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        // Alt+C: a short note, and a badge on the tray icon until the copy
        // it skips (D59).
        if self.flags.skip_asked.swap(false, Ordering::SeqCst) {
            self.skip_next_armed = true;
            let on_screen = self.note_wanted();
            let toast = self.toast_with(t!("toast-skip-next"), Duration::from_secs(2));
            toast.icon = Some(icons::Icon::EyeOff);
            toast.on_screen = on_screen;
        }
        if self.skip_next_armed && !self.flags.ignore_next.load(Ordering::SeqCst) {
            self.skip_next_armed = false;
        }
        let paused = !self.flags.enabled.load(Ordering::SeqCst);
        let look = if self.skip_next_armed {
            TrayLook::SkipNext
        } else if paused {
            TrayLook::Paused
        } else {
            TrayLook::Recording
        };
        if let Some(t) = &mut self.tray {
            t.set_paused(paused);
            t.set_look(look);
        }
        // Opening the window starts at the top: the newest item, or the best
        // match for the search. The next results select it.
        if self.win.opened.swap(false, Ordering::SeqCst) {
            self.keep_typed_name();
            // A text left in the middle of an edit is still there to finish.
            let edited = self.editing_clip.as_ref().map(|(id, _)| *id);
            self.list.selected = edited;
            self.edit_focus = edited.is_some();
            self.dirty = true;
            self.item_menu = None;
            self.menu_by_key = false;
            self.keys_sheet = None;
            self.clear_marks();
            self.whats_new_open = false;
            self.qr_modal = None;
            self.close_viewer();
            // An error from while the window was hidden (such as after starting
            // at sign-in) gets its full time on screen.
            if let Some((_, at)) = &mut self.error {
                *at = Instant::now();
            }
            // Read now, so the main button names it when the window shows.
            let window = self.win.previous.load(Ordering::SeqCst);
            if paste::exists(window) {
                let _ = self.paste_target_name(window);
            }
        }
        if self.start_hidden > 0 {
            self.start_hidden -= 1;
            self.win.hide();
            ctx.request_repaint();
        }
        let (close, minimized) = ctx.input(|i| {
            (
                i.viewport().close_requested(),
                i.viewport().minimized.unwrap_or(false),
            )
        });
        if self.tray.is_some() {
            if close && !self.quitting {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.win.hide();
            }
            // Only the moment of minimising: the window stays minimised while hidden.
            if minimized && !self.was_minimized && !self.win.hidden.load(Ordering::SeqCst) {
                self.win.hide();
            }
        }
        self.was_minimized = minimized;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::Storage as _;

    /// app.ron in memory.
    struct Entries(HashMap<String, String>);

    impl eframe::Storage for Entries {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_string(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }

    /// Minimized, or full screen for a picture, the window keeps the place
    /// and size it had before.
    #[test]
    fn a_minimized_window_keeps_its_place_and_size() {
        let mut storage = Entries(HashMap::new());
        let mut kept = None;
        // What eframe saves before the app's `save`, then what the app leaves.
        let mut save = |entry: &str, is_temporary: bool| {
            storage.set_string(WINDOW_KEY, entry.to_string());
            keep_window_state(&mut storage, is_temporary, &mut kept);
            storage.get_string(WINDOW_KEY).unwrap()
        };
        assert_eq!(save("1040 by 680 at 32,32", false), "1040 by 680 at 32,32");
        assert_eq!(save("0 by 0 at -32000", true), "1040 by 680 at 32,32");
        assert_eq!(save("1200 by 900 at 40,40", false), "1200 by 900 at 40,40");
        assert_eq!(save("full screen", true), "1200 by 900 at 40,40");
    }

    /// What `is_outside_show` says frame after frame, for what the app did
    /// (hidden or not) and what Windows says (shown or not, or unknown).
    fn outside_shows(frames: &[(bool, Option<bool>)]) -> Vec<bool> {
        let mut hide_took_effect = false;
        frames
            .iter()
            .map(|&(is_hidden, is_shown)| {
                is_outside_show(&mut hide_took_effect, is_hidden, is_shown)
            })
            .collect()
    }

    /// The black window: hidden by the app, then shown by something else.
    /// It counts once; the show that follows makes it the app's again.
    #[test]
    fn a_hidden_window_shown_by_windows_counts_as_shown() {
        let frames = [
            (false, Some(true)),
            // The hide is asked for; the window goes at the end of the frame.
            (true, Some(true)),
            (true, Some(false)),
            (true, Some(false)),
            // Another program, or Windows, shows it.
            (true, Some(true)),
            (true, Some(true)),
        ];
        assert_eq!(
            outside_shows(&frames),
            [false, false, false, false, true, false]
        );
    }

    /// A hide asked for between frames (the window shortcut) is still on
    /// the screen in the next frame: that is no show.
    #[test]
    fn a_hide_that_has_not_taken_effect_is_no_outside_show() {
        let frames = [(false, Some(true)), (true, Some(true)), (true, Some(true))];
        assert_eq!(outside_shows(&frames), [false, false, false]);
    }

    /// Shown again by the app, the window forgets the hide; so does a window
    /// started by sign-in during the frames that hide it (counted as not
    /// hidden by the app), while eframe shows it once.
    #[test]
    fn showing_the_window_forgets_the_hide() {
        let frames = [
            (true, Some(false)),
            (false, Some(false)),
            (false, Some(true)),
            (true, Some(true)),
        ];
        assert_eq!(outside_shows(&frames), [false, false, false, false]);
    }

    /// A window that comes back minimised is not on the screen yet; it
    /// counts when it opens.
    #[test]
    fn a_window_shown_minimised_counts_once_it_opens() {
        let frames = [(true, Some(false)), (true, Some(false)), (true, Some(true))];
        assert_eq!(outside_shows(&frames), [false, false, true]);
    }

    /// Where the system can't tell whether the window is shown (Wayland),
    /// nothing counts.
    #[test]
    fn an_unknown_window_never_counts_as_shown() {
        let frames = [(true, None), (true, None), (true, Some(true))];
        assert_eq!(outside_shows(&frames), [false, false, false]);
    }
}
