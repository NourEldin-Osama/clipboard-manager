//! The global shortcuts: registering them with Windows, and Win+V for the
//! quick popup with its Explorer restart (D109).

use std::sync::atomic::AtomicU64;
use std::sync::Mutex;

use global_hotkey::hotkey::Code;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use super::*;

/// Keeps the registrations alive; dropping the manager unregisters them.
pub(super) struct Hotkeys {
    /// Also asked again for Win+V while Explorer holds it (`win_v_logic`).
    manager: GlobalHotKeyManager,
}

/// Where Win+V for the popup stands (D109).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum WinV {
    /// The setting is off.
    Off,
    /// The app holds Win+V.
    Ready,
    /// Explorer still holds Win+V: the app asks for it again at `next`,
    /// often until `fast_until` (just after a restart), then now and then.
    Waiting {
        next: Instant,
        fast_until: Option<Instant>,
    },
    /// Windows' setting couldn't be changed; why, to show in Settings.
    #[cfg_attr(not(windows), allow(dead_code))]
    Failed(String),
}

impl WinV {
    /// Waiting, asking again in a while.
    fn waiting() -> Self {
        WinV::Waiting {
            next: Instant::now() + WIN_V_RETRY,
            fast_until: None,
        }
    }
}

/// How often the app asks for Win+V while Explorer holds it, and how often
/// right after it restarts Explorer.
const WIN_V_RETRY: Duration = Duration::from_secs(30);

const WIN_V_RETRY_FAST: Duration = Duration::from_millis(500);

/// How long the news that Win+V changed hands stays: it comes seconds
/// after the click, while the taskbar comes back, so it stays longer than
/// a short message.
pub(super) const WIN_V_NEWS_FOR: Duration = Duration::from_secs(4);

/// The ids of the registered global shortcuts, `NO_HOTKEY` when one isn't
/// set. The global-hotkey library keeps only the first event handler it is
/// given, so that handler reads the current ids from here.
#[derive(Default)]
pub(super) struct HotkeyIds {
    popup: AtomicU64,
    window: AtomicU64,
    ignore: AtomicU64,
    /// Win+V, which opens the popup too (D109).
    win_v: AtomicU64,
    /// Pastes the next item in order, while items wait.
    order: AtomicU64,
    /// The program in front at each press of `order`, the oldest first,
    /// until the window takes them.
    order_presses: Mutex<Vec<paste::Window>>,
    /// Ctrl+V, while it pastes the newest copy cleaned (D130).
    clean_paste: AtomicU64,
    /// The program in front when `clean_paste` was pressed, until the window
    /// takes it.
    clean_press: Mutex<Option<paste::Window>>,
}

