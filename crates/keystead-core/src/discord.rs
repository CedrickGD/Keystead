//! The Discord bot file.
//!
//! A vault can have a Discord bot ([`crate::model::VaultData::discord_bot`]).
//! The bot never sees the vault or the master password: after every change
//! the desktop app writes the items marked "für Discord"
//! ([`crate::model::VaultItem::discord`]; only logins and notes, not
//! trashed) as one file, sealed with the bot's own random key, into a folder
//! of the user's choice (a share of the NAS the bot runs on). The bot
//! (`crates/keystead-discord`) gets the key once and reads that file.
//!
//! File layout: [`BOT_FILE_MAGIC`] ‖ 24-byte nonce ‖ XChaCha20-Poly1305
//! ciphertext of the JSON [`BotFile`] (tag appended), the magic as AAD.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::crypto::{self, SecretKey, KEY_LEN, NONCE_LEN};
use crate::error::{Error, Result};
use crate::format;
use crate::model::{ItemType, SsoData, VaultData};

/// Name of the bot file inside the chosen folder.
pub const BOT_FILE_NAME: &str = "keystead-discord.ksbot";
/// First bytes of a bot file (format version 1).
pub const BOT_FILE_MAGIC: &[u8; 8] = b"KSBOT\x001\n";
/// Version inside the JSON.
pub const BOT_FILE_VERSION: u32 = 1;
/// A bot file larger than this is refused when read.
pub const BOT_FILE_MAX_BYTES: usize = 32 * 1024 * 1024;

/// The decrypted content of a bot file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BotFile {
    pub version: u32,
    /// Name of the vault the items come from.
    pub vault_name: String,
    /// Unix ms when the desktop app wrote the file.
    pub exported_at: i64,
    pub items: Vec<BotItem>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BotItemKind {
    #[default]
    Login,
    Note,
}

/// One item as the bot sees it. `Debug` never prints a secret.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BotItem {
    pub id: String,
    pub kind: BotItemKind,
    pub name: String,
    /// Folder name ("" = none).
    pub folder: String,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub username: String,
    pub password: String,
    pub uris: Vec<String>,
    /// TOTP seed (base32 or `otpauth://` URI), "" = none.
    pub totp: String,
    pub notes: String,
    pub sso: Option<SsoData>,
    pub updated_at: i64,
}

impl std::fmt::Debug for BotItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BotItem")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field("name", &self.name)
            .field("password_len", &self.password.len())
            .field("has_totp", &!self.totp.is_empty())
            .field("notes_len", &self.notes.len())
            .finish()
    }
}

/// A fresh bot key: Base64 (standard, padded) of 32 random bytes.
pub fn new_key() -> Result<String> {
    let key = crypto::random_key()?;
    Ok(crypto::b64_encode(&key[..]))
}

/// Parses a bot key as [`new_key`] makes it (surrounding whitespace is
/// ignored). Anything else → `invalid_input:bot_key`.
pub fn parse_key(key: &str) -> Result<SecretKey> {
    let bytes = zeroize::Zeroizing::new(
        crypto::b64_decode(key.trim()).map_err(|_| Error::invalid("bot_key"))?,
    );
    if bytes.len() != KEY_LEN {
        return Err(Error::invalid("bot_key"));
    }
    let mut out = SecretKey::new([0u8; KEY_LEN]);
    out.copy_from_slice(&bytes);
    Ok(out)
}

