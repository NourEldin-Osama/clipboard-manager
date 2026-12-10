//! Background thread that owns the OCR engine and the embedding model, so the
//! UI never blocks on inference. Searches go first, then model switches, then
//! new copies, then indexing of the existing history.

use std::collections::{HashSet, VecDeque};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};

use crate::config::EmbedBackend;
use crate::config::TextReader;
use crate::embed::{server::ServerEmbedder, Embedder, Embedding, TextRole};
use crate::i18n::{log_error, log_server_error, t};
use crate::llama::{self, Role};
use crate::net::ServerError;
use crate::ocr::Reader;
use crate::store::{Kind, Store};

/// Items embedded per model call while indexing.
const EMBED_BATCH: usize = 16;

pub enum Job {
    Ocr(u64),
    /// Reads an image's text again after it failed, also when the reader
    /// itself couldn't start before.
    OcrAgain(u64),
    Embed(u64),
    SetBackend(EmbedBackend),
    SetTextReader(TextReader),
    /// Asks the search server whether it answers again (or loads its model
    /// again, if that failed), without a message when it still doesn't.
    Probe,
}

pub enum Event {
    /// A status line, in the interface language.
    Status(String),
    /// What the reading model's llama-server is doing while it starts, in
    /// the interface language; empty once it answers or stops.
    ReaderStatus(String),
    /// An error to show, in the interface language (the log has it in English).
    Error(String),
    /// A request to an Unsloth server at `from` failed, and Unsloth Studio
    /// runs at `studio` (D112): the window offers that address.
    StudioElsewhere {
        from: String,
        studio: String,
    },
    /// A backend is loaded; carries the embeddings already stored for it.
    BackendReady {
        key: String,
        images: bool,
        stored: Vec<(u64, Embedding)>,
    },
    BackendOff,
    /// The search model's server refused an image: images now go to it as
    /// their read text.
    ImagesRefused {
        key: String,
    },
    Ocr {
        id: u64,
        text: String,
    },
    /// Reading the image's text failed; it can be tried again.
    OcrFailed {
        id: u64,
    },
    /// The search server stopped answering, or answers again. Sent only
    /// when that changes.
    SearchServer {
        answering: bool,
    },
    Embedded {
        id: u64,
        key: String,
        embedding: Option<Embedding>,
    },
    QueryVector {
        seq: u64,
        key: String,
        embedding: Embedding,
    },
    /// Pending indexing jobs left.
    Queue(usize),
}

pub struct Worker {
    tx: Sender<Message>,
    pending: Arc<std::sync::atomic::AtomicUsize>,
}

enum Message {
    Query(u64, String),
    Job(Job, Priority),
}

#[derive(Clone, Copy)]
enum Priority {
    /// For an item just copied: the user may search for it right away.
    Fresh,
    /// Indexing the existing history.
    Backfill,
}

impl Worker {
    pub fn spawn(
        store: Arc<Store>,
        text_reader: TextReader,
        events: Sender<Event>,
        wake: impl Fn() + Send + 'static,
    ) -> Self {
        let (tx, rx) = channel();
        let pending = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let p = pending.clone();
        std::thread::Builder::new()
            .name("indexer".into())
            .spawn(move || {
                let mut st = State {
                    store,
                    events,
                    wake: Box::new(wake),
                    text_reader,
                    ocr: None,
                    ocr_failed: false,
                    ocr_error_shown: false,
                    embedder: None,
                    backend: None,
                    have: HashSet::new(),
                    failed: HashSet::new(),
                    images_refused: false,
                    image_worked: false,
                    index_error_shown: false,
                    search_answering: true,
                    pending: p,
                    reader_start: None,
                    reader_checked: Instant::now(),
                    waiting: Vec::new(),
                };
                st.run(rx);
            })
            .expect("spawn worker");
        Self { tx, pending }
    }

    /// Work for an item just copied, or a model switch: goes before
    /// background indexing.
    pub fn send(&self, job: Job) {
        self.push(job, Priority::Fresh);
    }

    /// Background work on the existing history (indexing, OCR of old images):
    /// runs when nothing newer is waiting.
    pub fn send_backfill(&self, job: Job) {
        self.push(job, Priority::Backfill);
    }

