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
//!
//! The other direction: an item the owner types into Discord (`/new`) is
//! written by the bot as a [`BotRequest`] file – same layout with
//! [`BOT_REQUEST_MAGIC`], sealed with the same key – into the folder
//! [`BOT_INBOX_DIR`] next to the bot file. The desktop app adds it to the
//! vault the next time that vault is open
//! ([`crate::vault::UnlockedVault::add_discord_items`]) and deletes the
//! file. Besides adding, a request can change an item, move it to the
//! trash or carry an import file ([`BotAction`]); the bot never deletes
//! anything for good and never sees more than the bot file.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::crypto::{self, SecretKey, KEY_LEN, NONCE_LEN};
use crate::error::{Error, Result};
use crate::format;
use crate::model::{
    CustomField, FieldKind, Folder, ItemType, LoginUri, SsoData, VaultData, VaultItem,
};
use crate::util;

/// Name of the bot file inside the chosen folder.
pub const BOT_FILE_NAME: &str = "keystead-discord.ksbot";
/// First bytes of a bot file (format version 1).
pub const BOT_FILE_MAGIC: &[u8; 8] = b"KSBOT\x001\n";
/// Version inside the JSON.
pub const BOT_FILE_VERSION: u32 = 1;
/// A bot file larger than this is refused when read.
pub const BOT_FILE_MAX_BYTES: usize = 32 * 1024 * 1024;

/// Folder inside the bot folder the bot writes [`BotRequest`] files into.
pub const BOT_INBOX_DIR: &str = "keystead-discord-inbox";
/// Extension of a request file.
pub const BOT_REQUEST_EXT: &str = "ksadd";
/// First bytes of a request file (format version 1).
pub const BOT_REQUEST_MAGIC: &[u8; 8] = b"KSADD\x001\n";
/// Version inside the JSON of a request that adds an item.
pub const BOT_REQUEST_VERSION: u32 = 1;
/// Version of every other request ([`BotAction`]); builds that only know
/// version 1 refuse it instead of adding a wrong item.
pub const BOT_REQUEST_VERSION_ACTIONS: u32 = 2;
/// A request file larger than this is refused.
pub const BOT_REQUEST_MAX_BYTES: usize = 12 * 1024 * 1024;
/// An import file the bot takes is at most this large.
pub const BOT_IMPORT_MAX_BYTES: usize = 5 * 1024 * 1024;
/// Custom fields of an item beyond this are dropped.
pub const BOT_FIELDS_MAX: usize = 20;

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
    /// Custom fields (text and hidden ones; a boolean field as "true" /
    /// "false"). Missing in older files → empty.
    pub fields: Vec<BotField>,
    pub updated_at: i64,
}

/// A custom field as the bot sees it. `Debug` never prints the value.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BotField {
    pub name: String,
    pub value: String,
    /// Masked like a password.
    pub hidden: bool,
}

impl std::fmt::Debug for BotField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BotField")
            .field("name", &self.name)
            .field("value_len", &self.value.len())
            .field("hidden", &self.hidden)
            .finish()
    }
}

/// A new item the owner entered in Discord, on its way into the vault.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BotRequest {
    pub version: u32,
    /// Random id of this request (also part of the file name).
    pub id: String,
    /// Unix ms when the bot took the request.
    pub created_at: i64,
    /// What to do. Missing (version 1) → add.
    pub action: BotAction,
    /// The item. Add: `id` and `updated_at` are ignored. Update and trash:
    /// `id` names the item.
    pub item: BotItem,
    /// Update: the parts of `item` to take over ([`BotItem`] field names:
    /// `name`, `username`, `password`, `uris`, `notes`, `folder`, `tags`,
    /// `favorite`, `totp`); everything else stays.
    pub set: Vec<String>,
    /// Import: the file.
    pub import: Option<BotImport>,
}

/// What a [`BotRequest`] asks for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BotAction {
    #[default]
    Add,
    /// Change parts of the item `item.id`.
    Update,
    /// Move the item `item.id` to the trash.
    Trash,
    /// Import the file in `import` (existing items are skipped).
    Import,
}

