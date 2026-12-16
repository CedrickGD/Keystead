//! An unlocked vault: decrypted data plus the vault key, persisted through
//! the v1 file format.
//!
//! Every mutating method works on a copy of the data and only commits it to
//! memory after the file was written successfully, so a failed save (for
//! example `Error::Conflict`) never leaves memory and disk out of sync.
//!
//! Replacing a secret that opens the vault (master password, recovery key)
//! also replaces the vault key ("rotation"), so the old secret together
//! with an older copy of the file (the `.bak`, a backup, a synced version)
//! cannot decrypt the current or any later revision.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use zeroize::{Zeroize, Zeroizing};

use crate::attachments::{self, ATTACHMENTS_PER_ITEM_MAX, ATTACHMENT_MAX_BYTES};
use crate::crypto::{self, SecretKey};
use crate::discord;
use crate::error::{Error, Result};
use crate::format::{self, VaultFile};
use crate::icons;
use crate::import::{self, ConflictMode, ImportPlan, ImportReport};
use crate::matching;
use crate::model::{
    now_ms, ApiKeyData, AttachmentEntry, AttachmentInfo, DiscordBotConfig, Folder,
    GeneratedPassword, GeneratedPasswordInfo, ItemSummary, ItemType, PasswordHistoryEntry,
    VaultData, VaultInfo, VaultItem,
};
use crate::sync::{self, SyncHead};
use crate::util;

/// Maximum number of previous passwords kept per login.
pub const PASSWORD_HISTORY_MAX: usize = 10;
/// Maximum number of generated passwords kept in the generator history.
pub const GENERATOR_HISTORY_MAX: usize = 50;
/// Maximum length of vault, item and folder names (characters).
pub const NAME_MAX_CHARS: usize = 200;
/// Maximum length of one item tag (characters).
pub const TAG_MAX_CHARS: usize = 50;
/// Maximum number of tags per item.
pub const TAGS_MAX: usize = 20;

/// A vault that has been unlocked with its master password or recovery key.
pub struct UnlockedVault {
    path: PathBuf,
    /// Header as last read from / written to disk.
    file: VaultFile,
    key: SecretKey,
    /// Master-password key-encryption key for `file.kdf` (salt and
    /// parameters); always opens `file.wrapped_key` to `key`. Lets the
    /// recovery-key operations wrap a fresh vault key without asking for the
    /// password again, and lets [`UnlockedVault::reload_if_changed`] follow
    /// a vault key rotated by another process.
    master_kek: SecretKey,
    data: VaultData,
    /// The verified ancestry of the write in `file` (its sync proof, see
    /// `sync::SyncProof`; empty when it has none that verifies): the
    /// digests of the writes it descends from, newest first. Every commit
    /// puts the previous head in front and seals the new write's proof
    /// with it.
    lineage: Vec<String>,
}

/// What an open session can tell about another copy of its vault file
/// ([`UnlockedVault::check_copy`]) – e.g. the copy in a synced cloud folder,
/// whose plain header (revision included) anyone with write access to that
/// folder can change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyCheck {
    /// This session's master KEK opens the copy's vault key and that key its
    /// payload: a genuine write of this vault under the same master
    /// password.
    Opens,
    /// The copy cannot be genuine: it has this session's KDF salt and
    /// parameters, so this KEK must open it, but its vault key or payload
    /// does not authenticate – or the KEK opens a key wrapped for another
    /// salt. Damaged, or changed by hand (e.g. a raised revision).
    Forged,
    /// The copy belongs to another master password (another salt or KDF
    /// parameters, and this KEK does not open it): this session cannot
    /// tell.
    OtherPassword,
}

/// The new secrets of a save that replaces what opens the vault.
struct Rekey {
    key: SecretKey,
    master_kek: SecretKey,
}

impl std::fmt::Debug for UnlockedVault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never print the key or the data.
        f.debug_struct("UnlockedVault")
            .field("path", &self.path)
            .field("id", &self.file.id)
            .field("revision", &self.file.revision)
            .finish_non_exhaustive()
    }
}

impl Drop for UnlockedVault {
    fn drop(&mut self) {
        wipe_data(&mut self.data);
    }
}

/// Overwrites the secret strings of the vault data before the memory is freed.
pub(crate) fn wipe_data(data: &mut VaultData) {
    wipe_items(&mut data.items);
    for g in &mut data.generator_history {
        g.password.zeroize();
    }
    icons::wipe_icons(&mut data.icons);
    attachments::wipe(data);
    // Unknown fields of a later format version may hold secrets too.
    data.extra.0.values_mut().for_each(import::wipe_value);
}

/// Gives every generator history entry without an id (payloads written
/// before ids existed) or with the id of an earlier entry a fresh UUID, so
/// each entry can be addressed by id. Runs whenever data is loaded into an
/// [`UnlockedVault`]; the next save persists the ids. Returns how many ids
/// were assigned.
pub(crate) fn assign_generator_history_ids(data: &mut VaultData) -> usize {
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut assigned = 0;
    for entry in &mut data.generator_history {
        if entry.id.is_empty() || seen.contains(&entry.id) {
            entry.id = util::new_id();
            assigned += 1;
        }
        seen.insert(entry.id.clone());
    }
    assigned
}

/// Overwrites the secret strings of items before the memory is freed.
pub(crate) fn wipe_items(items: &mut [VaultItem]) {
    for item in items {
        wipe_item(item);
    }
}

/// Overwrites the secret strings of one item.
pub(crate) fn wipe_item(item: &mut VaultItem) {
    item.name.zeroize();
    item.notes.zeroize();
    wipe_tags(&mut item.tags);
    if let Some(l) = item.login.as_mut() {
        l.username.zeroize();
        l.password.zeroize();
        l.totp.zeroize();
        for u in &mut l.uris {
            u.uri.zeroize();
        }
    }
    if let Some(c) = item.card.as_mut() {
        c.cardholder_name.zeroize();
        c.number.zeroize();
        c.code.zeroize();
        c.exp_month.zeroize();
        c.exp_year.zeroize();
    }
    if let Some(i) = item.identity.as_mut() {
        for s in [
            &mut i.first_name,
            &mut i.last_name,
            &mut i.email,
            &mut i.phone,
            &mut i.address1,
            &mut i.address2,
            &mut i.postal_code,
            &mut i.city,
            &mut i.username,
        ] {
            s.zeroize();
        }
    }
    if let Some(a) = item.api_key.as_mut() {
        a.key.zeroize();
        a.key_id.zeroize();
        a.url.zeroize();
    }
    for f in &mut item.fields {
        f.name.zeroize();
        f.value.zeroize();
    }
    for h in &mut item.password_history {
        h.password.zeroize();
    }
}

/// Overwrites tags (personal data like notes) before the memory is freed.
fn wipe_tags(tags: &mut [String]) {
    for tag in tags {
        tag.zeroize();
    }
}

/// Trims a user supplied name and checks it is non-empty and not too long.
pub(crate) fn validate_name(name: &str, what: &str) -> Result<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(Error::invalid(format!("{what}_required")));
    }
    if trimmed.chars().count() > NAME_MAX_CHARS {
        return Err(Error::invalid(format!("{what}_too_long")));
    }
    Ok(trimmed.to_owned())
}

/// Trims one tag and checks it is non-empty (`tag_required`) and at most
/// [`TAG_MAX_CHARS`] characters (`tag_too_long`).
fn validate_tag(tag: &str) -> Result<String> {
    let trimmed = tag.trim();
    if trimmed.is_empty() {
        return Err(Error::invalid("tag_required"));
    }
    if trimmed.chars().count() > TAG_MAX_CHARS {
        return Err(Error::invalid("tag_too_long"));
    }
    Ok(trimmed.to_owned())
}