    fn push(&self, job: Job, priority: Priority) {
        if !matches!(job, Job::SetBackend(_) | Job::SetTextReader(_) | Job::Probe) {
            self.pending
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        let _ = self.tx.send(Message::Job(job, priority));
    }

    pub fn query(&self, seq: u64, text: String) {
        let _ = self.tx.send(Message::Query(seq, text));
    }
}

/// What the worker has to do, in the order it does it: the newest search
/// (the user is waiting for it), a model switch (queued work belongs to the
/// new model), work for new copies, then background indexing.
#[derive(Default)]
struct Queues {
    query: Option<(u64, String)>,
    backend: Option<EmbedBackend>,
    reader: Option<TextReader>,
    fresh: VecDeque<Job>,
    backfill: VecDeque<Job>,
}

enum Next {
    Query(u64, String),
    Backend(EmbedBackend),
    Reader(TextReader),
    Ocr(u64),
    OcrAgain(u64),
    Embed(Vec<u64>),
    Probe,
}

impl Queues {
    fn push(&mut self, m: Message) {
        match m {
            // Only the newest search and the latest model choice matter.
            Message::Query(seq, text) => self.query = Some((seq, text)),
            Message::Job(Job::SetBackend(b), _) => self.backend = Some(b),
            Message::Job(Job::SetTextReader(r), _) => self.reader = Some(r),
            Message::Job(job, Priority::Fresh) => self.fresh.push_back(job),
            Message::Job(job, Priority::Backfill) => self.backfill.push_back(job),
        }
    }

    fn is_empty(&self) -> bool {
        self.query.is_none()
            && self.backend.is_none()
            && self.reader.is_none()
            && self.fresh.is_empty()
            && self.backfill.is_empty()
    }

    fn next(&mut self) -> Option<Next> {
        if let Some((seq, text)) = self.query.take() {
            return Some(Next::Query(seq, text));
        }
        if let Some(b) = self.backend.take() {
            return Some(Next::Backend(b));
        }
        if let Some(r) = self.reader.take() {
            return Some(Next::Reader(r));
        }
        let queue = if self.fresh.is_empty() {
            &mut self.backfill
        } else {
            &mut self.fresh
        };
        match queue.pop_front()? {
            Job::Ocr(id) => Some(Next::Ocr(id)),
            Job::OcrAgain(id) => Some(Next::OcrAgain(id)),
            Job::Probe => Some(Next::Probe),
            Job::Embed(id) => {
                // Many inputs per request are much faster, especially over HTTP.
                let mut ids = vec![id];
                while ids.len() < EMBED_BATCH {
                    match queue.front() {
                        Some(Job::Embed(more)) => {
                            ids.push(*more);
                            queue.pop_front();
                        }
                        _ => break,
                    }
                }
                Some(Next::Embed(ids))
            }
            Job::SetBackend(b) => Some(Next::Backend(b)),
            Job::SetTextReader(r) => Some(Next::Reader(r)),
        }
    }
}

impl Next {
    /// The item ids this step works on.
    fn ids(&self) -> Vec<u64> {
        match self {
            Next::Ocr(id) | Next::OcrAgain(id) => vec![*id],
            Next::Embed(ids) => ids.clone(),
            Next::Query(..) | Next::Backend(_) | Next::Reader(_) | Next::Probe => Vec::new(),
        }
    }
}

struct State {
    store: Arc<Store>,
    events: Sender<Event>,
    wake: Box<dyn Fn() + Send>,
    /// The reader chosen in Settings; `ocr` is that reader once made.
    text_reader: TextReader,
    ocr: Option<Reader>,
    ocr_failed: bool,
    /// A failure to read an image was shown since the reader was chosen.
    ocr_error_shown: bool,
    embedder: Option<Box<dyn Embedder>>,
    /// The model last asked for, to load again if a panic loses it.
    backend: Option<EmbedBackend>,
    /// Items that already have a vector from the current model; a repeated
    /// request for them is skipped.
    have: HashSet<u64>,
    /// Items a model or the OCR library panicked on: skipped until restart.
    failed: HashSet<u64>,
    /// The current model's server refused an image, so images go to it as
    /// their read text.
    images_refused: bool,
    /// The current model's server took an image.
    image_worked: bool,
    /// A failure to index an item was shown since the model loaded.
    index_error_shown: bool,
    /// The search server answered its last request (or nothing was asked
    /// yet). While it doesn't, indexing waits for a probe that works.
    search_answering: bool,
    pending: Arc<std::sync::atomic::AtomicUsize>,
    /// When the reading model's llama-server was started, while it doesn't
    /// answer yet: images wait for it, and search goes on.
    reader_start: Option<Instant>,
    /// When that server was last looked at.
    reader_checked: Instant,
    /// Images waiting for that server.
    waiting: Vec<u64>,
}

impl State {
    fn emit(&self, e: Event) {
        let _ = self.events.send(e);
        (self.wake)();
    }

    /// Shows a server's error, and when it says that Unsloth Studio runs at
    /// another address, offers that address too.
    fn server_error(&self, text: String, e: &anyhow::Error) {
        self.emit(Event::Error(text));
        if let Some((from, studio)) = crate::net::studio_elsewhere(e) {
            self.emit(Event::StudioElsewhere { from, studio });
        }
    }

