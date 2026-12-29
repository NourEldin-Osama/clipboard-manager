//! The clipboard history: every item in memory, with its search text and its
//! vector, kept in step with the database. All changes to the history go
//! through here; there is no UI code, so the rules can be tested on their own.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use anyhow::Result;

use crate::embed::Embedding;
use crate::search::Snapshot;
use crate::store::{now, Item, Kind, Origin, Store};

/// Longest tag kept, in characters.
const MAX_TAG_CHARS: usize = 40;

/// Longest name of an item kept, in characters.
const MAX_NAME_CHARS: usize = 120;

/// A name as an item keeps it: on one line and not too long. None when
/// nothing is left of it.
pub fn clean_name(name: &str) -> Option<String> {
    let words: Vec<&str> = name.split_whitespace().collect();
    let name: String = words.join(" ").chars().take(MAX_NAME_CHARS).collect();
    (!name.is_empty()).then_some(name)
}

/// Gives out item ids on any thread: the window takes them for new copies,
/// and a restore for the items it adds.
#[derive(Clone)]
pub struct Ids(Arc<AtomicU64>);

impl Ids {
    pub fn next(&self) -> u64 {
        self.0.fetch_add(1, Ordering::Relaxed)
    }
}

pub struct Library {
    store: Arc<Store>,
    /// Every item, in the order it was added. A running search may share them
    /// (see `snapshot`); a change then copies only the item it changes.
    items: Vec<Arc<Item>>,
    /// Where each item is in `items`, by id.
    positions: HashMap<u64, usize>,
    /// Each item's searchable text as keyword search compares it
    /// (`search::normalize`).
    lower: HashMap<u64, Arc<str>>,
    /// The current model's vector for each item that has one.
    embeddings: HashMap<u64, Arc<Embedding>>,
    ids: Ids,
    /// Every tag in use with its count, worked out again only after the
    /// history changes: the top bar shows them in every frame.
    tags: OnceLock<Arc<[(String, usize)]>>,
    /// Cached search snapshot, rebuilt lazily only after a mutation.
    snapshot: OnceLock<Arc<Snapshot>>,
    /// First index in `items` for each clipboard item's hash, for O(1) duplicate lookup.
    clipboard_hashes: HashMap<u64, usize>,
}

/// An item taken out of the history but not yet deleted from the disk, so it
/// can still be put back ("Undo").
pub struct Removed {
    pub item: Arc<Item>,
    /// Where it was in `items()`, so it comes back in the same place.
    position: usize,
    embedding: Option<Arc<Embedding>>,
}

impl Library {
    pub fn open(store: Arc<Store>) -> Result<Self> {
        let items: Vec<Arc<Item>> = store.all_items()?.into_iter().map(Arc::new).collect();
        let lower = items.iter().map(|i| (i.id, lowered(i))).collect();
        let mut library = Self {
            ids: Ids(Arc::new(AtomicU64::new(store.next_id()?))),
            store,
            items,
            positions: HashMap::new(),
            lower,
            embeddings: HashMap::new(),
            tags: OnceLock::new(),
            snapshot: OnceLock::new(),
            clipboard_hashes: HashMap::new(),
        };
        library.reindex_from(0);
        Ok(library)
    }

    /// For the worker and the image files; history rows change only here.
    pub fn store(&self) -> &Arc<Store> {
        &self.store
    }

    pub fn items(&self) -> &[Arc<Item>] {
        &self.items
    }

    pub fn get(&self, id: u64) -> Option<&Item> {
        self.positions.get(&id).map(|&p| &*self.items[p])
    }

    /// What a search reads. O(1) pointer clone until the history changes.
    pub fn snapshot(&self) -> Arc<Snapshot> {
        Arc::clone(self.snapshot.get_or_init(|| {
            Arc::new(Snapshot::from_parts(
                self.items.clone(),
                &self.lower,
                &self.embeddings,
            ))
        }))
    }

    /// An id no item has used in this session.
    pub fn new_id(&mut self) -> u64 {
        self.ids.next()
    }

    /// Where `new_id` takes its ids from, for a thread that adds items.
    pub fn ids(&self) -> Ids {
        self.ids.clone()
    }

    /// The kind and content of every item: what a restore leaves out.
    pub fn contents(&self) -> HashSet<(Kind, u64)> {
        self.items.iter().map(|i| (i.kind, i.hash)).collect()
    }

    /// Saves items a restore made, with the ids it gave them and their
    /// formatting and pictures already saved, and adds them. Returns their
    /// ids and kinds.
    pub fn add_restored(&mut self, items: Vec<Item>) -> Result<Vec<(u64, Kind)>> {
        if let Err(e) = self.store.put_many(&items) {
            // Takes their formatting and pictures off the disk again.
            if let Err(cleanup) = self.store.delete_many(&items) {
                log::warn!("removing what a failed restore saved: {cleanup:#}");
            }
            return Err(e);
        }
        let added = items.iter().map(|i| (i.id, i.kind)).collect();
        for item in items {
            self.push(item);
        }
        Ok(added)
    }