/// Tags are compared case-insensitively ("Bank" and "bank" are one tag).
fn tag_eq(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn has_tag(tags: &[String], tag: &str) -> bool {
    tags.iter().any(|t| tag_eq(t, tag))
}

/// Normalises the tags of an item as the user typed them: each tag is
/// trimmed, empty ones are dropped, duplicates are removed
/// case-insensitively (the first spelling stays) and the order is kept.
/// A tag longer than [`TAG_MAX_CHARS`] → `invalid_input:tag_too_long`;
/// more than [`TAGS_MAX`] distinct tags → `invalid_input:tags_too_many`.
/// Longest single sign-on field (provider, account, organisation).
pub const SSO_FIELD_MAX_CHARS: usize = 200;

/// Trims the single sign-on fields of a login, shortens each to
/// [`SSO_FIELD_MAX_CHARS`] and drops an all-empty one.
fn normalize_sso(item: &mut VaultItem) {
    let Some(login) = item.login.as_mut() else {
        return;
    };
    if let Some(sso) = login.sso.as_mut() {
        for field in [&mut sso.provider, &mut sso.account, &mut sso.organization] {
            *field = truncate_chars(field.trim(), SSO_FIELD_MAX_CHARS);
        }
        if sso.provider.is_empty() && sso.account.is_empty() && sso.organization.is_empty() {
            login.sso = None;
        }
    }
}

/// Trims the parts of an API key (a pasted key often brings a line break)
/// and checks the expiry date: empty or a real "YYYY-MM-DD" date
/// (`invalid_input:api_key_expires` otherwise).
fn normalize_api_key(item: &mut VaultItem) -> Result<()> {
    let Some(api) = item.api_key.as_mut() else {
        return Ok(());
    };
    trim_api_key(api);
    if !api.expires.is_empty() && !is_iso_date(&api.expires) {
        return Err(Error::invalid("api_key_expires"));
    }
    Ok(())
}

/// [`normalize_api_key`] for imported items, where nothing is refused: an
/// expiry that is no valid date is dropped.
fn normalize_api_key_lossy(item: &mut VaultItem) {
    if let Some(api) = item.api_key.as_mut() {
        trim_api_key(api);
        if !is_iso_date(&api.expires) {
            api.expires.zeroize();
            api.expires.clear();
        }
    }
}

fn trim_api_key(api: &mut ApiKeyData) {
    for field in [
        &mut api.key,
        &mut api.key_id,
        &mut api.url,
        &mut api.expires,
    ] {
        let trimmed = field.trim();
        if trimmed.len() != field.len() {
            let mut owned = trimmed.to_owned();
            std::mem::swap(field, &mut owned);
            owned.zeroize();
        }
    }
}

/// A real calendar date "YYYY-MM-DD" (year 1000–9999, leap years
/// respected).
pub fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    if !(digits(0..4) && digits(5..7) && digits(8..10)) {
        return false;
    }
    let year: u32 = s[0..4].parse().unwrap_or(0);
    let month: u32 = s[5..7].parse().unwrap_or(0);
    let day: u32 = s[8..10].parse().unwrap_or(0);
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    year >= 1000 && (1..=days).contains(&day)
}

pub(crate) fn normalize_tags(tags: Vec<String>) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for tag in tags {
        if tag.trim().is_empty() {
            continue;
        }
        let tag = validate_tag(&tag)?;
        if has_tag(&out, &tag) {
            continue;
        }
        if out.len() == TAGS_MAX {
            return Err(Error::invalid("tags_too_many"));
        }
        out.push(tag);
    }
    Ok(out)
}

/// [`normalize_tags`] for imported items, where nothing is refused: a tag
/// longer than [`TAG_MAX_CHARS`] is shortened and tags beyond [`TAGS_MAX`]
/// are dropped.
fn normalize_tags_lossy(tags: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for tag in tags {
        let shortened = truncate_chars(tag.trim(), TAG_MAX_CHARS);
        let tag = shortened.trim();
        if tag.is_empty() || has_tag(&out, tag) {
            continue;
        }
        if out.len() == TAGS_MAX {
            break;
        }
        out.push(tag.to_owned());
    }
    out
}

impl UnlockedVault {
    pub(crate) fn from_parts(
        path: PathBuf,
        file: VaultFile,
        key: SecretKey,
        master_kek: SecretKey,
        mut data: VaultData,
    ) -> Self {
        assign_generator_history_ids(&mut data);
        let lineage = sync::verify_proof(&file, &key).unwrap_or_default();
        UnlockedVault {
            path,
            file,
            key,
            master_kek,
            data,
            lineage,
        }
    }

    /// Public description (id, name, timestamps, recovery flag).
    pub fn info(&self) -> VaultInfo {
        self.file.info(&self.path)
    }

    /// Vault id.
    pub fn id(&self) -> &str {
        &self.file.id
    }

    /// Vault name.
    pub fn name(&self) -> &str {
        &self.file.name
    }

    /// Revision of the file this state corresponds to.
    pub fn revision(&self) -> u64 {
        self.file.revision
    }

    pub fn data(&self) -> &VaultData {
        &self.data
    }

    /// All items including trashed ones.
    pub fn items(&self) -> &[VaultItem] {
        &self.data.items
    }

    pub fn folders(&self) -> &[Folder] {
        &self.data.folders
    }

    /// The generator history, newest first (with the passwords).
    pub fn generator_history(&self) -> &[GeneratedPassword] {
        &self.data.generator_history
    }

    /// The generator history without passwords (id and time), newest first.
    pub fn generator_history_info(&self) -> Vec<GeneratedPasswordInfo> {
        self.data
            .generator_history
            .iter()
            .map(GeneratedPassword::info)
            .collect()
    }

    /// One generator history entry by id.
    pub fn generated_password(&self, id: &str) -> Option<&GeneratedPassword> {
        self.data.generator_history.iter().find(|g| g.id == id)
    }

    pub fn item(&self, id: &str) -> Option<&VaultItem> {
        self.data.items.iter().find(|i| i.id == id)
    }

    /// Non-trashed items, sorted by name (case-insensitive).
    pub fn summaries(&self) -> Vec<ItemSummary> {
        let mut v: Vec<&VaultItem> = self.data.items.iter().filter(|i| !i.is_trashed()).collect();
        sort_by_name(&mut v);
        v.into_iter().map(VaultItem::summary).collect()
    }

    /// Non-trashed items matching every whitespace-separated term of
    /// `query` (case-insensitive) in name, username, URIs, notes, tags or
    /// card brand. An empty query returns all summaries.
    pub fn search(&self, query: &str) -> Vec<ItemSummary> {
        let terms: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let mut v: Vec<&VaultItem> = self
            .data
            .items
            .iter()
            .filter(|i| !i.is_trashed() && matches_terms(i, &terms))
            .collect();
        sort_by_name(&mut v);
        v.into_iter().map(VaultItem::summary).collect()
    }

    /// Non-trashed logins with a URI matching `url` (see
    /// [`matching::uri_matches`]); favorites first, then by name.
    pub fn logins_for_url(&self, url: &str) -> Vec<ItemSummary> {
        let mut v: Vec<&VaultItem> = self
            .data
            .items
            .iter()
            .filter(|i| !i.is_trashed() && i.item_type == ItemType::Login)
            .filter(|i| {
                i.login
                    .as_ref()
                    .is_some_and(|l| l.uris.iter().any(|u| matching::uri_matches(u, url)))
            })
            .collect();
        sort_by_name(&mut v);
        v.sort_by_key(|i| !i.favorite);
        v.into_iter().map(VaultItem::summary).collect()
    }

    /// Non-trashed logins with a URI naming the Android app `package`
    /// ([`matching::app_uri_matches`]); favorites first, then by name.
    pub fn logins_for_app(&self, package: &str) -> Vec<ItemSummary> {
        let mut v: Vec<&VaultItem> = self
            .data
            .items
            .iter()
            .filter(|i| !i.is_trashed() && i.item_type == ItemType::Login)
            .filter(|i| {
                i.login
                    .as_ref()
                    .is_some_and(|l| l.uris.iter().any(|u| matching::app_uri_matches(u, package)))
            })
            .collect();
        sort_by_name(&mut v);
        v.sort_by_key(|i| !i.favorite);
        v.into_iter().map(VaultItem::summary).collect()
    }

