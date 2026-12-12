//! Updating the app from the window: checking, downloading, and restarting
//! into the new version (D65, D99).

use super::*;

/// Where an update stands.
pub(crate) enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    /// Found; waiting for "Download" (automatic downloads are off).
    Available(Release),
    Downloading(Release, Arc<Progress>),
    /// Verified and saved next to the exe; installs on restart or quit.
    Ready(Release, PathBuf),
    Failed {
        error: String,
        release: Option<Release>,
    },
}

/// How many bytes of an update's download are done, and of how many: the
/// release's size until the server names it.
pub(super) fn download_amounts(r: &Release, p: &Progress) -> (u64, u64) {
    let total = match p.total.load(Ordering::Relaxed) {
        0 => r.size,
        total => total,
    };
    (p.done.load(Ordering::Relaxed), total.max(1))
}

/// What a button of the update's message, or of the Version row in
/// Settings, About, asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum UpdateAction {
    /// Hides the message until the update's next step.
    Close,
    Skip,
    Download,
    Cancel,
    Restart,
    /// Downloads again after a failed download, or checks again after a
    /// failed check.
    TryAgain,
    WhatsNew,
}

pub(super) enum UpdateMsg {
    Checked {
        result: Result<Release, String>,
        manual: bool,
    },
    Downloaded(Result<PathBuf, String>),
}

/// How often a running app looks for a new release.
pub(super) const UPDATE_EVERY: Duration = Duration::from_secs(24 * 3600);

/// After a failed background check (offline, say), try again sooner.
pub(super) const UPDATE_RETRY: Duration = Duration::from_secs(3600);

/// The message of the previous version, back in place of an update to
/// `version` that never worked. It stays until closed.
pub(super) fn update_rolled_back(toast: &mut Toast, version: &str) {
    toast.text = t!("toast-update-rolled-back", version = version);
    toast.detail = Some(t!("toast-update-rolled-back-detail", version = version));
    toast.icon = Some(icons::Icon::Warning);
    toast.how_long = Duration::MAX;
}

impl App {
    /// Looks for a new release in the background.
    pub(super) fn check_for_update(&mut self, manual: bool, ctx: &egui::Context) {
        if self.update_rx.is_some() || update::build().is_none() {
            return;
        }
        let (tx, rx) = channel();
        let c = ctx.clone();
        std::thread::spawn(move || {
            let result = update::check().map_err(|e| format!("{e:#}"));
            let _ = tx.send(UpdateMsg::Checked { result, manual });
            c.request_repaint();
        });
        self.update_rx = Some(rx);
        if !matches!(
            self.update,
            UpdateState::Downloading(..) | UpdateState::Ready(..)
        ) {
            self.update = UpdateState::Checking;
        }
        self.next_update_check = Instant::now() + UPDATE_EVERY;
    }

