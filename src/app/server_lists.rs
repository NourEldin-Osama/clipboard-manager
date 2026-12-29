//! What the app finds about model servers while Settings shows: the servers
//! and model programs on this PC, and the models each saved server lists.

use super::*;

/// What `LocalServers` finds: the model servers that answer, and the
/// model programs installed.
type FoundLocally = (
    Vec<crate::embed::local::LocalServer>,
    Vec<crate::embed::programs::Program>,
);

/// Model servers found on this PC (D66), and the model programs installed
/// on it (D113), asked again at most every 30 seconds while a screen that
/// offers them shows, or more often while one waits for a server.
#[derive(Default)]
pub(super) struct LocalServers {
    pub(super) found: Vec<crate::embed::local::LocalServer>,
    pub(super) programs: Vec<crate::embed::programs::Program>,
    pub(super) asked: Option<Instant>,
    pub(super) pending: Option<Receiver<FoundLocally>>,
}

impl LocalServers {
    const AGAIN: Duration = Duration::from_secs(30);

    /// Looks for them, unless that is running or was done just now. The
    /// programs turned `off` are left alone (D114).
    pub(super) fn look(&mut self, ctx: &egui::Context, off: &[ServerKind]) {
        self.look_every(ctx, Self::AGAIN, off);
    }

    /// The user turned looking for the program `kind` on or off: what was
    /// found of it goes, an answer still on its way is dropped, as it was
    /// asked the old way, and the next look starts at once.
    pub(super) fn switched(&mut self, kind: ServerKind) {
        self.found.retain(|found| found.kind != kind);
        self.pending = None;
        self.asked = None;
    }

    /// Looks for them unless that is running or was done less than `every`
    /// ago, and draws again then, to look again.
    pub(super) fn look_every(&mut self, ctx: &egui::Context, every: Duration, off: &[ServerKind]) {
        // The thread wakes the window when it is done.
        if self.pending.is_some() {
            return;
        }
        if let Some(asked) = self.asked.filter(|t| t.elapsed() < every) {
            ctx.request_repaint_after(every.saturating_sub(asked.elapsed()));
            return;
        }
        let (tx, rx) = channel();
        let wake = ctx.clone();
        let off = off.to_vec();
        let started = std::thread::Builder::new()
            .name("local-servers".into())
            .spawn(move || {
                let servers = crate::embed::local::find(&off);
                let places = crate::embed::programs::Places::from_env();
                let programs = crate::embed::programs::find(&places);
                let _ = tx.send((servers, programs));
                wake.request_repaint();
            });
        if started.is_ok() {
            self.asked = Some(Instant::now());
            self.pending = Some(rx);
        }
    }

    pub(super) fn poll(&mut self) {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok((found, programs)) => {
                    self.found = found;
                    self.programs = programs;
                    self.pending = None;
                }
                Err(TryRecvError::Disconnected) => self.pending = None,
                Err(TryRecvError::Empty) => {}
            }
        }
    }
}

/// The models each saved server lists, for the model menus (D67), and
/// whether it answers, for its row on the Servers page: asked once each
/// time Settings opens.
#[derive(Default)]
pub(super) struct ServerLists {
    /// By the server's address and key.
    found: HashMap<String, ListedModels>,
    pending: HashMap<String, Receiver<ListedModels>>,
}

/// What a server offers, or the error to show and where Unsloth Studio runs
/// when the error says it runs at another address.
pub(super) type ModelsFound = Result<crate::embed::server::ServerModels, (String, Option<String>)>;

/// What a saved server answered: the ids of the models it lists, the names
/// it gives some of them besides, by id, and how it stands.
#[derive(Default)]
struct ListedModels {
    ids: Vec<String>,
    names: HashMap<String, String>,
    state: Answer,
}

/// Whether a saved server answers when asked for its models.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Answer {
    Answers,
    /// It wants an API key, or another one.
    NeedsKey,
    #[default]
    Silent,
}

impl From<crate::embed::local::Listed> for ListedModels {
    fn from(listed: crate::embed::local::Listed) -> Self {
        use crate::embed::local::Listed;
        let (ids, names, state) = match listed {
            Listed::Models(ids, names) => (ids, names, Answer::Answers),
            Listed::NoModels => (Vec::new(), HashMap::new(), Answer::Answers),
            Listed::NeedsKey => (Vec::new(), HashMap::new(), Answer::NeedsKey),
            Listed::Nothing => Default::default(),
        };
        Self { ids, names, state }
    }
}

impl ServerLists {
    pub(super) fn key(server: &crate::config::Server) -> String {
        format!("{}|{}", server.base_url.trim(), server.api_key.trim())
    }

    /// Asks each server not asked yet.
    pub(super) fn ask(&mut self, servers: &[crate::config::Server], ctx: &egui::Context) {
        for server in servers {
            let key = Self::key(server);
            if self.found.contains_key(&key) || self.pending.contains_key(&key) {
                continue;
            }
            let (tx, rx) = channel();
            let (url, api_key, kind) =
                (server.base_url.clone(), server.api_key.clone(), server.kind);
            let wake = ctx.clone();
            let started = std::thread::Builder::new()
                .name("server-models".into())
                .spawn(move || {
                    let listed = crate::embed::local::models_at(&url, &api_key, kind);
                    let _ = tx.send(listed.into());
                    wake.request_repaint();
                });
            if started.is_ok() {
                self.pending.insert(key, rx);
            }
        }
    }

