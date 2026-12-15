//! The vault's Discord bot (desktop): its settings commands and the bot
//! file (see `keystead_core::discord` and "Discord bot" in
//! docs/ARCHITECTURE.md).
//!
//! While a vault with a bot and a chosen folder is open, the bot file is
//! rewritten whenever the vault's revision changes: right after every
//! change made here ([`refresh`], called by `Core::mutate_with`) and, for
//! changes that arrive otherwise (a sync), by a check every
//! [`CHECK_EVERY`]. The file is sealed under the state lock (fast) and
//! written on a thread of its own: a slow or offline NAS never blocks the
//! app. The bot key never reaches the webview: `copy_discord_bot_key`
//! puts it on the clipboard (cleared like a password).

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;

use keystead_core::discord::{self, BOT_FILE_NAME};
use keystead_core::model::{now_ms, ItemType, VaultData};
use keystead_core::UnlockedVault;
use serde::Serialize;
use zeroize::Zeroizing;

use crate::commands::{run, CmdResult, Shared};
use crate::error::{AppError, AppResult};
use crate::state::{log, Core};

/// How often an open vault is checked for changes the bot file lacks.
const CHECK_EVERY: Duration = Duration::from_secs(30);

/// What the settings page shows (`DiscordBotStatus` in `src/lib/types.ts`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscordBotStatus {
    pub enabled: bool,
    /// Folder the bot file goes to ("" = not chosen).
    pub folder: String,
    /// The bot sees every login and note, not only the marked ones.
    pub share_all: bool,
    /// Items the file carries: logins and notes, not trashed, marked "für
    /// Discord" (all of them with `share_all`).
    pub item_count: usize,
    /// Unix ms of the last successful write of this vault's file in this
    /// session.
    pub last_written_at: Option<i64>,
    /// Error of the last write attempt ("io:…"), `None` after a success.
    pub last_error: Option<String>,
}

/// The last write of this session.
#[derive(Default)]
struct Written {
    vault_id: String,
    revision: u64,
    folder: PathBuf,
    at: Option<i64>,
    error: Option<String>,
}

static LAST: Mutex<Option<Written>> = Mutex::new(None);
/// Serialises the writes (a newer job waits for an older one).
static WRITING: Mutex<()> = Mutex::new(());

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A sealed bot file waiting to be written.
struct Job {
    vault_id: String,
    revision: u64,
    folder: PathBuf,
    bytes: Zeroizing<Vec<u8>>,
}

fn item_count(data: &VaultData) -> usize {
    let share_all = data.discord_bot.as_ref().is_some_and(|b| b.share_all);
    data.items
        .iter()
        .filter(|i| {
            (i.discord || share_all)
                && !i.is_trashed()
                && matches!(i.item_type, ItemType::Login | ItemType::Note)
        })
        .count()
}

/// The job for `vault` if it has a bot with a folder and its revision was
/// not written there yet (or `force`).
fn job(vault: &UnlockedVault, force: bool) -> AppResult<Option<Job>> {
    let Some(bot) = vault.discord_bot() else {
        return Ok(None);
    };
    if bot.folder.trim().is_empty() {
        return Ok(None);
    }
    let folder = PathBuf::from(bot.folder.trim());
    let revision = vault.revision();
    if !force {
        let last = lock(&LAST);
        if last.as_ref().is_some_and(|w| {
            w.vault_id == vault.id()
                && w.revision == revision
                && w.folder == folder
                && w.error.is_none()
        }) {
            return Ok(None);
        }
    }
    let file = discord::bot_file(vault.data(), vault.name(), now_ms());
    let bytes = Zeroizing::new(discord::seal_bot_file(&bot.key, &file)?);
    Ok(Some(Job {
        vault_id: vault.id().to_owned(),
        revision,
        folder,
        bytes,
    }))
}

/// Writes `job` (atomically) and records the outcome.
fn write(job: &Job) -> AppResult<()> {
    let _writing = lock(&WRITING);
    {
        // A newer revision already written: this job is stale.
        let last = lock(&LAST);
        if last.as_ref().is_some_and(|w| {
            w.vault_id == job.vault_id
                && w.folder == job.folder
                && w.revision > job.revision
                && w.error.is_none()
        }) {
            return Ok(());
        }
    }
    let result =
        keystead_core::format::write_atomic(&job.folder.join(BOT_FILE_NAME), &job.bytes, false)
            .map_err(AppError::from);
    let error = result.as_ref().err().map(AppError::code);
    if let Some(e) = &error {
        log(format_args!("could not write the Discord bot file: {e}"));
    }
    let mut last = lock(&LAST);
    let at = if error.is_none() {
        Some(now_ms())
    } else {
        last.as_ref()
            .filter(|w| w.vault_id == job.vault_id)
            .and_then(|w| w.at)
    };
    *last = Some(Written {
        vault_id: job.vault_id.clone(),
        revision: job.revision,
        folder: job.folder.clone(),
        at,
        error,
    });
    result
}

