//! Persistent storage for history items and their embeddings (redb, pure Rust).
//!
//! Images are written as PNG files next to the database; the database keeps
//! metadata, OCR text and one embedding per (model, item).
//!
//! On Windows the items, the copied images' files and the embeddings are
//! encrypted with the history's key (see `vault`).

use std::borrow::Cow;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use redb::{
    Database, ReadableDatabase, ReadableTable, ReadableTableMetadata, TableDefinition, TableError,
    TableHandle,
};
use serde::{Deserialize, Serialize};

use crate::embed::Embedding;
use crate::i18n::t;
use crate::vault::{self, Vault};

const ITEMS: TableDefinition<u64, &[u8]> = TableDefinition::new("items");
/// A table of embeddings, by model key and item id.
type VectorTable = TableDefinition<'static, (&'static str, u64), &'static [u8]>;
/// The embeddings of a history without a key, as `Embedding::to_bytes`.
const EMBEDDINGS: VectorTable = TableDefinition::new("embeddings");
/// The embeddings of a history with a key, each sealed to its model and
/// item. They need a table of their own: a plain multi-vector row starts
/// with the same byte as a sealed value, so the two can't share one.
const VECTORS: VectorTable = TableDefinition::new("vectors");
/// The model keys that have rows in the embeddings' table, so deleting an
/// item visits one row per model instead of scanning every stored vector.
const MODELS: TableDefinition<&str, ()> = TableDefinition::new("models");
/// Facts about the file itself, such as `schema_version`.
const META: TableDefinition<&str, u64> = TableDefinition::new("meta");
/// The history's key, sealed for the Windows account (`HISTORY_KEY`).
const SECRETS: TableDefinition<&str, &[u8]> = TableDefinition::new("secrets");
/// The formatted versions of text items (`Formats`), read only to paste.
const FORMATS: TableDefinition<u64, &[u8]> = TableDefinition::new("formats");
const HISTORY_KEY: &str = "history_key";

/// The stored format. A file from a later app version is refused rather
/// than misread. Where the secrets table holds a key, item rows and the
/// copied images' files are encrypted, and those images' paths are
/// relative to the images folder, and its embeddings are sealed in VECTORS.
/// Since 0.12.0 the format stays 3: an older version only misses those
/// embeddings and indexes again.
const SCHEMA_VERSION: u64 = 3;

/// redb's page cache defaults to 1 GiB, on top of the history the app already
/// holds in memory; a clipboard history needs far less.
const CACHE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Text,
    Link,
    Image,
    Files,
}