    /// Saves a new item and adds it to the history.
    pub fn add(&mut self, item: Item) -> Result<()> {
        self.store.put(&item)?;
        self.push(item);
        Ok(())
    }

    /// Saves a batch of imported files in one transaction and adds them,
    /// skipping files imported before. Returns the ids and kinds added.
    pub fn add_imported(&mut self, batch: Vec<Item>) -> Result<Vec<(u64, Kind)>> {
        let mut known: HashSet<u64> = self
            .items
            .iter()
            .filter(|i| i.origin == Origin::Imported)
            .map(|i| i.hash)
            .collect();
        let mut new = Vec::new();
        for mut item in batch {
            // Also skips a second copy of a file within the batch.
            if known.insert(item.hash) {
                item.id = self.new_id();
                new.push(item);
            }
        }
        self.store.put_many(&new)?;
        let added = new.iter().map(|i| (i.id, i.kind)).collect();
        for item in new {
            self.push(item);
        }
        Ok(added)
    }

    fn push(&mut self, item: Item) {
        let pos = self.items.len();
        if item.origin == Origin::Clipboard {
            self.clipboard_hashes.entry(item.hash).or_insert(pos);
        }
        self.lower.insert(item.id, lowered(&item));
        self.positions.insert(item.id, pos);
        self.items.push(Arc::new(item));
        self.tags.take();
        self.snapshot.take();
    }

    /// The item to change; copied first if a search still reads it.
    fn get_mut(&mut self, id: u64) -> Option<&mut Item> {
        let p = *self.positions.get(&id)?;
        // Its tags or text may change.
        self.tags.take();
        self.snapshot.take();
        Some(Arc::make_mut(&mut self.items[p]))
    }

    /// The clipboard item with exactly this text.
    pub fn clipboard_text(&self, text: &str) -> Option<&Item> {
        let mut items = self.items.iter().map(|it| &**it);
        items.find(|it| {
            it.origin == Origin::Clipboard
                && matches!(it.kind, Kind::Text | Kind::Link)
                && *it.text == *text
        })
    }

    /// A repeated copy: the clipboard item with the same content counts as
    /// new again; it moves to the top and stays as it is otherwise. With
    /// `trimmed`, the text of a text copy without the spaces, tabs and line
    /// breaks at its ends, a clipboard text or link item whose text is the
    /// same once trimmed counts too, when no item has the very same
    /// content. Returns whether there was one.
    pub fn touch_duplicate(&mut self, hash: u64, trimmed: Option<&str>) -> Result<bool> {
        let same = self.clipboard_hashes.get(&hash).copied().filter(|&p| {
            self.items
                .get(p)
                .is_some_and(|i| i.origin == Origin::Clipboard && i.hash == hash)
        });
        let same_trimmed = || {
            let trimmed = trimmed?;
            self.items.iter().position(|i| {
                i.origin == Origin::Clipboard
                    && matches!(i.kind, Kind::Text | Kind::Link)
                    && i.text.trim() == trimmed
            })
        };
        let Some(p) = same.or_else(same_trimmed) else {
            return Ok(false);
        };
        let it = Arc::make_mut(&mut self.items[p]);
        it.created = now();
        let (id, created) = (it.id, it.created);
        self.store.update(id, |stored| stored.created = created)?;
        self.snapshot.take();
        Ok(true)
    }

    /// Copying an item from the list counts as a use ("Most used"), and makes
    /// a clipboard item recent.
    pub fn record_use(&mut self, id: u64) -> Result<()> {
        let Some(it) = self.get_mut(id) else {
            return Ok(());
        };
        it.uses = it.uses.saturating_add(1);
        if it.origin == Origin::Clipboard {
            it.created = now();
        }
        let (uses, created) = (it.uses, it.created);
        self.store.update(id, |stored| {
            stored.uses = uses;
            stored.created = created;
        })?;
        Ok(())
    }

    pub fn toggle_pin(&mut self, id: u64) -> Result<()> {
        let Some(it) = self.get_mut(id) else {
            return Ok(());
        };
        it.pinned = !it.pinned;
        let pinned = it.pinned;
        self.store.update(id, |stored| stored.pinned = pinned)?;
        Ok(())
    }

    /// Names an item, on one line, or takes its name off when `name` is
    /// empty. Returns whether that changed anything.
    pub fn set_name(&mut self, id: u64, name: &str) -> Result<bool> {
        let name = clean_name(name);
        if self.get(id).is_none_or(|it| it.name == name) {
            return Ok(false);
        }
        let Some(it) = self.get_mut(id) else {
            return Ok(false);
        };
        it.name = name.clone();
        let lower = lowered(it);
        self.lower.insert(id, lower);
        self.store.update(id, |stored| stored.name = name)?;
        Ok(true)
    }