/// Seals the open vault's bot file if it is due and writes it on a thread
/// of its own. Called with no state lock held.
pub fn refresh(core: &Core) {
    let job = {
        let st = core.state();
        match st.vault.as_ref().map(|v| job(v, false)) {
            Some(Ok(job)) => job,
            Some(Err(e)) => {
                log(format_args!(
                    "could not seal the Discord bot file: {}",
                    e.code()
                ));
                None
            }
            None => None,
        }
    };
    if let Some(job) = job {
        let spawned = std::thread::Builder::new()
            .name("keystead-discord-bot".into())
            .spawn(move || {
                let _ = write(&job);
            });
        if let Err(e) = spawned {
            log(format_args!("could not start the Discord bot writer: {e}"));
        }
    }
}

/// Starts the periodic check (ends when the core is gone).
pub fn spawn_checker(core: &Arc<Core>) {
    let weak: Weak<Core> = Arc::downgrade(core);
    let spawned = std::thread::Builder::new()
        .name("keystead-discord-check".into())
        .spawn(move || loop {
            std::thread::sleep(CHECK_EVERY);
            let Some(core) = weak.upgrade() else {
                return;
            };
            refresh(&core);
        });
    if let Err(e) = spawned {
        log(format_args!("could not start the Discord bot check: {e}"));
    }
}

fn status_of(vault: &UnlockedVault) -> DiscordBotStatus {
    let Some(bot) = vault.discord_bot() else {
        return DiscordBotStatus {
            item_count: item_count(vault.data()),
            ..Default::default()
        };
    };
    let last = lock(&LAST);
    let last = last.as_ref().filter(|w| {
        w.vault_id == vault.id() && w.folder.as_path() == std::path::Path::new(bot.folder.trim())
    });
    DiscordBotStatus {
        enabled: true,
        folder: bot.folder.clone(),
        share_all: bot.share_all,
        item_count: item_count(vault.data()),
        last_written_at: last.and_then(|w| w.at),
        last_error: last.and_then(|w| w.error.clone()),
    }
}

fn status(core: &Core, page_vault_id: Option<&str>) -> AppResult<DiscordBotStatus> {
    let st = core.state();
    Ok(status_of(st.page_vault(page_vault_id)?))
}

/// `discord_bot_status` → [`DiscordBotStatus`].
#[tauri::command]
pub async fn discord_bot_status(
    core: Shared<'_>,
    page_vault_id: Option<String>,
) -> CmdResult<DiscordBotStatus> {
    run(&core, false, move |c| status(c, page_vault_id.as_deref())).await
}

/// `enable_discord_bot` → [`DiscordBotStatus`]: a fresh key (kept if the
/// bot is on already).
#[tauri::command]
pub async fn enable_discord_bot(
    core: Shared<'_>,
    page_vault_id: Option<String>,
) -> CmdResult<DiscordBotStatus> {
    run(&core, true, move |c| {
        c.mutate_for_page(page_vault_id.as_deref(), |v| {
            v.enable_discord_bot().map(drop)
        })?;
        status(c, page_vault_id.as_deref())
    })
    .await
}

/// `disable_discord_bot(deleteFile)` → [`DiscordBotStatus`]: forgets key and
/// folder; with `deleteFile` the bot file in the folder is removed too.
#[tauri::command]
pub async fn disable_discord_bot(
    core: Shared<'_>,
    page_vault_id: Option<String>,
    delete_file: bool,
) -> CmdResult<DiscordBotStatus> {
    run(&core, true, move |c| {
        let folder = {
            let st = c.state();
            st.page_vault(page_vault_id.as_deref())?
                .discord_bot()
                .map(|b| b.folder.trim().to_owned())
                .unwrap_or_default()
        };
        c.mutate_for_page(page_vault_id.as_deref(), |v| v.disable_discord_bot())?;
        if delete_file && !folder.is_empty() {
            let path = PathBuf::from(&folder).join(BOT_FILE_NAME);
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(AppError::io(format!("{}: {e}", path.display()))),
            }
        }
        status(c, page_vault_id.as_deref())
    })
    .await
}

