//! The key that encrypts the history, and encryption with it.
//!
//! The key is 32 random bytes. The history file keeps it sealed with DPAPI
//! (Windows encryption tied to the user's account), so only that account on
//! that PC can use it. Each item, image file and search vector is encrypted
//! with AES-256-GCM and a fresh random nonce, and bound to what it is and its
//! id (a vector also to its model), so a row or a file can't be swapped for
//! another. Systems without DPAPI keep the history plain.

use anyhow::{anyhow, bail, Context, Result};
use aws_lc_rs::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM, NONCE_LEN};
use aws_lc_rs::rand::{SecureRandom, SystemRandom};

/// The first byte of an encrypted value. A plain item starts with `{`, and a
/// later format would get another number.
const FORMAT: u8 = 1;
const TAG_LEN: usize = 16;

pub struct Vault {
    key: LessSafeKey,
    random: SystemRandom,
}

impl Vault {
    /// A new random key, with its sealed form to store. `None` on systems
    /// without DPAPI, where the history stays plain.
    pub fn create() -> Result<Option<(Vault, Vec<u8>)>> {
        let random = SystemRandom::new();
        let mut raw = [0u8; 32];
        random
            .fill(&mut raw)
            .map_err(|_| anyhow!("no random numbers for a key"))?;
        let Some(sealed) = crate::secure::protect(&raw)? else {
            return Ok(None);
        };
        Ok(Some((Self::from_raw(&raw)?, sealed)))
    }

    /// The key from its sealed form. Fails on another Windows account or PC.
    pub fn open(sealed: &[u8]) -> Result<Vault> {
        Self::from_raw(&crate::secure::unprotect(sealed)?)
    }

    fn from_raw(raw: &[u8]) -> Result<Vault> {
        let key = UnboundKey::new(&AES_256_GCM, raw)
            .map_err(|_| anyhow!("the key has the wrong length"))?;
        Ok(Vault {
            key: LessSafeKey::new(key),
            random: SystemRandom::new(),
        })
    }

    /// `plain` encrypted and bound to `context`, which says what it is.
    pub fn seal(&self, context: &[u8], plain: &[u8]) -> Result<Vec<u8>> {
        let mut nonce = [0u8; NONCE_LEN];
        self.random
            .fill(&mut nonce)
            .map_err(|_| anyhow!("no random numbers for encryption"))?;
        let mut body = plain.to_vec();
        self.key
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(context),
                &mut body,
            )
            .map_err(|_| anyhow!("encrypting failed"))?;
        let mut out = Vec::with_capacity(1 + NONCE_LEN + body.len());
        out.push(FORMAT);
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&body);
        Ok(out)
    }

    /// What `seal` was given, if `sealed` is intact and bound to `context`.
    pub fn unseal(&self, context: &[u8], sealed: &[u8]) -> Result<Vec<u8>> {
        let (&format, rest) = sealed.split_first().context("an empty encrypted value")?;
        if format != FORMAT {
            bail!("an encrypted value in an unknown format ({format})");
        }
        if rest.len() < NONCE_LEN + TAG_LEN {
            bail!("an encrypted value that is too short");
        }
        let (nonce, body) = rest.split_at(NONCE_LEN);
        let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| anyhow!("a bad nonce"))?;
        let mut body = body.to_vec();
        let plain = self
            .key
            .open_in_place(nonce, Aad::from(context), &mut body)
            .map_err(|_| anyhow!("an encrypted value is damaged or belongs elsewhere"))?;
        Ok(plain.to_vec())
    }
}

/// Whether `bytes` came from `seal`: a plain item starts with `{` instead.
pub fn is_sealed(bytes: &[u8]) -> bool {
    bytes.first() == Some(&FORMAT)
}

/// What an item row is bound to.
pub fn item_context(id: u64) -> Vec<u8> {
    [b"item ".as_slice(), &id.to_le_bytes()].concat()
}