    /// Creates or updates an item and persists the vault.
    ///
    /// * New if `id` is empty or unknown: assigns a UUID and `createdAt`.
    /// * Always sets `updatedAt`; keeps `createdAt`/`deletedAt` of an
    ///   existing item.
    /// * Logins: a changed password moves the old one to the password
    ///   history (max 10) and sets `passwordRevisedAt`.
    /// * login/card/identity are normalised to the item type; an unknown
    ///   folder id is cleared.
    /// * Tags are normalised (see [`normalize_tags`]): `tag_too_long` /
    ///   `tags_too_many` refuse the save.
    pub fn save_item(&mut self, mut item: VaultItem) -> Result<VaultItem> {
        item.name = validate_name(&item.name, "name")?;
        item.tags = normalize_tags(std::mem::take(&mut item.tags))?;
        item.normalize();
        normalize_sso(&mut item);
        normalize_api_key(&mut item)?;
        let now = now_ms();
        self.mutate(move |data| Ok(store_item(data, item, now)))
    }

    /// Moves an item to the trash.
    pub fn trash_item(&mut self, id: &str) -> Result<()> {
        let now = now_ms();
        self.mutate(|data| {
            let item = find_item_mut(data, id)?;
            if item.deleted_at.is_none() {
                item.deleted_at = Some(now);
            }
            Ok(())
        })
    }

    /// Restores an item from the trash.
    pub fn restore_item(&mut self, id: &str) -> Result<()> {
        self.mutate(|data| {
            find_item_mut(data, id)?.deleted_at = None;
            Ok(())
        })
    }

    /// Deletes an item permanently.
    pub fn delete_item(&mut self, id: &str) -> Result<()> {
        self.mutate(|data| {
            let pos = data
                .items
                .iter()
                .position(|i| i.id == id)
                .ok_or_else(|| Error::NotFound(format!("item {id}")))?;
            data.items.remove(pos);
            Ok(())
        })
    }

    /// Permanently deletes all trashed items; returns how many.
    pub fn empty_trash(&mut self) -> Result<usize> {
        let count = self.data.items.iter().filter(|i| i.is_trashed()).count();
        if count == 0 {
            return Ok(0);
        }
        self.mutate(|data| {
            data.items.retain(|i| !i.is_trashed());
            Ok(count)
        })
    }

    /// Creates (empty or unknown id) or renames a folder.
    pub fn save_folder(&mut self, folder: Folder) -> Result<Folder> {
        let name = validate_name(&folder.name, "name")?;
        self.mutate(|data| {
            if !folder.id.is_empty() {
                if let Some(f) = data.folders.iter_mut().find(|f| f.id == folder.id) {
                    f.name = name;
                    return Ok(f.clone());
                }
            }
            let f = Folder {
                id: util::new_id(),
                name,
            };
            data.folders.push(f.clone());
            Ok(f)
        })
    }

    /// Deletes a folder; its items are moved to "no folder".
    pub fn delete_folder(&mut self, id: &str) -> Result<()> {
        self.mutate(|data| {
            let pos = data
                .folders
                .iter()
                .position(|f| f.id == id)
                .ok_or_else(|| Error::NotFound(format!("folder {id}")))?;
            data.folders.remove(pos);
            for item in data.items.iter_mut() {
                if item.folder_id.as_deref() == Some(id) {
                    item.folder_id = None;
                }
            }
            Ok(())
        })
    }

    /// Renames the tag `from` to `to` on every item – the trash included –
    /// in one save. `from` is matched case-insensitively; `to` is validated
    /// like a single tag (`tag_required`, `tag_too_long`). An item that
    /// already carries `to` (in any spelling) just loses `from` (merge).
    /// Returns the number of changed items; nothing to change → `Ok(0)`
    /// without a new revision, so a second call is a no-op. On
    /// `Error::Conflict` nothing changed: `reload_if_changed()` and call
    /// again.
    pub fn rename_tag(&mut self, from: &str, to: &str) -> Result<usize> {
        let to = validate_tag(to)?;
        let from = from.trim();
        self.mutate_if_changed(|data| {
            let changed = retag_items(&mut data.items, from, Some(&to));
            Ok((changed, changed > 0))
        })
    }

    /// Removes the tag `tag` (matched case-insensitively) from every item –
    /// the trash included – in one save. Returns the number of changed
    /// items; see [`Self::rename_tag`] for the no-op and conflict behaviour.
    pub fn delete_tag(&mut self, tag: &str) -> Result<usize> {
        let tag = tag.trim();
        self.mutate_if_changed(|data| {
            let changed = retag_items(&mut data.items, tag, None);
            Ok((changed, changed > 0))
        })
    }

    /// Prepends a generated password to the generator history (max 50) as
    /// an entry with a fresh id.
    pub fn add_generated_password(&mut self, password: &str) -> Result<()> {
        if password.is_empty() {
            return Err(Error::invalid("password_empty"));
        }
        let now = now_ms();
        self.mutate(|data| {
            data.generator_history.insert(
                0,
                GeneratedPassword {
                    id: util::new_id(),
                    password: password.to_owned(),
                    created_at: now,
                },
            );
            data.generator_history.truncate(GENERATOR_HISTORY_MAX);
            Ok(())
        })
    }

    /// The vault's Discord bot (see [`crate::discord`]), if any.
    pub fn discord_bot(&self) -> Option<&DiscordBotConfig> {
        self.data.discord_bot.as_ref()
    }

    /// Turns the Discord bot on with a fresh key (a bot that is already on
    /// keeps its key and folder). Returns the key.
    pub fn enable_discord_bot(&mut self) -> Result<String> {
        if let Some(bot) = &self.data.discord_bot {
            return Ok(bot.key.clone());
        }
        let key = discord::new_key()?;
        let stored = key.clone();
        self.mutate(move |data| {
            data.discord_bot = Some(DiscordBotConfig {
                key: stored.clone(),
                folder: String::new(),
                share_all: false,
            });
            Ok(())
        })?;
        Ok(key)
    }

    /// Gives the Discord bot a fresh key: the bot on the NAS can no longer
    /// read files written from now on until it gets the new one. Not on →
    /// `invalid_input:bot_off`.
    pub fn renew_discord_bot_key(&mut self) -> Result<String> {
        if self.data.discord_bot.is_none() {
            return Err(Error::invalid("bot_off"));
        }
        let key = discord::new_key()?;
        let stored = key.clone();
        self.mutate(move |data| {
            if let Some(bot) = data.discord_bot.as_mut() {
                bot.key = stored.clone();
            }
            Ok(())
        })?;
        Ok(key)
    }

    /// Sets the folder the bot file is written to (trimmed; "" = none).
    /// Not on → `invalid_input:bot_off`.
    pub fn set_discord_bot_folder(&mut self, folder: &str) -> Result<()> {
        if self.data.discord_bot.is_none() {
            return Err(Error::invalid("bot_off"));
        }
        let folder = folder.trim().to_owned();
        self.mutate(move |data| {
            if let Some(bot) = data.discord_bot.as_mut() {
                bot.folder = folder.clone();
            }
            Ok(())
        })
    }

    /// Whether the bot sees every login and note instead of only the marked
    /// ones. Not on → `invalid_input:bot_off`.
    pub fn set_discord_bot_share_all(&mut self, share_all: bool) -> Result<()> {
        if self.data.discord_bot.is_none() {
            return Err(Error::invalid("bot_off"));
        }
        self.mutate(move |data| {
            if let Some(bot) = data.discord_bot.as_mut() {
                bot.share_all = share_all;
            }
            Ok(())
        })
    }