impl Kind {
    /// Its name in the interface language.
    pub fn label(self) -> String {
        match self {
            Kind::Text => t!("kind-text"),
            Kind::Link => t!("kind-link"),
            Kind::Image => t!("kind-image"),
            Kind::Files => t!("kind-files"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Origin {
    Clipboard,
    /// Added from disk via import / drag-and-drop; never auto-pruned.
    Imported,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    pub id: u64,
    pub kind: Kind,
    pub origin: Origin,
    /// Text content, or the newline-separated paths for `Files`.
    /// Shared so that cloning an item never copies large text.
    pub text: Arc<str>,
    /// PNG on disk for `Image` items.
    pub image: Option<PathBuf>,
    pub width: u32,
    pub height: u32,
    /// Text recognised in the image; `None` = not processed yet.
    pub ocr: Option<Arc<str>>,
    pub pinned: bool,
    /// Unix seconds.
    pub created: i64,
    pub hash: u64,
    /// File this item was imported from.
    #[serde(default)]
    pub source: Option<PathBuf>,
    /// User labels, as typed; compared case-insensitively.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Times it was copied back from the list ("Most used").
    #[serde(default)]
    pub uses: u32,
    /// The program it was copied from, as in `chrome.exe`, when known.
    #[serde(default)]
    pub app: Option<String>,
    /// That program's whole path, for its own name and icon. Copies made
    /// before 0.6 don't have it.
    #[serde(default)]
    pub program: Option<PathBuf>,
    /// It has formatted versions in the store (`Store::formats`).
    #[serde(default)]
    pub formatted: bool,
    /// What the user calls it: its title in place of its content's first
    /// line. Items saved before 0.16 have none.
    #[serde(default)]
    pub name: Option<String>,
}

impl Item {
    /// A new item copied now, with nothing optional set yet.
    pub fn new(id: u64, kind: Kind, origin: Origin, text: Arc<str>) -> Self {
        Self {
            id,
            kind,
            origin,
            hash: fnv1a(text.as_bytes()),
            text,
            image: None,
            width: 0,
            height: 0,
            ocr: None,
            pinned: false,
            created: now(),
            source: None,
            tags: Vec::new(),
            uses: 0,
            app: None,
            program: None,
            formatted: false,
            name: None,
        }
    }

    /// Everything keyword search looks at.
    pub fn searchable_text(&self) -> String {
        let mut s = String::from(&*self.text);
        if let Some(name) = &self.name {
            s.push('\n');
            s.push_str(name);
        }
        // A link is found by its letters as people read them too.
        if self.kind == Kind::Link {
            let readable = crate::net::readable_url(&self.text);
            if readable != *self.text {
                s.push('\n');
                s.push_str(&readable);
            }
        }
        if let Some(o) = self.ocr.as_deref().filter(|o| !o.is_empty()) {
            s.push('\n');
            s.push_str(o);
        }
        if let Some(p) = &self.source {
            s.push('\n');
            s.push_str(&p.to_string_lossy());
        }
        // "#work" and plain "work" both find a tagged item.
        for t in &self.tags {
            s.push_str("\n#");
            s.push_str(t);
        }
        s
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| t.eq_ignore_ascii_case(tag))
    }

    /// Kept by pruning and "Clear history": the user marked it as worth keeping.
    pub fn is_kept(&self) -> bool {
        self.pinned || !self.tags.is_empty() || self.name.is_some()
    }

    /// Its name, or without one its content's title.
    pub fn title(&self) -> String {
        match &self.name {
            Some(name) => name.clone(),
            None => self.content_title(),
        }
    }

    /// First non-empty line, shortened; never copies the whole text.
    pub fn content_title(&self) -> String {
        let src: &str = match self.kind {
            Kind::Image => match self.ocr.as_deref() {
                Some(o) if !o.trim().is_empty() => o,
                _ => {
                    return match &self.source {
                        Some(p) => p
                            .file_name()
                            .map(|f| f.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                        // Its size is on the line under the title.
                        None => t!("item-image"),
                    };
                }
            },
            _ => &self.text,
        };
        let mut lines = src.lines().map(str::trim).filter(|l| !l.is_empty());
        let line = lines.next().unwrap_or("");
        // A first line without a letter or a digit, such as the bracket JSON
        // starts with, says nothing alone: the next lines follow it.
        let mut joined = String::new();
        if !line.chars().any(char::is_alphanumeric) {
            joined.push_str(line);
            for next in lines.take(TITLE_LINES) {
                joined.push(' ');
                joined.extend(next.chars().take(TITLE_LENGTH));
                if joined.chars().count() > TITLE_LENGTH {
                    break;
                }
            }
        }
        let line = if joined.is_empty() { line } else { &joined };
        let mut out: String = line.chars().take(TITLE_LENGTH).collect();
        if line.chars().nth(TITLE_LENGTH).is_some() {
            out.push('…');
        }
        out
    }
}

/// How many letters of an item's text its title shows at most.
const TITLE_LENGTH: usize = 120;

/// How many more lines a title takes in when the first one says nothing.
const TITLE_LINES: usize = 6;

/// The formatted versions of a text copy, as the clipboard had them, so a
/// paste can give them back unchanged.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Formats {
    /// The clipboard's "HTML Format" data, header included.
    pub html: Option<Vec<u8>>,
    /// The clipboard's "Rich Text Format" data.
    pub rtf: Option<Vec<u8>>,
}

impl Formats {
    /// Each version as a presence byte, a length and the bytes.
    fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for part in [&self.html, &self.rtf] {
            match part {
                Some(bytes) => {
                    out.push(1);
                    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
                    out.extend_from_slice(bytes);
                }
                None => out.push(0),
            }
        }
        out
    }

    fn decode(mut bytes: &[u8]) -> Result<Self> {
        let mut part = || -> Result<Option<Vec<u8>>> {
            let (&present, rest) = bytes.split_first().context("formatting is cut short")?;
            bytes = rest;
            if present == 0 {
                return Ok(None);
            }
            let length = bytes.get(..4).context("formatting is cut short")?;
            let length = u32::from_le_bytes(length.try_into()?) as usize;
            let data = bytes
                .get(4..4 + length)
                .context("formatting is cut short")?;
            bytes = &bytes[4 + length..];
            Ok(Some(data.to_vec()))
        };
        let html = part()?;
        let rtf = part()?;
        Ok(Self { html, rtf })
    }
}

pub struct Store {
    db: Database,
    vault: Option<Arc<Vault>>,
    pub images: ImageFiles,
    /// Where the history went when this Windows account couldn't open it; a
    /// new, empty one took its place, and the app says so once.
    pub moved_aside: Option<PathBuf>,
}

impl Store {
    /// Opens the history, creating it if needed. On Windows it is encrypted:
    /// one whose key this account can't open, or a plain one an older version
    /// wrote, is moved aside for a new, empty one.
    pub fn open(db_path: &Path, images_dir: &Path) -> Result<Self> {
        let mut db = open_database(db_path)?;
        let mut moved_aside = None;
        let vault = match stored_key(&db)? {
            Some(sealed) => match Vault::open(&sealed) {
                Ok(vault) => Some(vault),
                Err(e) => {
                    log::error!("the history's key can't be opened on this account: {e:#}");
                    drop(db);
                    moved_aside = Some(move_aside(db_path, images_dir)?);
                    db = open_database(db_path)?;
                    new_key(&db)?
                }
            },
            // Without DPAPI a history is always plain; on Windows a plain one
            // with items was written by an older version, which isn't read.
            None if cfg!(windows) && has_items(&db)? => {
                log::error!("the history was written by an older version; starting a new one");
                drop(db);
                moved_aside = Some(move_aside(db_path, images_dir)?);
                db = open_database(db_path)?;
                new_key(&db)?
            }
            None => new_key(&db)?,
        };
        if vault.is_some() {
            drop_plain_vectors(&mut db);
        }
        let vault = vault.map(Arc::new);
        Ok(Self {
            db,
            images: ImageFiles {
                dir: images_dir.to_path_buf(),
                vault: vault.clone(),
            },
            vault,
            moved_aside,
        })
    }

    /// Whether the items, images and embeddings are encrypted.
    pub fn is_encrypted(&self) -> bool {
        self.vault.is_some()
    }

    /// The table that keeps the embeddings: sealed ones apart from plain ones.
    fn vector_table(&self) -> VectorTable {
        if self.vault.is_some() {
            VECTORS
        } else {
            EMBEDDINGS
        }
    }

    /// The stored form of an embedding: sealed to its model and item when
    /// there is a key.
    fn encode_vector(&self, model: &str, id: u64, embedding: &Embedding) -> Result<Vec<u8>> {
        let bytes = embedding.to_bytes();
        match &self.vault {
            Some(vault) => vault.seal(&vault::vector_context(model, id), &bytes),
            None => Ok(bytes),
        }
    }

    fn decode_vector(&self, model: &str, id: u64, stored: &[u8]) -> Result<Embedding> {
        let bytes = match &self.vault {
            Some(vault) => Cow::Owned(vault.unseal(&vault::vector_context(model, id), stored)?),
            None => Cow::Borrowed(stored),
        };
        Embedding::from_bytes(&bytes).context("an embedding in an unknown layout")
    }

    /// The stored form of an item: encrypted when there is a key.
    fn encode(&self, item: &Item) -> Result<Vec<u8>> {
        let json = serde_json::to_vec(item)?;
        match &self.vault {
            Some(vault) => vault.seal(&vault::item_context(item.id), &json),
            None => Ok(json),
        }
    }

    fn decode(&self, id: u64, stored: &[u8]) -> Result<Item> {
        let json = if vault::is_sealed(stored) {
            let vault = self
                .vault
                .as_ref()
                .context("an encrypted item, but no key")?;
            Cow::Owned(vault.unseal(&vault::item_context(id), stored)?)
        } else {
            Cow::Borrowed(stored)
        };
        Ok(serde_json::from_slice(&json)?)
    }

    pub fn all_items(&self) -> Result<Vec<Item>> {
        let txn = self.db.begin_read()?;
        let table = txn.open_table(ITEMS)?;
        let mut out = Vec::new();
        for row in table.iter()? {
            let (k, v) = row?;
            match self.decode(k.value(), v.value()) {
                Ok(item) => out.push(item),
                Err(e) => log::warn!("skipping unreadable item {}: {e:#}", k.value()),
            }
        }
        Ok(out)
    }

    pub fn get(&self, id: u64) -> Result<Option<Item>> {
        let txn = self.db.begin_read()?;
        let table = txn.open_table(ITEMS)?;
        // Bound first: what `get` returns borrows the table.
        let item = match table.get(id)? {
            Some(v) => Some(self.decode(id, v.value())?),
            None => None,
        };
        Ok(item)
    }

    pub fn next_id(&self) -> Result<u64> {
        let txn = self.db.begin_read()?;
        let table = txn.open_table(ITEMS)?;
        let next = table.last()?.map(|(k, _)| k.value() + 1).unwrap_or(1);
        Ok(next)
    }

    pub fn put(&self, item: &Item) -> Result<()> {
        self.put_many(std::slice::from_ref(item))
    }

    /// Saves items in one transaction: one disk sync for a whole import batch
    /// instead of one per file.
    pub fn put_many(&self, items: &[Item]) -> Result<()> {
        if items.is_empty() {
            return Ok(());
        }
        let txn = self.db.begin_write()?;
        {
            let mut table = txn.open_table(ITEMS)?;
            for item in items {
                table.insert(item.id, self.encode(item)?.as_slice())?;
            }
        }
        txn.commit()?;
        Ok(())
    }

    /// Changes fields of a stored item in one transaction. The UI and the OCR
    /// worker both write items; with whole-item writes, one could undo the
    /// other's change (a pin lost to an OCR result). Returns the saved item, or
    /// `None` if it was deleted meanwhile, which then stays deleted.
    pub fn update(&self, id: u64, change: impl FnOnce(&mut Item)) -> Result<Option<Item>> {
        let txn = self.db.begin_write()?;
        let saved = {
            let mut table = txn.open_table(ITEMS)?;
            let stored: Option<Item> = table
                .get(id)?
                .map(|v| self.decode(id, v.value()))
                .transpose()?;
            let Some(mut item) = stored else {
                return Ok(None);
            };
            change(&mut item);
            table.insert(id, self.encode(&item)?.as_slice())?;
            item
        };
        txn.commit()?;
        Ok(Some(saved))
    }

    /// Saves the formatted versions of a text item.
    pub fn put_formats(&self, id: u64, formats: &Formats) -> Result<()> {
        let bytes = formats.encode();
        let stored = match &self.vault {
            Some(vault) => vault.seal(&vault::formats_context(id), &bytes)?,
            None => bytes,
        };
        let txn = self.db.begin_write()?;
        txn.open_table(FORMATS)?.insert(id, stored.as_slice())?;
        txn.commit()?;
        Ok(())
    }

    /// The formatted versions of a text item, if it has any.
    pub fn formats(&self, id: u64) -> Result<Option<Formats>> {
        let txn = self.db.begin_read()?;
        let table = txn.open_table(FORMATS)?;
        let Some(stored) = table.get(id)? else {
            return Ok(None);
        };
        let bytes = match &self.vault {
            Some(vault) => vault.unseal(&vault::formats_context(id), stored.value())?,
            None => stored.value().to_vec(),
        };
        Formats::decode(&bytes).map(Some)
    }

    /// Removes any stored formatted versions of a text item.
    pub fn delete_formats(&self, id: u64) -> Result<()> {
        let txn = self.db.begin_write()?;
        txn.open_table(FORMATS)?.remove(id)?;
        txn.commit()?;
        Ok(())
    }

    #[cfg(test)]
    pub fn delete(&self, item: &Item) -> Result<()> {
        self.delete_many(std::slice::from_ref(item))
    }

    /// Removes items with their vectors under every model, in one transaction
    /// (one disk sync however many there are), then their image files.
    pub fn delete_many(&self, items: &[Item]) -> Result<()> {
        if items.is_empty() {
            return Ok(());
        }
        let txn = self.db.begin_write()?;
        {
            let models: Vec<String> = txn
                .open_table(MODELS)?
                .iter()?
                .filter_map(|row| row.ok())
                .map(|(k, _)| k.value().to_string())
                .collect();
            let mut table = txn.open_table(ITEMS)?;
            let mut vectors = txn.open_table(self.vector_table())?;
            let mut formats = txn.open_table(FORMATS)?;
            for item in items {
                table.remove(item.id)?;
                formats.remove(item.id)?;
                for model in &models {
                    vectors.remove((model.as_str(), item.id))?;
                }
            }
        }
        txn.commit()?;
        for item in items {
            if let Some(p) = &item.image {
                if item.origin == Origin::Clipboard {
                    self.images.remove(p);
                }
            }
        }
        Ok(())
    }

    pub fn put_embedding(&self, model: &str, id: u64, e: &Embedding) -> Result<()> {
        self.put_embeddings(model, &[(id, e)])
    }

    /// Saves vectors for one model in one transaction: one disk sync for a
    /// whole indexing batch instead of one per item.
    pub fn put_embeddings(&self, model: &str, rows: &[(u64, &Embedding)]) -> Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        let txn = self.db.begin_write()?;
        {
            let mut table = txn.open_table(self.vector_table())?;
            for (id, e) in rows {
                table.insert((model, *id), self.encode_vector(model, *id, e)?.as_slice())?;
            }
            txn.open_table(MODELS)?.insert(model, ())?;
        }
        txn.commit()?;
        Ok(())
    }

    /// All embeddings stored for `model`. One that can't be read is
    /// skipped, and its item gets a new one.
    pub fn embeddings(&self, model: &str) -> Result<Vec<(u64, Embedding)>> {
        let txn = self.db.begin_read()?;
        let table = match txn.open_table(self.vector_table()) {
            // The first embedding saved makes the table.
            Err(TableError::TableDoesNotExist(_)) => return Ok(Vec::new()),
            table => table?,
        };
        let mut out = Vec::new();
        for row in table.range((model, 0u64)..=(model, u64::MAX))? {
            let (k, v) = row?;
            let id = k.value().1;
            match self.decode_vector(model, id, v.value()) {
                Ok(e) => out.push((id, e)),
                Err(e) => log::warn!("skipping the unreadable embedding of item {id}: {e:#}"),
            }
        }
        Ok(out)
    }
}

/// Drops the plain embeddings 0.11.0 kept in a history with a key. Nothing
/// reads them since that history's embeddings are sealed in VECTORS, so the
/// items are indexed again. The file is then compacted, which writes it
/// again without the plain copies its free space still holds. Compacting
/// needs the file to itself, so this runs while the history opens. A
/// failure is logged, and the next start tries again.
fn drop_plain_vectors(db: &mut Database) {
    let dropped = (|| -> Result<bool> {
        let has_plain = db
            .begin_read()?
            .list_tables()?
            .any(|table| table.name() == EMBEDDINGS.name());
        if !has_plain {
            return Ok(false);
        }
        let txn = db.begin_write()?;
        txn.delete_table(EMBEDDINGS)?;
        txn.commit()?;
        Ok(true)
    })();
    match dropped {
        Ok(false) => {}
        Ok(true) => {
            log::info!("dropped the plain embeddings an older version kept");
            if let Err(e) = db.compact(redb::CompactionMode::Balanced) {
                log::warn!(
                    "compacting the history after dropping its plain embeddings failed: {e:#}"
                );
            }
        }
        Err(e) => log::error!("dropping the plain embeddings failed: {e:#}"),
    }
}

/// The files of copied images, encrypted when the history has a key. Cheap
/// to clone, for the threads that read and write them.
#[derive(Clone)]
pub struct ImageFiles {
    dir: PathBuf,
    vault: Option<Arc<Vault>>,
}

impl ImageFiles {
    /// The file a stored image path names. Encrypted images are stored
    /// relative to the images folder; imported ones keep the path of the
    /// user's own file.
    pub fn path(&self, stored: &Path) -> PathBuf {
        if stored.is_absolute() {
            stored.to_path_buf()
        } else {
            self.dir.join(stored)
        }
    }