/// What a text's formatting row is bound to.
pub fn formats_context(id: u64) -> Vec<u8> {
    [b"formats ".as_slice(), &id.to_le_bytes()].concat()
}

/// What an image file is bound to.
pub fn image_context(id: u64) -> Vec<u8> {
    [b"image ".as_slice(), &id.to_le_bytes()].concat()
}

/// What a search vector row is bound to: its item and the model that made
/// it. The id has a fixed length and comes first, so no other pair of a
/// model and an id gives the same bytes.
pub fn vector_context(model: &str, id: u64) -> Vec<u8> {
    [b"vector ".as_slice(), &id.to_le_bytes(), model.as_bytes()].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_vault() -> Vault {
        Vault::from_raw(&[9; 32]).unwrap()
    }

    #[test]
    fn a_sealed_value_opens_again_and_hides_its_text() {
        let vault = test_vault();
        let sealed = vault.seal(&item_context(1), b"my secret copy").unwrap();
        assert!(is_sealed(&sealed));
        assert!(!sealed.windows(6).any(|w| w == b"secret"));
        assert_eq!(
            vault.unseal(&item_context(1), &sealed).unwrap(),
            b"my secret copy"
        );
        // The same text never seals the same way twice.
        assert_ne!(
            sealed,
            vault.seal(&item_context(1), b"my secret copy").unwrap()
        );
    }

    #[test]
    fn a_changed_or_moved_value_is_refused() {
        let vault = test_vault();
        let sealed = vault.seal(&item_context(1), b"my secret copy").unwrap();
        assert!(
            vault.unseal(&item_context(2), &sealed).is_err(),
            "another item"
        );
        assert!(
            vault.unseal(&image_context(1), &sealed).is_err(),
            "an image"
        );
        let mut changed = sealed.clone();
        *changed.last_mut().unwrap() ^= 1;
        assert!(
            vault.unseal(&item_context(1), &changed).is_err(),
            "a changed byte"
        );
        let other = Vault::from_raw(&[8; 32]).unwrap();
        assert!(
            other.unseal(&item_context(1), &sealed).is_err(),
            "another key"
        );
        assert!(!is_sealed(br#"{"id":1}"#));
    }

    #[cfg(windows)]
    #[test]
    fn the_key_is_sealed_for_this_account() {
        let (vault, sealed) = Vault::create().unwrap().expect("DPAPI on Windows");
        let reopened = Vault::open(&sealed).unwrap();
        let value = vault.seal(&item_context(3), b"copy").unwrap();
        assert_eq!(reopened.unseal(&item_context(3), &value).unwrap(), b"copy");
        assert!(Vault::open(b"not a sealed key").is_err());
    }

    /// A value that 0.12.2 sealed with the `ring` crate, before the app
    /// moved to `aws-lc-rs`: key `[9; 32]`, `item_context(7)`.
    const SEALED_BY_RING: &str = "017c93de15f088ce03f448ef1658d13fbe16c8ceadbe514aa4d45daffe43ad6ba4ba4294a62ff576fb1ea694629a77";

    fn from_hex(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn a_history_sealed_by_an_older_version_still_opens() {
        let sealed = from_hex(SEALED_BY_RING);
        let plain = test_vault().unseal(&item_context(7), &sealed).unwrap();
        assert_eq!(plain, b"a copy from 0.12.2");
    }

    /// The same nonce gives the same bytes as before, so an older version
    /// opens what this one seals (after an update is rolled back, say).
    #[test]
    fn sealing_gives_the_bytes_an_older_version_gave() {
        let sealed = from_hex(SEALED_BY_RING);
        let nonce: [u8; NONCE_LEN] = sealed[1..1 + NONCE_LEN].try_into().unwrap();
        let mut body = b"a copy from 0.12.2".to_vec();
        test_vault()
            .key
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(item_context(7)),
                &mut body,
            )
            .unwrap();
        assert_eq!([&[FORMAT][..], &nonce, &body].concat(), sealed);
    }
}