    /// Turns the Discord bot off (forgets its key and folder; the item marks
    /// stay). An existing bot file is not touched here.
    pub fn disable_discord_bot(&mut self) -> Result<()> {
        if self.data.discord_bot.is_none() {
            return Ok(());
        }
        self.mutate(|data| {
            data.discord_bot = None;
            Ok(())
        })
    }

    pub fn clear_generator_history(&mut self) -> Result<()> {
        self.mutate(|data| {
            data.generator_history.clear();
            Ok(())
        })
    }

    /// Hosts of non-trashed logins whose website icon should be fetched at
    /// `now` (Unix ms): none stored yet, the last attempt 30 days old, or
    /// the last failure 7 days old. Hosts that must not be contacted (IP
    /// literals, `localhost`, `.local`, intranet names) are left out. See
    /// [`icons::hosts_needing_fetch`].
    pub fn icon_hosts_needing_fetch(&self, now: i64) -> Vec<String> {
        icons::hosts_needing_fetch(&self.data, now)
    }

    /// The stored icon of `host` (base64 of a 64×64 PNG), if any.
    pub fn icon_for_host(&self, host: &str) -> Option<&str> {
        self.data.icons.get(host)?.png.as_deref()
    }

    /// The stored icon of an item ([`icons::icon_host`]), if any.
    pub fn icon_for_item(&self, item: &VaultItem) -> Option<&str> {
        self.icon_for_host(&icons::icon_host(item)?)
    }

    /// Stores the results of an icon fetch run in **one** save: PNG bytes,
    /// or `None` for a failed fetch (keeps an older icon, retried after 7
    /// days). Hosts that no longer belong to a non-trashed login are
    /// ignored, and icons of such hosts are removed. Returns the number of
    /// entries written; nothing is saved if nothing changed. On
    /// `Error::Conflict` nothing changed: `reload_if_changed()` and call
    /// again with the same results.
    pub fn set_icons(&mut self, results: &[(String, Option<Vec<u8>>)], now: i64) -> Result<usize> {
        if results.is_empty() && self.data.icons.is_empty() {
            return Ok(0);
        }
        self.mutate_if_changed(|data| {
            let written = icons::apply_icons(data, results, now);
            let pruned = icons::prune_icons(data);
            Ok((written, written > 0 || pruned > 0))
        })
    }

    /// Removes every stored website icon (one save). Returns how many.
    pub fn clear_icons(&mut self) -> Result<usize> {
        let count = self.data.icons.len();
        if count == 0 {
            return Ok(0);
        }
        self.mutate(|data| {
            icons::wipe_icons(&mut data.icons);
            Ok(count)
        })
    }

    /// `<vault path>.attachments`: the directory of the attachment blobs
    /// (see [`crate::attachments`]). It exists once a file was attached.
    pub fn attachments_dir(&self) -> PathBuf {
        attachments::dir_for(&self.path)
    }

    /// The attachments of an item, oldest first (empty for an unknown item).
    pub fn attachments_of(&self, item_id: &str) -> Vec<AttachmentInfo> {
        attachments::of_item(&self.data, item_id)
    }

    /// The key-free description of one attachment.
    pub fn attachment_info(&self, id: &str) -> Option<AttachmentInfo> {
        self.data.attachments.get(id).map(|e| e.info(id))
    }

    /// Attaches a file to an item: seals `bytes` under a fresh key into
    /// `<attachments dir>/<new id>.bin`, then records the entry in one save.
    ///
    /// Checked before anything is written: the item exists
    /// (`Error::NotFound`) and is not in the trash (`invalid_input:
    /// item_trashed`), it has fewer than [`ATTACHMENTS_PER_ITEM_MAX`]
    /// attachments (`invalid_input:attachments_too_many`), the trimmed
    /// `name` is 1–200 characters ([`attachments::validate_name`]) and the
    /// file is at most [`ATTACHMENT_MAX_BYTES`]
    /// (`unsupported:attachment_too_large`). If the save fails – on
    /// `Error::Conflict` too – the blob is removed again and nothing
    /// changed: `reload_if_changed()` and call again.
    pub fn add_attachment(
        &mut self,
        item_id: &str,
        name: &str,
        bytes: &[u8],
    ) -> Result<AttachmentInfo> {
        let item = self
            .item(item_id)
            .ok_or_else(|| Error::NotFound(format!("item {item_id}")))?;
        if item.is_trashed() {
            return Err(Error::invalid("item_trashed"));
        }
        if self.attachments_of(item_id).len() >= ATTACHMENTS_PER_ITEM_MAX {
            return Err(Error::invalid("attachments_too_many"));
        }
        let name = attachments::validate_name(name)?;
        let size = bytes.len() as u64;
        if size > ATTACHMENT_MAX_BYTES {
            return Err(Error::Unsupported("attachment_too_large".into()));
        }
        let id = util::new_id();
        let key = crypto::random_key()?;
        let blob = attachments::seal_blob(&key, &self.file.id, &id, bytes)?;
        let path = attachments::blob_path(&self.attachments_dir(), &id);
        format::write_atomic(&path, &blob, false)?;
        let entry = AttachmentEntry {
            item_id: item_id.to_owned(),
            name,
            size,
            created_at: now_ms(),
            key: crypto::b64_encode(key.as_slice()),
        };
        let info = entry.info(&id);
        let result = self.mutate(|data| {
            data.attachments.insert(id.clone(), entry);
            Ok(())
        });
        if let Err(e) = result {
            // Its key was never saved: the blob is worthless, remove it.
            let _ = fs::remove_file(&path);
            return Err(e);
        }
        Ok(info)
    }

    /// Removes an attachment: drops its entry (and with it the only key to
    /// the blob) in one save, then deletes the blob file best effort.
    /// `Error::NotFound` for an unknown id.
    pub fn remove_attachment(&mut self, id: &str) -> Result<()> {
        self.mutate(|data| {
            let mut entry = data
                .attachments
                .remove(id)
                .ok_or_else(|| Error::NotFound(format!("attachment {id}")))?;
            attachments::wipe_entry(&mut entry);
            Ok(())
        })?;
        attachments::remove_blobs(&self.attachments_dir(), &[id.to_owned()]);
        Ok(())
    }