/// An import file on its way into the vault. `Debug` never prints it.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BotImport {
    /// `"csv"` or `"bitwarden_json"` ([`crate::import::ImportFormat`]).
    pub format: String,
    /// File name as uploaded (for the log only).
    pub name: String,
    pub text: String,
}

impl std::fmt::Debug for BotImport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BotImport")
            .field("format", &self.format)
            .field("text_len", &self.text.len())
            .finish()
    }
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
                fields: i
                    .fields
                    .iter()
                    .filter(|f| !f.name.trim().is_empty() || !f.value.is_empty())
                    .take(BOT_FIELDS_MAX)
                    .map(|f| BotField {
                        name: f.name.clone(),
                        value: f.value.clone(),
                        hidden: f.kind == FieldKind::Hidden,
                    })
                    .collect(),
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

/// `magic` ‖ nonce ‖ ciphertext of `json`, the magic as AAD.
fn seal(magic: &[u8; 8], key: &SecretKey, json: &[u8]) -> Result<Vec<u8>> {
    let sealed = crypto::seal(key, json, magic)?;
    let mut out = Vec::with_capacity(magic.len() + NONCE_LEN + sealed.ciphertext.len());
    out.extend_from_slice(magic);
    out.extend_from_slice(&sealed.nonce);
    out.extend_from_slice(&sealed.ciphertext);
    Ok(out)
}

/// The JSON inside a file made by [`seal`]. A missing magic →
/// `corrupt:<not_code>`.
fn open(
    magic: &[u8; 8],
    key: &SecretKey,
    bytes: &[u8],
    not_code: &str,
) -> Result<zeroize::Zeroizing<Vec<u8>>> {
    let rest = bytes
        .strip_prefix(&magic[..])
        .filter(|r| r.len() > NONCE_LEN)
        .ok_or_else(|| Error::corrupt(not_code))?;
    let (nonce, ciphertext) = rest.split_at(NONCE_LEN);
    crypto::open(key, nonce, ciphertext, magic)
}

/// Seals `file` with the bot key (as [`new_key`] makes it).
pub fn seal_bot_file(key: &str, file: &BotFile) -> Result<Vec<u8>> {
    let key = parse_key(key)?;
    let json = zeroize::Zeroizing::new(serde_json::to_vec(file)?);
    seal(BOT_FILE_MAGIC, &key, &json)
}

