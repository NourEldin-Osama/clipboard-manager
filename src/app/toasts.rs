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
    pub(super) fn can_be_pushed_out(&self) -> bool {
        self.update.is_none() && self.question.is_none() && self.how_long != Duration::MAX
    }

    /// It holds the text of a copy that wasn't saved: for Show, or in its
    /// Save anyway.
    pub(super) fn holds_secret(&self) -> bool {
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
pub(super) const SECRET_UNSEEN_FOR: Duration = Duration::from_secs(60);

/// Lets go of the copy's text that `toast` holds once no window showed it
/// for `SECRET_UNSEEN_FOR` up to `now`; the message stays, without Show and
/// Save anyway. `seen`: a window shows it now. Returns how long it may keep
/// the text from now on, if it holds any.
pub(super) fn forget_unseen_secret(
    toast: &mut Toast,
    now: Instant,
    seen: bool,
) -> Option<Duration> {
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
pub(super) fn message_time(text: &str) -> Duration {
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
pub(super) fn toast_to_push_out(toasts: &[Toast]) -> Option<usize> {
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
pub(super) const SHORT_MESSAGE_FOR: Duration = Duration::from_millis(1400);

impl App {
    pub(super) fn toast(&mut self, s: impl Into<String>) {
        let text = s.into();
        let how_long = message_time(&text);
        self.toast_for(text, how_long);
    }

    pub(super) fn toast_for(&mut self, s: impl Into<String>, how_long: Duration) {
        self.toast_with(s, how_long);
    }

    /// Adds a message in front of the others, to be given a button or a
    /// second line. With three showing, the oldest that may go goes, never
    /// the update's or a question; a delete it could undo stays in the undo
    /// history for Ctrl+Z.
    pub(super) fn toast_with(&mut self, s: impl Into<String>, how_long: Duration) -> &mut Toast {
        if let Some(at) = toast_to_push_out(&self.toasts) {
            self.toasts.remove(at);
        }
        self.toast_seq += 1;
        self.toasts.push(Toast {
            text: s.into(),
            detail: None,
            icon: None,
            how_long,
            shown_for: Duration::ZERO,
            action: None,
            keys: None,
            secret: None,
            on_screen: false,
            drawn: false,
            id: self.toast_seq,
            seen_at: Instant::now(),
            update: None,
            question: None,
        });
        self.toasts.last_mut().expect("a message was just added")
    }

    /// Runs the messages' time: only while a window shows them and the
    /// pointer is not on them. A message whose time is up goes. The time in
    /// which a delete can be undone runs the same way, also after its
    /// message is gone; when it is over, the delete becomes final.
    pub(super) fn tick_toasts(&mut self, ctx: &egui::Context, shown: bool) {
        let now = Instant::now();
        let last = self.toasts_tick.replace(now);
        if self.toasts.is_empty() && self.undo_history.is_empty() {
            return;
        }
        let step = last.map_or(Duration::ZERO, |last| now - last);
        // A note on the screen shows its message while the window doesn't.
        let keep_secret_for = self
            .toasts
            .iter_mut()
            .filter_map(|toast| forget_unseen_secret(toast, now, shown || toast.on_screen))
            .min();
        if let Some(wait) = keep_secret_for {
            ctx.request_repaint_after(wait);
        }
        // A long gap means no window drew meanwhile: that time doesn't count.
        if step < Duration::from_secs(1) {
            for toast in &mut self.toasts {
                let runs = if toast.on_screen {
                    !self.note_hovered
                } else {
                    shown && !self.toasts_hovered
                };
                if runs {
                    toast.shown_for += step;
                }
            }
            if shown && !self.toasts_hovered {
                self.undo_history.tick(step);
            }
        }
        self.toasts.retain(|t| t.shown_for < t.how_long);
        self.finish_expired_deletes();
        if shown || self.toasts.iter().any(|t| t.on_screen) {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A message of `how_long`, as `toast_with` makes it.
    fn message(id: u64, how_long: Duration) -> Toast {
        Toast {
            text: format!("message {id}"),
            detail: None,
            icon: None,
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