    /// Reads and decrypts an attachment. `Error::NotFound` for an unknown
    /// id or a missing blob file, `Error::Corrupt` for a blob that is
    /// tampered with, swapped or otherwise not this attachment's.
    pub fn read_attachment(&self, id: &str) -> Result<Zeroizing<Vec<u8>>> {
        let entry = self
            .data
            .attachments
            .get(id)
            .ok_or_else(|| Error::NotFound(format!("attachment {id}")))?;
        let key = attachments::decode_key(entry)?;
        let path = attachments::blob_path(&self.attachments_dir(), id);
        let file = fs::File::open(&path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Error::NotFound(format!("attachment file {}", path.display()))
            } else {
                Error::io_at(&path, e)
            }
        })?;
        // A blob larger than any attachment can be is not ours: do not read
        // it into memory whole.
        let limit = ATTACHMENT_MAX_BYTES + attachments::BLOB_OVERHEAD as u64;
        let mut blob = Zeroizing::new(Vec::new());
        file.take(limit + 1)
            .read_to_end(&mut blob)
            .map_err(|e| Error::io_at(&path, e))?;
        if blob.len() as u64 > limit {
            return Err(Error::corrupt("attachment blob is too large"));
        }
        attachments::open_blob(&key, &self.file.id, id, &blob)
    }

    /// Deletes blob and temporary files in the attachments directory that
    /// no entry references and that are at least an hour old (see
    /// [`attachments::sweep`]). Returns how many were removed.
    pub fn sweep_attachments(&self) -> usize {
        attachments::sweep(&self.attachments_dir(), &self.data)
    }

    /// Adds imported items and folders with fresh ids and persists once.
    ///
    /// Folder ids referenced by the items are mapped to the new ids; an
    /// imported folder whose name already exists (case-insensitive) is merged
    /// into the existing folder. Returns the number of imported items.
    pub fn import_items(&mut self, items: Vec<VaultItem>, folders: Vec<Folder>) -> Result<usize> {
        if items.is_empty() && folders.is_empty() {
            return Ok(0);
        }
        let now = now_ms();
        self.mutate(move |data| Ok(add_imported(data, items, folders, now)))
    }

    /// Adds the items the owner entered through the Discord bot
    /// ([`crate::discord::BotRequest`]) in one save: marked "für Discord",
    /// a named folder merged with an existing one of that name (or
    /// created). Nothing is refused for its content (names and tags are
    /// shortened like on an import). Returns the number of added items.
    /// No bot → `invalid_input:bot_off`.
    pub fn add_discord_items(&mut self, requests: &[crate::discord::BotRequest]) -> Result<usize> {
        if self.data.discord_bot.is_none() {
            return Err(Error::invalid("bot_off"));
        }
        let mut items = Vec::with_capacity(requests.len());
        let mut folders = Vec::new();
        for request in requests {
            let (mut item, folder) = crate::discord::request_item(request);
            normalize_sso(&mut item);
            items.push(item);
            folders.extend(folder);
        }
        self.import_items(items, folders)
    }

    /// Carries out one request of the Discord bot: add an item, change
    /// parts of one, move one to the trash or import a file (existing
    /// items are skipped). Returns how many items it touched. An item
    /// that is gone or in the trash → `not_found`; no bot →
    /// `invalid_input:bot_off`.
    pub fn apply_discord_request(&mut self, request: &crate::discord::BotRequest) -> Result<usize> {
        use crate::discord::BotAction;
        if self.data.discord_bot.is_none() {
            return Err(Error::invalid("bot_off"));
        }
        let live = |vault: &Self, id: &str| {
            vault
                .item(id)
                .filter(|i| !i.is_trashed())
                .cloned()
                .ok_or_else(|| Error::NotFound(format!("item {id}")))
        };
        match request.action {
            BotAction::Add => self.add_discord_items(std::slice::from_ref(request)),
            BotAction::Trash => {
                live(self, &request.item.id)?;
                self.trash_item(&request.item.id).map(|()| 1)
            }
            BotAction::Import => {
                let import = request
                    .import
                    .as_ref()
                    .ok_or_else(|| Error::invalid("bot_import"))?;
                let report = import::import_text_into(self, &import.format, &import.text)?;
                Ok(report.imported)
            }
            BotAction::Update => {
                let mut item = live(self, &request.item.id)?;
                let src = &request.item;
                let sets = |part: &str| request.set.iter().any(|s| s == part);
                if sets("name") && !src.name.trim().is_empty() {
                    item.name = truncate_chars(src.name.trim(), NAME_MAX_CHARS);
                }
                if sets("notes") {
                    item.notes = src.notes.clone();
                }
                if sets("favorite") {
                    item.favorite = src.favorite;
                }
                if sets("tags") {
                    item.tags = normalize_tags_lossy(src.tags.clone());
                }
                if let Some(login) = item.login.as_mut() {
                    if sets("username") {
                        login.username = src.username.trim().to_owned();
                    }
                    if sets("password") {
                        login.password = src.password.clone();
                    }
                    if sets("totp") {
                        login.totp = src.totp.trim().to_owned();
                    }
                    if sets("uris") {
                        // Keep the match rule of an address that stays.
                        let old = std::mem::take(&mut login.uris);
                        login.uris = src
                            .uris
                            .iter()
                            .map(|u| u.trim())
                            .filter(|u| !u.is_empty())
                            .map(|u| {
                                old.iter()
                                    .find(|o| o.uri.trim() == u)
                                    .cloned()
                                    .unwrap_or_else(|| crate::model::LoginUri {
                                        uri: u.to_owned(),
                                        ..Default::default()
                                    })
                            })
                            .collect();
                    }
                }
                if sets("folder") && !src.folder.trim().is_empty() {
                    let name = src.folder.trim();
                    let existing = self
                        .data
                        .folders
                        .iter()
                        .find(|f| f.name.trim().to_lowercase() == name.to_lowercase())
                        .map(|f| f.id.clone());
                    item.folder_id = Some(match existing {
                        Some(id) => id,
                        None => {
                            self.save_folder(Folder {
                                id: String::new(),
                                name: truncate_chars(name, NAME_MAX_CHARS),
                            })?
                            .id
                        }
                    });
                }
                self.save_item(item).map(|_| 1)
            }
        }
    }

    /// Applies an import plan from [`import::plan_import`] in one save (one
    /// revision; nothing is written if nothing changes).
    ///
    /// The incoming items are classified again against the *current* data –
    /// the vault may have changed since the plan was made:
    ///
    /// * an item that became a duplicate is skipped (`duplicates`);
    /// * a conflict whose login is gone (deleted, trashed, or no longer the
    ///   same site and username) is added as a new item if no other login
    ///   matches it;
    /// * `mode` applies only to the conflicts of the preview, and only while
    ///   they still conflict with the login the preview named. Whatever
    ///   else conflicts now – an item planned as new, or a conflict that now
    ///   meets another login – is not imported (`conflictsSkipped`) in
    ///   every mode, so the commit never touches a login the user did not
    ///   decide about.
    ///
    /// Then:
    ///
    /// * New items get fresh ids; folders of the file are merged by name
    ///   into existing folders or created – only those an added item uses.
    /// * Conflicts: [`ConflictMode::Skip`] leaves them out
    ///   (`conflictsSkipped`); [`ConflictMode::KeepBoth`] adds the incoming
    ///   login as a new item; [`ConflictMode::Update`] takes the incoming
    ///   password over into the existing login through the normal save path
    ///   (the old password goes into the password history,
    ///   `passwordRevisedAt` is set) and its TOTP seed if the existing login
    ///   has none. An existing TOTP seed is never replaced and an empty
    ///   incoming password never clears one; a conflict with nothing to take
    ///   over is reported in `conflictsSkipped`. A login is updated at most
    ///   once per commit.
    /// * Conflicts the caller removed from `plan.conflicts` are not imported
    ///   either and are reported in `conflictsSkipped` as planned.
    ///
    /// The plan is dropped (and its secrets overwritten) either way; use
    /// [`Self::commit_import_ref`] to keep it for a retry after an error
    /// such as `Error::Conflict`.
    pub fn commit_import(&mut self, plan: ImportPlan, mode: ConflictMode) -> Result<ImportReport> {
        self.commit_import_ref(&plan, mode)
    }

    /// [`Self::commit_import`] without consuming the plan: on an error
    /// (`conflict` → `reload_if_changed()`, then retry) nothing has changed
    /// and the same plan can be committed again. Committing a plan a second
    /// time after success adds nothing – its items are duplicates by then.
    pub fn commit_import_ref(
        &mut self,
        plan: &ImportPlan,
        mode: ConflictMode,
    ) -> Result<ImportReport> {
        let now = now_ms();
        // Lists for the UI are capped (`IMPORT_LIST_LIMIT`), the counts are
        // complete – a file with millions of duplicates or warnings must not
        // turn into a report of that size.
        let mut report = ImportReport {
            skipped: plan.invalid,
            duplicates: import::first(&plan.duplicates),
            duplicate_count: plan.duplicates.len(),
            warnings: import::first(&plan.warnings),
            warning_count: plan.warning_count(),
            ..Default::default()
        };
        self.mutate_if_changed(move |data| {
            let resolved = import::resolve_import(&data.items, plan, mode);
            report.duplicate_count += resolved.duplicates.len();
            let room = import::IMPORT_LIST_LIMIT.saturating_sub(report.duplicates.len());
            report
                .duplicates
                .extend(resolved.duplicates.into_iter().take(room));
            report.conflicts_skipped = resolved.conflicts_skipped;
            for update in resolved.updates {
                let import::PendingUpdate {
                    position,
                    mut incoming,
                    matched,
                } = update;
                match import::take_over(&data.items[position], &incoming) {
                    Some(item) => {
                        let mut saved = store_item(data, item, now);
                        wipe_item(&mut saved);
                        report.updated += 1;
                    }
                    None => report.conflicts_skipped.push(matched),
                }
                wipe_item(&mut incoming);
            }
            let to_add = resolved.to_add;
            let mut folders = plan.folders.clone();
            folders.retain(|f| {
                to_add
                    .iter()
                    .any(|i| i.folder_id.as_deref() == Some(f.id.as_str()))
            });
            report.imported = add_imported(data, to_add, folders, now);
            let changed = report.imported > 0 || report.updated > 0;
            Ok((report, changed))
        })
    }

    /// Renames the vault.
    pub fn rename(&mut self, name: &str) -> Result<()> {
        let name = validate_name(name, "name")?;
        let mut header = self.file.clone();
        header.name = name;
        let data = self.data.clone();
        self.write(header, data)
    }

    /// True if `password` is the current master password.
    pub fn verify_master_password(&self, password: &str) -> bool {
        self.file
            .unwrap_key(password)
            .is_ok_and(|k| crypto::ct_eq(k.as_slice(), self.key.as_slice()))
    }

    /// Changes the master password and rotates the vault key: a fresh key
    /// encrypts the data, so the old password does not open this or any
    /// later revision, even together with an older copy of the file. No
    /// `.bak` of the previous revision is left behind.
    ///
    /// The recovery code of an existing recovery key is not known here, and
    /// the old recovery box only opens the old key. So a vault with a
    /// recovery key gets a **new** one (wrapping the new key), formatted as
    /// `XXXXX-XXXXX-XXXXX-XXXXX-XXXXX` and returned as `Some`; the old code
    /// stops working like the old password. `None` without recovery key.
    pub fn change_master_password(&mut self, current: &str, new: &str) -> Result<Option<String>> {
        if !self.verify_master_password(current) {
            return Err(Error::WrongPassword);
        }
        if new.is_empty() {
            return Err(Error::invalid("password_empty"));
        }
        let key = crypto::random_key()?;
        let mut header = self.file.clone();
        let master_kek = header.set_master_password_kek(&key, new, self.file.kdf_params())?;
        let mut code = None;
        if header.has_recovery() {
            let new_code = format::generate_recovery_code()?;
            header.set_recovery_code(&key, &new_code)?;
            code = Some(new_code);
        }
        let data = self.data.clone();
        if let Err(e) = self.commit(header, data, Some(Rekey { key, master_kek })) {
            // Never written: the code opens nothing.
            code.zeroize();
            return Err(e);
        }
        Ok(code)
    }

    /// Creates a new recovery key (replacing an existing one) and returns
    /// it formatted as `XXXXX-XXXXX-XXXXX-XXXXX-XXXXX`. Rotates the vault
    /// key: a replaced recovery code does not open this or any later
    /// revision, even together with an older copy of the file.
    pub fn create_recovery_key(&mut self) -> Result<String> {
        let code = format::generate_recovery_code()?;
        let (mut header, rekey) = self.rotated_header()?;
        header.set_recovery_code(&rekey.key, &code)?;
        let data = self.data.clone();
        self.commit(header, data, Some(rekey))?;
        Ok(code)
    }

    /// Removes the recovery key. Rotates the vault key (see
    /// [`Self::create_recovery_key`]).
    pub fn remove_recovery_key(&mut self) -> Result<()> {
        let (mut header, rekey) = self.rotated_header()?;
        header.recovery = None;
        let data = self.data.clone();
        self.commit(header, data, Some(rekey))
    }

    pub fn has_recovery_key(&self) -> bool {
        self.file.has_recovery()
    }

    /// A copy of the header with a fresh vault key wrapped by the (unchanged)
    /// master password. The recovery box still wraps the old key: callers
    /// replace or remove it.
    fn rotated_header(&self) -> Result<(VaultFile, Rekey)> {
        // Invariant check: the cached KEK opens the current header.
        let current = self
            .file
            .unwrap_key_with_kek(&self.master_kek)
            .map_err(|_| Error::KeyChanged)?;
        if !crypto::ct_eq(current.as_slice(), self.key.as_slice()) {
            return Err(Error::KeyChanged);
        }
        let key = crypto::random_key()?;
        let mut header = self.file.clone();
        header.wrap_key_with_kek(&self.master_kek, &key)?;
        Ok((
            header,
            Rekey {
                key,
                master_kek: self.master_kek.clone(),
            },
        ))
    }

    /// Persists the data under a header whose key wrappings belong to
    /// `key`/`master_kek` (used by the store after a recovery-key unlock).
    pub(crate) fn rekey_and_save(
        &mut self,
        header: VaultFile,
        key: SecretKey,
        master_kek: SecretKey,
    ) -> Result<()> {
        let data = self.data.clone();
        self.commit(header, data, Some(Rekey { key, master_kek }))
    }

    /// Persists the current state (atomic write, revision check, `.bak`).
    pub fn save(&mut self) -> Result<()> {
        let header = self.file.clone();
        let data = self.data.clone();
        self.write(header, data)
    }

    /// Persists the current state like [`Self::save`], as a write that
    /// supersedes `superseded` – the folder's copy of a conflict the user
    /// resolves by keeping this side's state: its revision is above both
    /// (`max(own, superseded) + 1`), and its sync proof names
    /// `superseded`'s head (and, if `superseded`'s proof verifies with this
    /// session's master key, its ancestors) as ancestors besides this
    /// side's own, so every other device sees its head superseded rather
    /// than a conflict. The checks stay those of a save – the file on disk
    /// must still be the revision this session loaded (`Error::Conflict`
    /// otherwise) – and the previous revision is kept as `.bak`.
    pub fn save_superseding(&mut self, superseded: &VaultFile) -> Result<()> {
        let header = self.file.clone();
        let data = self.data.clone();
        let head = sync::head_of(superseded);
        let ancestors = self.verified_lineage_of(superseded).unwrap_or_default();
        let also = (head.digest, ancestors);
        self.commit_above(header, data, None, superseded.revision, Some(also))
    }

    /// Re-reads the file if another process saved a newer revision.
    /// Returns true if the data was reloaded.
    ///
    /// * A different vault id → `Error::Corrupt`.
    /// * An older revision than the one in memory → `Error::Rollback`
    ///   (restored backup/copy or tampering); the newer in-memory state is
    ///   kept, and saving keeps failing with `Error::Conflict`.
    /// * A newer revision is opened with this session's master KEK (the
    ///   vault key may have been rotated by a recovery-key change). If that
    ///   does not open it – the master password was changed elsewhere –
    ///   `Error::KeyChanged`: the vault has to be unlocked again.
    pub fn reload_if_changed(&mut self) -> Result<bool> {
        let on_disk = VaultFile::read(&self.path)?;
        if on_disk.id != self.file.id {
            return Err(Error::corrupt(
                "vault file was replaced by a different vault",
            ));
        }
        if on_disk.revision == self.file.revision {
            return Ok(false);
        }
        if on_disk.revision < self.file.revision {
            return Err(Error::Rollback);
        }
        let key = on_disk
            .unwrap_key_with_kek(&self.master_kek)
            .map_err(|e| match e {
                Error::WrongPassword => Error::KeyChanged,
                other => other,
            })?;
        let mut data = on_disk.decrypt_payload(&key)?;
        assign_generator_history_ids(&mut data);
        let mut old = std::mem::replace(&mut self.data, data);
        wipe_data(&mut old);
        self.lineage = sync::verify_proof(&on_disk, &key).unwrap_or_default();
        self.file = on_disk;
        self.key = key;
        Ok(true)
    }

    /// Checks `file` – another copy of this vault's file, e.g. the one in a
    /// synced folder – with this session's keys, without changing anything
    /// (see [`CopyCheck`]). Nothing is kept: a decrypted payload is wiped.
    /// The caller compares the ids first (a file of another vault never
    /// [`CopyCheck::Opens`]: the key wrapping binds the id).
    pub fn check_copy(&self, file: &VaultFile) -> CopyCheck {
        let same_kdf =
            file.kdf.salt == self.file.kdf.salt && file.kdf_params() == self.file.kdf_params();
        match (file.unwrap_key_with_kek(&self.master_kek), same_kdf) {
            (Ok(key), true) => match file.decrypt_payload(&key) {
                Ok(mut data) => {
                    wipe_data(&mut data);
                    CopyCheck::Opens
                }
                Err(_) => CopyCheck::Forged,
            },
            // A KEK opens only what was wrapped for its salt: the header's
            // salt or parameters were changed.
            (Ok(_), false) => CopyCheck::Forged,
            (Err(_), true) => CopyCheck::Forged,
            (Err(_), false) => CopyCheck::OtherPassword,
        }
    }

    /// How many of this session's attachments the copy `file` does not
    /// have (by attachment id) – what keeping that copy over this session's
    /// state would drop. Decrypts the copy with this session's master KEK
    /// (nothing is kept: the payload is wiped); `None` if that does not
    /// open it (another master password, forged, damaged). Ids and counts
    /// only, no secrets.
    pub fn attachments_missing_in_copy(&self, file: &VaultFile) -> Option<usize> {
        self.attachment_difference(file)
            .map(|(only_here, _)| only_here)
    }

    /// The attachments only this session's state has and those only the
    /// copy `file` has (by attachment id): what keeping the copy, and what
    /// keeping this session's state, would drop. Like
    /// [`Self::attachments_missing_in_copy`]: `None` if this session's
    /// master KEK does not open the copy; counts only, nothing is kept.
    pub fn attachment_difference(&self, file: &VaultFile) -> Option<(usize, usize)> {
        let key = file.unwrap_key_with_kek(&self.master_kek).ok()?;
        let mut data = file.decrypt_payload(&key).ok()?;
        let only_here = self
            .data
            .attachments
            .keys()
            .filter(|id| !data.attachments.contains_key(*id))
            .count();
        let only_there = data
            .attachments
            .keys()
            .filter(|id| !self.data.attachments.contains_key(*id))
            .count();
        wipe_data(&mut data);
        Some((only_here, only_there))
    }

    /// The sync head of the write this session opened (or last wrote).
    pub fn head(&self) -> SyncHead {
        sync::head_of(&self.file)
    }

    /// The verified ancestry of this session's write (newest first; empty
    /// when its file had no sync proof that verifies) – see
    /// `sync::SyncProof`.
    pub fn lineage(&self) -> &[String] {
        &self.lineage
    }

    /// Whether this session's write descends from `head`: a higher
    /// revision of the same vault, and `head` is in its verified ancestry.
    pub fn descends_from(&self, head: &SyncHead) -> bool {
        head.id == self.file.id
            && self.file.revision > head.revision
            && self.lineage.contains(&head.digest)
    }

    /// The verified ancestry of `file` – another copy of this vault, e.g.
    /// the cloud folder's: this session's master KEK must open its vault
    /// key (a genuine wrapping of this master password) and that key its
    /// sync proof. `None` otherwise (another master password, no proof, a
    /// proof that does not verify). Says nothing about the payload –
    /// [`Self::check_copy`] does.
    pub fn verified_lineage_of(&self, file: &VaultFile) -> Option<Vec<String>> {
        if file.id != self.file.id {
            return None;
        }
        let key = file.unwrap_key_with_kek(&self.master_kek).ok()?;
        sync::verify_proof(file, &key)
    }

    /// The base64 nonce of the payload this session opened (or last wrote).
    /// Every write draws a fresh one, so together with the revision it tells
    /// two writes of the vault file apart. Not secret (it is in the file's
    /// plain header).
    pub fn payload_nonce(&self) -> &str {
        &self.file.payload.nonce
    }

    /// Path of the vault file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// A copy of this session's master key-encryption key: what the mobile
    /// app's device unlock (biometrics) stores wrapped in the platform
    /// keystore, so [`crate::VaultStore::unlock_with_master_kek`] can open
    /// the vault again without the password. It opens the current header's
    /// `wrapped_key`; a master-password change – here or elsewhere – makes
    /// it worthless (fresh salt), a recovery-key change does not. Must
    /// never reach the UI layer.
    pub fn master_kek(&self) -> SecretKey {
        self.master_kek.clone()
    }

    /// The base64 key-derivation salt of this session's header – the salt
    /// [`UnlockedVault::master_kek`] was derived with. Not secret (it is in
    /// the file's plain header); every master-password change picks a
    /// fresh one, so a stored KEK whose salt no longer matches the file's
    /// (`VaultFile::kdf.salt`) is known to be worthless without trying it.
    pub fn kdf_salt(&self) -> &str {
        &self.file.kdf.salt
    }

    /// Applies `f` to a copy of the data, persists it and commits it to
    /// memory only on success.
    fn mutate<R>(&mut self, f: impl FnOnce(&mut VaultData) -> Result<R>) -> Result<R> {
        self.mutate_if_changed(|data| f(data).map(|r| (r, true)))
    }

    /// Like [`Self::mutate`], but `f` also reports whether it changed
    /// anything; if not, nothing is written (no new revision).
    fn mutate_if_changed<R>(
        &mut self,
        f: impl FnOnce(&mut VaultData) -> Result<(R, bool)>,
    ) -> Result<R> {
        let mut data = self.data.clone();
        let (result, changed) = match f(&mut data) {
            Ok(r) => r,
            Err(e) => {
                wipe_data(&mut data);
                return Err(e);
            }
        };
        if !changed {
            wipe_data(&mut data);
            return Ok(result);
        }
        // Icons of hosts no login uses any more (deleted, trashed, address
        // changed) leave the vault with the change, and so do the
        // attachment entries of items that no longer exist.
        icons::prune_icons(&mut data);
        let orphaned = attachments::prune(&mut data);
        let header = self.file.clone();
        self.write(header, data)?;
        // Their keys are gone with this revision: the blobs are worthless.
        // Best effort – `sweep_attachments` catches what is left behind.
        attachments::remove_blobs(&self.attachments_dir(), &orphaned);
        Ok(result)
    }

    /// Writes `header` + `data` as the next revision with the current keys.
    fn write(&mut self, header: VaultFile, data: VaultData) -> Result<()> {
        self.commit(header, data, None)
    }

    /// Writes `header` + `data` as the next revision. Holds the inter-process
    /// lock while checking that the file on disk is still at the revision we
    /// loaded (`Error::Conflict` otherwise).
    ///
    /// With `rekey` the payload is encrypted with `rekey.key` (the header
    /// already carries the matching wrappings), the previous revision is not
    /// kept as `.bak` (it would still open with the replaced secret) and the
    /// in-memory keys are replaced once the file was written.
    fn commit(&mut self, header: VaultFile, data: VaultData, rekey: Option<Rekey>) -> Result<()> {
        self.commit_above(header, data, rekey, 0, None)
    }

    /// [`Self::commit`] with the new revision `max(own, min_revision) + 1`
    /// (`commit` itself: `min_revision` 0, the next revision). Every write
    /// carries a sync proof (`sync::seal_proof`, under the key that
    /// encrypts its payload – after a rotation the new one): its ancestors
    /// are the previous head, `also`'s head (a write it supersedes) and the
    /// lineages of both.
    fn commit_above(
        &mut self,
        mut header: VaultFile,
        mut data: VaultData,
        rekey: Option<Rekey>,
        min_revision: u64,
        also: Option<(String, Vec<String>)>,
    ) -> Result<()> {
        let previous = sync::head_of(&self.file).digest;
        let lineage = match &also {
            None => sync::next_lineage(&[&previous], &[&self.lineage]),
            Some((head, ancestors)) => {
                sync::next_lineage(&[&previous, head], &[&self.lineage, ancestors])
            }
        };
        let result = (|| {
            if !self.path.exists() {
                // Deleted by another process: never recreate it silently
                // (and do not leave a stray lock file behind).
                return Err(Error::NotFound(format!(
                    "vault file {}",
                    self.path.display()
                )));
            }
            let _lock = format::lock_vault_file(&self.path)?;
            let on_disk = VaultFile::read(&self.path)?;
            if on_disk.revision != self.file.revision || on_disk.id != self.file.id {
                return Err(Error::Conflict);
            }
            header.revision = self
                .file
                .revision
                .max(min_revision)
                .checked_add(1)
                .ok_or_else(|| Error::corrupt("the revision cannot be raised any further"))?;
            header.updated_at = now_ms().max(self.file.updated_at);
            match &rekey {
                None => {
                    header.encrypt_payload(&self.key, &data)?;
                    sync::seal_proof(&mut header, &self.key, &lineage);
                    header.write_atomic(&self.path, true)
                }
                Some(rekey) => {
                    header.encrypt_payload(&rekey.key, &data)?;
                    sync::seal_proof(&mut header, &rekey.key, &lineage);
                    header.write_atomic(&self.path, false)?;
                    format::supersede_backup(&self.path);
                    Ok(())
                }
            }
        })();
        match result {
            Ok(()) => {
                self.file = header;
                self.lineage = lineage;
                let mut old = std::mem::replace(&mut self.data, data);
                wipe_data(&mut old);
                if let Some(rekey) = rekey {
                    self.key = rekey.key;
                    self.master_kek = rekey.master_kek;
                }
                Ok(())
            }
            Err(e) => {
                wipe_data(&mut data);
                Err(e)
            }
        }
    }
}