    /// Saves a copied image. Returns the path to keep in its item.
    pub fn save(&self, id: u64, rgba: &image::RgbaImage) -> Result<PathBuf> {
        let mut png = Vec::new();
        rgba.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)?;
        self.save_png(id, &png)
    }

    /// Saves the PNG file of a copied image, such as one from a backup.
    /// Returns the path to keep in its item.
    pub fn save_png(&self, id: u64, png: &[u8]) -> Result<PathBuf> {
        let Some(vault) = &self.vault else {
            let path = self.dir.join(format!("{id}.png"));
            std::fs::write(&path, png)?;
            return Ok(path);
        };
        let name = PathBuf::from(format!("{id}.png.enc"));
        std::fs::write(
            self.dir.join(&name),
            vault.seal(&vault::image_context(id), png)?,
        )?;
        Ok(name)
    }

    /// An image of the history, decoded.
    pub fn open(&self, id: u64, stored: &Path) -> Result<image::DynamicImage> {
        let path = self.path(stored);
        if path.extension().is_none_or(|e| e != "enc") {
            return Ok(image::open(&path)?);
        }
        Ok(image::load_from_memory(&self.read(id, stored)?)?)
    }

    /// The file of an image of the history as it was saved, decrypted: a
    /// PNG for a copied image.
    pub fn read(&self, id: u64, stored: &Path) -> Result<Vec<u8>> {
        let path = self.path(stored);
        let bytes = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
        if path.extension().is_none_or(|e| e != "enc") {
            return Ok(bytes);
        }
        let vault = self
            .vault
            .as_ref()
            .context("an encrypted image, but no key")?;
        vault.unseal(&vault::image_context(id), &bytes)
    }