    /// Replaces the text of a text or link item, updating its hash, link/text
    /// kind, search text, and clearing stale formatting and embeddings.
    pub fn update_text(&mut self, id: u64, new_text: String) -> Result<bool> {
        let Some(it) = self.get_mut(id) else {
            return Ok(false);
        };
        if !matches!(it.kind, Kind::Text | Kind::Link) {
            return Ok(false);
        }
        let new_hash = crate::store::fnv1a(new_text.as_bytes());
        let new_kind = crate::store::text_kind(&new_text);
        let was_formatted = it.formatted;
        let old_hash = it.hash;
        let is_clipboard = it.origin == Origin::Clipboard;
        let shared: Arc<str> = Arc::from(new_text.as_str());
        it.text = shared.clone();
        it.hash = new_hash;
        it.kind = new_kind;
        it.formatted = false;
        let new_lower = lowered(it);
        self.store.update(id, |stored| {
            stored.text = shared;
            stored.hash = new_hash;
            stored.kind = new_kind;
            stored.formatted = false;
        })?;
        if was_formatted {
            if let Err(e) = self.store.delete_formats(id) {
                log::warn!("removing stale formats for item {id}: {e:#}");
            }
        }
        self.lower.insert(id, new_lower);
        self.embeddings.remove(&id);
        if is_clipboard && old_hash != new_hash {
            self.rebuild_clipboard_hashes();
        }
        Ok(true)
    }

    /// Text the OCR worker found and already saved.
    pub fn set_ocr(&mut self, id: u64, text: &str) {
        if let Some(it) = self.get_mut(id) {
            it.ocr = Some(text.into());
            let lower = lowered(it);
            self.lower.insert(id, lower);
        }
    }