/// Opens a bot file. Not a bot file → `corrupt:not_a_bot_file`; wrong key
/// or tampered → `corrupt:authentication failed`.
pub fn open_bot_file(key: &SecretKey, bytes: &[u8]) -> Result<BotFile> {
    if bytes.len() > BOT_FILE_MAX_BYTES {
        return Err(Error::corrupt("bot_file_too_large"));
    }
    let json = open(BOT_FILE_MAGIC, key, bytes, "not_a_bot_file")?;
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

/// A request for `item` with a fresh random id.
pub fn new_request(item: BotItem, now: i64) -> BotRequest {
    BotRequest {
        version: BOT_REQUEST_VERSION,
        id: util::new_id(),
        created_at: now,
        item,
        ..Default::default()
    }
}

/// A request that changes (`set` names the parts) or trashes `item.id`.
pub fn new_action_request(action: BotAction, item: BotItem, set: &[&str], now: i64) -> BotRequest {
    BotRequest {
        version: BOT_REQUEST_VERSION_ACTIONS,
        action,
        set: set.iter().map(|s| (*s).to_owned()).collect(),
        ..new_request(item, now)
    }
}

/// A request that imports `text` (`format`: `"csv"` or `"bitwarden_json"`).
pub fn new_import_request(format: &str, name: &str, text: String, now: i64) -> BotRequest {
    BotRequest {
        version: BOT_REQUEST_VERSION_ACTIONS,
        action: BotAction::Import,
        import: Some(BotImport {
            format: format.to_owned(),
            name: name.to_owned(),
            text,
        }),
        ..new_request(BotItem::default(), now)
    }
}

/// Seals `request` with the bot key.
pub fn seal_bot_request(key: &SecretKey, request: &BotRequest) -> Result<Vec<u8>> {
    let json = zeroize::Zeroizing::new(serde_json::to_vec(request)?);
    seal(BOT_REQUEST_MAGIC, key, &json)
}

/// Opens a request file. Not one → `corrupt:not_a_bot_request`; wrong key
/// or tampered → `corrupt:authentication failed`.
pub fn open_bot_request(key: &SecretKey, bytes: &[u8]) -> Result<BotRequest> {
    if bytes.len() > BOT_REQUEST_MAX_BYTES {
        return Err(Error::corrupt("bot_request_too_large"));
    }
    let json = open(BOT_REQUEST_MAGIC, key, bytes, "not_a_bot_request")?;
    let request: BotRequest = serde_json::from_slice(&json)?;
    let known = match request.action {
        BotAction::Add => {
            request.version == BOT_REQUEST_VERSION || request.version == BOT_REQUEST_VERSION_ACTIONS
        }
        _ => request.version == BOT_REQUEST_VERSION_ACTIONS,
    };
    if !known {
        return Err(Error::Unsupported("bot_request_version".into()));
    }
    Ok(request)
}

/// Seals `request` and writes it atomically into `inbox` (created if
/// missing) as `<created_at>-<id>.`[`BOT_REQUEST_EXT`]. Returns the path.
pub fn write_bot_request(inbox: &Path, key: &SecretKey, request: &BotRequest) -> Result<PathBuf> {
    // The id becomes part of a file name.
    if request.id.is_empty()
        || !request
            .id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err(Error::invalid("bot_request_id"));
    }
    let bytes = seal_bot_request(key, request)?;
    let path = inbox.join(format!(
        "{:013}-{}.{BOT_REQUEST_EXT}",
        request.created_at.max(0),
        request.id
    ));
    format::write_atomic(&path, &bytes, false)?;
    Ok(path)
}