    fn run(&mut self, rx: Receiver<Message>) {
        let mut queues = Queues::default();
        self.start_reader_server();
        loop {
            self.check_reader_server(&mut queues);
            // Wait only when there is nothing to do, then take everything that
            // has arrived, so a newer search or a model switch goes first.
            // While the reading model's llama-server starts, look at it again
            // every second.
            if queues.is_empty() {
                if self.reader_start.is_some() {
                    match rx.recv_timeout(Duration::from_secs(1)) {
                        Ok(m) => queues.push(m),
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                } else {
                    match rx.recv() {
                        Ok(m) => queues.push(m),
                        Err(_) => return,
                    }
                }
            }
            for m in rx.try_iter() {
                queues.push(m);
            }
            let Some(next) = queues.next() else {
                continue;
            };
            let ids = next.ids();
            let was_backend = matches!(next, Next::Backend(_));
            // A panic in a model or the OCR library must not end indexing
            // for the rest of the session.
            let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.run_one(next)));
            if run.is_err() {
                self.recover(&ids, was_backend);
            }
            if !ids.is_empty() {
                let done = ids.len();
                let left = self
                    .pending
                    .fetch_sub(done, std::sync::atomic::Ordering::Relaxed)
                    .saturating_sub(done);
                self.emit(Event::Queue(left));
            }
        }
    }

    fn run_one(&mut self, next: Next) {
        match next {
            Next::Query(seq, text) => self.run_query(seq, &text),
            Next::Backend(b) => self.set_backend(b),
            Next::Reader(r) => {
                self.text_reader = r;
                self.ocr = None;
                self.ocr_failed = false;
                self.ocr_error_shown = false;
                self.start_reader_server();
            }
            Next::Ocr(id) => self.read_image(id),
            Next::OcrAgain(id) => {
                // The user asked: a reader that couldn't start gets another go.
                if self.ocr_failed {
                    self.ocr_failed = false;
                    self.ocr_error_shown = false;
                }
                self.failed.remove(&id);
                self.read_image(id);
            }
            Next::Embed(ids) => self.embed_batch(&ids),
            Next::Probe => self.probe(),
        }
    }

    fn read_image(&mut self, id: u64) {
        if let Err(e) = self.do_ocr(id) {
            // A server can fail for every image: the first failure shows.
            if self.ocr_error_shown {
                log::warn!("reading the text in item {id} failed: {e:#}");
            } else {
                self.ocr_error_shown = true;
                self.server_error(log_server_error!("error-ocr-unavailable", &e), &e);
            }
            self.emit(Event::OcrFailed { id });
        }
    }

    /// Notes whether the search server answered; the window hears only when
    /// that changes.
    fn search_answered(&mut self, answered: bool) {
        if self.search_answering != answered {
            self.search_answering = answered;
            if answered {
                log::info!("the search server answers again");
            }
            self.emit(Event::SearchServer {
                answering: answered,
            });
        }
    }

    /// Asks the search server whether it answers again, quietly: a server
    /// that still doesn't adds no message. A model that failed to load is
    /// loaded again.
    fn probe(&mut self) {
        let Some(emb) = self.embedder.as_mut() else {
            if let Some(b) = self.backend.clone() {
                self.load_backend(b, true);
            }
            return;
        };
        match emb.embed_texts(&["ping".into()], TextRole::Query) {
            Ok(_) => self.search_answered(true),
            Err(e) => log::debug!("the search server still doesn't answer: {e:#}"),
        }
    }

