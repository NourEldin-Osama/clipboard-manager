//! Paste in order: items selected together wait in a small window over the
//! other programs (`view/order_window.rs`), and each press of one shortcut
//! pastes the next of them, as into the fields of a form. The shortcut
//! belongs to the app only while items wait; the rest of the time it is the
//! other programs' own.

use super::*;

/// How long the window stays once everything is pasted, and when the last
/// item still needs the user's own Ctrl+V.
const DONE_FOR: Duration = Duration::from_millis(1800);
const COPIED_FOR: Duration = Duration::from_secs(8);

/// The program gets this long to read an item off the clipboard before the
/// next one takes its place there.
const READ_WITHIN: Duration = Duration::from_millis(200);

/// The items waiting to be pasted one after another.
pub(super) struct PasteOrder {
    pub(super) ids: Vec<u64>,
    /// The place of the item the shortcut pastes next.
    pub(super) next: usize,
    /// The shortcut is the app's while the items wait. Without it, a click
    /// on an item still pastes it.
    pub(super) has_key: bool,
    /// Items that were copied but couldn't be pasted into the program: the
    /// window says so, and how to paste them.
    only_copied: Vec<u64>,
    /// Since when every item is pasted; the window goes a little later.
    done_at: Option<Instant>,
    /// Where the window is, in points, from when it appeared.
    pub(super) at: Option<egui::Pos2>,
    /// The user put the window there themselves.
    pub(super) is_moved: bool,
    /// While the window is dragged: from its corner to the pointer.
    pub(super) grip: Option<Vec2>,
    /// The window, as Windows' handle for it, once found.
    pub(super) window_handle: Option<isize>,
}

impl PasteOrder {
    fn new(ids: Vec<u64>) -> Self {
        Self {
            ids,
            next: 0,
            has_key: false,
            only_copied: Vec::new(),
            done_at: None,
            at: None,
            is_moved: false,
            grip: None,
            window_handle: None,
        }
    }

    /// The item at `place` is pasted now; the one after it is next.
    fn take(&mut self, place: usize) -> Option<u64> {
        let id = *self.ids.get(place)?;
        self.next = place + 1;
        self.only_copied.retain(|other| *other != id);
        Some(id)
    }

    /// The item at `place` was copied, and waits for the user's own Ctrl+V.
    pub(super) fn is_only_copied(&self, place: usize) -> bool {
        let id = self.ids.get(place);
        id.is_some_and(|id| self.only_copied.contains(id))
    }

    /// The item before the next one is on the clipboard but not pasted.
    pub(super) fn waits_for_paste(&self) -> bool {
        self.next > 0 && self.is_only_copied(self.next - 1)
    }

    /// Every item is pasted.
    pub(super) fn is_done(&self) -> bool {
        self.next >= self.ids.len()
    }

    /// Items deleted meanwhile leave, and the next one stays the next.
    fn keep(&mut self, is_there: impl Fn(u64) -> bool) {
        let gone_before = self.ids[..self.next.min(self.ids.len())]
            .iter()
            .filter(|id| !is_there(**id))
            .count();
        self.next -= gone_before;
        self.ids.retain(|id| is_there(*id));
    }
}

/// What became of an item that was copied to be pasted in order.
pub(super) enum InOrder {
    Pasted,
    /// Windows doesn't let this app press keys in that program.
    OutOfReach,
    Failed,
}

impl App {
    /// Lets `ids` wait to be pasted one after another, and leaves the
    /// screen to the program they go to.
    pub(super) fn start_paste_order(&mut self, ids: Vec<u64>) {
        self.end_paste_order();
        let mut order = PasteOrder::new(ids);
        order.has_key = self.hold_order_key(true);
        log::info!("{} items wait to be pasted in order", order.ids.len());
        self.order = Some(order);
        // The note, if one shows, makes room for the window.
        self.note.at = None;
        self.clear_marks();
        self.win.hide();
    }

    /// The shortcut was pressed in the app itself while items wait: the ones
    /// selected in the full window now take their place.
    fn start_paste_order_again(&mut self) {
        let is_in_list = self.focused.load(Ordering::SeqCst) && self.settings.draft.is_none();
        let ids = self.group_as_selected();
        if is_in_list && !ids.is_empty() {
            self.start_paste_order(ids);
        }
    }

    /// The items stop waiting: the window goes, and the shortcut is the
    /// other programs' again.
    pub(super) fn end_paste_order(&mut self) {
        let Some(order) = self.order.take() else {
            return;
        };
        // Without it, the keys may be another shortcut of the app's.
        if order.has_key {
            self.hold_order_key(false);
        }
        self.note.at = None;
    }