    /// Images the OCR worker has not read yet.
    pub fn images_without_ocr(&self) -> impl Iterator<Item = u64> + '_ {
        self.items
            .iter()
            .filter(|i| i.kind == Kind::Image && i.ocr.is_none())
            .map(|i| i.id)
    }

    // ----- tags --------------------------------------------------------------

    /// Every tag in use with its item count, most used first.
    pub fn all_tags(&self) -> Arc<[(String, usize)]> {
        self.tags.get_or_init(|| count_tags(&self.items)).clone()
    }

    /// Every tag in use, in lower case, the one on the oldest item first.
    pub fn tags_oldest_first(&self) -> Vec<String> {
        let mut oldest: HashMap<String, i64> = HashMap::new();
        for item in &self.items {
            for tag in &item.tags {
                let first = oldest.entry(tag.to_lowercase()).or_insert(item.created);
                *first = item.created.min(*first);
            }
        }
        let mut tags: Vec<(i64, String)> = oldest.into_iter().map(|(tag, at)| (at, tag)).collect();
        tags.sort();
        tags.into_iter().map(|(_, tag)| tag).collect()
    }

    pub fn any_has_tag(&self, tag: &str) -> bool {
        self.items.iter().any(|i| i.has_tag(tag))
    }

    /// Adds comma-separated tags, keeping the spelling of a tag already in use.
    pub fn add_tags(&mut self, id: u64, input: &str) -> Result<()> {
        let known = self.all_tags();
        let Some(it) = self.get_mut(id) else {
            return Ok(());
        };
        for t in input
            .split(',')
            .map(|t| t.trim().trim_start_matches('#').trim())
            .filter(|t| !t.is_empty())
        {
            let t: String = t.chars().take(MAX_TAG_CHARS).collect();
            if it.has_tag(&t) {
                continue;
            }
            let t = known
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(&t))
                .map(|(k, _)| k.clone())
                .unwrap_or(t);
            it.tags.push(t);
        }
        self.save_tags(id)
    }

    pub fn remove_tag(&mut self, id: u64, tag: &str) -> Result<()> {
        if let Some(it) = self.get_mut(id) {
            it.tags.retain(|t| !t.eq_ignore_ascii_case(tag));
        }
        self.save_tags(id)
    }

    /// Removes a tag from every item that has it. Returns the ids of the
    /// items that had it, for Undo.
    pub fn delete_tag(&mut self, tag: &str) -> Result<Vec<u64>> {
        let ids: Vec<u64> = self
            .items
            .iter()
            .filter(|i| i.has_tag(tag))
            .map(|i| i.id)
            .collect();
        for id in &ids {
            self.remove_tag(*id, tag)?;
        }
        Ok(ids)
    }

    /// Saves an item's tags, and only them, so OCR text saved meanwhile stays.
    fn save_tags(&mut self, id: u64) -> Result<()> {
        let Some(it) = self.get(id) else {
            return Ok(());
        };
        let (tags, lower) = (it.tags.clone(), lowered(it));
        self.store.update(id, |stored| stored.tags = tags)?;
        self.lower.insert(id, lower);
        self.snapshot.take();
        Ok(())
    }

    // ----- vectors -----------------------------------------------------------

    /// A newly loaded model's stored vectors replace the old model's.
    pub fn set_embeddings(&mut self, stored: Vec<(u64, Embedding)>) {
        self.embeddings = stored
            .into_iter()
            .map(|(id, e)| (id, Arc::new(e)))
            .collect();
        self.snapshot.take();
    }

    pub fn set_embedding(&mut self, id: u64, e: Embedding) {
        self.embeddings.insert(id, Arc::new(e));
        self.snapshot.take();
    }

    /// Another model is loading: the vectors in memory no longer match it.
    pub fn clear_embeddings(&mut self) {
        self.embeddings.clear();
        self.snapshot.take();
    }

    /// Items the current model has no vector for yet.
    pub fn missing_embeddings(&self) -> impl Iterator<Item = u64> + '_ {
        self.items
            .iter()
            .filter(|i| !self.embeddings.contains_key(&i.id))
            .map(|i| i.id)
    }

    // ----- removing ----------------------------------------------------------

    /// Takes an item out of the history in memory only: `forget` then deletes
    /// it from the disk, and `put_back` undoes the removal.
    pub fn take(&mut self, id: u64) -> Option<Removed> {
        let position = self.positions.remove(&id)?;
        let item = self.items.remove(position);
        self.reindex_from(position);
        self.lower.remove(&id);
        let embedding = self.embeddings.remove(&id);
        Some(Removed {
            item,
            position,
            embedding,
        })
    }

    pub fn put_back(&mut self, removed: Removed) {
        let Removed {
            item,
            position,
            embedding,
        } = removed;
        self.lower.insert(item.id, lowered(&item));
        if let Some(e) = embedding {
            self.embeddings.insert(item.id, e);
        }
        let position = position.min(self.items.len());
        self.items.insert(position, item);
        self.reindex_from(position);
    }

    /// Deletes a taken item from the disk: its row, vectors and image file.
    #[cfg(test)]
    pub fn forget(&self, removed: Removed) -> Result<()> {
        self.store.delete(&removed.item)
    }

    /// Deletes taken items from the disk in one transaction.
    pub fn forget_many(&self, removed: Vec<Removed>) -> Result<()> {
        let items: Vec<Item> = removed.iter().map(|r| Item::clone(&r.item)).collect();
        self.store.delete_many(&items)
    }

    /// How many items Clear history would delete.
    pub fn clearable_count(&self) -> usize {
        self.items.iter().filter(|i| is_clearable(i)).count()
    }

    /// Deletes the oldest clearable items beyond `max`. Returns the removed ids.
    pub fn prune(&mut self, max: usize) -> Result<Vec<u64>> {
        let doomed: HashSet<u64> = self.over_limit(max).into_iter().collect();
        self.remove_where(|i| doomed.contains(&i.id))
    }

    /// The oldest clearable items beyond `max`: what `prune` deletes.
    pub fn over_limit(&self, max: usize) -> Vec<u64> {
        let mut history: Vec<(i64, u64)> = self
            .items
            .iter()
            .filter(|i| is_clearable(i))
            .map(|i| (i.created, i.id))
            .collect();
        if history.len() <= max {
            return Vec::new();
        }
        history.sort();
        let excess = history.len() - max;
        history.into_iter().take(excess).map(|(_, id)| id).collect()
    }

    /// Deletes the clearable items copied before `cutoff` (Unix seconds).
    /// Returns the removed ids.
    pub fn prune_older_than(&mut self, cutoff: i64) -> Result<Vec<u64>> {
        self.remove_where(|i| is_clearable(i) && i.created < cutoff)
    }

    /// The clearable items copied before `cutoff`: what `prune_older_than`
    /// deletes.
    pub fn older_than(&self, cutoff: i64) -> Vec<u64> {
        self.items
            .iter()
            .filter(|i| is_clearable(i) && i.created < cutoff)
            .map(|i| i.id)
            .collect()
    }

    /// The items Clear history deletes: copies that aren't pinned, tagged
    /// or added as files.
    pub fn clearable(&self) -> Vec<u64> {
        self.items
            .iter()
            .filter(|i| is_clearable(i))
            .map(|i| i.id)
            .collect()
    }

    /// Deletes the matching items from the disk in one transaction, then from
    /// memory. If the disk part fails, nothing changes.
    fn remove_where(&mut self, doomed: impl Fn(&Item) -> bool) -> Result<Vec<u64>> {
        let removed: Vec<Item> = self
            .items
            .iter()
            .filter(|i| doomed(i))
            .map(|i| Item::clone(i))
            .collect();
        self.store.delete_many(&removed)?;
        let ids: Vec<u64> = removed.iter().map(|i| i.id).collect();
        for id in &ids {
            self.lower.remove(id);
            self.embeddings.remove(id);
            self.positions.remove(id);
        }
        self.items.retain(|i| !doomed(i));
        self.reindex_from(0);
        Ok(ids)
    }

    /// Brings `positions` up to date for the items from `start` on, after an
    /// item was inserted or removed there.
    fn reindex_from(&mut self, start: usize) {
        for (p, item) in self.items.iter().enumerate().skip(start) {
            self.positions.insert(item.id, p);
        }
        self.rebuild_clipboard_hashes();
        // Items came or went.
        self.tags.take();
        self.snapshot.take();
    }

    fn rebuild_clipboard_hashes(&mut self) {
        self.clipboard_hashes.clear();
        for (p, item) in self.items.iter().enumerate() {
            if item.origin == Origin::Clipboard {
                self.clipboard_hashes.entry(item.hash).or_insert(p);
            }
        }
    }
}