    pub(super) fn download_update(&mut self, r: Release, ctx: &egui::Context) {
        let progress = Arc::new(Progress::default());
        let (tx, rx) = channel();
        let (p, rr, c) = (progress.clone(), r.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(UpdateMsg::Downloaded(
                update::download(&rr, &p).map_err(|e| format!("{e:#}")),
            ));
            c.request_repaint();
        });
        self.update_rx = Some(rx);
        self.update = UpdateState::Downloading(r, progress);
        self.update_hidden = false;
    }

    pub(super) fn update_logic(&mut self, ctx: &egui::Context) {
        if self.cfg.update_check && Instant::now() >= self.next_update_check {
            self.check_for_update(false, ctx);
        }
        let Some(rx) = &self.update_rx else { return };
        let msg = match rx.try_recv() {
            Ok(msg) => msg,
            Err(TryRecvError::Empty) => {
                if matches!(self.update, UpdateState::Downloading(..)) {
                    ctx.request_repaint_after(Duration::from_millis(250));
                }
                return;
            }
            // The check or download thread died (a panic): without this the
            // channel stays "busy" and no later check would ever start.
            Err(TryRecvError::Disconnected) => {
                log::warn!("the update thread stopped without an answer");
                self.update_rx = None;
                self.update = UpdateState::Idle;
                self.next_update_check = Instant::now() + UPDATE_RETRY;
                return;
            }
        };
        self.update_rx = None;
        match msg {
            UpdateMsg::Checked {
                result: Ok(r),
                manual,
            } => {
                match &self.update {
                    UpdateState::Downloading(..) => return,
                    // A release newer than the one waiting takes its place.
                    // The one waiting stays on the disk until the new one is
                    // verified, so it still installs at the next start if
                    // this download fails.
                    UpdateState::Ready(waiting, _)
                        if !r.is_newer_than(waiting)
                            || (!manual && r.key() == self.cfg.skipped_update) =>
                    {
                        return;
                    }
                    _ => {}
                }
                if !r.is_newer() {
                    self.update = if manual {
                        UpdateState::UpToDate
                    } else {
                        UpdateState::Idle
                    };
                } else if !manual && r.key() == self.cfg.skipped_update {
                    self.update = UpdateState::Idle;
                } else if self.cfg.update_download {
                    self.download_update(r, ctx);
                } else {
                    self.update = UpdateState::Available(r);
                    self.update_hidden = false;
                }
            }
            UpdateMsg::Checked {
                result: Err(e),
                manual,
            } => {
                log::warn!("update check: {e}");
                if !manual {
                    self.next_update_check = Instant::now() + UPDATE_RETRY;
                }
                // A failed background check (offline, say) isn't worth a bar.
                self.update = if manual {
                    UpdateState::Failed {
                        error: e,
                        release: None,
                    }
                } else {
                    UpdateState::Idle
                };
            }
            UpdateMsg::Downloaded(result) => {
                let (release, progress) =
                    match std::mem::replace(&mut self.update, UpdateState::Idle) {
                        UpdateState::Downloading(r, p) => (r, p),
                        _ => return,
                    };
                self.update = match result {
                    Ok(path) => UpdateState::Ready(release, path),
                    // Cancelled: back to asking.
                    Err(_) if progress.cancel.load(Ordering::Relaxed) => {
                        UpdateState::Available(release)
                    }
                    Err(e) => {
                        log::warn!("update download: {e}");
                        UpdateState::Failed {
                            error: e,
                            release: Some(release),
                        }
                    }
                };
                self.update_hidden = false;
            }
        }
    }

    /// A version just installed by an update counts as working once its
    /// window has drawn and stayed open for `update::WORKING_AFTER`. Then
    /// the previous version goes (`update::mark_working`).
    pub(super) fn pending_update_logic(&mut self, ctx: &egui::Context) {
        let Some(works_at) = self.update_works_at else {
            return;
        };
        let now = Instant::now();
        if now < works_at {
            ctx.request_repaint_after(works_at - now);
            return;
        }
        update::mark_working();
        self.update_works_at = None;
    }

    /// Swaps in the downloaded version and starts it.
    pub(super) fn restart_to_update(&mut self, ctx: &egui::Context) {
        let UpdateState::Ready(r, path) = &self.update else {
            return;
        };
        let r = r.clone();
        let result = update::install(&r, path).and_then(|exe| match update::relaunch(&exe) {
            Ok(()) => Ok(()),
            // The new version wouldn't start: keep this one.
            Err(e) => match update::roll_back() {
                Ok(()) => Err(e),
                Err(back) => {
                    Err(e.context(format!("putting this version back failed too: {back:#}")))
                }
            },
        });
        match result {
            Ok(()) => {
                self.update = UpdateState::Idle;
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => {
                self.update = UpdateState::Failed {
                    error: format!("{e:#}"),
                    release: Some(r),
                }
            }
        }
    }

    /// Carries out a button of the update's message or of the Version row in
    /// Settings, About.
    pub(super) fn update_action(&mut self, action: UpdateAction, ctx: &egui::Context) {
        match action {
            UpdateAction::Close => self.update_hidden = true,
            UpdateAction::Skip => {
                if let UpdateState::Available(r) = &self.update {
                    let key = r.key();
                    // Open Settings applies its draft every frame, which
                    // would undo this.
                    if let Some(draft) = &mut self.draft {
                        draft.skipped_update = key.clone();
                    }
                    self.cfg.skipped_update = key;
                    self.save_config();
                }
                self.update = UpdateState::Idle;
            }
            UpdateAction::Download | UpdateAction::TryAgain => match &self.update {
                UpdateState::Available(r)
                | UpdateState::Failed {
                    release: Some(r), ..
                } => {
                    let r = r.clone();
                    self.download_update(r, ctx);
                }
                // A check that failed is made again.
                UpdateState::Failed { release: None, .. } => {
                    self.update_hidden = false;
                    self.check_for_update(true, ctx);
                }
                _ => {}
            },
            UpdateAction::Cancel => {
                if let UpdateState::Downloading(_, p) = &self.update {
                    p.cancel.store(true, Ordering::Relaxed);
                }
            }
            UpdateAction::Restart => self.restart_to_update(ctx),
            UpdateAction::WhatsNew => {
                let notes = match &self.update {
                    UpdateState::Available(r)
                    | UpdateState::Downloading(r, _)
                    | UpdateState::Ready(r, _)
                    | UpdateState::Failed {
                        release: Some(r), ..
                    } => Some(r.notes_url.clone()),
                    _ => None,
                };
                if let Some(url) = notes {
                    ctx.open_url(egui::OpenUrl::new_tab(url));
                }
            }
        }
    }

    /// A downloaded update not yet installed goes in on quit, for the next start.
    pub(crate) fn install_on_exit(&mut self) {
        if let UpdateState::Ready(release, path) = &self.update {
            if let Err(e) = update::install(release, path) {
                log::warn!("installing update on exit: {e:#}");
            }
        }
    }
}
