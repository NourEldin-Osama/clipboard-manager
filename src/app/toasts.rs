//! The messages at the bottom of the window (D55): what one holds, how long
//! it stays, and which one goes when a new one needs its place.

use super::*;

/// A short message at the bottom of the window (D55), with an optional
/// button. Up to three show at once, the newest in front.
pub(super) struct Toast {
    pub(super) text: String,
    /// A second, quieter line.
    pub(super) detail: Option<String>,
    pub(super) icon: Option<icons::Icon>,
    /// The icon's color when it isn't the usual one of the icon
    /// (`messages::icon_color`): a tag's own.
    pub(super) icon_color: Option<Color32>,
    /// How long it shows. Its time runs only while a window shows it and
    /// the pointer is not on the messages.
    pub(super) how_long: Duration,
    pub(super) shown_for: Duration,
    /// The button's text and what it does.
    pub(super) action: Option<(String, Command)>,
    /// The keys that do the same as the button, shown in it.
    pub(super) keys: Option<String>,
    /// The whole text of a copy that wasn't saved, shown while Show is held.
    pub(super) secret: Option<String>,
    /// Shown in the note at the screen's corner, not in the window (D56).
    pub(super) on_screen: bool,
    /// Drawn in the window at least once: it has slid in.
    pub(super) drawn: bool,
    /// Tells the messages apart, for egui.
    pub(super) id: u64,
    /// When a window last showed it: a held-back copy's text leaves memory
    /// a minute after that (`forget_unseen_secret`).
    pub(super) seen_at: Instant,
    /// Makes this the update's message (D65): its text, buttons and progress
    /// follow `App::update`, and it lasts until the update is done or closed.
    pub(super) update: Option<view::UpdateParts>,
    /// Makes this a question that waits for its answer: its button, or
    /// Cancel, Esc or its window closing, which answer no.
    pub(super) question: Option<view::Question>,
}

impl Toast {
    /// A newer message may push it out: not the update's, not a question
    /// waiting for its answer, and not one that stays until it is closed.
    fn can_be_pushed_out(&self) -> bool {
        self.update.is_none() && self.question.is_none() && self.how_long != Duration::MAX
    }

    /// The popup leaves it out: it is about an update of the app.
    pub(super) fn belongs_to_full_window(&self) -> bool {
        self.update.is_some() || matches!(self.action, Some((_, Command::ShowWhatsNew)))
    }

    /// The full window shows it, or the popup when `in_popup`: a message on
    /// the screen's corner shows in the note instead, and a question only in
    /// the window that asked it.
    pub(super) fn shows_in(&self, in_popup: bool) -> bool {
        !self.on_screen
            && !(in_popup && self.belongs_to_full_window())
            && self
                .question
                .as_ref()
                .is_none_or(|q| q.in_popup == in_popup)
    }

    /// It holds the text of a copy that wasn't saved: for Show, or in its
    /// Save anyway.
    fn holds_secret(&self) -> bool {
        self.secret.is_some() || matches!(self.action, Some((_, Command::SaveSkipped(_))))
    }

    /// The number of the delete its button brings back, if it has one.
    pub(super) fn undoes(&self) -> Option<u64> {
        match self.action {
            Some((_, Command::UndoDelete(number))) => Some(number),
            _ => None,
        }
    }
}

/// How long a "Not saved" message keeps the copy's text while no window
/// shows it (D57). Its own time waits meanwhile, which could be hours.
const SECRET_UNSEEN_FOR: Duration = Duration::from_secs(60);

/// Lets go of the copy's text that `toast` holds once no window showed it
/// for `SECRET_UNSEEN_FOR` up to `now`; the message stays, without Show and
/// Save anyway. `seen`: a window shows it now. Returns how long it may keep
/// the text from now on, if it holds any.
fn forget_unseen_secret(toast: &mut Toast, now: Instant, seen: bool) -> Option<Duration> {
    if !toast.holds_secret() {
        return None;
    }
    if now.saturating_duration_since(toast.seen_at) >= SECRET_UNSEEN_FOR {
        toast.secret = None;
        toast.action = None;
        return None;
    }
    if seen {
        toast.seen_at = now;
    }
    Some(SECRET_UNSEEN_FOR.saturating_sub(now.saturating_duration_since(toast.seen_at)))
}

/// How long a message without a button shows: a word or two at a glance, a
/// sentence as long as a message that names a key.
fn message_time(text: &str) -> Duration {
    if text.split_whitespace().count() > 2 {
        KEY_HINT_FOR
    } else {
        SHORT_MESSAGE_FOR
    }
}

/// At most this many messages show at once; a newer one pushes out the
/// oldest that may go (`Toast::can_be_pushed_out`). When none may, the new
/// one shows too.
pub(super) const MAX_TOASTS: usize = 3;