/// Every tag `items` use with its item count, most used first; a tag's
/// spellings count together.
fn count_tags(items: &[Arc<Item>]) -> Arc<[(String, usize)]> {
    let mut counts: HashMap<String, (String, usize)> = HashMap::new();
    for t in items.iter().flat_map(|i| &i.tags) {
        counts
            .entry(t.to_lowercase())
            .or_insert_with(|| (t.clone(), 0))
            .1 += 1;
    }
    let mut tags: Vec<(String, usize)> = counts.into_values().collect();
    tags.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
    });
    tags.into()
}

/// What keyword search looks in: the searchable text, normalized once.
fn lowered(item: &Item) -> Arc<str> {
    crate::search::normalize(&item.searchable_text()).into()
}

/// What the history limit and Clear history may delete: copied items the
/// user did not pin, tag or name. Imported files stay too.
fn is_clearable(item: &Item) -> bool {
    item.origin == Origin::Clipboard && !item.is_kept()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(name: &str) -> (std::path::PathBuf, Library) {
        let dir = std::env::temp_dir().join(format!("cbm-library-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Arc::new(Store::open(&dir.join("t.redb"), &dir).unwrap());
        (dir, Library::open(store).unwrap())
    }

    fn add(lib: &mut Library, text: &str, created: i64) -> u64 {
        let id = lib.new_id();
        let mut item = Item::new(id, Kind::Text, Origin::Clipboard, text.into());
        item.created = created;
        lib.add(item).unwrap();
        id
    }

    #[test]
    fn changes_reach_the_disk_and_survive_a_reopen() {
        let (dir, mut lib) = open("reopen");
        let a = add(&mut lib, "Invoice", 1);
        lib.toggle_pin(a).unwrap();
        lib.add_tags(a, "work, #Taxes").unwrap();
        lib.record_use(a).unwrap();
        let store = lib.store.clone();
        drop(lib);
        let lib = Library::open(store).unwrap();
        let it = lib.get(a).unwrap();
        assert!(it.pinned);
        assert_eq!(it.tags, ["work", "Taxes"]);
        assert_eq!(it.uses, 1);
        assert!(lib.lower[&a].contains("#taxes"), "tags are searchable");
        drop(lib);
        std::fs::remove_dir_all(dir).ok();
    }

    /// A name is saved, found by search on its own words beside the
    /// content's, and keeps its item; an empty one takes it off again.
    #[test]
    fn a_name_is_saved_searched_and_keeps_its_item() {
        let (dir, mut lib) = open("name");
        let a = add(&mut lib, "SA44 2000 0001 2345", 1);
        let b = add(&mut lib, "other", 2);
        assert!(lib.set_name(a, "  Company\n IBAN ").unwrap());
        assert!(!lib.set_name(a, "Company IBAN").unwrap(), "the same name");
        assert!(lib.lower[&a].contains("company iban"));
        assert!(lib.lower[&a].contains("sa44 2000"));
        let duplicate = lib.get(a).unwrap().hash;
        assert!(lib.touch_duplicate(duplicate, None).unwrap());
        assert_eq!(lib.clearable(), [b], "a named item stays");
        let store = lib.store.clone();
        drop(lib);
        let mut lib = Library::open(store).unwrap();
        assert_eq!(lib.get(a).unwrap().name.as_deref(), Some("Company IBAN"));
        assert!(lib.set_name(a, " ").unwrap());
        assert_eq!(lib.store.get(a).unwrap().unwrap().name, None);
        assert!(!lib.lower[&a].contains("company"));
        assert_eq!(lib.clearable().len(), 2);
        assert!(lib.set_name(b, &"x".repeat(500)).unwrap());
        let kept = lib.get(b).unwrap().name.as_ref().unwrap().len();
        assert_eq!(kept, MAX_NAME_CHARS);
        // The very same text is found, and nothing close to it.
        assert_eq!(
            clean_name("  Company \n IBAN "),
            Some("Company IBAN".into())
        );
        let text = lib.get(a).unwrap().text.clone();
        assert_eq!(lib.clipboard_text(&text).map(|it| it.id), Some(a));
        assert!(lib.clipboard_text(&format!("{text} ")).is_none());
        drop(lib);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn tags_keep_the_spelling_already_in_use() {
        let (dir, mut lib) = open("tags");
        let a = add(&mut lib, "a", 1);
        let b = add(&mut lib, "b", 2);
        lib.add_tags(a, "Work").unwrap();
        lib.add_tags(b, "work, work").unwrap();
        assert_eq!(lib.get(b).unwrap().tags, ["Work"]);
        assert_eq!(*lib.all_tags(), [("Work".to_string(), 2)]);
        assert_eq!(lib.delete_tag("WORK").unwrap(), [a, b]);
        assert!(!lib.any_has_tag("work"));
        drop(lib);
        std::fs::remove_dir_all(dir).ok();
    }

    /// Undo after removing a tag everywhere puts it back on the items that
    /// had it, and on no other.
    #[test]
    fn the_tag_on_the_oldest_item_comes_first() {
        let (dir, mut lib) = open("tag-age");
        for (created, tags) in [(30, "new, Work"), (10, "old"), (20, "work")] {
            let id = add(&mut lib, &created.to_string(), created);
            lib.add_tags(id, tags).unwrap();
        }
        assert_eq!(lib.tags_oldest_first(), ["old", "work", "new"]);
        drop(lib);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_tag_removed_everywhere_goes_back_on_its_items() {
        let (dir, mut lib) = open("tag-back");
        let a = add(&mut lib, "a", 1);
        let b = add(&mut lib, "b", 2);
        let c = add(&mut lib, "c", 3);
        lib.add_tags(a, "Work, Home").unwrap();
        lib.add_tags(c, "Work").unwrap();
        let had = lib.delete_tag("Work").unwrap();
        assert_eq!(had, [a, c]);
        for id in had {
            lib.add_tags(id, "Work").unwrap();
        }
        assert_eq!(lib.get(a).unwrap().tags, ["Home", "Work"]);
        assert!(lib.get(b).unwrap().tags.is_empty());
        assert_eq!(lib.store.get(c).unwrap().unwrap().tags, ["Work"], "saved");
        drop(lib);
        std::fs::remove_dir_all(dir).ok();
    }

    /// The tag list is worked out once and kept, so it must follow every
    /// change: tags added and removed, items taken, put back and cleared.
    #[test]
    fn the_tag_list_follows_every_change() {
        let (dir, mut lib) = open("tag-list");
        let a = add(&mut lib, "a", 1);
        let b = add(&mut lib, "b", 2);
        let counts = |lib: &Library| lib.all_tags().to_vec();
        assert!(counts(&lib).is_empty());
        lib.add_tags(a, "Work, Home").unwrap();
        lib.add_tags(b, "Work").unwrap();
        assert_eq!(
            counts(&lib),
            [("Work".to_string(), 2), ("Home".to_string(), 1)]
        );
        lib.remove_tag(a, "home").unwrap();
        assert_eq!(counts(&lib), [("Work".to_string(), 2)]);
        let taken = lib.take(b).unwrap();
        assert_eq!(counts(&lib), [("Work".to_string(), 1)]);
        lib.put_back(taken);
        assert_eq!(counts(&lib), [("Work".to_string(), 2)]);
        let c = add(&mut lib, "c", 3);
        lib.add_tags(c, "Later").unwrap();
        assert_eq!(counts(&lib).len(), 2);
        lib.delete_tag("work").unwrap();
        assert_eq!(counts(&lib), [("Later".to_string(), 1)]);
        drop(lib);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn deleting_by_age_keeps_pinned_tagged_and_imported_items() {
        let (dir, mut lib) = open("age");
        let old = add(&mut lib, "old", 100);
        let pinned = add(&mut lib, "pinned", 100);
        let tagged = add(&mut lib, "tagged", 100);
        let mut file = Item::new(lib.new_id(), Kind::Text, Origin::Imported, "a file".into());
        file.created = 100;
        let imported = file.id;
        lib.add(file).unwrap();
        let new = add(&mut lib, "new", 500);
        lib.toggle_pin(pinned).unwrap();
        lib.add_tags(tagged, "keep").unwrap();
        assert_eq!(lib.older_than(300), [old], "what would go, before it goes");
        assert_eq!(lib.prune_older_than(300).unwrap(), [old]);
        let mut left: Vec<u64> = lib.items().iter().map(|i| i.id).collect();
        left.sort();
        assert_eq!(left, [pinned, tagged, imported, new]);
        assert!(
            lib.store.get(old).unwrap().is_none(),
            "gone from the disk too"
        );
        drop(lib);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn prune_and_clear_keep_pinned_and_tagged_items() {
        let (dir, mut lib) = open("prune");
        let old = add(&mut lib, "old", 1);
        let pinned = add(&mut lib, "pinned", 2);
        let tagged = add(&mut lib, "tagged", 3);
        let new = add(&mut lib, "new", 4);
        lib.toggle_pin(pinned).unwrap();
        lib.add_tags(tagged, "keep").unwrap();
        assert_eq!(lib.clearable_count(), 2);
        assert_eq!(lib.prune(1).unwrap(), [old]);
        assert_eq!(lib.clearable_count(), 1);
        assert_eq!(lib.clearable(), [new]);
        let cleared = lib.take(new).unwrap();
        lib.forget(cleared).unwrap();
        assert_eq!(lib.clearable_count(), 0);
        let left: Vec<u64> = lib.items().iter().map(|i| i.id).collect();
        assert_eq!(left, [pinned, tagged]);
        assert_eq!(
            lib.get(tagged).unwrap().id,
            tagged,
            "found by id after removals"
        );
        assert!(lib.get(old).is_none() && lib.get(new).is_none());
        assert_eq!(lib.store.all_items().unwrap().len(), 2);
        drop(lib);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_taken_item_can_be_put_back_or_forgotten() {
        let (dir, mut lib) = open("undo");
        let a = add(&mut lib, "first", 1);
        let b = add(&mut lib, "second", 2);
        lib.set_embedding(a, Embedding::Dense(vec![1.0]));
        let removed = lib.take(a).unwrap();
        assert!(lib.get(a).is_none() && lib.embeddings.is_empty());
        assert_eq!(lib.get(b).unwrap().id, b, "found by id after a removal");
        lib.put_back(removed);
        assert_eq!(lib.items()[0].id, a, "it comes back in its place");
        assert_eq!(lib.get(a).unwrap().id, a);
        assert_eq!(lib.get(b).unwrap().id, b);
        assert!(lib.embeddings.contains_key(&a));
        let removed = lib.take(b).unwrap();
        lib.forget(removed).unwrap();
        assert!(lib.store.get(b).unwrap().is_none());
        drop(lib);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_search_snapshot_keeps_what_it_saw() {
        let (dir, mut lib) = open("snapshot");
        let a = add(&mut lib, "draft", 1);
        let seen = lib.snapshot();
        lib.toggle_pin(a).unwrap();
        lib.add_tags(a, "final").unwrap();
        assert!(!seen.items[0].pinned, "the search reads the item as it was");
        assert!(!seen.lower_by_idx[0].contains("final"));
        assert!(lib.get(a).unwrap().pinned);
        assert!(lib.lower[&a].contains("final"));
        drop(lib);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_repeated_copy_moves_the_old_item_to_the_top() {
        let (dir, mut lib) = open("duplicate");
        let a = add(&mut lib, "same", 1);
        let hash = lib.get(a).unwrap().hash;
        assert!(lib.touch_duplicate(hash, None).unwrap());
        assert!(lib.get(a).unwrap().created > 1);
        assert!(lib.store.get(a).unwrap().unwrap().created > 1);
        assert!(!lib.touch_duplicate(hash ^ 1, None).unwrap());
        drop(lib);
        std::fs::remove_dir_all(dir).ok();
    }

    /// A copy that differs only in the spaces, tabs and line breaks around
    /// its text merges with the clipboard text or link item when asked: the
    /// item keeps its own text and moves to the top. An item with the very
    /// same text comes first, and files and imported items don't count.
    #[test]
    fn a_copy_with_other_spaces_around_it_merges_when_asked() {
        let (dir, mut lib) = open("trimmed-duplicate");
        let hash = |text: &str| crate::store::fnv1a(text.as_bytes());
        let created = |lib: &Library, id: u64| lib.get(id).unwrap().created;
        let text = add(&mut lib, "  Meeting at 10\n", 1);
        let copy = " \tMeeting at 10\r\n\n";
        assert!(!lib.touch_duplicate(hash(copy), None).unwrap(), "off");
        assert_eq!(created(&lib, text), 1);
        assert!(lib.touch_duplicate(hash(copy), Some(copy.trim())).unwrap());
        assert!(created(&lib, text) > 1, "moved to the top");
        let stored = lib.store.get(text).unwrap().unwrap();
        assert!(stored.created > 1, "on the disk too");
        assert_eq!(&*lib.get(text).unwrap().text, "  Meeting at 10\n");
        assert!(!lib
            .touch_duplicate(hash("Meeting at 11"), Some("Meeting at 11"))
            .unwrap());

        let mut add_as = |kind: Kind, origin: Origin, text: &str| {
            let mut item = Item::new(lib.new_id(), kind, origin, text.into());
            item.created = 1;
            let id = item.id;
            lib.add(item).unwrap();
            id
        };
        let link = add_as(Kind::Link, Origin::Clipboard, "https://example.com\n");
        // An item with the very same text comes before an earlier one with
        // other spaces around it.
        let spaced = add_as(Kind::Text, Origin::Clipboard, "  Notes\n");
        let exact = add_as(Kind::Text, Origin::Clipboard, "Notes");
        // Files and imported items don't count.
        add_as(Kind::Files, Origin::Clipboard, "C:\\notes.txt");
        add_as(Kind::Text, Origin::Imported, "C:\\notes.txt");
        let link_copy = " https://example.com";
        assert!(lib
            .touch_duplicate(hash(link_copy), Some(link_copy.trim()))
            .unwrap());
        assert!(created(&lib, link) > 1, "a link");
        assert!(lib.touch_duplicate(hash("Notes"), Some("Notes")).unwrap());
        assert!(created(&lib, exact) > 1);
        assert_eq!(created(&lib, spaced), 1, "the very same text first");
        let path_copy = "C:\\notes.txt\n";
        assert!(!lib
            .touch_duplicate(hash(path_copy), Some(path_copy.trim()))
            .unwrap());
        drop(lib);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn an_import_skips_files_imported_before() {
        let (dir, mut lib) = open("import");
        let file = |text: &str| Item::new(0, Kind::Text, Origin::Imported, text.into());
        let first = lib
            .add_imported(vec![file("a"), file("b"), file("a")])
            .unwrap();
        assert_eq!(first.len(), 2);
        let second = lib.add_imported(vec![file("b"), file("c")]).unwrap();
        assert_eq!(second.len(), 1);
        let mut ids: Vec<u64> = lib
            .store
            .all_items()
            .unwrap()
            .iter()
            .map(|i| i.id)
            .collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 3, "three items, each with its own id");
        drop(lib);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn ocr_text_becomes_searchable() {
        let (dir, mut lib) = open("ocr");
        let id = lib.new_id();
        lib.add(Item::new(id, Kind::Image, Origin::Clipboard, "".into()))
            .unwrap();
        assert_eq!(lib.images_without_ocr().collect::<Vec<_>>(), [id]);
        lib.set_ocr(id, "Total Due");
        assert!(lib.lower[&id].contains("total due"));
        assert_eq!(lib.images_without_ocr().count(), 0);
        drop(lib);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn arabic_is_kept_as_search_compares_it() {
        let (dir, mut lib) = open("arabic");
        let id = add(&mut lib, "محضر الإجتماع", 1);
        assert!(lib.lower[&id].contains("الاجتماع"));
        assert_eq!(
            &*lib.get(id).unwrap().text,
            "محضر الإجتماع",
            "shown as copied"
        );
        drop(lib);
        std::fs::remove_dir_all(dir).ok();
    }

    /// How the window deletes several items with one Undo: taken from the
    /// last in the list to the first, put back the other way round.
    #[test]
    fn several_items_taken_last_first_come_back_in_their_places() {
        let (dir, mut lib) = open("group");
        let ids: Vec<u64> = (0..6)
            .map(|i| add(&mut lib, &format!("item {i}"), i))
            .collect();
        let before: Vec<u64> = lib.items().iter().map(|it| it.id).collect();
        let place = |lib: &Library, id: u64| lib.items().iter().position(|it| it.id == id);
        let mut group = [ids[1], ids[4], ids[2]];
        group.sort_by_key(|&id| std::cmp::Reverse(place(&lib, id)));
        let taken: Vec<Removed> = group.iter().filter_map(|&id| lib.take(id)).collect();
        assert_eq!(lib.items().len(), 3);
        for removed in taken.into_iter().rev() {
            lib.put_back(removed);
        }
        let after: Vec<u64> = lib.items().iter().map(|it| it.id).collect();
        assert_eq!(after, before);
        drop(lib);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn update_text_persists_changes_and_updates_kind_and_search_text() {
        let (dir, mut lib) = open("update_text");
        let id = lib.new_id();
        let mut it = Item::new(id, Kind::Text, Origin::Clipboard, "old text".into());
        it.formatted = true;
        lib.add(it).unwrap();
        lib.store()
            .put_formats(
                id,
                &crate::store::Formats {
                    html: Some(b"<b>old</b>".to_vec()),
                    rtf: None,
                },
            )
            .unwrap();

        let url = "https://example.com/docs".to_string();
        assert!(lib.update_text(id, url.clone()).unwrap());
        let updated = lib.get(id).unwrap();
        assert_eq!(&*updated.text, url);
        assert_eq!(updated.kind, Kind::Link);
        assert!(!updated.formatted);
        assert_eq!(updated.hash, crate::store::fnv1a(url.as_bytes()));
        assert!(lib.lower[&id].contains("example.com/docs"));
        assert!(lib.store().formats(id).unwrap().is_none());

        let store = lib.store().clone();
        drop(lib);
        let reopened = Library::open(store).unwrap();
        let reloaded = reopened.get(id).unwrap();
        assert_eq!(&*reloaded.text, url);
        assert_eq!(reloaded.kind, Kind::Link);
        assert!(!reloaded.formatted);
        drop(reopened);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn snapshot_is_shared_until_library_mutates() {
        let (dir, mut lib) = open("snapshot_share");
        let a = add(&mut lib, "alpha clip", 1);
        let snap1 = lib.snapshot();
        let snap2 = lib.snapshot();
        assert!(Arc::ptr_eq(&snap1, &snap2));

        assert!(lib
            .touch_duplicate(crate::store::fnv1a(b"alpha clip"), None)
            .unwrap());
        let snap3 = lib.snapshot();
        assert!(!Arc::ptr_eq(&snap1, &snap3));

        assert!(lib.touch_duplicate(0, Some("alpha clip")).unwrap());
        let snap4 = lib.snapshot();
        assert!(!Arc::ptr_eq(&snap3, &snap4));

        lib.toggle_pin(a).unwrap();
        let snap5 = lib.snapshot();
        assert!(!Arc::ptr_eq(&snap4, &snap5));

        lib.update_text(a, "beta clip".into()).unwrap();
        let snap6 = lib.snapshot();
        assert!(!Arc::ptr_eq(&snap5, &snap6));
        assert!(!lib
            .touch_duplicate(crate::store::fnv1a(b"alpha clip"), None)
            .unwrap());
        assert!(lib
            .touch_duplicate(crate::store::fnv1a(b"beta clip"), None)
            .unwrap());

        drop(lib);
        std::fs::remove_dir_all(dir).ok();
    }
}