impl HotkeyIds {
    pub(super) fn take_order_presses(&self) -> Vec<paste::Window> {
        std::mem::take(&mut *self.order_presses.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub(super) fn take_clean_press(&self) -> Option<paste::Window> {
        self.clean_press
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
    }
}

const NO_HOTKEY: u64 = u64::MAX;

/// Win+V, which opens the popup when the setting is on (D109).
fn win_v_hotkey() -> HotKey {
    HotKey::new(Some(Modifiers::META), Code::KeyV)
}

/// Ctrl+V, which the app holds while it pastes the newest copy cleaned.
fn paste_hotkey() -> HotKey {
    HotKey::new(Some(Modifiers::CONTROL), Code::KeyV)
}

/// What to show when Windows' list of turned-off Win shortcuts couldn't
/// take the V key.
#[cfg(windows)]
fn win_v_error(e: &anyhow::Error) -> String {
    if e.downcast_ref::<crate::win_v::Full>().is_some() {
        log_error!("error-win-v-full")
    } else {
        log_error!("error-win-v-registry", error = format!("{e:#}"))
    }
}

impl App {
    pub(super) fn register_hotkeys(&mut self, ctx: &egui::Context) {
        let is_order_key_used_twice = self.is_order_key_used_twice();
        self.hotkey.hotkeys = None;
        self.hotkey.paused = false;
        self.hotkey.error = None;
        self.hotkey.conflicts.clear();
        let manager = match GlobalHotKeyManager::new() {
            Ok(m) => m,
            Err(e) => {
                self.hotkey.error = Some(log_error!(
                    "error-hotkeys-unavailable",
                    error = e.to_string()
                ));
                return;
            }
        };
        let mut parse = |s: &str| -> Option<HotKey> {
            if s.trim().is_empty() {
                return None;
            }
            match HotKey::from_str(s) {
                Ok(h) => match manager.register(h) {
                    Ok(()) => Some(h),
                    // Windows refused it: another app (or Windows) holds these keys.
                    Err(global_hotkey::Error::AlreadyRegistered(_)) => {
                        self.hotkey.conflicts.push(s.trim().to_string());
                        self.hotkey.error = Some(log_error!("error-hotkey-taken", keys = s.trim()));
                        None
                    }
                    Err(e) => {
                        self.hotkey.error = Some(log_error!(
                            "error-hotkey-invalid",
                            keys = s.trim(),
                            error = e.to_string()
                        ));
                        None
                    }
                },
                Err(e) => {
                    self.hotkey.error = Some(log_error!(
                        "error-hotkey-invalid",
                        keys = s.trim(),
                        error = e.to_string()
                    ));
                    None
                }
            }
        };
        let popup = parse(&self.cfg.popup_hotkey);
        let window = parse(&self.cfg.window_hotkey);
        let ignore = parse(&self.cfg.ignore_next_hotkey);
        let order = if is_order_key_used_twice {
            None
        } else {
            parse(&self.cfg.paste_order_hotkey)
        };
        let win_v = self.register_win_v(&manager, &[popup, window, ignore, order]);
        let id = |h: Option<HotKey>| h.map_or(NO_HOTKEY, |h| u64::from(h.id()));
        let ids = &self.hotkey.ids;
        ids.popup.store(id(popup), Ordering::SeqCst);
        ids.window.store(id(window), Ordering::SeqCst);
        ids.ignore.store(id(ignore), Ordering::SeqCst);
        ids.win_v.store(id(win_v), Ordering::SeqCst);
        ids.order.store(id(order), Ordering::SeqCst);
        // Registered above only to learn whether another program has it: it
        // stays the other programs' while no items wait.
        match &mut self.order {
            Some(waiting) => waiting.has_key = order.is_some(),
            None => {
                if let Some(Err(e)) = order.map(|key| manager.unregister(key)) {
                    log::warn!("letting go of the paste in order shortcut failed: {e}");
                }
            }
        }
        let (c, flags, focused, win, ids) = (
            ctx.clone(),
            self.flags.clone(),
            self.focused.clone(),
            self.win.clone(),
            self.hotkey.ids.clone(),
        );
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            if e.state() != HotKeyState::Pressed {
                return;
            }
            let pressed = u64::from(e.id());
            if pressed == ids.popup.load(Ordering::SeqCst)
                || pressed == ids.win_v.load(Ordering::SeqCst)
            {
                if win.is_popup_open() && win.popup_focused.load(Ordering::SeqCst) {
                    win.hide();
                } else {
                    win.show_popup(paste::window_in_front());
                }
            } else if pressed == ids.window.load(Ordering::SeqCst) {
                if win.is_popup_open() {
                    win.continue_in_full();
                } else if focused.load(Ordering::SeqCst) && !win.hidden.load(Ordering::SeqCst) {
                    win.hide();
                } else {
                    win.show_over(paste::window_in_front());
                }
            } else if pressed == ids.ignore.load(Ordering::SeqCst) {
                flags.ignore_next.store(true, Ordering::SeqCst);
                flags.skip_asked.store(true, Ordering::SeqCst);
            } else if pressed == ids.order.load(Ordering::SeqCst) {
                paste::keep_menu_closed();
                let mut presses = ids.order_presses.lock().unwrap_or_else(|e| e.into_inner());
                presses.push(paste::window_in_front());
            } else if pressed == ids.clean_paste.load(Ordering::SeqCst) {
                let mut press = ids.clean_press.lock().unwrap_or_else(|e| e.into_inner());
                *press = Some(paste::window_in_front());
            }
            c.request_repaint();
        }));
        self.hotkey.hotkeys = Some(Hotkeys { manager });
        // The manager before this one let go of Ctrl+V with the rest.
        if self.clean_copy.is_some() && !self.hold_ctrl_v(true) {
            self.clean_copy = None;
        }
    }

    /// Takes Ctrl+V from the other programs, or gives it back to them
    /// (`clean_paste`). Returns whether that worked.
    pub(super) fn hold_ctrl_v(&self, hold: bool) -> bool {
        let ids = &self.hotkey.ids;
        ids.clean_paste.store(NO_HOTKEY, Ordering::SeqCst);
        // None while a shortcut is being recorded in Settings.
        let Some(hotkeys) = self.hotkey.hotkeys.as_ref().filter(|_| cfg!(windows)) else {
            return false;
        };
        let key = paste_hotkey();
        let done = if hold {
            hotkeys.manager.register(key)
        } else {
            hotkeys.manager.unregister(key)
        };
        match &done {
            Ok(()) if hold => ids.clean_paste.store(u64::from(key.id()), Ordering::SeqCst),
            Ok(()) => {}
            // Another program may hold it, or a shortcut of the app's own.
            Err(e) => log::warn!("Ctrl+V for the cleaned copy (held: {hold}): {e}"),
        }
        done.is_ok()
    }

    /// Takes the shortcut that pastes in order from the other programs, or
    /// gives it back to them. Returns whether that worked.
    pub(super) fn hold_order_key(&self, hold: bool) -> bool {
        let Some(hotkeys) = &self.hotkey.hotkeys else {
            return false;
        };
        if self.is_order_key_used_twice() {
            return false;
        }
        let Ok(key) = HotKey::from_str(self.cfg.paste_order_hotkey.trim()) else {
            return false;
        };
        let done = if hold {
            hotkeys.manager.register(key)
        } else {
            hotkeys.manager.unregister(key)
        };
        match &done {
            // Another program may have had it when the app started.
            Ok(()) => {
                let id = u64::from(key.id());
                self.hotkey.ids.order.store(id, Ordering::SeqCst);
            }
            Err(e) => log::warn!("the paste in order shortcut (held: {hold}): {e}"),
        }
        done.is_ok()
    }

    /// The shortcut that pastes in order has the keys of another shortcut
    /// of the app's, which keeps them. Settings says so beside both.
    pub(super) fn is_order_key_used_twice(&self) -> bool {
        let key = |keys: &str| HotKey::from_str(keys.trim()).ok().map(|key| key.id());
        let order = key(&self.cfg.paste_order_hotkey);
        let others = [
            &self.cfg.popup_hotkey,
            &self.cfg.window_hotkey,
            &self.cfg.ignore_next_hotkey,
        ];
        order.is_some() && others.into_iter().any(|keys| key(keys) == order)
    }

    /// Registers Win+V for the popup while the setting is on (D109). While
    /// Explorer still holds it, the app waits and asks again (`win_v_logic`).
    /// `taken` are the app's other shortcuts, just registered.
    fn register_win_v(
        &mut self,
        manager: &GlobalHotKeyManager,
        taken: &[Option<HotKey>],
    ) -> Option<HotKey> {
        if !self.cfg.win_v || !cfg!(windows) {
            self.hotkey.win_v = WinV::Off;
            return None;
        }
        // Windows' list couldn't be changed: Win+V stays Explorer's.
        if matches!(self.hotkey.win_v, WinV::Failed(_)) {
            return None;
        }
        let key = win_v_hotkey();
        // One of the app's own shortcuts is Win+V already.
        if taken.iter().flatten().any(|h| h.id() == key.id()) {
            self.hotkey.win_v = WinV::Ready;
            return None;
        }
        match manager.register(key) {
            Ok(()) => {
                self.hotkey.win_v = WinV::Ready;
                Some(key)
            }
            Err(e) => {
                if !matches!(e, global_hotkey::Error::AlreadyRegistered(_)) {
                    log::warn!("registering Win+V failed: {e}");
                }
                // A wait that a restart sped up keeps its pace.
                if !matches!(self.hotkey.win_v, WinV::Waiting { .. }) {
                    self.hotkey.win_v = WinV::waiting();
                }
                None
            }
        }
    }

    /// While Explorer holds Win+V, asks Windows for it again: often right
    /// after a restart, then every 30 seconds. Runs in every frame.
    pub(crate) fn win_v_logic(&mut self, ctx: &egui::Context) {
        let WinV::Waiting { next, fast_until } = self.hotkey.win_v else {
            return;
        };
        let now = Instant::now();
        if now < next {
            ctx.request_repaint_after(next - now);
            return;
        }
        // None while a shortcut is being recorded; asked again after that.
        let Some(hotkeys) = &self.hotkey.hotkeys else {
            return;
        };
        let key = win_v_hotkey();
        if hotkeys.manager.register(key).is_ok() {
            self.hotkey
                .ids
                .win_v
                .store(u64::from(key.id()), Ordering::SeqCst);
            self.hotkey.win_v = WinV::Ready;
            self.toast_for(t!("toast-win-v-ready"), WIN_V_NEWS_FOR);
            return;
        }
        let fast_until = fast_until.filter(|until| now < *until);
        let wait = if fast_until.is_some() {
            WIN_V_RETRY_FAST
        } else {
            WIN_V_RETRY
        };
        self.hotkey.win_v = WinV::Waiting {
            next: now + wait,
            fast_until,
        };
        ctx.request_repaint_after(wait);
    }

    /// At start: Windows' list matches the setting again (D109). A Windows
    /// update or another app may have taken the V out, and a V the app
    /// added for a setting since turned off goes back to Windows.
    #[cfg(windows)]
    pub(super) fn check_win_v(&mut self) {
        if self.cfg.win_v {
            if let Err(e) = crate::win_v::claim() {
                self.hotkey.win_v = WinV::Failed(win_v_error(&e));
            }
        } else if crate::win_v::has_marker() {
            match crate::win_v::give_back() {
                Ok(_) => log::info!("gave Win+V back to Windows: the setting is off"),
                Err(e) => log::warn!("giving Win+V back to Windows failed: {e:#}"),
            }
        }
    }

    /// The setting changed in Settings (D109): Windows' list follows, then
    /// the shortcuts, and the app offers to restart Explorer when that is
    /// all that's left.
    #[cfg(windows)]
    pub(crate) fn switch_win_v(&mut self, ctx: &egui::Context) {
        if self.cfg.win_v {
            self.hotkey.win_v = WinV::Off;
            if let Err(e) = crate::win_v::claim() {
                self.set_error(win_v_error(&e));
                self.cfg.win_v = false;
                self.save_config();
                return;
            }
            self.register_hotkeys(ctx);
            match self.hotkey.win_v {
                WinV::Ready => self.toast_for(t!("toast-win-v-ready"), WIN_V_NEWS_FOR),
                WinV::Waiting { .. } => self.ask_to_restart_explorer(true, true),
                _ => {}
            }
        } else {
            // Win+V is let go first, so the restarted Explorer can take it.
            self.register_hotkeys(ctx);
            match crate::win_v::give_back() {
                Ok(true) => self.ask_to_restart_explorer(false, true),
                Ok(false) => {}
                Err(e) => {
                    self.set_error(log_error!("error-win-v-registry", error = format!("{e:#}")))
                }
            }
        }
    }

    /// Offers to restart Explorer, which then reads Windows' list again:
    /// for Win+V to open the popup (`on`), or to give it back to Windows.
    /// Right after a change in Settings it is a question that waits for its
    /// answer; at start, a message with a button.
    pub(super) fn ask_to_restart_explorer(&mut self, on: bool, question: bool) {
        let text = if on {
            t!("toast-win-v-restart-question")
        } else {
            t!("toast-win-v-give-back-question")
        };
        let toast = self.toast_with(text, Duration::from_secs(15));
        toast.action = Some((t!("toast-win-v-restart"), Command::RestartExplorer));
        if question {
            toast.how_long = Duration::MAX;
            toast.question = Some(view::Question {
                in_popup: false,
                focus: false,
            });
        }
    }

    /// Restarts Explorer through the helper (D109), and asks for Win+V
    /// often meanwhile.
    #[cfg(windows)]
    pub(super) fn restart_explorer(&mut self) {
        if self.hotkey.explorer_restarting {
            return;
        }
        self.hotkey.explorer_restarting = true;
        self.toast(t!("toast-win-v-restarting"));
        self.background.restart_explorer();
        if let WinV::Waiting { .. } = self.hotkey.win_v {
            let now = Instant::now();
            self.hotkey.win_v = WinV::Waiting {
                next: now,
                fast_until: Some(now + Duration::from_secs(30)),
            };
        }
    }
}