/// The message a new one pushes out, if the stack is full.
fn toast_to_push_out(toasts: &[Toast]) -> Option<usize> {
    if toasts.len() < MAX_TOASTS {
        return None;
    }
    toasts.iter().position(Toast::can_be_pushed_out)
}

/// How long the message after a delete shows. Its delete can be undone
/// for longer (`undo::UNDO_WINDOW`).
pub(super) const DELETED_MESSAGE_FOR: Duration = Duration::from_secs(8);

/// How long a message that names a key stays.
pub(super) const KEY_HINT_FOR: Duration = Duration::from_secs(4);

/// How long a message of one or two words stays.
const SHORT_MESSAGE_FOR: Duration = Duration::from_millis(1400);

/// The messages showing, the newest last, and what runs their time.
#[derive(Default)]
pub(super) struct Messages {
    pub(super) list: Vec<Toast>,
    /// The number the newest message got.
    newest_id: u64,
    /// The pointer is on the stack in the window: their time stops.
    pub(super) hovered: bool,
    /// The pointer is on the note on the screen: its message's time stops.
    pub(super) note_hovered: bool,
    /// When the time last ran.
    last_tick: Option<Instant>,
}

/// What a step of the messages' time leaves the app to do.
struct Ticked {
    /// The time that ran for what the window shows under no pointer: the
    /// deletes that can still be undone wait as long.
    window_time: Duration,
    /// When to look again, to let go of a held-back copy nobody saw.
    forget_secret_in: Option<Duration>,
    /// Something shows a message, so its time needs more frames. Read
    /// before the app lets go of the deletes whose time is up.
    is_showing: bool,
}

impl Messages {
    /// Adds a message in front of the others, to be given a button or a
    /// second line. With three showing, the oldest that may go goes, never
    /// the update's or a question; a delete it could undo stays in the undo
    /// history for Ctrl+Z.
    fn push(&mut self, text: String, how_long: Duration) -> &mut Toast {
        if let Some(at) = toast_to_push_out(&self.list) {
            self.list.remove(at);
        }
        self.newest_id += 1;
        self.list.push(Toast {
            text,
            detail: None,
            icon: None,
            icon_color: None,
            how_long,
            shown_for: Duration::ZERO,
            action: None,
            keys: None,
            secret: None,
            on_screen: false,
            drawn: false,
            id: self.newest_id,
            seen_at: Instant::now(),
            update: None,
            question: None,
        });
        self.list.last_mut().expect("a message was just added")
    }

    /// Runs the messages' time up to `now`: only while something shows
    /// them (`shown` for the window, the note for its own message) and the
    /// pointer is not on them. A message whose time is up goes.
    fn tick(&mut self, now: Instant, shown: bool) -> Ticked {
        let last = self.last_tick.replace(now);
        let step = last.map_or(Duration::ZERO, |last| now - last);
        // A note on the screen shows its message while the window doesn't.
        let forget_secret_in = self
            .list
            .iter_mut()
            .filter_map(|toast| forget_unseen_secret(toast, now, shown || toast.on_screen))
            .min();
        // A long gap means no window drew meanwhile: that time doesn't count.
        let step = if step < Duration::from_secs(1) {
            step
        } else {
            Duration::ZERO
        };
        let window_runs = shown && !self.hovered;
        for toast in &mut self.list {
            let runs = if toast.on_screen {
                !self.note_hovered
            } else {
                window_runs
            };
            if runs {
                toast.shown_for += step;
            }
        }
        self.list.retain(|t| t.shown_for < t.how_long);
        Ticked {
            window_time: if window_runs { step } else { Duration::ZERO },
            forget_secret_in,
            is_showing: shown || self.list.iter().any(|t| t.on_screen),
        }
    }
}

impl App {
    /// Closes every message this window shows (the popup when `in_popup`),
    /// as the close button of each does: a question is answered no, the
    /// update's message comes back at the update's next step, and a delete
    /// can still be undone with Ctrl+Z. Whether there were any.
    pub(super) fn close_messages(&mut self, in_popup: bool) -> bool {
        self.close_messages_where(|toast| toast.shows_in(in_popup))
    }

    /// Closes the messages waiting for the note on the screen, too.
    pub(super) fn close_screen_messages(&mut self) {
        self.close_messages_where(|toast| toast.on_screen);
    }

    fn close_messages_where(&mut self, closing: impl Fn(&Toast) -> bool) -> bool {
        let list = &mut self.messages.list;
        let before = list.len();
        let has_question = list.iter().any(|t| closing(t) && t.question.is_some());
        self.update_hidden |= list.iter().any(|t| closing(t) && t.update.is_some());
        list.retain(|toast| !closing(toast));
        // Typing goes to the search field again, as after its Cancel.
        if has_question {
            self.focus_search.store(true, Ordering::SeqCst);
        }
        list.len() < before
    }