/// The data part of [`UnlockedVault::save_item`] (name validated and item
/// normalised by the caller): creates or replaces the item, maintains the
/// password history. Returns the stored item.
fn store_item(data: &mut VaultData, mut item: VaultItem, now: i64) -> VaultItem {
    if let Some(fid) = item.folder_id.as_deref() {
        if !data.folders.iter().any(|f| f.id == fid) {
            item.folder_id = None;
        }
    }
    let existing = if item.id.is_empty() {
        None
    } else {
        data.items.iter().position(|i| i.id == item.id)
    };
    match existing {
        Some(pos) => {
            let old = &data.items[pos];
            item.created_at = old.created_at;
            item.deleted_at = old.deleted_at;
            let old_password = zeroize::Zeroizing::new(old.password().to_owned());
            let old_revised = old.login.as_ref().and_then(|l| l.password_revised_at);
            if let Some(login) = item.login.as_mut() {
                if !old_password.is_empty() && *old_password != login.password {
                    item.password_history.insert(
                        0,
                        PasswordHistoryEntry {
                            password: old_password.to_string(),
                            replaced_at: now,
                        },
                    );
                    login.password_revised_at = Some(now);
                } else {
                    // Maintained by the core only.
                    login.password_revised_at = old_revised;
                }
            }
            item.password_history.truncate(PASSWORD_HISTORY_MAX);
            item.updated_at = now;
            let mut old = std::mem::replace(&mut data.items[pos], item.clone());
            wipe_item(&mut old);
        }
        None => {
            item.id = util::new_id();
            item.created_at = now;
            item.updated_at = now;
            item.deleted_at = None;
            if let Some(login) = item.login.as_mut() {
                login.password_revised_at = None;
            }
            item.password_history.truncate(PASSWORD_HISTORY_MAX);
            data.items.push(item.clone());
        }
    }
    item
}