/// The items of `data` the bot may see: logins and notes marked
/// `discord` – or all of them with the bot's `share_all` –, not in the
/// trash, in vault order.
pub fn bot_file(data: &VaultData, vault_name: &str, now: i64) -> BotFile {
    let folder_name = |id: &Option<String>| {
        id.as_deref()
            .and_then(|id| data.folders.iter().find(|f| f.id == id))
            .map(|f| f.name.clone())
            .unwrap_or_default()
    };
    let share_all = data.discord_bot.as_ref().is_some_and(|b| b.share_all);
    let items = data
        .items
        .iter()
        .filter(|i| (i.discord || share_all) && !i.is_trashed())
        .filter_map(|i| {
            let kind = match i.item_type {
                ItemType::Login => BotItemKind::Login,
                ItemType::Note => BotItemKind::Note,
                _ => return None,
            };
            let login = i.login.as_ref();
            Some(BotItem {
                id: i.id.clone(),
                kind,
                name: i.name.clone(),
                folder: folder_name(&i.folder_id),
                tags: i.tags.clone(),
                favorite: i.favorite,
                username: login.map(|l| l.username.clone()).unwrap_or_default(),
                password: login.map(|l| l.password.clone()).unwrap_or_default(),
                uris: login
                    .map(|l| {
                        l.uris
                            .iter()
                            .map(|u| u.uri.trim().to_owned())
                            .filter(|u| !u.is_empty())
                            .collect()
                    })
                    .unwrap_or_default(),
                totp: login.map(|l| l.totp.trim().to_owned()).unwrap_or_default(),
                notes: i.notes.clone(),
                sso: login.and_then(|l| l.sso.clone()),
                updated_at: i.updated_at,
            })
        })
        .collect();
    BotFile {
        version: BOT_FILE_VERSION,
        vault_name: vault_name.to_owned(),
        exported_at: now,
        items,
    }
}

/// Seals `file` with the bot key (as [`new_key`] makes it).
pub fn seal_bot_file(key: &str, file: &BotFile) -> Result<Vec<u8>> {
    let key = parse_key(key)?;
    let json = zeroize::Zeroizing::new(serde_json::to_vec(file)?);
    let sealed = crypto::seal(&key, &json, BOT_FILE_MAGIC)?;
    let mut out = Vec::with_capacity(BOT_FILE_MAGIC.len() + NONCE_LEN + sealed.ciphertext.len());
    out.extend_from_slice(BOT_FILE_MAGIC);
    out.extend_from_slice(&sealed.nonce);
    out.extend_from_slice(&sealed.ciphertext);
    Ok(out)
}

/// Opens a bot file. Not a bot file → `corrupt:not_a_bot_file`; wrong key
/// or tampered → `corrupt:authentication failed`.
pub fn open_bot_file(key: &SecretKey, bytes: &[u8]) -> Result<BotFile> {
    if bytes.len() > BOT_FILE_MAX_BYTES {
        return Err(Error::corrupt("bot_file_too_large"));
    }
    let rest = bytes
        .strip_prefix(&BOT_FILE_MAGIC[..])
        .filter(|r| r.len() > NONCE_LEN)
        .ok_or_else(|| Error::corrupt("not_a_bot_file"))?;
    let (nonce, ciphertext) = rest.split_at(NONCE_LEN);
    let json = crypto::open(key, nonce, ciphertext, BOT_FILE_MAGIC)?;
    let file: BotFile = serde_json::from_slice(&json)?;
    if file.version != BOT_FILE_VERSION {
        return Err(Error::Unsupported("bot_file_version".into()));
    }
    Ok(file)
}