    /// Deletes a copied image's file. Files outside the images folder are
    /// the user's own, and stay.
    fn remove(&self, stored: &Path) {
        let path = self.path(stored);
        if !path.starts_with(&self.dir) {
            return;
        }
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                log::warn!("deleting {}: {e}", path.display());
            }
            _ => {}
        }
    }
}

fn open_database(path: &Path) -> Result<Database> {
    let db = redb::Builder::new()
        .set_cache_size(CACHE_BYTES)
        .create(path)
        .context("opening database")?;
    create_tables(&db)?;
    Ok(db)
}

/// Creates missing tables and stamps the file with SCHEMA_VERSION; a file
/// from a later version is refused. The embeddings' table, which depends
/// on the key, is made by the first embedding saved.
fn create_tables(db: &Database) -> Result<()> {
    let txn = db.begin_write()?;
    {
        txn.open_table(ITEMS)?;
        txn.open_table(SECRETS)?;
        txn.open_table(FORMATS)?;
        txn.open_table(MODELS)?;
        let mut meta = txn.open_table(META)?;
        let version = meta.get("schema_version")?.map_or(1, |v| v.value());
        if version > SCHEMA_VERSION {
            bail!("the history was saved by a newer version of the app (format {version}); update the app");
        }
        meta.insert("schema_version", SCHEMA_VERSION)?;
    }
    txn.commit()?;
    Ok(())
}

/// The history's key as stored: sealed for the Windows account.
fn stored_key(db: &Database) -> Result<Option<Vec<u8>>> {
    let txn = db.begin_read()?;
    let table = txn.open_table(SECRETS)?;
    // Bound first: what `get` returns borrows the table.
    let key = table.get(HISTORY_KEY)?.map(|v| v.value().to_vec());
    Ok(key)
}

fn has_items(db: &Database) -> Result<bool> {
    let txn = db.begin_read()?;
    Ok(!txn.open_table(ITEMS)?.is_empty()?)
}

/// Gives an empty history a new key. `None` on systems without DPAPI.
fn new_key(db: &Database) -> Result<Option<Vault>> {
    let Some((vault, sealed)) = Vault::create()? else {
        return Ok(None);
    };
    let txn = db.begin_write()?;
    txn.open_table(SECRETS)?
        .insert(HISTORY_KEY, sealed.as_slice())?;
    txn.commit()?;
    Ok(Some(vault))
}

/// Moves a history this account can't open out of the way, whole: it opens
/// again on the account and PC that made it. Returns where it went.
fn move_aside(db_path: &Path, images_dir: &Path) -> Result<PathBuf> {
    let stamp = chrono::Local::now().format("%Y-%m-%d-%H%M%S");
    let aside = db_path.with_file_name(format!("history-unreadable-{stamp}.redb"));
    std::fs::rename(db_path, &aside)
        .with_context(|| format!("moving the unreadable history to {}", aside.display()))?;
    if images_dir.exists() {
        let images_aside = images_dir.with_file_name(format!("images-unreadable-{stamp}"));
        std::fs::rename(images_dir, &images_aside)
            .with_context(|| format!("moving its images to {}", images_aside.display()))?;
        std::fs::create_dir_all(images_dir)?;
    }
    Ok(aside)
}