    pub(super) fn toast(&mut self, s: impl Into<String>) {
        let text = s.into();
        let how_long = message_time(&text);
        self.toast_for(text, how_long);
    }

    /// `toast` with an icon that tells what happened before it is read.
    pub(super) fn toast_icon(&mut self, icon: icons::Icon, s: impl Into<String>) -> &mut Toast {
        let text = s.into();
        let how_long = message_time(&text);
        let toast = self.toast_with(text, how_long);
        toast.icon = Some(icon);
        toast
    }

    pub(super) fn toast_for(&mut self, s: impl Into<String>, how_long: Duration) {
        self.toast_with(s, how_long);
    }

    /// Adds a message in front of the others (`Messages::push`), to be
    /// given a button or a second line.
    pub(super) fn toast_with(&mut self, s: impl Into<String>, how_long: Duration) -> &mut Toast {
        self.messages.push(s.into(), how_long)
    }

    /// Runs the messages' time: only while a window shows them and the
    /// pointer is not on them. A message whose time is up goes. The time in
    /// which a delete can be undone runs the same way, also after its
    /// message is gone; when it is over, the delete becomes final.
    pub(super) fn tick_toasts(&mut self, ctx: &egui::Context, shown: bool) {
        let nothing_waits = self.messages.list.is_empty() && self.undo_history.is_empty();
        let ticked = self.messages.tick(Instant::now(), shown);
        if nothing_waits {
            return;
        }
        if let Some(wait) = ticked.forget_secret_in {
            ctx.request_repaint_after(wait);
        }
        self.undo_history.tick(ticked.window_time);
        self.finish_expired_deletes();
        if ticked.is_showing {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A message of `how_long`, as `Messages::push` makes it.
    fn message(id: u64, how_long: Duration) -> Toast {
        Toast {
            text: format!("message {id}"),
            detail: None,
            icon: None,
            icon_color: None,
            how_long,
            shown_for: Duration::ZERO,
            action: None,
            keys: None,
            secret: None,
            on_screen: false,
            drawn: false,
            id,
            seen_at: Instant::now(),
            update: None,
            question: None,
        }
    }

    /// A held-back copy's text stays while a window shows its message, and
    /// leaves memory after a minute that none did; the message stays.
    #[test]
    fn a_held_back_copy_leaves_memory_a_minute_after_it_was_last_seen() {
        let start = Instant::now();
        let mut toast = message(1, Duration::from_secs(8));
        toast.seen_at = start;
        toast.secret = Some("hunter2".into());
        let later = |seconds| start + Duration::from_secs(seconds);
        assert_eq!(
            forget_unseen_secret(&mut toast, later(50), true),
            Some(SECRET_UNSEEN_FOR)
        );
        assert_eq!(
            forget_unseen_secret(&mut toast, later(100), false),
            Some(Duration::from_secs(10)),
            "seen 50 seconds ago"
        );
        assert_eq!(forget_unseen_secret(&mut toast, later(110), true), None);
        assert!(toast.secret.is_none() && !toast.holds_secret());
        assert_eq!(
            forget_unseen_secret(&mut message(2, Duration::MAX), later(999), false),
            None
        );
    }

    /// A message's four seconds run only while the window shows it and the
    /// pointer is off the stack; the deletes that can be undone wait as long.
    #[test]
    fn a_message_s_time_runs_only_while_it_shows_under_no_pointer() {
        let start = Instant::now();
        let at = |tenths: u64| start + Duration::from_millis(tenths * 100);
        let mut messages = Messages::default();
        messages.push("Copied".into(), Duration::from_secs(4));
        let first = messages.tick(at(0), true);
        assert_eq!(first.window_time, Duration::ZERO, "no step before it");

        let shown = messages.tick(at(5), true);
        assert_eq!(shown.window_time, Duration::from_millis(500));
        assert!(shown.is_showing);

        let hidden = messages.tick(at(10), false);
        assert_eq!(hidden.window_time, Duration::ZERO);
        assert!(!hidden.is_showing, "nothing shows it: no frames needed");

        messages.hovered = true;
        let under_pointer = messages.tick(at(15), true);
        assert_eq!(under_pointer.window_time, Duration::ZERO);
        assert_eq!(messages.list[0].shown_for, Duration::from_millis(500));
    }

    /// A step of a second or more means no window drew meanwhile (the PC
    /// slept, the window was hidden): the message still gets its full time.
    #[test]
    fn a_long_gap_takes_nothing_from_a_message_s_time() {
        let start = Instant::now();
        let mut messages = Messages::default();
        messages.push("Copied".into(), Duration::from_secs(4));
        messages.tick(start, true);
        let after_sleep = messages.tick(start + Duration::from_secs(60), true);
        assert_eq!(after_sleep.window_time, Duration::ZERO);
        assert_eq!(messages.list[0].shown_for, Duration::ZERO);
    }

    /// A message goes when its time is up, and the others stay.
    #[test]
    fn a_message_goes_when_its_time_is_up() {
        let start = Instant::now();
        let at = |tenths: u64| start + Duration::from_millis(tenths * 100);
        let mut messages = Messages::default();
        messages.push("Copied".into(), Duration::from_millis(900));
        messages.push("Deleted 3".into(), Duration::from_secs(8));
        for tenths in 0..=10 {
            messages.tick(at(tenths), true);
        }
        let left: Vec<&str> = messages.list.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(left, ["Deleted 3"]);
    }

    /// The note on the screen shows its message while the window is hidden:
    /// its time runs then, and stops only under the pointer on the note.
    #[test]
    fn a_note_s_message_runs_while_the_window_is_hidden() {
        let start = Instant::now();
        let at = |tenths: u64| start + Duration::from_millis(tenths * 100);
        let mut messages = Messages::default();
        messages
            .push("Copied".into(), Duration::from_secs(4))
            .on_screen = true;
        messages.tick(at(0), false);
        let hidden = messages.tick(at(5), false);
        assert!(hidden.is_showing, "the note needs frames for its time");
        assert_eq!(hidden.window_time, Duration::ZERO);
        assert_eq!(messages.list[0].shown_for, Duration::from_millis(500));

        // The pointer on the stack in the window is not on the note.
        messages.hovered = true;
        messages.tick(at(10), true);
        assert_eq!(messages.list[0].shown_for, Duration::from_secs(1));

        messages.note_hovered = true;
        messages.tick(at(15), false);
        assert_eq!(messages.list[0].shown_for, Duration::from_secs(1));
    }

    /// Each message gets the next number, also after an older one left, so
    /// the window never takes a new message for one it already drew.
    #[test]
    fn each_message_gets_its_own_number() {
        let mut messages = Messages::default();
        let first = messages.push("Copied".into(), Duration::from_secs(4)).id;
        messages.list.clear();
        let second = messages.push("Copied".into(), Duration::from_secs(4)).id;
        assert_ne!(first, second);
    }

    /// One or two words show for a glance; a sentence as long as a message
    /// that names a key.
    #[test]
    fn a_sentence_shows_longer_than_a_word_or_two() {
        assert_eq!(message_time("Copied"), SHORT_MESSAGE_FOR);
        assert_eq!(message_time("Deleted 3"), SHORT_MESSAGE_FOR);
        assert_eq!(
            message_time("Pictures can't be copied together"),
            KEY_HINT_FOR
        );
    }

    /// The popup shows no news of an update, only what the user did in it.
    #[test]
    fn news_of_an_update_belongs_to_the_full_window() {
        let timed = Duration::from_secs(2);
        let mut update = message(1, Duration::MAX);
        update.update = Some(view::UpdateParts::default());
        let mut updated = message(2, timed);
        updated.action = Some(("What's new".into(), Command::ShowWhatsNew));
        let mut deleted = message(3, timed);
        deleted.action = Some(("Undo".into(), Command::UndoDelete(1)));
        assert!(update.belongs_to_full_window());
        assert!(updated.belongs_to_full_window());
        assert!(!deleted.belongs_to_full_window());
        assert!(!message(4, timed).belongs_to_full_window());
    }

    /// A full stack pushes out its oldest timed message, never the
    /// update's, a question or one that stays until it is closed; when none
    /// may go, nothing does.
    #[test]
    fn a_new_message_pushes_out_the_oldest_that_may_go() {
        let timed = Duration::from_secs(2);
        let mut update = message(1, Duration::MAX);
        update.update = Some(view::UpdateParts::default());
        let mut question = message(2, Duration::MAX);
        question.question = Some(view::Question {
            in_popup: false,
            focus: false,
        });
        let stays = message(3, Duration::MAX);
        let mut toasts = vec![update, question, stays];
        assert_eq!(toast_to_push_out(&toasts), None);
        toasts.push(message(4, timed));
        assert_eq!(toast_to_push_out(&toasts), Some(3));
        let not_full = vec![message(5, timed), message(6, timed)];
        assert_eq!(toast_to_push_out(&not_full), None);
        let full = vec![message(7, timed), message(8, timed), message(9, timed)];
        assert_eq!(toast_to_push_out(&full), Some(0));
    }
}