/// The data part of [`UnlockedVault::import_items`]: adds the items with
/// fresh ids, merges or creates the folders and maps the folder references.
/// Returns the number of added items.
fn add_imported(
    data: &mut VaultData,
    items: Vec<VaultItem>,
    folders: Vec<Folder>,
    now: i64,
) -> usize {
    let mut id_map = std::collections::HashMap::new();
    for folder in folders {
        let name = folder.name.trim();
        if name.is_empty() {
            continue;
        }
        let target = match data
            .folders
            .iter()
            .find(|f| f.name.trim().to_lowercase() == name.to_lowercase())
        {
            Some(existing) => existing.id.clone(),
            None => {
                let f = Folder {
                    id: util::new_id(),
                    name: truncate_chars(name, NAME_MAX_CHARS),
                };
                let id = f.id.clone();
                data.folders.push(f);
                id
            }
        };
        id_map.insert(folder.id, target);
    }
    let count = items.len();
    for mut item in items {
        item.id = util::new_id();
        item.normalize();
        item.name = truncate_chars(item.name.trim(), NAME_MAX_CHARS);
        if item.name.is_empty() {
            item.name = "?".to_owned();
        }
        item.tags = normalize_tags_lossy(std::mem::take(&mut item.tags));
        normalize_api_key_lossy(&mut item);
        item.folder_id = item.folder_id.and_then(|f| id_map.get(&f).cloned());
        item.deleted_at = None;
        if item.created_at <= 0 {
            item.created_at = now;
        }
        if item.updated_at <= 0 {
            item.updated_at = now;
        }
        item.password_history.truncate(PASSWORD_HISTORY_MAX);
        data.items.push(item);
    }
    count
}