/// `set_discord_bot_folder(folder)` → [`DiscordBotStatus`]. The file is
/// written there right away (the status after this call may not show it
/// yet; the page asks again).
#[tauri::command]
pub async fn set_discord_bot_folder(
    core: Shared<'_>,
    page_vault_id: Option<String>,
    folder: String,
) -> CmdResult<DiscordBotStatus> {
    run(&core, true, move |c| {
        c.mutate_for_page(page_vault_id.as_deref(), |v| {
            v.set_discord_bot_folder(&folder)
        })?;
        status(c, page_vault_id.as_deref())
    })
    .await
}

/// `set_discord_bot_share_all(shareAll)` → [`DiscordBotStatus`]: the bot
/// sees every login and note (`true`) or only the marked ones.
#[tauri::command]
pub async fn set_discord_bot_share_all(
    core: Shared<'_>,
    page_vault_id: Option<String>,
    share_all: bool,
) -> CmdResult<DiscordBotStatus> {
    run(&core, true, move |c| {
        c.mutate_for_page(page_vault_id.as_deref(), |v| {
            v.set_discord_bot_share_all(share_all)
        })?;
        status(c, page_vault_id.as_deref())
    })
    .await
}

/// `renew_discord_bot_key` → [`DiscordBotStatus`]: the bot needs the new
/// key (`copy_discord_bot_key`) to read the files written from now on.
#[tauri::command]
pub async fn renew_discord_bot_key(
    core: Shared<'_>,
    page_vault_id: Option<String>,
) -> CmdResult<DiscordBotStatus> {
    run(&core, true, move |c| {
        c.mutate_for_page(page_vault_id.as_deref(), |v| {
            v.renew_discord_bot_key().map(drop)
        })?;
        status(c, page_vault_id.as_deref())
    })
    .await
}

/// `copy_discord_bot_key`: puts the bot key on the clipboard (cleared like
/// a copied password). Bot off → `invalid_input:bot_off`.
#[tauri::command]
pub async fn copy_discord_bot_key(
    core: Shared<'_>,
    page_vault_id: Option<String>,
) -> CmdResult<()> {
    run(&core, true, move |c| {
        let (key, epoch) = {
            let st = c.state();
            let vault = st.page_vault(page_vault_id.as_deref())?;
            let key = vault
                .discord_bot()
                .map(|b| Zeroizing::new(b.key.clone()))
                .ok_or_else(|| AppError::invalid("bot_off"))?;
            (key, c.lock_epoch())
        };
        c.copy_to_clipboard_since(&key, true, Some(epoch))
    })
    .await
}

/// `write_discord_bot_file` → [`DiscordBotStatus`]: writes the file now
/// (waits for it), e.g. after the NAS was offline.
#[tauri::command]
pub async fn write_discord_bot_file(
    core: Shared<'_>,
    page_vault_id: Option<String>,
) -> CmdResult<DiscordBotStatus> {
    run(&core, true, move |c| {
        let job = {
            let st = c.state();
            let vault = st.page_vault(page_vault_id.as_deref())?;
            if vault
                .discord_bot()
                .is_none_or(|b| b.folder.trim().is_empty())
            {
                return Err(AppError::invalid("bot_folder"));
            }
            job(vault, true)?
        };
        if let Some(job) = job {
            write(&job)?;
        }
        status(c, page_vault_id.as_deref())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use keystead_core::model::VaultItem;

    #[test]
    fn counts_only_marked_logins_and_notes() {
        let mut a = VaultItem::new(ItemType::Login, "a");
        a.discord = true;
        let b = VaultItem::new(ItemType::Login, "b");
        let mut c = VaultItem::new(ItemType::Note, "c");
        c.discord = true;
        c.deleted_at = Some(1);
        let mut d = VaultItem::new(ItemType::Card, "d");
        d.discord = true;
        let data = VaultData {
            items: vec![a, b, c, d],
            ..Default::default()
        };
        assert_eq!(item_count(&data), 1);
        let all = VaultData {
            discord_bot: Some(keystead_core::model::DiscordBotConfig {
                share_all: true,
                ..Default::default()
            }),
            ..data
        };
        assert_eq!(item_count(&all), 2);
    }
}