    /// After a panic: the items are skipped until restart, and a model the
    /// panic took with it is loaded again (unless loading was what panicked).
    fn recover(&mut self, ids: &[u64], was_backend: bool) {
        log::error!("indexing panicked on items {ids:?}; they are skipped until the app restarts");
        self.failed.extend(ids);
        self.ocr = None;
        self.emit(Event::Error(t!("error-indexing-skipped")));
        if was_backend {
            self.embedder = None;
            self.emit(Event::BackendOff);
        } else if self.embedder.is_none() {
            if let Some(b) = self.backend.clone() {
                let reload =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.set_backend(b)));
                if reload.is_err() {
                    self.embedder = None;
                    self.emit(Event::BackendOff);
                }
            }
        }
    }

    fn run_query(&mut self, seq: u64, text: &str) {
        let Some(emb) = self.embedder.as_mut() else {
            return;
        };
        match emb.embed_texts(&[text.to_string()], TextRole::Query) {
            Ok(mut v) if !v.is_empty() => {
                let key = emb.key();
                self.emit(Event::QueryVector {
                    seq,
                    key,
                    embedding: v.remove(0),
                });
                self.search_answered(true);
            }
            Ok(_) => self.search_answered(true),
            // While the server is known to be down, each search adds no
            // message; the status bar already says so.
            Err(e) if server_down(&e) && !self.search_answering => {
                log::debug!("search by meaning failed: {e:#}");
            }
            Err(e) => {
                self.server_error(log_server_error!("error-query-embedding", &e), &e);
                if server_down(&e) {
                    self.search_answered(false);
                }
            }
        }
    }

    fn set_backend(&mut self, b: EmbedBackend) {
        self.load_backend(b, false);
    }

    /// Loads the search model. `quiet` for a retry: no status line, and no
    /// message when the server still doesn't answer.
    fn load_backend(&mut self, b: EmbedBackend, quiet: bool) {
        self.embedder = None;
        self.have.clear();
        self.images_refused = false;
        self.image_worked = false;
        self.index_error_shown = false;
        if !quiet {
            self.search_answering = true;
        }
        self.backend = Some(b.clone());
        let loaded: Result<Option<Box<dyn Embedder>>> = match &b {
            EmbedBackend::None => Ok(None),
            EmbedBackend::Server(cfg) => {
                if !quiet {
                    self.emit(Event::Status(if cfg.launch.is_some() {
                        t!("status-starting-llama")
                    } else {
                        // The host alone: an address may carry a password.
                        // Left to right inside an Arabic sentence too.
                        let host = crate::app::bidi::left_to_right(crate::net::host(&cfg.base_url));
                        t!("status-connecting", host = host)
                    }));
                }
                ServerEmbedder::new(cfg.as_ref().clone()).and_then(|mut s| {
                    // Probe once so misconfiguration shows up immediately.
                    s.embed_texts(&["ping".into()], TextRole::Query)?;
                    Ok(Some(Box::new(s) as Box<dyn Embedder>))
                })
            }
        };
        match loaded {
            Ok(Some(e)) => {
                let key = e.key();
                let stored = self.store.embeddings(&key).unwrap_or_default();
                self.have = stored.iter().map(|(id, _)| *id).collect();
                let images = e.supports_images();
                self.embedder = Some(e);
                self.emit(Event::BackendReady {
                    key,
                    images,
                    stored,
                });
                self.search_answered(true);
            }
            Ok(None) => self.emit(Event::BackendOff),
            Err(e) if quiet => log::debug!("the search model still doesn't load: {e:#}"),
            Err(e) => {
                self.server_error(log_server_error!("error-model", &e), &e);
                self.emit(Event::BackendOff);
                // Only a server that doesn't answer may come back by itself;
                // a wrong setting waits for the user.
                if server_down(&e) {
                    self.search_answered(false);
                }
            }
        }
    }

    fn ensure_ocr(&mut self) -> Option<&Reader> {
        if self.ocr.is_none() && !self.ocr_failed {
            let r = match self.text_reader.clone() {
                TextReader::Off => return None,
                #[cfg(windows)]
                TextReader::Windows => crate::ocr::WindowsReader::new().map(Reader::Windows),
                #[cfg(not(windows))]
                TextReader::Windows => Err(anyhow!("Windows' reader works only on Windows")),
                TextReader::Server(cfg) => Ok(Reader::Server(crate::ocr::ServerReader::new(cfg))),
            };
            match r {
                Ok(o) => self.ocr = Some(o),
                Err(e) => {
                    self.ocr_failed = true;
                    self.server_error(log_server_error!("error-ocr-unavailable", &e), &e);
                }
            }
        }
        self.ocr.as_ref()
    }

    /// Starts llama-server for a reading model the app starts itself, in the
    /// background: images wait until it answers (see `check_reader_server`),
    /// and search goes on meanwhile.
    fn start_reader_server(&mut self) {
        llama::stop(Role::Read);
        if self.reader_start.take().is_some() {
            self.emit(Event::ReaderStatus(String::new()));
        }
        let TextReader::Server(cfg) = &mut self.text_reader else {
            return;
        };
        let Some(launch) = cfg.launch.clone() else {
            return;
        };
        cfg.base_url = format!("http://127.0.0.1:{}/v1", launch.port);
        match llama::start(Role::Read, &launch) {
            Ok(()) => {
                self.reader_start = Some(Instant::now());
                // By its name, the first start downloads the model.
                let status = if launch.hf.trim().is_empty() {
                    t!("status-reader-starting")
                } else {
                    t!("status-reader-downloading")
                };
                self.emit(Event::ReaderStatus(status));
            }
            Err(e) => {
                self.ocr_failed = true;
                self.server_error(log_server_error!("error-ocr-unavailable", &e), &e);
            }
        }
    }

    /// Images that waited for the reading model's llama-server go back in the
    /// queue once it answers, or once there is nothing to wait for any more.
    /// If it stopped while starting, it says so, and the images go back
    /// unread.
    fn check_reader_server(&mut self, queues: &mut Queues) {
        let Some(started) = self.reader_start else {
            for id in self.waiting.drain(..) {
                queues.fresh.push_back(Job::Ocr(id));
            }
            return;
        };
        if self.reader_checked.elapsed() < Duration::from_secs(1) {
            return;
        }
        self.reader_checked = Instant::now();
        match llama::exited(Role::Read) {
            Ok(Some(status)) => {
                self.reader_start = None;
                self.ocr_failed = true;
                self.emit(Event::ReaderStatus(String::new()));
                let status = status.to_string();
                self.emit(Event::Error(log_error!(
                    "error-reader-server-stopped",
                    status = status
                )));
                for id in self.waiting.drain(..) {
                    queues.fresh.push_back(Job::Ocr(id));
                }
            }
            Ok(None) => {
                let TextReader::Server(cfg) = &self.text_reader else {
                    return;
                };
                if llama::ready(&cfg.base_url) {
                    log::info!(
                        "the reading model's llama-server answers after {:?}",
                        started.elapsed()
                    );
                    self.reader_start = None;
                    self.emit(Event::ReaderStatus(String::new()));
                    for id in self.waiting.drain(..) {
                        queues.fresh.push_back(Job::Ocr(id));
                    }
                }
            }
            Err(e) => log::warn!("looking at the reading model's llama-server: {e:#}"),
        }
    }

    fn do_ocr(&mut self, id: u64) -> Result<()> {
        if self.failed.contains(&id) {
            return Ok(());
        }
        // Its llama-server is still starting: the image waits for it.
        if self.reader_start.is_some() {
            self.waiting.push(id);
            // Still to do, though `run` counts this step as done.
            self.pending.fetch_add(1, Relaxed);
            return Ok(());
        }
        let Some(item) = self.store.get(id)? else {
            return Ok(());
        };
        let Some(path) = item.image.clone() else {
            return Ok(());
        };
        if item.ocr.is_some() {
            return Ok(());
        }
        let img = self.store.images.open(id, &path)?;
        let Some(ocr) = self.ensure_ocr() else {
            // The reader couldn't start: the image says so, and can try again.
            if self.ocr_failed {
                self.emit(Event::OcrFailed { id });
            }
            return Ok(());
        };
        let started = Instant::now();
        let text = ocr.recognize(&img)?;
        log::info!(
            "read the text in item {id} in {:.1} s",
            started.elapsed().as_secs_f32()
        );
        // Only the OCR field: a pin or tag set while OCR ran stays, and an item
        // deleted meanwhile stays deleted.
        let saved = self
            .store
            .update(id, |stored| stored.ocr = Some(text.as_str().into()))?;
        if saved.is_some() {
            // Its text changed, so a text vector made before is out of date.
            self.have.remove(&id);
            self.emit(Event::Ocr { id, text });
        }
        Ok(())
    }

    fn embed_batch(&mut self, ids: &[u64]) {
        // Already indexed by this model (a repeated request), or failed before.
        let ids: Vec<u64> = ids
            .iter()
            .copied()
            .filter(|id| !self.have.contains(id) && !self.failed.contains(id))
            .collect();
        if ids.is_empty() {
            return;
        }
        // While the server doesn't answer, each request would fail too. These
        // items are sent again when a probe finds the server back.
        if !self.search_answering {
            return;
        }
        // Taken out so the store and event channel stay usable while it runs,
        // and put back even if it panics, so indexing can go on after it.
        let Some(mut emb) = self.embedder.take() else {
            return;
        };
        let started = Instant::now();
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.embed_with(&mut emb, &ids)
        }));
        self.embedder = Some(emb);
        if let Err(panic) = run {
            std::panic::resume_unwind(panic);
        }
        log::debug!(
            "indexed items {ids:?} in {:.2} s",
            started.elapsed().as_secs_f32()
        );
    }

    fn embed_with(&mut self, emb: &mut Box<dyn Embedder>, ids: &[u64]) {
        let key = emb.key();
        let mut texts: Vec<(u64, String)> = Vec::new();
        for &id in ids {
            let item = match self.store.get(id) {
                Ok(Some(i)) => i,
                _ => continue,
            };
            if item.kind == Kind::Image && emb.supports_images() && !self.images_refused {
                let r = item
                    .image
                    .clone()
                    .ok_or_else(|| anyhow!("image item without file"))
                    .and_then(|p| self.store.images.open(id, &p))
                    .and_then(|img| emb.embed_image(&img));
                if !self.refuses_images(&key, &r) {
                    self.image_worked |= r.is_ok();
                    self.finish(&key, id, r);
                    continue;
                }
            }
            let text: String = item.searchable_text().chars().take(8000).collect();
            if text.trim().is_empty() {
                self.emit(Event::Embedded {
                    id,
                    key: key.clone(),
                    embedding: None,
                });
            } else {
                texts.push((id, text));
            }
        }
        if !texts.is_empty() {
            let inputs: Vec<String> = texts.iter().map(|(_, t)| t.clone()).collect();
            match emb.embed_texts(&inputs, TextRole::Document) {
                Ok(vs) => {
                    let done = texts.iter().map(|(id, _)| *id).zip(vs).collect();
                    self.finish_all(&key, done);
                }
                // One bad input fails the whole request; retry individually to isolate it.
                Err(_) if texts.len() > 1 => {
                    for (id, t) in &texts {
                        // The server itself stopped: the rest would fail too.
                        if !self.search_answering {
                            break;
                        }
                        let r = emb
                            .embed_texts(std::slice::from_ref(t), TextRole::Document)
                            .and_then(|mut v| {
                                v.pop().ok_or_else(|| anyhow!("no embedding returned"))
                            });
                        self.finish(&key, *id, r);
                    }
                }
                Err(e) => self.finish(&key, texts[0].0, Err(e)),
            }
        }
    }

    /// Whether `result` is the first sign that the model's server takes no
    /// images. Images then go to it as their read text until the model
    /// changes or the app restarts, and the app hears it once. After an image
    /// worked, a refusal is about that image only.
    fn refuses_images(&mut self, key: &str, result: &Result<Embedding>) -> bool {
        let Err(e) = result else {
            return false;
        };
        let refused = matches!(
            e.downcast_ref::<ServerError>(),
            Some(ServerError::NoImages { .. })
        );
        if !refused || self.image_worked {
            return false;
        }
        log::warn!(
            "{e:#}; images go to this model as their read text until the model changes or the app restarts"
        );
        self.images_refused = true;
        self.emit(Event::ImagesRefused {
            key: key.to_string(),
        });
        true
    }

    /// Saves a whole batch's vectors in one transaction, then reports each one.
    fn finish_all(&mut self, key: &str, done: Vec<(u64, Embedding)>) {
        self.search_answered(true);
        let rows: Vec<(u64, &Embedding)> = done.iter().map(|(id, e)| (*id, e)).collect();
        if let Err(err) = self.store.put_embeddings(key, &rows) {
            log::warn!("saving embeddings failed: {err:#}");
        }
        for (id, embedding) in done {
            self.have.insert(id);
            self.emit(Event::Embedded {
                id,
                key: key.to_string(),
                embedding: Some(embedding),
            });
        }
    }

    fn finish(&mut self, key: &str, id: u64, r: Result<Embedding>) {
        match &r {
            Ok(_) => self.search_answered(true),
            Err(e) if server_down(e) => self.search_answered(false),
            Err(_) => {}
        }
        let embedding = match r {
            Ok(e) => {
                if let Err(err) = self.store.put_embedding(key, id, &e) {
                    log::warn!("saving embedding failed: {err:#}");
                }
                self.have.insert(id);
                Some(e)
            }
            // A server that stopped fails every item: the first failure
            // shows, the others go only to a debug log.
            Err(e) if self.index_error_shown => {
                log::debug!("embedding item {id} failed: {e:#}");
                None
            }
            Err(e) => {
                self.index_error_shown = true;
                self.server_error(log_server_error!("error-indexing", &e), &e);
                None
            }
        };
        self.emit(Event::Embedded {
            id,
            key: key.to_string(),
            embedding,
        });
    }
}