/// The vault item of `request` (marked "für Discord", so the bot sees what
/// it added) and, if the request names a folder, that folder with a
/// placeholder id the item refers to – for
/// [`crate::vault::UnlockedVault::import_items`], which merges it with an
/// existing folder of that name.
pub fn request_item(request: &BotRequest) -> (VaultItem, Option<Folder>) {
    let src = &request.item;
    let item_type = match src.kind {
        BotItemKind::Login => ItemType::Login,
        BotItemKind::Note => ItemType::Note,
    };
    let mut item = VaultItem::new(item_type, src.name.trim());
    item.discord = true;
    item.favorite = src.favorite;
    item.tags = src.tags.clone();
    item.notes = src.notes.clone();
    item.fields = src
        .fields
        .iter()
        .filter(|f| !f.name.trim().is_empty() || !f.value.is_empty())
        .take(BOT_FIELDS_MAX)
        .map(|f| CustomField {
            name: f.name.trim().to_owned(),
            value: f.value.clone(),
            kind: if f.hidden {
                FieldKind::Hidden
            } else {
                FieldKind::Text
            },
        })
        .collect();
    if let Some(login) = item.login.as_mut() {
        login.username = src.username.trim().to_owned();
        login.password = src.password.clone();
        login.totp = src.totp.trim().to_owned();
        login.uris = src
            .uris
            .iter()
            .map(|u| u.trim())
            .filter(|u| !u.is_empty())
            .map(|u| LoginUri {
                uri: u.to_owned(),
                ..Default::default()
            })
            .collect();
        login.sso = src.sso.clone();
    }
    let folder = (!src.folder.trim().is_empty()).then(|| Folder {
        id: format!("discord-request:{}", request.id),
        name: src.folder.trim().to_owned(),
    });
    item.folder_id = folder.as_ref().map(|f| f.id.clone());
    (item, folder)
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn request() -> BotRequest {
        new_request(
            BotItem {
                name: " Spotify ".into(),
                folder: "streaming".into(),
                tags: vec!["Musik".into()],
                favorite: true,
                username: "max".into(),
                password: "s3cret-pw".into(),
                uris: vec!["https://spotify.com".into(), " ".into()],
                totp: " JBSWY3DPEHPK3PXP ".into(),
                notes: "Familienabo".into(),
                fields: vec![
                    BotField {
                        name: "PIN".into(),
                        value: "4711".into(),
                        hidden: true,
                    },
                    BotField::default(),
                ],
                ..Default::default()
            },
            5,
        )
    }

    #[test]
    fn request_round_trip_and_file() {
        let key = parse_key(&new_key().unwrap()).unwrap();
        let req = request();
        assert_eq!(req.version, BOT_REQUEST_VERSION);
        assert!(!format!("{req:?}").contains("s3cret"));
        assert!(!format!("{req:?}").contains("4711"));

        let dir = tempfile::tempdir().unwrap();
        let inbox = dir.path().join(BOT_INBOX_DIR);
        let path = write_bot_request(&inbox, &key, &req).unwrap();
        assert_eq!(path.extension().unwrap(), BOT_REQUEST_EXT);
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.starts_with(BOT_REQUEST_MAGIC));
        assert!(!bytes.windows(9).any(|w| w == b"s3cret-pw"));
        assert_eq!(open_bot_request(&key, &bytes).unwrap(), req);

        let other = parse_key(&new_key().unwrap()).unwrap();
        assert_eq!(
            open_bot_request(&other, &bytes).unwrap_err().code(),
            "corrupt:authentication failed"
        );
        // A bot file is not a request (and the other way round).
        let file = seal_bot_file(&crypto::b64_encode(&key[..]), &BotFile::default()).unwrap();
        assert_eq!(
            open_bot_request(&key, &file).unwrap_err().code(),
            "corrupt:not_a_bot_request"
        );
        assert_eq!(
            open_bot_file(&key, &bytes).unwrap_err().code(),
            "corrupt:not_a_bot_file"
        );
        let bad = BotRequest {
            id: "../x".into(),
            ..req
        };
        // Other actions travel as version 2 and are refused as version 1.
        let trash = new_action_request(
            BotAction::Trash,
            BotItem {
                id: "l1".into(),
                ..Default::default()
            },
            &[],
            9,
        );
        let sealed = seal_bot_request(&key, &trash).unwrap();
        assert_eq!(
            open_bot_request(&key, &sealed).unwrap().action,
            BotAction::Trash
        );
        let downgraded = BotRequest {
            version: BOT_REQUEST_VERSION,
            ..trash
        };
        let sealed = seal_bot_request(&key, &downgraded).unwrap();
        assert_eq!(
            open_bot_request(&key, &sealed).unwrap_err().code(),
            "unsupported:bot_request_version"
        );
        let import = new_import_request("csv", "x.csv", "name,password\na,s3cret-pw".into(), 1);
        assert!(!format!("{import:?}").contains("s3cret"));
        assert_eq!(
            write_bot_request(&inbox, &key, &bad).unwrap_err().code(),
            "invalid_input:bot_request_id"
        );
    }

    #[test]
    fn request_becomes_a_vault_item() {
        let req = request();
        let (item, folder) = request_item(&req);
        assert_eq!(item.item_type, ItemType::Login);
        assert_eq!(item.name, "Spotify");
        assert!(item.discord && item.favorite);
        assert_eq!(item.notes, "Familienabo");
        let login = item.login.as_ref().unwrap();
        assert_eq!(
            (login.username.as_str(), login.password.as_str()),
            ("max", "s3cret-pw")
        );
        assert_eq!(login.totp, "JBSWY3DPEHPK3PXP");
        assert_eq!(login.uris.len(), 1);
        assert_eq!(item.fields.len(), 1);
        assert_eq!(item.fields[0].kind, FieldKind::Hidden);
        let folder = folder.unwrap();
        assert_eq!(folder.name, "streaming");
        assert_eq!(item.folder_id.as_deref(), Some(folder.id.as_str()));

        let note = new_request(
            BotItem {
                kind: BotItemKind::Note,
                name: "WLAN".into(),
                notes: "pw".into(),
                username: "ignored".into(),
                ..Default::default()
            },
            1,
        );
        let (item, folder) = request_item(&note);
        assert_eq!(item.item_type, ItemType::Note);
        assert!(item.login.is_none() && folder.is_none());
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