/// Seals the bot file of `data` and writes it atomically to
/// `<folder>/`[`BOT_FILE_NAME`]. An empty folder → `invalid_input:bot_folder`.
pub fn write_bot_file(
    folder: &Path,
    key: &str,
    data: &VaultData,
    vault_name: &str,
    now: i64,
) -> Result<usize> {
    if folder.as_os_str().is_empty() {
        return Err(Error::invalid("bot_folder"));
    }
    let file = bot_file(data, vault_name, now);
    let bytes = seal_bot_file(key, &file)?;
    format::write_atomic(&folder.join(BOT_FILE_NAME), &bytes, false)?;
    Ok(file.items.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Folder, LoginUri, VaultItem};

    fn data() -> VaultData {
        let mut login = VaultItem::new(ItemType::Login, "Netflix");
        login.id = "l1".into();
        login.discord = true;
        login.folder_id = Some("f1".into());
        if let Some(l) = login.login.as_mut() {
            l.username = "max".into();
            l.password = "s3cret-pw".into();
            l.uris = vec![
                LoginUri {
                    uri: " https://netflix.com ".into(),
                    ..Default::default()
                },
                LoginUri::default(),
            ];
        }
        let mut hidden = VaultItem::new(ItemType::Login, "Bank");
        hidden.id = "l2".into();
        let mut trashed = VaultItem::new(ItemType::Note, "Alt");
        trashed.discord = true;
        trashed.deleted_at = Some(1);
        let mut note = VaultItem::new(ItemType::Note, "WLAN");
        note.discord = true;
        note.notes = "pw: hallo".into();
        let mut card = VaultItem::new(ItemType::Card, "Visa");
        card.discord = true;
        VaultData {
            items: vec![login, hidden, trashed, note, card],
            folders: vec![Folder {
                id: "f1".into(),
                name: "Streaming".into(),
            }],
            ..Default::default()
        }
    }

    #[test]
    fn only_marked_logins_and_notes() {
        let file = bot_file(&data(), "Privat", 7);
        let names: Vec<_> = file.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["Netflix", "WLAN"]);
        assert_eq!(file.items[0].folder, "Streaming");
        assert_eq!(file.items[0].uris, ["https://netflix.com"]);
        assert_eq!(file.items[1].kind, BotItemKind::Note);
        assert_eq!((file.version, file.exported_at), (1, 7));
        assert!(!format!("{:?}", file.items[0]).contains("s3cret"));
    }

    #[test]
    fn share_all_takes_every_login_and_note() {
        let mut data = data();
        data.discord_bot = Some(crate::model::DiscordBotConfig {
            share_all: true,
            ..Default::default()
        });
        let file = bot_file(&data, "Privat", 7);
        let names: Vec<_> = file.items.iter().map(|i| i.name.as_str()).collect();
        // Not the trashed note, not the card.
        assert_eq!(names, ["Netflix", "Bank", "WLAN"]);
    }

    #[test]
    fn seal_open_round_trip() {
        let key = new_key().unwrap();
        let file = bot_file(&data(), "Privat", 7);
        let bytes = seal_bot_file(&key, &file).unwrap();
        assert!(bytes.starts_with(BOT_FILE_MAGIC));
        assert!(!bytes.windows(9).any(|w| w == b"s3cret-pw"));
        let opened = open_bot_file(&parse_key(&format!(" {key}\n")).unwrap(), &bytes).unwrap();
        assert_eq!(opened, file);

        let other = parse_key(&new_key().unwrap()).unwrap();
        assert_eq!(
            open_bot_file(&other, &bytes).unwrap_err().code(),
            "corrupt:authentication failed"
        );
        let mut tampered = bytes.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert!(open_bot_file(&parse_key(&key).unwrap(), &tampered).is_err());
        assert_eq!(
            open_bot_file(&other, b"hello").unwrap_err().code(),
            "corrupt:not_a_bot_file"
        );
    }

    #[test]
    fn bad_keys_are_refused() {
        for key in ["", "abc", &crypto::b64_encode(&[1u8; 16])] {
            assert_eq!(parse_key(key).unwrap_err().code(), "invalid_input:bot_key");
        }
    }

    #[test]
    fn writes_the_file_into_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let key = new_key().unwrap();
        let n = write_bot_file(dir.path(), &key, &data(), "Privat", 1).unwrap();
        assert_eq!(n, 2);
        let bytes = std::fs::read(dir.path().join(BOT_FILE_NAME)).unwrap();
        let file = open_bot_file(&parse_key(&key).unwrap(), &bytes).unwrap();
        assert_eq!(file.items.len(), 2);
        assert_eq!(
            write_bot_file(Path::new(""), &key, &data(), "x", 1)
                .unwrap_err()
                .code(),
            "invalid_input:bot_folder"
        );
    }
}