/// The data part of [`UnlockedVault::rename_tag`] (`to = Some`) and
/// [`UnlockedVault::delete_tag`] (`to = None`): replaces or removes every
/// tag equal to `from` (case-insensitive) on every item. Returns the number
/// of changed items.
fn retag_items(items: &mut [VaultItem], from: &str, to: Option<&str>) -> usize {
    let mut changed = 0;
    for item in items {
        if retag_item(item, from, to) {
            changed += 1;
        }
    }
    changed
}

/// [`retag_items`] for one item. An item that carries `to` already (in
/// any spelling, besides `from` itself) keeps that tag and only loses
/// `from`; otherwise `from` is replaced in place, so the order is kept.
/// True if the item changed.
fn retag_item(item: &mut VaultItem, from: &str, to: Option<&str>) -> bool {
    if !has_tag(&item.tags, from) {
        return false;
    }
    let merge = to.is_some_and(|to| item.tags.iter().any(|t| !tag_eq(t, from) && tag_eq(t, to)));
    let mut tags = Vec::with_capacity(item.tags.len());
    let mut replaced = false;
    for tag in &item.tags {
        if !tag_eq(tag, from) {
            tags.push(tag.clone());
        } else if let Some(to) = to {
            if !merge && !replaced {
                tags.push(to.to_owned());
                replaced = true;
            }
        }
    }
    if tags == item.tags {
        return false;
    }
    let mut old = std::mem::replace(&mut item.tags, tags);
    wipe_tags(&mut old);
    true
}

fn find_item_mut<'a>(data: &'a mut VaultData, id: &str) -> Result<&'a mut VaultItem> {
    data.items
        .iter_mut()
        .find(|i| i.id == id)
        .ok_or_else(|| Error::NotFound(format!("item {id}")))
}

fn sort_by_name(v: &mut [&VaultItem]) {
    v.sort_by_cached_key(|i| (i.name.to_lowercase(), i.id.clone()));
}

fn truncate_chars(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

fn matches_terms(item: &VaultItem, terms: &[String]) -> bool {
    if terms.is_empty() {
        return true;
    }
    let mut haystack = Vec::with_capacity(4 + item.tags.len());
    haystack.push(item.name.to_lowercase());
    haystack.push(item.notes.to_lowercase());
    haystack.extend(item.tags.iter().map(|t| t.to_lowercase()));
    if let Some(l) = &item.login {
        haystack.push(l.username.to_lowercase());
        haystack.extend(l.uris.iter().map(|u| u.uri.to_lowercase()));
    }
    if let Some(c) = &item.card {
        haystack.push(c.brand.to_lowercase());
    }
    if let Some(a) = &item.api_key {
        haystack.push(a.key_id.to_lowercase());
        haystack.push(a.url.to_lowercase());
    }
    terms
        .iter()
        .all(|t| haystack.iter().any(|h| h.contains(t.as_str())))
}