/// Whether `e` says the server itself isn't working (no answer, a failure on
/// its side, a missing key, an unknown model), not only that it refused this
/// one request.
fn server_down(e: &anyhow::Error) -> bool {
    matches!(
        e.downcast_ref::<ServerError>(),
        Some(
            ServerError::Unreachable { .. }
                | ServerError::Failed { .. }
                | ServerError::NeedsKey { .. }
                | ServerError::NotFound { .. }
                | ServerError::NoModels { .. }
                | ServerError::OtherProgram { .. }
                | ServerError::StudioMoved { .. }
        )
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(job: Job, priority: Priority) -> Message {
        Message::Job(job, priority)
    }

    fn order(queues: &mut Queues) -> Vec<String> {
        std::iter::from_fn(|| queues.next())
            .map(|next| match next {
                Next::Query(seq, _) => format!("query {seq}"),
                Next::Backend(_) => "backend".into(),
                Next::Reader(_) => "reader".into(),
                Next::Ocr(id) => format!("ocr {id}"),
                Next::OcrAgain(id) => format!("ocr again {id}"),
                Next::Embed(ids) => format!("embed {ids:?}"),
                Next::Probe => "probe".into(),
            })
            .collect()
    }

    #[test]
    fn the_latest_reader_choice_comes_before_the_images_waiting() {
        let mut queues = Queues::default();
        queues.push(job(Job::Ocr(1), Priority::Fresh));
        queues.push(job(
            Job::SetTextReader(TextReader::Windows),
            Priority::Fresh,
        ));
        queues.push(job(
            Job::SetTextReader(TextReader::Server(Default::default())),
            Priority::Fresh,
        ));
        assert_eq!(order(&mut queues), ["reader", "ocr 1"]);
    }

    #[test]
    fn searches_then_model_switch_then_new_copies_then_backfill() {
        let mut queues = Queues::default();
        queues.push(job(Job::Embed(1), Priority::Backfill));
        queues.push(job(Job::Embed(2), Priority::Backfill));
        queues.push(job(Job::Ocr(9), Priority::Fresh));
        queues.push(job(Job::SetBackend(EmbedBackend::None), Priority::Fresh));
        queues.push(Message::Query(1, "old".into()));
        queues.push(Message::Query(2, "newest".into()));
        queues.push(job(Job::Embed(9), Priority::Fresh));
        assert_eq!(
            order(&mut queues),
            ["query 2", "backend", "ocr 9", "embed [9]", "embed [1, 2]"]
        );
        assert!(queues.is_empty());
    }

    /// A model that panics on any text containing "boom".
    struct Fragile;

    impl Embedder for Fragile {
        fn key(&self) -> String {
            "fragile".into()
        }
        fn supports_images(&self) -> bool {
            false
        }
        fn embed_texts(&mut self, texts: &[String], _: TextRole) -> Result<Vec<Embedding>> {
            assert!(
                !texts.iter().any(|t| t.contains("boom")),
                "the model crashed"
            );
            Ok(texts.iter().map(|_| Embedding::Dense(vec![1.0])).collect())
        }
        fn embed_image(&mut self, _: &image::DynamicImage) -> Result<Embedding> {
            unreachable!("text only")
        }
    }

    /// The worker's state as `spawn` makes it, without the thread.
    fn state(store: Arc<Store>, events: Sender<Event>) -> State {
        State {
            store,
            events,
            wake: Box::new(|| {}),
            text_reader: TextReader::Windows,
            ocr: None,
            ocr_failed: false,
            ocr_error_shown: false,
            embedder: None,
            backend: None,
            have: HashSet::new(),
            failed: HashSet::new(),
            images_refused: false,
            image_worked: false,
            index_error_shown: false,
            search_answering: true,
            pending: Arc::default(),
            reader_start: None,
            reader_checked: Instant::now(),
            waiting: Vec::new(),
        }
    }

    /// A model whose server stopped.
    struct Stopped;

    impl Embedder for Stopped {
        fn key(&self) -> String {
            "stopped".into()
        }
        fn supports_images(&self) -> bool {
            false
        }
        fn embed_texts(&mut self, _: &[String], _: TextRole) -> Result<Vec<Embedding>> {
            Err(ServerError::Unreachable {
                url: "http://127.0.0.1:8888/v1/embeddings".into(),
                reason: "connection refused".into(),
            }
            .into())
        }
        fn embed_image(&mut self, _: &image::DynamicImage) -> Result<Embedding> {
            unreachable!("text only")
        }
    }

    #[test]
    fn a_server_that_stopped_gets_one_message() {
        let dir = std::env::temp_dir().join(format!("cbm-worker-stopped-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Arc::new(Store::open(&dir.join("t.redb"), &dir).unwrap());
        for id in 1..=3 {
            let it = crate::store::Item::new(
                id,
                Kind::Text,
                crate::store::Origin::Clipboard,
                format!("text {id}").into(),
            );
            store.put(&it).unwrap();
        }
        let (events, rx) = channel();
        let mut st = state(store.clone(), events);
        st.embedder = Some(Box::new(Stopped));
        st.run_one(Next::Embed(vec![1, 2]));
        st.run_one(Next::Embed(vec![3]));
        let errors = rx
            .try_iter()
            .filter(|event| matches!(event, Event::Error(_)))
            .count();
        assert_eq!(errors, 1);
        drop((st, store));
        std::fs::remove_dir_all(dir).ok();
    }

    /// Whether each `SearchServer` event said the server answers.
    fn answering(rx: &Receiver<Event>) -> Vec<bool> {
        rx.try_iter()
            .filter_map(|event| match event {
                Event::SearchServer { answering } => Some(answering),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_server_that_stopped_is_asked_again_quietly() {
        let dir = std::env::temp_dir().join(format!("cbm-worker-probe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Arc::new(Store::open(&dir.join("t.redb"), &dir).unwrap());
        let (events, rx) = channel();
        let mut st = state(store.clone(), events);
        st.embedder = Some(Box::new(Stopped));
        st.run_query(1, "trip");
        // A second search and a probe that still fail add nothing.
        st.run_query(2, "trip");
        st.run_one(Next::Probe);
        let errors = rx
            .try_iter()
            .inspect(|event| {
                if let Event::SearchServer { answering } = event {
                    assert!(!answering);
                }
            })
            .filter(|event| matches!(event, Event::Error(_)))
            .count();
        assert_eq!(errors, 1);
        // The server is back: the window hears it once.
        st.embedder = Some(Box::new(Fragile));
        st.run_one(Next::Probe);
        st.run_one(Next::Probe);
        assert_eq!(answering(&rx), [true]);
        drop((st, store));
        std::fs::remove_dir_all(dir).ok();
    }

    /// A model on a server that takes only text, with Send images on.
    struct TextOnly;

    impl Embedder for TextOnly {
        fn key(&self) -> String {
            "text-only".into()
        }
        fn supports_images(&self) -> bool {
            true
        }
        fn embed_texts(&mut self, texts: &[String], _: TextRole) -> Result<Vec<Embedding>> {
            Ok(texts.iter().map(|_| Embedding::Dense(vec![1.0])).collect())
        }
        fn embed_image(&mut self, _: &image::DynamicImage) -> Result<Embedding> {
            Err(ServerError::NoImages {
                url: "http://127.0.0.1:8888/v1/embeddings".into(),
                said: "'input' is required for embeddings".into(),
            }
            .into())
        }
    }

    #[test]
    fn a_server_that_refuses_images_gets_their_read_text() {
        let dir = std::env::temp_dir().join(format!("cbm-worker-images-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Arc::new(Store::open(&dir.join("t.redb"), &dir).unwrap());
        for id in [1, 2] {
            let mut it = crate::store::Item::new(
                id,
                Kind::Image,
                crate::store::Origin::Clipboard,
                "".into(),
            );
            it.image = Some(store.images.save(id, &image::RgbaImage::new(4, 4)).unwrap());
            it.ocr = Some(format!("read text {id}").into());
            store.put(&it).unwrap();
        }
        let (events, rx) = channel();
        let mut st = state(store.clone(), events);
        st.embedder = Some(Box::new(TextOnly));
        st.run_one(Next::Embed(vec![1, 2]));
        assert!(st.have.contains(&1) && st.have.contains(&2));
        assert_eq!(store.embeddings("text-only").unwrap().len(), 2);
        let refused = rx
            .try_iter()
            .filter(|event| matches!(event, Event::ImagesRefused { .. }))
            .count();
        assert_eq!(refused, 1, "the app hears it once");
        drop((st, store));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_server_it_cannot_reach_turns_meaning_search_off_with_an_error() {
        let dir = std::env::temp_dir().join(format!("cbm-worker-server-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Arc::new(Store::open(&dir.join("t.redb"), &dir).unwrap());
        let (events, rx) = channel();
        let mut st = state(store.clone(), events);
        st.embedder = Some(Box::new(Fragile));
        // A port on this PC that nothing listens on: the connection is refused.
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let server = crate::config::ServerConfig {
            base_url: format!("http://127.0.0.1:{port}/v1"),
            ..Default::default()
        };
        st.set_backend(EmbedBackend::Server(Box::new(server)));
        assert!(st.embedder.is_none(), "the previous model is not kept");
        let seen: Vec<&str> = rx
            .try_iter()
            .map(|event| match event {
                Event::Status(_) => "status",
                Event::Error(_) => "error",
                Event::BackendOff => "off",
                // The window asks it again later.
                Event::SearchServer { answering: false } => "not answering",
                _ => "other",
            })
            .collect();
        assert_eq!(seen, ["status", "error", "off", "not answering"]);
        drop((st, store));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_panic_skips_its_items_and_indexing_goes_on() {
        let dir = std::env::temp_dir().join(format!("cbm-worker-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Arc::new(Store::open(&dir.join("t.redb"), &dir).unwrap());
        for (id, text) in [(1, "fine"), (2, "boom"), (3, "also fine")] {
            let mut it = crate::store::Item::new(
                id,
                Kind::Text,
                crate::store::Origin::Clipboard,
                text.into(),
            );
            it.created = id as i64;
            store.put(&it).unwrap();
        }
        let (events, _rx) = channel();
        let mut st = state(store.clone(), events);
        st.embedder = Some(Box::new(Fragile));
        // What `run` does for each step, without the thread.
        for next in [Next::Embed(vec![1, 2]), Next::Embed(vec![3])] {
            let ids = next.ids();
            let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| st.run_one(next)));
            if run.is_err() {
                st.recover(&ids, false);
            }
        }
        assert!(
            st.failed.contains(&2),
            "the item that crashed the model is skipped"
        );
        assert!(st.embedder.is_some(), "the model survives the panic");
        assert!(st.have.contains(&3), "indexing went on");
        assert_eq!(store.embeddings("fragile").unwrap().len(), 1);
        drop((st, store));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn embeds_are_batched_up_to_the_limit() {
        let mut queues = Queues::default();
        for id in 0..20 {
            queues.push(job(Job::Embed(id), Priority::Backfill));
        }
        let first = order(&mut queues);
        assert_eq!(first.len(), 2);
        assert!(first[0].starts_with("embed [0, 1,") && first[0].ends_with("15]"));
        assert_eq!(first[1], "embed [16, 17, 18, 19]");
    }
}