    /// Pastes the items asked for by the shortcut, and ends once they are
    /// all pasted. Runs in every frame, also while the window is hidden.
    pub(super) fn paste_order_logic(&mut self, ctx: &egui::Context) {
        for target in self.hotkey.ids.take_order_presses() {
            if target == paste::NO_WINDOW {
                self.start_paste_order_again();
            } else if let Some(next) = self.order.as_ref().map(|order| order.next) {
                self.paste_from_order(next, target);
            }
        }
        let library = &self.library;
        let Some(order) = &mut self.order else {
            return;
        };
        order.keep(|id| library.get(id).is_some());
        if order.ids.is_empty() {
            self.end_paste_order();
            return;
        }
        if !order.is_done() {
            order.done_at = None;
            return;
        }
        let now = Instant::now();
        let stays_for = if order.waits_for_paste() {
            COPIED_FOR
        } else {
            DONE_FOR
        };
        let shown_since = *order.done_at.get_or_insert(now);
        let closes_at = shown_since + stays_for;
        if now >= closes_at {
            self.end_paste_order();
        } else {
            ctx.request_repaint_after(closes_at - now);
        }
    }

    /// Pastes the item at `place` into the program `target`, after those
    /// asked for before it.
    pub(super) fn paste_from_order(&mut self, place: usize, target: paste::Window) {
        let Some(id) = self.order.as_mut().and_then(|order| order.take(place)) else {
            return;
        };
        let Some(write) = self.write_item(id, Paste::Yes) else {
            return;
        };
        // The app presses Ctrl+V itself.
        self.leave_ctrl_v();
        self.background.run(move || {
            let outcome = write().map(|()| {
                if paste::is_out_of_reach(target) {
                    return InOrder::OutOfReach;
                }
                let pasted = paste::paste_into(target);
                std::thread::sleep(READ_WITHIN);
                match pasted {
                    Ok(()) => InOrder::Pasted,
                    Err(e) => {
                        log::warn!("pasting in order failed, the item is copied: {e:#}");
                        InOrder::Failed
                    }
                }
            });
            Done::CopiedInOrder { id, outcome }
        });
    }

    /// An item of the order was pasted, or only copied; then the window says
    /// so, and a message says why, on the screen while notes are on.
    pub(super) fn finish_in_order(&mut self, id: u64, outcome: Result<InOrder, CopyError>) {
        let outcome = match outcome {
            Ok(outcome) => outcome,
            Err(e) => {
                // It never got to the clipboard: it is next again.
                if let Some(order) = &mut self.order {
                    let place = order.ids.iter().position(|other| *other == id);
                    order.next = place.unwrap_or(order.next);
                }
                return self.copy_failed(e);
            }
        };
        if let Err(e) = self.library.record_use(id) {
            self.set_error(log_error!("error-saving-item", error = e.to_string()));
        }
        self.dirty = true;
        let text = match outcome {
            InOrder::Pasted => return self.tick_pasted(),
            InOrder::OutOfReach => t!("toast-copied-admin"),
            InOrder::Failed => t!("toast-paste-failed"),
        };
        if let Some(order) = &mut self.order {
            order.only_copied.push(id);
        }
        let on_screen = self.note_wanted();
        self.toast_with(text, Duration::from_secs(8)).on_screen = on_screen;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_are_pasted_one_after_another() {
        let mut order = PasteOrder::new(vec![7, 8, 9]);
        assert_eq!(order.take(order.next), Some(7));
        assert_eq!(order.take(order.next), Some(8));
        assert!(!order.is_done());
        assert_eq!(order.take(order.next), Some(9));
        assert!(order.is_done());
        assert_eq!(order.take(order.next), None, "nothing is left");
        // A click goes back to one, and on from there.
        assert_eq!(order.take(0), Some(7));
        assert_eq!(order.take(order.next), Some(8));
    }

    /// An item that couldn't be pasted says so until it is asked for again.
    #[test]
    fn an_item_only_copied_waits_for_the_users_paste() {
        let mut order = PasteOrder::new(vec![7, 8]);
        order.take(0);
        assert!(!order.waits_for_paste());
        order.only_copied.push(7);
        assert!(order.waits_for_paste());
        assert!(order.is_only_copied(0) && !order.is_only_copied(1));
        order.take(1);
        assert!(!order.waits_for_paste(), "the one after it was pasted");
        order.take(0);
        assert!(!order.is_only_copied(0), "it is tried again");
    }

    #[test]
    fn a_deleted_item_leaves_and_the_next_one_stays() {
        let mut order = PasteOrder::new(vec![1, 2, 3, 4]);
        order.take(0);
        order.take(1);
        order.keep(|id| id != 1);
        assert_eq!(order.ids[order.next], 3, "a pasted one was deleted");
        order.keep(|id| id != 3);
        assert_eq!(order.ids[order.next], 4, "the next one was deleted");
        order.keep(|id| id != 4);
        assert!(order.is_done());
    }
}