/// FNV-1a: a stable hash for de-duplication (std's hasher may change between releases).
pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn text_kind(text: &str) -> Kind {
    if looks_like_link(text) {
        Kind::Link
    } else {
        Kind::Text
    }
}

pub fn looks_like_link(s: &str) -> bool {
    let t = s.trim();
    !t.contains(char::is_whitespace)
        && (t.starts_with("http://") || t.starts_with("https://") || t.starts_with("www."))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: u64, text: &str) -> Item {
        Item::new(id, Kind::Text, Origin::Clipboard, text.into())
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cbm-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn file_contains(path: &Path, text: &str) -> bool {
        let bytes = std::fs::read(path).unwrap();
        bytes.windows(text.len()).any(|w| w == text.as_bytes())
    }

    /// A history without a key, as systems without DPAPI keep it.
    fn plain_store(path: &Path, dir: &Path) -> Store {
        Store {
            db: open_database(path).unwrap(),
            vault: None,
            images: ImageFiles {
                dir: dir.to_path_buf(),
                vault: None,
            },
            moved_aside: None,
        }
    }

    /// A row of an embeddings' table as it is stored.
    fn stored_row(store: &Store, table: VectorTable, model: &str, id: u64) -> Option<Vec<u8>> {
        let txn = store.db.begin_read().unwrap();
        let table = txn.open_table(table).ok()?;
        let row = table.get((model, id)).unwrap();
        row.map(|stored| stored.value().to_vec())
    }

    fn has_table(store: &Store, table: VectorTable) -> bool {
        let txn = store.db.begin_read().unwrap();
        let mut tables = txn.list_tables().unwrap();
        tables.any(|handle| handle.name() == table.name())
    }

    /// Whether `stored` is `embedding` sealed to its model and item, with
    /// none of its plain bytes showing.
    #[cfg(windows)]
    fn is_sealed_vector(
        store: &Store,
        model: &str,
        id: u64,
        embedding: &Embedding,
        stored: &[u8],
    ) -> bool {
        let plain = embedding.to_bytes();
        let vault = store.vault.as_ref().unwrap();
        let unsealed = vault.unseal(&vault::vector_context(model, id), stored);
        let shows_plain = stored.windows(plain.len()).any(|w| w == plain.as_slice());
        unsealed.is_ok_and(|bytes| bytes == plain) && !shows_plain
    }

    #[test]
    fn formats_keep_each_version_or_its_absence() {
        for formats in [
            Formats::default(),
            Formats {
                html: Some(b"<b>hi</b>".to_vec()),
                rtf: None,
            },
            Formats {
                html: None,
                rtf: Some(b"{\\rtf1 hi}".to_vec()),
            },
            Formats {
                html: Some(Vec::new()),
                rtf: Some(b"x".to_vec()),
            },
        ] {
            assert_eq!(Formats::decode(&formats.encode()).unwrap(), formats);
        }
        assert!(
            Formats::decode(&[1, 9, 0, 0, 0, b'x']).is_err(),
            "cut short"
        );
    }

    #[test]
    fn formatting_is_stored_apart_and_deleted_with_its_item() {
        let dir = temp_dir("formats");
        let path = dir.join("history.redb");
        let store = Store::open(&path, &dir).unwrap();
        let mut it = item(1, "bold words");
        it.formatted = true;
        store.put(&it).unwrap();
        let formats = Formats {
            html: Some(b"<b>bold words in a formatted copy</b>".to_vec()),
            rtf: Some(b"{\\rtf1 {\\b bold words in a formatted copy}}".to_vec()),
        };
        store.put_formats(1, &formats).unwrap();
        assert_eq!(store.formats(1).unwrap(), Some(formats));
        assert_eq!(store.formats(2).unwrap(), None);
        if store.is_encrypted() {
            drop(store);
            assert!(!file_contains(&path, "formatted copy"));
            let store = Store::open(&path, &dir).unwrap();
            store.delete(&it).unwrap();
            assert_eq!(store.formats(1).unwrap(), None);
        } else {
            store.delete(&it).unwrap();
            assert_eq!(store.formats(1).unwrap(), None);
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[cfg(windows)]
    #[test]
    fn a_new_history_is_encrypted() {
        let dir = temp_dir("encrypted");
        let path = dir.join("history.redb");
        let store = Store::open(&path, &dir).unwrap();
        assert!(store.is_encrypted());
        store.put(&item(1, "a secret phrase")).unwrap();
        assert_eq!(&*store.get(1).unwrap().unwrap().text, "a secret phrase");
        let image = image::RgbaImage::from_pixel(4, 3, image::Rgba([10, 20, 30, 255]));
        let stored = store.images.save(5, &image).unwrap();
        assert_eq!(stored, PathBuf::from("5.png.enc"));
        assert!(!std::fs::read(dir.join(&stored))
            .unwrap()
            .starts_with(b"\x89PNG"));
        assert_eq!(store.images.open(5, &stored).unwrap().into_rgba8(), image);
        drop(store);
        assert!(!file_contains(&path, "a secret phrase"));
        let store = Store::open(&path, &dir).unwrap();
        assert_eq!(&*store.get(1).unwrap().unwrap().text, "a secret phrase");
        drop(store);
        std::fs::remove_dir_all(dir).ok();
    }

    #[cfg(windows)]
    #[test]
    fn a_plain_history_from_an_older_version_is_moved_aside() {
        let dir = temp_dir("plain");
        let path = dir.join("history.redb");
        let images_dir = dir.join("images");
        std::fs::create_dir_all(&images_dir).unwrap();
        // Plain rows and no key, as an older version wrote them.
        {
            let db = Database::create(&path).unwrap();
            let txn = db.begin_write().unwrap();
            {
                let mut items = txn.open_table(ITEMS).unwrap();
                let it = item(1, "plain text");
                items
                    .insert(it.id, serde_json::to_vec(&it).unwrap().as_slice())
                    .unwrap();
            }
            txn.commit().unwrap();
        }
        let store = Store::open(&path, &images_dir).unwrap();
        let aside = store
            .moved_aside
            .clone()
            .expect("the old history is moved aside");
        assert!(file_contains(&aside, "plain text"), "kept as it was");
        assert!(store.is_encrypted());
        assert!(store.all_items().unwrap().is_empty());
        drop(store);
        std::fs::remove_dir_all(dir).ok();
    }

    #[cfg(windows)]
    #[test]
    fn a_history_this_account_cant_open_is_moved_aside() {
        let dir = temp_dir("aside");
        let path = dir.join("history.redb");
        let images_dir = dir.join("images");
        std::fs::create_dir_all(&images_dir).unwrap();
        let store = Store::open(&path, &images_dir).unwrap();
        store.put(&item(1, "from another account")).unwrap();
        drop(store);
        // What another account's key looks like here: one DPAPI can't open.
        {
            let db = Database::create(&path).unwrap();
            let txn = db.begin_write().unwrap();
            txn.open_table(SECRETS)
                .unwrap()
                .insert(HISTORY_KEY, b"another account's key".as_slice())
                .unwrap();
            txn.commit().unwrap();
        }
        let store = Store::open(&path, &images_dir).unwrap();
        let aside = store
            .moved_aside
            .clone()
            .expect("the old history is moved aside");
        assert!(aside.exists());
        assert!(store.is_encrypted());
        assert!(store.all_items().unwrap().is_empty());
        assert!(images_dir.is_dir());
        drop(store);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn deletes_reach_every_model() {
        let dir = temp_dir("models");
        let store = Store::open(&dir.join("t.redb"), &dir).unwrap();
        let it = item(1, "a");
        store.put(&it).unwrap();
        for model in ["m1", "m2"] {
            store
                .put_embedding(model, 1, &Embedding::Dense(vec![1.0]))
                .unwrap();
        }
        store.delete(&it).unwrap();
        assert!(store.embeddings("m1").unwrap().is_empty());
        assert!(store.embeddings("m2").unwrap().is_empty());
        drop(store);
        std::fs::remove_dir_all(dir).ok();
    }

    #[cfg(windows)]
    #[test]
    fn embeddings_are_sealed_and_read_back() {
        let dir = temp_dir("sealed-vectors");
        let path = dir.join("t.redb");
        let store = Store::open(&path, &dir).unwrap();
        assert!(store.embeddings("m").unwrap().is_empty(), "no table yet");
        let dense = Embedding::Dense(vec![0.6, 0.8]);
        let multi = Embedding::from_rows(vec![vec![1.0, 0.0], vec![0.0, 1.0]]);
        store
            .put_embeddings("m", &[(1, &dense), (2, &multi)])
            .unwrap();
        for (id, embedding) in [(1, &dense), (2, &multi)] {
            let stored = stored_row(&store, VECTORS, "m", id).unwrap();
            assert!(is_sealed_vector(&store, "m", id, embedding, &stored));
        }
        assert!(!has_table(&store, EMBEDDINGS), "nothing is kept plain");
        drop(store);
        let store = Store::open(&path, &dir).unwrap();
        assert_eq!(store.embeddings("m").unwrap(), [(1, dense), (2, multi)]);
        store.delete(&item(2, "")).unwrap();
        assert_eq!(stored_row(&store, VECTORS, "m", 2), None);
        drop(store);
        std::fs::remove_dir_all(dir).ok();
    }

    #[cfg(windows)]
    #[test]
    fn an_embedding_moved_to_another_item_or_model_is_refused() {
        let dir = temp_dir("moved-vector");
        let store = Store::open(&dir.join("t.redb"), &dir).unwrap();
        let embedding = Embedding::Dense(vec![1.0, 0.0]);
        store.put_embedding("m", 1, &embedding).unwrap();
        let sealed = stored_row(&store, VECTORS, "m", 1).unwrap();
        // The same bytes under another item, and under another model.
        let txn = store.db.begin_write().unwrap();
        {
            let mut table = txn.open_table(VECTORS).unwrap();
            table.insert(("m", 2), sealed.as_slice()).unwrap();
            table.insert(("other", 1), sealed.as_slice()).unwrap();
        }
        txn.commit().unwrap();
        assert_eq!(store.embeddings("m").unwrap(), [(1, embedding)]);
        assert!(store.embeddings("other").unwrap().is_empty());
        drop(store);
        std::fs::remove_dir_all(dir).ok();
    }

    #[cfg(windows)]
    #[test]
    fn plain_embeddings_from_an_older_version_are_dropped() {
        let dir = temp_dir("drop-plain");
        let path = dir.join("t.redb");
        let store = Store::open(&path, &dir).unwrap();
        store.put_many(&[item(1, "one")]).unwrap();
        let dense = Embedding::Dense(vec![0.6, 0.8, 0.125, 0.375]);
        // A plain row, as 0.11.0 kept it.
        let txn = store.db.begin_write().unwrap();
        {
            let mut table = txn.open_table(EMBEDDINGS).unwrap();
            table.insert(("m", 1), dense.to_bytes().as_slice()).unwrap();
            let mut models = txn.open_table(MODELS).unwrap();
            models.insert("m", ()).unwrap();
        }
        txn.commit().unwrap();
        drop(store);

        // Opening the history drops them and compacts the file. The file
        // is read while the store is closed: an open one is locked.
        drop(Store::open(&path, &dir).unwrap());
        let file = std::fs::read(&path).unwrap();
        let plain = dense.to_bytes();
        let left = file.windows(plain.len()).any(|w| w == plain.as_slice());
        assert!(!left, "no plain copy left in the file's free space");
        let store = Store::open(&path, &dir).unwrap();
        assert!(!has_table(&store, EMBEDDINGS), "the plain table is gone");
        assert!(store.embeddings("m").unwrap().is_empty(), "indexed again");
        assert_eq!(store.all_items().unwrap().len(), 1, "the item stays");
        drop(store);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_history_without_a_key_keeps_its_embeddings_plain() {
        let dir = temp_dir("plain-vectors");
        let store = plain_store(&dir.join("t.redb"), &dir);
        assert!(store.embeddings("m").unwrap().is_empty(), "no table yet");
        store.put(&item(1, "one")).unwrap();
        let multi = Embedding::from_rows(vec![vec![1.0, 0.0], vec![0.0, 1.0]]);
        store.put_embedding("m", 1, &multi).unwrap();
        assert_eq!(
            stored_row(&store, EMBEDDINGS, "m", 1),
            Some(multi.to_bytes())
        );
        assert!(!has_table(&store, VECTORS));
        assert!(has_table(&store, EMBEDDINGS), "plain, in the plain table");
        assert_eq!(store.embeddings("m").unwrap(), [(1, multi)]);
        store.delete(&item(1, "one")).unwrap();
        assert!(store.embeddings("m").unwrap().is_empty());
        drop(store);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_file_from_a_newer_version_is_refused() {
        let dir = temp_dir("newer");
        let path = dir.join("t.redb");
        drop(Store::open(&path, &dir).unwrap());
        {
            let db = Database::create(&path).unwrap();
            let txn = db.begin_write().unwrap();
            txn.open_table(META)
                .unwrap()
                .insert("schema_version", 99)
                .unwrap();
            txn.commit().unwrap();
        }
        let refused = Store::open(&path, &dir)
            .err()
            .expect("a newer format must be refused");
        assert!(format!("{refused:#}").contains("newer version"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn batches_are_saved_and_deleted_together() {
        let dir = temp_dir("batch");
        let store = Store::open(&dir.join("t.redb"), &dir).unwrap();
        let items = [item(1, "one"), item(2, "two"), item(3, "three")];
        store.put_many(&items).unwrap();
        assert_eq!(store.all_items().unwrap().len(), 3);
        let v = Embedding::Dense(vec![0.5, 0.5]);
        store
            .put_embeddings("m", &[(1, &v), (2, &v), (3, &v)])
            .unwrap();
        assert_eq!(store.embeddings("m").unwrap().len(), 3);
        store.delete_many(&items[..2]).unwrap();
        assert_eq!(store.all_items().unwrap().len(), 1);
        assert_eq!(store.embeddings("m").unwrap().len(), 1);
        drop(store);
        std::fs::remove_dir_all(dir).ok();
    }

    /// An item saved before names came reads as one without a name, and a
    /// name takes the title's place and is searched.
    #[test]
    fn a_name_is_the_title_and_old_items_have_none() {
        let mut saved = serde_json::to_value(item(1, "SA44 2000 0001")).unwrap();
        let fields = saved.as_object_mut().unwrap();
        assert!(fields.remove("name").is_some(), "saved with the item");
        let mut it: Item = serde_json::from_value(saved).unwrap();
        assert_eq!(it.name, None);
        assert_eq!(it.title(), "SA44 2000 0001");
        assert!(!it.is_kept());
        it.name = Some("Company IBAN".into());
        assert_eq!(it.title(), "Company IBAN");
        assert_eq!(it.content_title(), "SA44 2000 0001");
        let searched = it.searchable_text();
        assert!(searched.contains("Company IBAN") && searched.contains("SA44 2000 0001"));
        assert!(it.is_kept(), "naming it says it is worth keeping");
    }

    #[test]
    fn a_title_goes_on_when_the_first_line_is_only_brackets() {
        let title = |text: &str| item(1, text).title();
        assert_eq!(title("\n  Lunch at noon \nBring the plan"), "Lunch at noon");
        assert_eq!(
            title("{\n  \"name\": \"Sara\",\n  \"city\": \"Riyadh\"\n}"),
            "{ \"name\": \"Sara\", \"city\": \"Riyadh\" }"
        );
        assert_eq!(title("---"), "---");
        assert_eq!(title(" \n "), "");
        // Long lines after the brackets are cut as a long first line is.
        let long = title(&format!("[\n{}", "كلمة ".repeat(5000)));
        assert_eq!(long.chars().count(), TITLE_LENGTH + 1);
        assert!(long.starts_with("[ كلمة") && long.ends_with('…'));
    }

    #[test]
    fn roundtrip_items_and_embeddings() {
        let dir = std::env::temp_dir().join(format!("cbm-store-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Store::open(&dir.join("t.redb"), &dir).unwrap();
        assert_eq!(store.next_id().unwrap(), 1);
        store.put(&item(1, "hello")).unwrap();
        store.put(&item(2, "world")).unwrap();
        assert_eq!(store.next_id().unwrap(), 3);
        store
            .put_embedding("m", 1, &Embedding::Dense(vec![1.0, 0.0]))
            .unwrap();
        store
            .put_embedding("m", 2, &Embedding::from_rows(vec![vec![0.0, 1.0]; 3]))
            .unwrap();
        store
            .put_embedding("other", 2, &Embedding::Dense(vec![0.5]))
            .unwrap();
        assert_eq!(store.embeddings("m").unwrap().len(), 2);
        store.delete(&item(2, "world")).unwrap();
        assert_eq!(store.all_items().unwrap().len(), 1);
        assert_eq!(store.embeddings("m").unwrap().len(), 1);
        assert!(store.embeddings("other").unwrap().is_empty());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn updates_change_only_their_own_fields() {
        let dir = std::env::temp_dir().join(format!("cbm-update-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Store::open(&dir.join("t.redb"), &dir).unwrap();
        store.put(&item(1, "screenshot")).unwrap();
        // The UI pins while OCR runs; the OCR result then saves only its text.
        store.update(1, |it| it.pinned = true).unwrap();
        store
            .update(1, |it| it.ocr = Some("found text".into()))
            .unwrap();
        let it = store.get(1).unwrap().unwrap();
        assert!(it.pinned);
        assert_eq!(it.ocr.as_deref(), Some("found text"));
        // An item deleted meanwhile is not brought back.
        assert!(store.update(2, |it| it.pinned = true).unwrap().is_none());
        assert!(store.get(2).unwrap().is_none());
        drop(store);
        std::fs::remove_dir_all(dir).ok();
    }

    /// Fills a data folder with made-up items over the last two weeks, for
    /// checking the window and taking screenshots without anyone's history:
    /// `SAMPLE_HOME=<empty folder> cargo test -- --ignored sample_history`,
    /// then start the app with CLIPBOARD_MANAGER_HOME set to that folder.
    #[test]
    #[ignore]
    fn sample_history() {
        let home = std::env::var("SAMPLE_HOME").expect("SAMPLE_HOME");
        let paths = crate::config::Paths::at(PathBuf::from(home)).unwrap();
        let store = Store::open(&paths.db, &paths.images).unwrap();
        let hour = 3600;
        let day = 24 * hour;
        let samples: [(Kind, &str, &str, i64); 17] = [
            (Kind::Text, "Meeting moved to Thursday at 10:30, room 4B.", "Teams.exe", hour / 6),
            (Kind::Link, "https://www.rust-lang.org/learn", "chrome.exe", hour),
            (Kind::Text, "#5865F2", "Figma.exe", 2 * hour),
            (Kind::Text, "fn main() {\n    println!(\"Hello, world!\");\n}", "Code.exe", 3 * hour),
            (Kind::Text, "Invoice 4821: 3 boxes of paper, 2 toner cartridges. Total 1,240 SAR, due on the 15th.", "OUTLOOK.EXE", 5 * hour),
            (Kind::Text, "موعد الاجتماع يوم الخميس الساعة العاشرة والنصف صباحًا", "Teams.exe", day + 2 * hour),
            (Kind::Link, "https://ar.wikipedia.org/wiki/%D8%A7%D9%84%D8%B1%D9%8A%D8%A7%D8%B6", "msedge.exe", day + 4 * hour),
            (Kind::Text, "C:\\Users\\Public\\Documents\\report-2026.pdf", "explorer.exe", day + 5 * hour),
            (Kind::Text, "The quick brown fox jumps over the lazy dog. Pack my box with five dozen liquor jugs. How vexingly quick daft zebras jump! Sphinx of black quartz, judge my vow. The five boxing wizards jump quickly, and a wizard's job is to vex chumps quickly in fog.", "WINWORD.EXE", day + 7 * hour),
            (Kind::Files, "C:\\Users\\Public\\Documents\\budget-2026.xlsx\nC:\\Users\\Public\\Pictures\\team-photo.jpg", "explorer.exe", day + 7 * hour),
            (Kind::Text, "git commit -m \"Fix the release notes\"", "cmd.exe", 2 * day),
            (Kind::Text, "rgb(88, 101, 242)", "Code.exe", 3 * day),
            (Kind::Link, "https://github.com/NourEldin-Osama/clipboard-manager/releases", "chrome.exe", 4 * day),
            (Kind::Text, "Dear team, the new version is out. Please update and tell me what you think.", "OUTLOOK.EXE", 6 * day),
            (Kind::Text, "SELECT name, total FROM orders WHERE total > 1000 ORDER BY total DESC;", "Code.exe", 8 * day),
            (Kind::Text, "Grocery list: milk, eggs, bread, dates, olive oil", "Notepad.exe", 11 * day),
            (Kind::Text, "مرحبًا بالعالم", "Notepad.exe", 13 * day),
        ];
        // The programs the items came from, so they show real icons and
        // names, as real copies always do. In this order: SAMPLE_PROGRAMS,
        // pairs of a program's file name and its path separated by ";"
        // (`Teams.exe=C:\...\ms-teams.exe;Code.exe=...`), for programs
        // Windows keeps where a test can't find them; then four every
        // Windows PC has; then the path Windows notes under App Paths for
        // the current user or the machine. A path counts only if its file
        // is there; an item with none shows the stand-in icon.
        let listed: Vec<(String, PathBuf)> = std::env::var("SAMPLE_PROGRAMS")
            .unwrap_or_default()
            .split(';')
            .filter_map(|pair| pair.split_once('='))
            .map(|(name, path)| (name.trim().to_lowercase(), PathBuf::from(path.trim())))
            .collect();
        let system = std::env::var_os("SystemRoot").map(PathBuf::from);
        let edge = PathBuf::from(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe");
        let known = |app: &str| -> Option<PathBuf> {
            let system = system.as_ref()?;
            Some(match app {
                "Notepad.exe" => system.join("System32").join("notepad.exe"),
                "explorer.exe" => system.join("explorer.exe"),
                "cmd.exe" => system.join("System32").join("cmd.exe"),
                "msedge.exe" => edge.clone(),
                _ => return None,
            })
        };
        let program_of = |app: &str| -> Option<PathBuf> {
            let there = |path: &PathBuf| path.is_file();
            let name = app.to_lowercase();
            let listed = listed
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, p)| p.clone());
            listed
                .filter(there)
                .or_else(|| known(app).filter(there))
                .or_else(|| registered_program(app).filter(there))
        };
        let now = now();
        let mut id = store.next_id().unwrap();
        for (kind, text, app, age) in samples {
            let mut it = Item::new(id, kind, Origin::Clipboard, text.into());
            it.created = now - age;
            it.app = Some(app.into());
            it.program = program_of(app);
            it.pinned = text.starts_with("Meeting") || text.starts_with("git");
            if text.starts_with("Invoice") {
                it.tags = vec!["work".into()];
            }
            store.put(&it).unwrap();
            id += 1;
        }
        // Two pictures: a chart, and a photo-like gradient.
        for (n, age) in [(0u32, hour / 2), (1, 2 * day + hour)] {
            let picture = image::RgbaImage::from_fn(480, 320, |x, y| {
                if n == 0 {
                    let bar = x / 80;
                    let top = 300 - (bar * 37 % 240 + 40);
                    if y > top && x % 80 > 12 {
                        image::Rgba([88, 101, 242, 255])
                    } else {
                        image::Rgba([250, 250, 252, 255])
                    }
                } else {
                    image::Rgba([(x / 2) as u8, (100 + y / 4) as u8, 180, 255])
                }
            });
            let mut it = Item::new(id, Kind::Image, Origin::Clipboard, "".into());
            it.created = now - age;
            it.app = Some("SnippingTool.exe".into());
            it.program = program_of("SnippingTool.exe");
            it.image = Some(store.images.save(id, &picture).unwrap());
            it.width = picture.width();
            it.height = picture.height();
            store.put(&it).unwrap();
            id += 1;
        }
    }

    /// Where Windows notes the program `app` (a file name such as
    /// `chrome.exe`) is: the value under App Paths in the current user's
    /// part of the registry, else in the machine's.
    #[cfg(windows)]
    fn registered_program(app: &str) -> Option<PathBuf> {
        let key = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{app}");
        [
            windows_registry::CURRENT_USER,
            windows_registry::LOCAL_MACHINE,
        ]
        .into_iter()
        .find_map(|root| root.open(&key).ok()?.get_string("").ok())
        .map(|path| PathBuf::from(with_variables(path.trim().trim_matches('"'))))
    }

    #[cfg(not(windows))]
    fn registered_program(_app: &str) -> Option<PathBuf> {
        None
    }

    /// `text` with each `%NAME%` replaced by that environment variable, as
    /// Windows reads a path such as `%ProgramFiles%\App\app.exe`.
    #[cfg(windows)]
    fn with_variables(text: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some((before, after)) = rest.split_once('%') {
            let Some((name, next)) = after.split_once('%') else {
                break;
            };
            out.push_str(before);
            match std::env::var(name) {
                Ok(value) => out.push_str(&value),
                Err(_) => out.push_str(&format!("%{name}%")),
            }
            rest = next;
        }
        out.push_str(rest);
        out
    }
}