    pub(super) fn poll(&mut self) {
        let mut done = Vec::new();
        for (key, rx) in &self.pending {
            match rx.try_recv() {
                Ok(models) => done.push((key.clone(), models)),
                Err(TryRecvError::Disconnected) => done.push((key.clone(), Default::default())),
                Err(TryRecvError::Empty) => {}
            }
        }
        for (key, models) in done {
            self.pending.remove(&key);
            self.found.insert(key, models);
        }
    }

    /// What `server` listed, once it answered.
    pub(super) fn models(&self, server: &crate::config::Server) -> &[String] {
        self.found
            .get(&Self::key(server))
            .map_or(&[], |listed| listed.ids.as_slice())
    }

    /// How `server` stands, once it answered or its time to answer ended.
    pub(super) fn answer(&self, server: &crate::config::Server) -> Option<Answer> {
        self.found
            .get(&Self::key(server))
            .map(|listed| listed.state)
    }

    /// The names `server` gives the models it lists, by id.
    pub(super) fn names(&self, server: &crate::config::Server) -> Option<&HashMap<String, String>> {
        self.found
            .get(&Self::key(server))
            .map(|listed| &listed.names)
    }
}

/// Models offered by a server, fetched in the background.
#[derive(Default)]
pub(super) struct ModelList {
    /// The address and key last asked (see `key`); empty before any check.
    pub(super) url: String,
    pub(super) found: crate::embed::server::ServerModels,
    pub(super) error: Option<String>,
    /// Where Unsloth Studio runs, when the error says it runs at another
    /// address (D112).
    pub(super) studio: Option<String>,
    pub(super) pending: Option<Receiver<ModelsFound>>,
    /// The address and key as typed, and when they last changed.
    pub(super) typed: Option<(String, Instant)>,
}

impl ModelList {
    pub(super) fn poll(&mut self) {
        if let Some(rx) = &self.pending {
            if let Ok(r) = rx.try_recv() {
                self.pending = None;
                match r {
                    Ok(m) => {
                        self.found = m;
                        self.error = None;
                        self.studio = None;
                    }
                    Err((e, studio)) => {
                        self.found = Default::default();
                        self.error = Some(e);
                        self.studio = studio;
                    }
                }
            }
        }
    }

    pub(super) fn key(url: &str, api_key: &str) -> String {
        format!("{url}|{api_key}")
    }

    /// Asks the server of type `kind` at `url` what it offers.
    pub(super) fn fetch(
        &mut self,
        url: &str,
        api_key: &str,
        kind: ServerKind,
        ctx: &egui::Context,
    ) {
        let (tx, rx) = channel();
        let (u, k, c) = (url.to_string(), api_key.to_string(), ctx.clone());
        std::thread::spawn(move || {
            let found = crate::embed::server::list_models(&u, &k, kind).map_err(|e| {
                let studio = crate::net::studio_elsewhere(&e).map(|(_, studio)| studio);
                (crate::net::error_text(&e), studio)
            });
            let _ = tx.send(found);
            c.request_repaint();
        });
        self.url = Self::key(url, api_key);
        self.pending = Some(rx);
    }

    /// Checks the server once its address and key have stayed the same for a
    /// moment, so a half-typed address or key is never sent. The first check
    /// after opening the server runs at once.
    pub(super) fn fetch_when_settled(
        &mut self,
        url: &str,
        api_key: &str,
        kind: ServerKind,
        ctx: &egui::Context,
    ) {
        const SETTLE: Duration = Duration::from_millis(700);
        let key = Self::key(url, api_key);
        if self.url == key || url.trim().is_empty() {
            self.typed = None;
            return;
        }
        if self.url.is_empty() && self.pending.is_none() {
            self.fetch(url, api_key, kind, ctx);
            return;
        }
        let since = match &self.typed {
            Some((typed, since)) if *typed == key => *since,
            _ => {
                let now = Instant::now();
                self.typed = Some((key, now));
                now
            }
        };
        let waited = since.elapsed();
        if waited < SETTLE {
            ctx.request_repaint_after(SETTLE - waited);
        } else if self.pending.is_none() {
            self.typed = None;
            self.fetch(url, api_key, kind, ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embed::local::LocalServer;

    fn running(kind: ServerKind) -> LocalServer {
        LocalServer {
            kind,
            base_url: kind.address().to_string(),
            models: vec!["a-model".into()],
            needs_key: false,
        }
    }

    /// Turning a program off takes its running server out of what was found
    /// at once, and an answer asked before the switch never shows it again:
    /// the next frame looks anew.
    #[test]
    fn a_switched_program_s_server_goes_at_once() {
        let (_sender, answer_on_its_way) = channel();
        let mut local = LocalServers {
            found: vec![running(ServerKind::LlamaCpp), running(ServerKind::Ollama)],
            programs: Vec::new(),
            asked: Some(Instant::now()),
            pending: Some(answer_on_its_way),
        };
        local.switched(ServerKind::LlamaCpp);
        let left: Vec<ServerKind> = local.found.iter().map(|found| found.kind).collect();
        assert_eq!(left, [ServerKind::Ollama]);
        assert!(local.pending.is_none() && local.asked.is_none());
    }
}
