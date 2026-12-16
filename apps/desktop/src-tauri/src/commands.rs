//! Tauri commands – exactly the table "Desktop backend ↔ frontend" in
//! docs/ARCHITECTURE.md. Every command is `async` and runs its work on the
//! blocking thread pool (key derivation, file I/O), never on the main
//! thread. Errors are stable codes (see [`AppError::code`]).
//!
//! `#[cfg(desktop)]`: the command is not registered on the phone (the
//! feature is desktop-only, see "On the phone" in docs/ARCHITECTURE.md) and
//! therefore not compiled there; `gui.rs` holds the registration list.

#[cfg(desktop)]
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

#[cfg(desktop)]
use keystead_bridge::{register, BrowserId, BrowserInfo, PairedClient, EXTENSION_ID};
use keystead_core::health::{self, HealthReport, Strength};
#[cfg(desktop)]
use keystead_core::import::{self, ImportReport, LegacyVaultInfo};
use keystead_core::model::{Folder, VaultInfo, VaultItem};
use keystead_core::paths;
use keystead_core::settings::Settings;
use keystead_core::totp::{self, TotpCode};
#[cfg(desktop)]
use keystead_core::{export, Error as CoreError, VaultStore};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
#[cfg(desktop)]
use tauri::AppHandle;
use tauri::State;

#[cfg(desktop)]
use crate::bridge;
use crate::error::{AppError, AppResult};
#[cfg(desktop)]
use crate::extension;
use crate::platform;
#[cfg(desktop)]
use crate::portable;
use crate::secrets::{self, ItemListEntry};
#[cfg(desktop)]
use crate::state::log;
use crate::state::{Core, LockReason};
#[cfg(desktop)]
use crate::update::{self, UpdateInfo};
use crate::wipe::Wiped;

pub(crate) type Shared<'a> = State<'a, Arc<Core>>;
pub(crate) type CmdResult<T> = Result<T, String>;

/// Delay before events a freshly loaded page may have missed are re-sent:
/// its listeners subscribe asynchronously after boot, and the boot applies
/// its `session_state` answer only once all boot requests have returned.
const BOOT_RESEND_DELAY: Duration = Duration::from_millis(1000);

/// Runs `f` on the blocking pool. `activity`: the command is a deliberate
/// user action and resets the auto-lock timer (passive/polled commands such
/// as `totp_code` or `browser_status` must not keep the vault open).
pub(crate) async fn run<T, F>(core: &Shared<'_>, activity: bool, f: F) -> CmdResult<T>
where
    T: Send + 'static,
    F: FnOnce(&Arc<Core>) -> AppResult<T> + Send + 'static,
{
    let core = Arc::clone(core.inner());
    tauri::async_runtime::spawn_blocking(move || {
        if activity {
            core.touch_activity();
        }
        f(&core)
    })
    .await
    .map_err(|e| format!("io:{e}"))?
    .map_err(String::from)
}

/// Parses a JSON argument; malformed input → `invalid_input:<what>`.
pub(crate) fn parse<T: DeserializeOwned>(value: Value, what: &str) -> AppResult<T> {
    serde_json::from_value(value).map_err(|_| AppError::invalid(what))
}

#[cfg(desktop)]
fn exe() -> AppResult<std::path::PathBuf> {
    bridge::current_exe().ok_or_else(|| AppError::io("current_exe"))
}

// ---------------------------------------------------------------------------
// Response types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: String,
    data_dir: String,
    portable: bool,
    platform: &'static str,
    /// The browser extension's id (`null` on the phone: no browser
    /// integration there).
    extension_id: Option<&'static str>,
    /// The vault cannot be changed from this app: the UI hides every
    /// editing control. `false` on both platforms since the phone edits
    /// (stage 2b); kept for older pages.
    read_only: bool,
    /// Attachments cannot be added, saved or removed here (the phone: they
    /// stay view-only – image previews – and an edit keeps the PC's).
    attachments_read_only: bool,
    /// The sync methods besides a cloud folder this build can use
    /// (`webdav`, and `dropbox` with an app key compiled in).
    sync_providers: Vec<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionState {
    unlocked: bool,
    vault: Option<VaultInfo>,
    lock_epoch: u64,
}

#[cfg(desktop)]
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserStatus {
    server_running: bool,
    extension_id: &'static str,
    /// The folder the app keeps the browser extension in (load it unpacked
    /// from there) and the version the app delivers.
    extension_dir: String,
    extension_version: String,
    browsers: Vec<BrowserInfo>,
    clients: Vec<PairedClient>,
}

fn app_info_of(core: &Core) -> AppInfo {
    AppInfo {
        // The version from tauri.conf.json, which CI sets per build (e.g.
        // "2.0.0-beta.7"), or CI's KEYSTEAD_VERSION_LABEL.
        version: core.app_version().to_owned(),
        data_dir: core.data_dir().display().to_string(),
        portable: paths::is_portable(),
        platform: platform::platform_name(),
        #[cfg(desktop)]
        extension_id: Some(EXTENSION_ID),
        #[cfg(mobile)]
        extension_id: None,
        read_only: false,
        attachments_read_only: cfg!(mobile),
        sync_providers: crate::sync_server::providers(),
    }
}

#[cfg(desktop)]
fn browser_status_of(core: &Core) -> AppResult<BrowserStatus> {
    let server_running = bridge::is_running(core);
    Ok(BrowserStatus {
        server_running,
        extension_id: EXTENSION_ID,
        extension_dir: extension::extension_dir(&core.data_dir())
            .display()
            .to_string(),
        extension_version: extension::bundled_version().to_owned(),
        browsers: register::browsers(),
        clients: bridge::clients(core)?,
    })
}

#[cfg(desktop)]
fn parse_browsers(ids: &[String]) -> AppResult<Vec<BrowserId>> {
    ids.iter()
        .map(|id| {
            id.parse::<BrowserId>()
                .map_err(|_| AppError::invalid("browser"))
        })
        .collect()
}

// ---------------------------------------------------------------------------
// App & session
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn app_info(core: Shared<'_>) -> CmdResult<AppInfo> {
    run(&core, false, |c| Ok(app_info_of(c))).await
}

#[tauri::command]
pub async fn list_vaults(core: Shared<'_>) -> CmdResult<Vec<VaultInfo>> {
    run(&core, false, |c| Ok(c.store().list_vaults()?)).await
}

#[tauri::command]
pub async fn session_state(core: Shared<'_>) -> CmdResult<SessionState> {
    run(&core, false, |c| {
        let (vault, lock_epoch) = {
            let state = c.state();
            (state.vault().ok().map(|v| v.info()), c.lock_epoch())
        };
        if c.take_page_loaded() {
            let answered_vault = vault.as_ref().map(|v| v.id.clone());
            let c = Arc::clone(c);
            std::thread::spawn(move || {
                std::thread::sleep(BOOT_RESEND_DELAY);
                // A pairing request may have arrived before the page listened.
                #[cfg(desktop)]
                for request in bridge::pending_pairings(&c) {
                    c.emit_pairing_request(request);
                }
                // The extension may have unlocked, switched or locked the
                // vault while the page booted: its event got lost, or the boot
                // overwrote it with this (by then stale) answer.
                match (answered_vault, c.read(|v| v.info()).ok()) {
                    (answered, Some(info)) if answered.as_deref() != Some(info.id.as_str()) => {
                        c.emit_unlocked(&info)
                    }
                    (Some(_), None) => c.emit_locked(LockReason::Manual),
                    _ => {}
                }
            });
        }
        Ok(SessionState {
            unlocked: vault.is_some(),
            vault,
            lock_epoch,
        })
    })
    .await
}

#[tauri::command]
pub async fn create_vault(
    core: Shared<'_>,
    name: String,
    master_password: String,
) -> CmdResult<VaultInfo> {
    run(&core, true, move |c| {
        // A lock during the key derivation wins (see `Core::unlock`).
        let (epoch, store) = c.unlock_ticket();
        let vault = store.create_vault(&name, &master_password)?;
        c.install_vault_since(vault, epoch)
    })
    .await
}

#[tauri::command]
pub async fn unlock_vault(
    core: Shared<'_>,
    vault_id: String,
    master_password: String,
) -> CmdResult<VaultInfo> {
    run(&core, true, move |c| c.unlock(&vault_id, &master_password)).await
}

#[cfg(desktop)]
#[tauri::command]
pub async fn unlock_with_recovery(
    core: Shared<'_>,
    vault_id: String,
    recovery_key: String,
    new_master_password: String,
) -> CmdResult<VaultInfo> {
    run(&core, true, move |c| {
        // A lock during the key derivation wins (see `Core::unlock`).
        let (epoch, store) = c.unlock_ticket();
        let vault =
            store.unlock_with_recovery_key(&vault_id, &recovery_key, &new_master_password)?;
        // It saved a new write: a copy on trial ends here (its kept copy is
        // not dropped unless the new write descends from it).
        crate::sync_trial::after_save(store.root(), &vault);
        c.install_vault_since(vault, epoch)
    })
    .await
}

#[tauri::command]
pub async fn lock_vault(core: Shared<'_>) -> CmdResult<()> {
    // The UI navigates itself; no `vault://locked` for its own request.
    run(&core, false, |c| {
        c.lock(None);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn touch_activity(core: Shared<'_>) -> CmdResult<()> {
    run(&core, true, |_| Ok(())).await
}

// ---------------------------------------------------------------------------
// Items & folders
// ---------------------------------------------------------------------------

/// All items incl. trash, redacted: the webview never gets the secrets of
/// the whole vault (see `secrets`).
#[tauri::command]
pub async fn list_items(core: Shared<'_>) -> CmdResult<Wiped<Vec<ItemListEntry>>> {
    run(&core, false, |c| {
        c.read(|v| Wiped(secrets::list_entries(v)))
    })
    .await
}

#[tauri::command]
pub async fn list_folders(core: Shared<'_>) -> CmdResult<Vec<Folder>> {
    run(&core, false, |c| {
        c.read(|v| {
            let mut folders = v.folders().to_vec();
            folders.sort_by_cached_key(|f| (f.name.to_lowercase(), f.id.clone()));
            folders
        })
    })
    .await
}

// The commands that change or export the open vault also take
// `page_vault_id`: the vault the UI page works on. Another open vault (the
// browser extension switched vaults, the page has not reloaded yet) answers
// `locked` – see `Core::mutate_for_page`.

#[tauri::command]
pub async fn save_item(
    core: Shared<'_>,
    item: Value,
    page_vault_id: Option<String>,
) -> CmdResult<Wiped<ItemListEntry>> {
    run(&core, true, move |c| {
        let item = Wiped(parse::<VaultItem>(item, "item")?);
        c.mutate_for_page(page_vault_id.as_deref(), |v| {
            let saved = v.save_item(item.0.clone())?;
            Ok(secrets::saved_entry(v, saved))
        })
        .map(Wiped)
    })
    .await
}

#[tauri::command]
pub async fn trash_item(
    core: Shared<'_>,
    id: String,
    page_vault_id: Option<String>,
) -> CmdResult<()> {
    run(&core, true, move |c| {
        c.mutate_for_page(page_vault_id.as_deref(), |v| v.trash_item(&id))
    })
    .await
}

#[tauri::command]
pub async fn restore_item(
    core: Shared<'_>,
    id: String,
    page_vault_id: Option<String>,
) -> CmdResult<()> {
    run(&core, true, move |c| {
        c.mutate_for_page(page_vault_id.as_deref(), |v| v.restore_item(&id))
    })
    .await
}

#[tauri::command]
pub async fn delete_item(
    core: Shared<'_>,
    id: String,
    page_vault_id: Option<String>,
) -> CmdResult<()> {
    run(&core, true, move |c| {
        c.mutate_for_page(page_vault_id.as_deref(), |v| v.delete_item(&id))
    })
    .await
}

#[tauri::command]
pub async fn empty_trash(core: Shared<'_>, page_vault_id: Option<String>) -> CmdResult<usize> {
    run(&core, true, move |c| {
        c.mutate_for_page(page_vault_id.as_deref(), |v| v.empty_trash())
    })
    .await
}

#[tauri::command]
pub async fn save_folder(
    core: Shared<'_>,
    folder: Value,
    page_vault_id: Option<String>,
) -> CmdResult<Folder> {
    run(&core, true, move |c| {
        let folder: Folder = parse(folder, "folder")?;
        c.mutate_for_page(page_vault_id.as_deref(), |v| v.save_folder(folder.clone()))
    })
    .await
}

#[tauri::command]
pub async fn delete_folder(
    core: Shared<'_>,
    id: String,
    page_vault_id: Option<String>,
) -> CmdResult<()> {
    run(&core, true, move |c| {
        c.mutate_for_page(page_vault_id.as_deref(), |v| v.delete_folder(&id))
    })
    .await
}

/// `rename_tag(from, to, pageVaultId)` † → the number of changed items.
/// One save over every item incl. trash (see "Tags" in docs/ARCHITECTURE.md);
/// no event, the UI refetches `list_items`.
#[tauri::command]
pub async fn rename_tag(
    core: Shared<'_>,
    from: String,
    to: String,
    page_vault_id: Option<String>,
) -> CmdResult<usize> {
    run(&core, true, move |c| {
        rename_tag_on(c, page_vault_id.as_deref(), &from, &to)
    })
    .await
}

/// `delete_tag(tag, pageVaultId)` † → the number of changed items, like
/// [`rename_tag`].
#[tauri::command]
pub async fn delete_tag(
    core: Shared<'_>,
    tag: String,
    page_vault_id: Option<String>,
) -> CmdResult<usize> {
    run(&core, true, move |c| {
        delete_tag_on(c, page_vault_id.as_deref(), &tag)
    })
    .await
}

/// The work of [`rename_tag`]: the core's validation of `to`
/// (`invalid_input:tag_required` / `tag_too_long`) passes through.
fn rename_tag_on(c: &Core, page_vault_id: Option<&str>, from: &str, to: &str) -> AppResult<usize> {
    c.mutate_for_page(page_vault_id, |v| v.rename_tag(from, to))
}

/// The work of [`delete_tag`].
fn delete_tag_on(c: &Core, page_vault_id: Option<&str>, tag: &str) -> AppResult<usize> {
    c.mutate_for_page(page_vault_id, |v| v.delete_tag(tag))
}

// ---------------------------------------------------------------------------
// Strength, TOTP, clipboard, health (the generator: `crate::generator`)
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn password_strength(core: Shared<'_>, password: String) -> CmdResult<Strength> {
    run(&core, true, move |_| Ok(health::strength(&password, &[]))).await
}

#[tauri::command]
pub async fn totp_code(core: Shared<'_>, seed: String) -> CmdResult<TotpCode> {
    // Polled by the UI every period: not an activity.
    run(&core, false, move |_| Ok(totp::totp_now(&seed)?)).await
}

#[tauri::command]
pub async fn copy_text(
    core: Shared<'_>,
    text: String,
    sensitive: bool,
    page_vault_id: Option<String>,
    page_epoch: Option<u64>,
) -> CmdResult<()> {
    let received_at = core.lock_epoch();
    run(&core, true, move |c| {
        let text = zeroize::Zeroizing::new(text);
        if !sensitive {
            return c.copy_to_clipboard(&text, false);
        }
        // A page may have queued the IPC before a lock or vault switch.
        // The unlock and setup screens also copy secrets before opening a vault.
        let epoch = if let Some(id) = page_vault_id {
            c.state().page_vault(Some(&id))?;
            page_epoch.ok_or(AppError::Locked)?
        } else {
            received_at
        };
        c.copy_to_clipboard_since(&text, true, Some(epoch))
    })
    .await
}

/// The clipboard's text for the UI's own text-field menu ("Einfügen"): the
/// webview's clipboard API would show the browser's permission prompt.
/// `None` when the clipboard holds no text.
#[cfg(desktop)]
#[tauri::command]
pub async fn read_clipboard_text(core: Shared<'_>) -> CmdResult<Wiped<Option<String>>> {
    run(&core, true, |_| {
        Ok(Wiped(keystead_core::clipboard::read_text()?))
    })
    .await
}

#[tauri::command]
pub async fn health_report(core: Shared<'_>) -> CmdResult<HealthReport> {
    run(&core, true, |c| c.read(|v| health::health_report(v.data()))).await
}

// ---------------------------------------------------------------------------
// Vault management
// ---------------------------------------------------------------------------

/// Result of `change_master_password`: the recovery key that replaced the
/// vault's old one (`null` without recovery key), shown once by the UI.
/// Wiped once Tauri has serialized it.
#[cfg(desktop)]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MasterPasswordChanged {
    new_recovery_key: Option<String>,
}

#[cfg(desktop)]
impl Drop for MasterPasswordChanged {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.new_recovery_key);
    }
}

#[cfg(desktop)]
#[tauri::command]
pub async fn change_master_password(
    core: Shared<'_>,
    current: String,
    new_password: String,
    page_vault_id: Option<String>,
) -> CmdResult<MasterPasswordChanged> {
    run(&core, true, move |c| {
        let current = zeroize::Zeroizing::new(current);
        let new_password = zeroize::Zeroizing::new(new_password);
        change_master_password_on(c, page_vault_id.as_deref(), &current, &new_password)
    })
    .await
}

/// The work of [`change_master_password`] (rotates the vault key and
/// replaces an existing recovery key, see "Key rotation").
#[cfg(desktop)]
fn change_master_password_on(
    c: &Core,
    page_vault_id: Option<&str>,
    current: &str,
    new_password: &str,
) -> AppResult<MasterPasswordChanged> {
    c.mutate_for_page(page_vault_id, |v| {
        v.change_master_password(current, new_password)
    })
    .map(|new_recovery_key| MasterPasswordChanged { new_recovery_key })
}

#[cfg(desktop)]
#[tauri::command]
pub async fn create_recovery_key(
    core: Shared<'_>,
    page_vault_id: Option<String>,
) -> CmdResult<String> {
    run(&core, true, move |c| {
        c.mutate_for_page(page_vault_id.as_deref(), |v| v.create_recovery_key())
    })
    .await
}

#[cfg(desktop)]
#[tauri::command]
pub async fn remove_recovery_key(core: Shared<'_>, page_vault_id: Option<String>) -> CmdResult<()> {
    run(&core, true, move |c| {
        c.mutate_for_page(page_vault_id.as_deref(), |v| v.remove_recovery_key())
    })
    .await
}

#[tauri::command]
pub async fn rename_vault(
    core: Shared<'_>,
    name: String,
    page_vault_id: Option<String>,
) -> CmdResult<VaultInfo> {
    run(&core, true, move |c| {
        // The info of the renamed vault itself, not of one opened meanwhile.
        c.mutate_for_page(page_vault_id.as_deref(), |v| {
            v.rename(&name)?;
            Ok(v.info())
        })
    })
    .await
}

#[cfg(desktop)]
#[tauri::command]
pub async fn delete_vault(
    core: Shared<'_>,
    vault_id: String,
    master_password: String,
) -> CmdResult<()> {
    run(&core, false, move |c| {
        // Verifies the password (slow) without holding the state lock.
        c.store().delete_vault(&vault_id, &master_password)?;
        let closed = {
            let mut st = c.state();
            let closed = if st.vault.as_ref().is_some_and(|v| v.id() == vault_id) {
                c.begin_lock();
                st.vault.take()
            } else {
                None
            };
            if st.settings.last_vault_id.as_deref() == Some(vault_id.as_str()) {
                st.settings.last_vault_id = None;
                st.save_settings();
            }
            closed
        };
        // The UI navigates itself after deleting; no `vault://locked`.
        c.finish_lock(closed, None);
        // Its copy in the cloud folder goes as well (the phone keeps its own).
        c.mirror().request(crate::mirror::Job::Removed(vault_id));
        Ok(())
    })
    .await
}

// ---------------------------------------------------------------------------
// Import & export
// ---------------------------------------------------------------------------

#[cfg(desktop)]
#[tauri::command]
pub async fn legacy_scan(core: Shared<'_>) -> CmdResult<Vec<LegacyVaultInfo>> {
    run(&core, false, |_| Ok(import::legacy_scan())).await
}

#[cfg(desktop)]
#[tauri::command]
pub async fn import_data(
    core: Shared<'_>,
    format: String,
    path: String,
    password: Option<String>,
    page_vault_id: Option<String>,
) -> CmdResult<ImportReport> {
    run(&core, true, move |c| {
        if path.trim().is_empty() {
            return Err(AppError::invalid("path_required"));
        }
        let report = c.mutate_for_page(page_vault_id.as_deref(), |v| {
            import::import_into(v, &format, Path::new(&path), password.as_deref())
        })?;
        c.emit_changed();
        Ok(report)
    })
    .await
}

#[cfg(desktop)]
#[tauri::command]
pub async fn export_data(
    core: Shared<'_>,
    format: String,
    path: String,
    password: Option<String>,
    master_password: String,
    page_vault_id: Option<String>,
) -> CmdResult<()> {
    run(&core, true, move |c| {
        if path.trim().is_empty() {
            return Err(AppError::invalid("path_required"));
        }
        let st = c.state();
        let vault = st.page_vault(page_vault_id.as_deref())?;
        if !vault.verify_master_password(&master_password) {
            return Err(CoreError::WrongPassword.into());
        }
        export::export_to_file(vault.data(), &format, Path::new(&path), password.as_deref())?;
        // "Im Ordner anzeigen" (`show_export`) opens only this file's folder.
        crate::import_flow::remember_export(Path::new(&path));
        Ok(())
    })
    .await
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn get_settings(core: Shared<'_>) -> CmdResult<Settings> {
    run(&core, false, |c| Ok(c.state().settings.clone())).await
}

#[tauri::command]
pub async fn save_settings(core: Shared<'_>, settings: Value) -> CmdResult<Settings> {
    run(&core, true, move |c| {
        let settings: Settings = parse(settings, "settings")?;
        save_settings_on(c, settings)
    })
    .await
}

/// The work of [`save_settings`]. A new cloud-folder mirror folder is checked
/// before anything is saved (desktop). What only the backend changes stays
/// as stored ([`from_the_page`]): the generator presets and the default
/// preset (only the preset commands, `crate::generator`, change them – they
/// validate and report errors, and a settings object the page read before
/// such a change cannot undo it) and `deviceUnlock`.
fn save_settings_on(core: &Arc<Core>, settings: Settings) -> AppResult<Settings> {
    let settings = settings.normalized();
    #[cfg(desktop)]
    crate::mirror::check_setting(core, &settings)?;
    let ((), saved) = change_settings(core, |stored| {
        *stored = from_the_page(settings, stored);
        Ok(())
    })?;
    Ok(saved)
}

/// Changes the settings: `change` edits a copy of the current settings
/// under the state lock (so concurrent changes cannot undo each other); the
/// copy is normalised, persisted and only then made current. Afterwards the
/// side effects of what changed are applied (desktop: update checks, tray
/// labels, close-to-tray, bridge on/off, the cloud-folder mirror; website
/// icons; the phone's background-lock setting is read by the monitor). An
/// error of `change` or of the save changes nothing.
pub(crate) fn change_settings<R>(
    core: &Arc<Core>,
    change: impl FnOnce(&mut Settings) -> AppResult<R>,
) -> AppResult<(R, Settings)> {
    let (result, settings, old) = {
        let mut st = core.state();
        let mut next = st.settings.clone();
        let result = change(&mut next)?;
        let next = next.normalized();
        st.write_settings(&next)?;
        let old = std::mem::replace(&mut st.settings, next.clone());
        (result, next, old)
    };
    apply_side_effects(core, &old, &settings);
    Ok((result, settings))
}

/// What a settings change does besides storing the settings.
fn apply_side_effects(core: &Arc<Core>, old: &Settings, settings: &Settings) {
    if settings.website_icons != old.website_icons {
        core.icons().setting_changed(settings.website_icons);
    }
    #[cfg(desktop)]
    {
        if settings.update_channel != old.update_channel
            || (settings.update_check && !old.update_check)
        {
            core.wake_update_checker();
        }
        core.set_minimize_to_tray(settings.minimize_to_tray);
        if settings.sync_server != old.sync_server {
            crate::mirror::server_setting_changed(
                core,
                old.sync_server.as_ref(),
                settings.sync_server.as_ref(),
            );
        }
        if settings.sync_cloud != old.sync_cloud {
            crate::mirror::cloud_setting_changed(
                core,
                old.sync_cloud.as_ref(),
                settings.sync_cloud.as_ref(),
            );
        }
        if settings.mirror_folder != old.mirror_folder
            || settings.sync_server != old.sync_server
            || settings.sync_cloud != old.sync_cloud
        {
            crate::mirror::folder_changed(core);
        }
        if old.language != settings.language {
            core.with_tray(|tray| tray.set_language(settings.language));
        }
        if old.browser_integration != settings.browser_integration {
            if settings.browser_integration {
                if let Err(e) = bridge::start(core) {
                    // Reported through `browser_status().serverRunning`.
                    log(format_args!("browser bridge not started: {}", e.code()));
                }
                bridge::reregister_if_needed();
            } else {
                bridge::stop(core);
            }
        }
    }
}

/// Settings the page sent, with what only the backend changes taken from
/// the stored ones: `deviceUnlock` belongs to the fingerprint-unlock
/// commands (they set the unlock up and remove it – the page cannot turn
/// it on without the prompt, nor off without removing the setup), the
/// generator presets and the default preset to the preset commands,
/// `syncServer` to `set_sync_server` / `clear_sync_server` (they test the
/// server and store or remove its password), `syncCloud` to
/// `set_sync_dropbox` / `clear_sync_cloud` – except that a new
/// `mirrorFolder` replaces the server or account (one method per PC), and
/// only from a page that knew them: a page that read the settings before
/// `set_sync_server` still has the old folder and no server, and its save
/// must not bring the folder back over the server (its `mirrorFolder` is
/// ignored then).
fn from_the_page(mut page: Settings, stored: &Settings) -> Settings {
    page.device_unlock = stored.device_unlock;
    page.generator_presets = stored.generator_presets.clone();
    page.generator_default = stored.generator_default.clone();
    let picks_folder = page.mirror_folder.is_some() && page.mirror_folder != stored.mirror_folder;
    let stale = (stored.sync_server.is_some() && page.sync_server != stored.sync_server)
        || (stored.sync_cloud.is_some() && page.sync_cloud != stored.sync_cloud);
    if stale {
        page.mirror_folder = stored.mirror_folder.clone();
        page.sync_server = stored.sync_server.clone();
        page.sync_cloud = stored.sync_cloud.clone();
    } else if picks_folder {
        page.sync_server = None;
        page.sync_cloud = None;
    } else {
        page.sync_server = stored.sync_server.clone();
        page.sync_cloud = stored.sync_cloud.clone();
    }
    page
}

// ---------------------------------------------------------------------------
// Browser integration
// ---------------------------------------------------------------------------

#[cfg(desktop)]
#[tauri::command]
pub async fn browser_status(core: Shared<'_>) -> CmdResult<BrowserStatus> {
    // Polled by the settings page: not an activity.
    run(&core, false, |c| browser_status_of(c)).await
}

#[cfg(desktop)]
#[tauri::command]
pub async fn register_browsers(
    core: Shared<'_>,
    browsers: Vec<String>,
) -> CmdResult<BrowserStatus> {
    run(&core, true, move |c| {
        let ids = parse_browsers(&browsers)?;
        register::register(&ids, &exe()?)?;
        browser_status_of(c)
    })
    .await
}

#[cfg(desktop)]
#[tauri::command]
pub async fn unregister_browsers(
    core: Shared<'_>,
    browsers: Vec<String>,
) -> CmdResult<BrowserStatus> {
    run(&core, true, move |c| {
        let ids = parse_browsers(&browsers)?;
        register::unregister(&ids)?;
        browser_status_of(c)
    })
    .await
}

#[cfg(desktop)]
#[tauri::command]
pub async fn revoke_client(core: Shared<'_>, client_id: String) -> CmdResult<BrowserStatus> {
    run(&core, true, move |c| {
        bridge::revoke(c, &client_id)?;
        browser_status_of(c)
    })
    .await
}

#[cfg(desktop)]
#[tauri::command]
pub async fn respond_pairing(core: Shared<'_>, request_id: String, approve: bool) -> CmdResult<()> {
    run(&core, true, move |c| {
        let dispatcher = c.state().dispatcher.clone();
        let answered = dispatcher.is_some_and(|d| d.respond_pairing(&request_id, approve));
        if answered {
            Ok(())
        } else {
            // Unknown, already answered or timed out.
            Err(CoreError::NotFound(format!("pairing request {request_id}")).into())
        }
    })
    .await
}

// ---------------------------------------------------------------------------
// System
// ---------------------------------------------------------------------------

#[cfg(desktop)]
#[tauri::command]
pub async fn open_terminal(core: Shared<'_>) -> CmdResult<()> {
    run(&core, true, |_| platform::open_terminal(&exe()?)).await
}

#[cfg(desktop)]
#[tauri::command]
pub async fn open_data_dir(core: Shared<'_>) -> CmdResult<()> {
    run(&core, true, |c| platform::open_folder(&c.data_dir())).await
}

/// Opens the folder the app keeps the browser extension in (writes it
/// first if it is missing).
#[cfg(desktop)]
#[tauri::command]
pub async fn open_extension_dir(core: Shared<'_>) -> CmdResult<()> {
    run(&core, true, |c| {
        let dir = extension::deploy_logged(&c.data_dir());
        platform::open_folder(&dir)
    })
    .await
}

// ---------------------------------------------------------------------------
// Updates
// ---------------------------------------------------------------------------

/// Checks the configured update channel now ("Nach Updates suchen").
#[cfg(desktop)]
#[tauri::command]
pub async fn check_update(app: AppHandle, core: Shared<'_>) -> CmdResult<UpdateInfo> {
    let core = Arc::clone(core.inner());
    core.touch_activity();
    Ok(update::check_now(&app, &core).await?)
}

/// The update the last check found (a page that reloaded shows its banner
/// again), without a network request.
#[cfg(desktop)]
#[tauri::command]
pub async fn pending_update(core: Shared<'_>) -> CmdResult<Option<UpdateInfo>> {
    run(&core, false, |c| Ok(c.pending_update())).await
}

/// Downloads, verifies and installs the update, then restarts (see
/// `update::install`).
#[cfg(desktop)]
#[tauri::command]
pub async fn install_update(app: AppHandle, core: Shared<'_>) -> CmdResult<()> {
    let core = Arc::clone(core.inner());
    core.touch_activity();
    Ok(update::install(&app, &core).await?)
}

/// Moves the data between the OS data directory and `Keystead-Data` next to
/// the exe. The open vault is locked first (its file moves); the UI then
/// asks for the master password again.
#[cfg(desktop)]
#[tauri::command]
pub async fn set_portable_mode(core: Shared<'_>, enabled: bool) -> CmdResult<AppInfo> {
    run(&core, true, move |c| {
        switch_portable_mode(c, enabled, portable::preflight, portable::set_portable)?;
        Ok(app_info_of(c))
    })
    .await
}

/// `set_portable_mode` with the data move passed in (unit tests).
/// `preflight` runs while the vault is still open and the bridge running,
/// so the expected refusals change nothing. Once the vault had to be
/// closed for the move, `vault://locked {manual}` is emitted – whether the
/// move then succeeds or not – so the UI never keeps showing the items of a
/// vault that is no longer open.
#[cfg(desktop)]
fn switch_portable_mode(
    c: &Arc<Core>,
    enabled: bool,
    preflight: impl FnOnce(bool) -> AppResult<bool>,
    move_data: impl FnOnce(bool) -> AppResult<PathBuf>,
) -> AppResult<()> {
    if !preflight(enabled)? {
        return Ok(());
    }
    // Nothing may use the data directory while it moves.
    bridge::stop(c);
    let (result, closed) = {
        // Held across the move: nothing can unlock the vault meanwhile, and
        // an unlock already deriving its key (from the old location) will
        // not open its vault afterwards.
        let mut st = c.state();
        c.begin_lock();
        let closed = st.vault.take();
        let result = move_data(enabled).map(|dir| {
            st.store = VaultStore::new(dir);
        });
        (result, closed)
    };
    c.finish_lock(closed, Some(LockReason::Manual));
    if result.is_ok() {
        // The host manifest moved with the data directory.
        bridge::reregister_if_needed();
        // The extension folder is not moved (the browser may use it): write
        // it at the new location, the extension points the user there.
        extension::deploy_logged(&c.data_dir());
    }
    bridge::start_if_enabled(c);
    result
}

#[cfg(test)]
mod tests {
    use keystead_core::model::ItemType;
    use keystead_core::settings::Settings;

    use super::*;
    use crate::state::test_support::core_with_open_vault;
    use crate::state::EVENT_LOCKED;

    fn locked_events(c: &Core) -> Vec<Value> {
        c.emitted()
            .into_iter()
            .filter(|(name, _)| name == EVENT_LOCKED)
            .map(|(_, payload)| payload)
            .collect()
    }

    #[test]
    fn the_page_cannot_change_the_fingerprint_unlock_setting() {
        let stored = Settings {
            device_unlock: true,
            ..Settings::default()
        };
        let page = Settings {
            device_unlock: false,
            auto_lock_minutes: 5,
            ..Settings::default()
        };
        let saved = from_the_page(page, &stored);
        assert!(saved.device_unlock);
        assert_eq!(saved.auto_lock_minutes, 5);
        let page = Settings {
            device_unlock: true,
            ..Settings::default()
        };
        assert!(!from_the_page(page, &Settings::default()).device_unlock);
    }

    #[test]
    fn the_page_keeps_the_sync_server_unless_it_picks_a_folder() {
        let server = keystead_core::settings::SyncServer {
            url: "https://dav.example/".into(),
            user: "max".into(),
            folder: "Keystead".into(),
            cert_sha256: None,
            cas: true,
        };
        let stored = Settings {
            sync_server: Some(server.clone()),
            ..Settings::default()
        };
        // The page cannot set, change or remove it ...
        let saved = from_the_page(Settings::default(), &stored);
        assert_eq!(saved.sync_server, Some(server.clone()));
        let page = Settings {
            sync_server: Some(keystead_core::settings::SyncServer {
                url: "https://evil.example/".into(),
                ..server.clone()
            }),
            ..Settings::default()
        };
        assert_eq!(
            from_the_page(page.clone(), &stored).sync_server,
            Some(server.clone())
        );
        assert_eq!(from_the_page(page, &Settings::default()).sync_server, None);
        // ... but a new cloud folder from a page that knew the server
        // replaces it (one method per PC) ...
        let page = Settings {
            mirror_folder: Some("/home/max/Nextcloud/Keystead".into()),
            sync_server: Some(server.clone()),
            ..Settings::default()
        };
        let saved = from_the_page(page.clone(), &stored);
        assert_eq!(saved.sync_server, None);
        assert_eq!(saved.mirror_folder, page.mirror_folder);
        // ... while a page that read the settings before the server was set
        // (the old folder, no server) undoes nothing.
        let stale = Settings {
            mirror_folder: Some("/home/max/Nextcloud/Keystead".into()),
            language: keystead_core::settings::Language::En,
            ..Settings::default()
        };
        let saved = from_the_page(stale, &stored);
        assert_eq!(saved.sync_server, Some(server.clone()));
        assert_eq!(saved.mirror_folder, None);
        assert_eq!(saved.language, keystead_core::settings::Language::En);
        // The same folder again (stored with it somehow) keeps it.
        let both = Settings {
            mirror_folder: page.mirror_folder.clone(),
            ..stored
        };
        assert_eq!(from_the_page(page, &both).sync_server, Some(server));
    }

    #[test]
    fn master_password_change_returns_the_new_recovery_key() {
        let dir = tempfile::tempdir().unwrap();
        let c = core_with_open_vault(dir.path(), Settings::default());
        let id = c.read(|v| v.id().to_owned()).unwrap();
        let json = |r: MasterPasswordChanged| serde_json::to_value(&r).unwrap();

        // Without a recovery key none is created.
        let r = change_master_password_on(&c, Some(&id), "master", "second").unwrap();
        assert_eq!(json(r), serde_json::json!({ "newRecoveryKey": null }));

        // With one it is replaced: the old code stops working.
        let old = c.mutate(|v| v.create_recovery_key()).unwrap();
        let r = change_master_password_on(&c, Some(&id), "second", "third").unwrap();
        let new = json(r)["newRecoveryKey"].as_str().unwrap().to_owned();
        assert_eq!(new.len(), 29);
        assert_ne!(new, old);
        assert!(c.read(|v| v.has_recovery_key()).unwrap());

        // Another page's vault or a wrong password: nothing changes.
        for (page, current, code) in [
            ("other-vault", "third", "locked"),
            (id.as_str(), "nope", "wrong_password"),
        ] {
            let err = change_master_password_on(&c, Some(page), current, "x")
                .err()
                .expect("refused");
            assert_eq!(err.code(), code);
        }
        assert!(c.read(|v| v.verify_master_password("third")).unwrap());

        let store = VaultStore::new(c.data_dir());
        assert!(matches!(
            store.unlock_with_recovery_key(&id, &old, "x"),
            Err(CoreError::WrongPassword)
        ));
        assert!(store.unlock_with_recovery_key(&id, &new, "x").is_ok());
    }

    #[test]
    fn tag_commands_change_every_item_of_the_pages_vault() {
        let dir = tempfile::tempdir().unwrap();
        let c = core_with_open_vault(dir.path(), Settings::default());
        let id = c.read(|v| v.id().to_owned()).unwrap();
        let page = Some(id.as_str());
        let save = |name: &str, tags: &[&str]| {
            let mut item = VaultItem::new(ItemType::Login, name);
            item.tags = tags.iter().map(|t| (*t).to_owned()).collect();
            c.mutate(|v| v.save_item(item.clone())).unwrap().id
        };
        let bank = save("Bank", &["Finanzen", "Privat"]);
        let shop = save("Shop", &["finanzen"]);
        let note = save("Note", &["Arbeit"]);
        let old = save("Old", &["Finanzen"]);
        c.mutate(|v| v.trash_item(&old)).unwrap();
        // What the UI sees after it refetches the list.
        let tags_of = |id: &str| {
            let entries = c.read(secrets::list_entries).unwrap();
            entries.into_iter().find(|e| e.id == id).unwrap().tags
        };

        // Another page's vault or none: nothing changes.
        for page in [None, Some("other-vault")] {
            assert_eq!(
                rename_tag_on(&c, page, "Finanzen", "Geld")
                    .unwrap_err()
                    .code(),
                "locked"
            );
            assert_eq!(
                delete_tag_on(&c, page, "Finanzen").unwrap_err().code(),
                "locked"
            );
        }
        assert_eq!(tags_of(&bank), ["Finanzen", "Privat"]);

        // Renaming matches case-insensitively, trash included; the list
        // entries show the new tag in place.
        assert_eq!(rename_tag_on(&c, page, "finanzen", "Geld").unwrap(), 3);
        assert_eq!(tags_of(&bank), ["Geld", "Privat"]);
        assert_eq!(tags_of(&shop), ["Geld"]);
        assert_eq!(tags_of(&old), ["Geld"]);
        assert_eq!(tags_of(&note), ["Arbeit"]);
        // Renaming onto a tag an item already has merges the two.
        assert_eq!(rename_tag_on(&c, page, "Geld", "Privat").unwrap(), 3);
        assert_eq!(tags_of(&bank), ["Privat"]);
        assert_eq!(tags_of(&shop), ["Privat"]);
        // Nothing to rename; an invalid new name is the core's error.
        assert_eq!(rename_tag_on(&c, page, "Nope", "X").unwrap(), 0);
        assert_eq!(
            rename_tag_on(&c, page, "Privat", "  ").unwrap_err().code(),
            "invalid_input:tag_required"
        );
        assert_eq!(
            rename_tag_on(&c, page, "Privat", &"x".repeat(51))
                .unwrap_err()
                .code(),
            "invalid_input:tag_too_long"
        );
        assert_eq!(tags_of(&bank), ["Privat"]);

        assert_eq!(delete_tag_on(&c, page, "privat").unwrap(), 3);
        assert!(tags_of(&bank).is_empty());
        assert!(tags_of(&shop).is_empty());
        assert!(tags_of(&old).is_empty());
        assert_eq!(tags_of(&note), ["Arbeit"]);
        assert_eq!(delete_tag_on(&c, page, "Arbeit").unwrap(), 1);
        assert_eq!(delete_tag_on(&c, page, "Arbeit").unwrap(), 0);
        assert!(c
            .read(|v| v.items().iter().all(|i| i.tags.is_empty()))
            .unwrap());
    }

    /// Only the preset commands change the generator presets and the
    /// default: a settings object the page read before keeps neither from
    /// being saved nor undoes them.
    #[test]
    fn saving_settings_keeps_the_generator_presets() {
        let dir = tempfile::tempdir().unwrap();
        let c = core_with_open_vault(dir.path(), Settings::default());
        let stale = c.state().settings.clone();
        let saved = crate::generator::save_preset(
            &c,
            None,
            "Bank",
            keystead_core::generator::GeneratorOptions::default(),
        )
        .unwrap();
        crate::generator::set_default_preset(&c, &saved.id).unwrap();

        let result = save_settings_on(
            &c,
            Settings {
                clipboard_clear_seconds: 45,
                generator_presets: Vec::new(),
                generator_default: "pin".into(),
                ..stale
            },
        )
        .unwrap();
        assert_eq!(result.clipboard_clear_seconds, 45);
        assert_eq!(result.generator_presets.len(), 1);
        assert_eq!(result.generator_presets[0].id, saved.id);
        assert_eq!(result.generator_default, saved.id);
        assert_eq!(c.state().settings, result);
        assert_eq!(
            Settings::load_from(&c.data_dir().join("settings.json")),
            result
        );
    }

    #[test]
    fn refused_portable_switch_leaves_the_vault_open() {
        let dir = tempfile::tempdir().unwrap();
        let c = core_with_open_vault(dir.path(), Settings::default());
        let err = switch_portable_mode(
            &c,
            true,
            |_| Err(AppError::unsupported("portable_installed")),
            |_| panic!("must not move after a failed preflight"),
        )
        .unwrap_err();
        assert_eq!(err.code(), "unsupported:portable_installed");
        assert!(c.state().vault.is_some(), "vault must stay open");
        assert!(locked_events(&c).is_empty());

        // Already in the requested mode: nothing happens either.
        switch_portable_mode(&c, true, |_| Ok(false), |_| panic!("no move")).unwrap();
        assert!(c.state().vault.is_some());
    }

    #[test]
    fn failed_portable_move_announces_the_lock() {
        let dir = tempfile::tempdir().unwrap();
        let c = core_with_open_vault(dir.path(), Settings::default());
        let root = c.data_dir();
        let err = switch_portable_mode(&c, true, |_| Ok(true), |_| Err(AppError::io("read-only")))
            .unwrap_err();
        assert_eq!(err.code(), "io:read-only");
        assert!(c.state().vault.is_none());
        assert_eq!(c.data_dir(), root, "store unchanged");
        assert_eq!(
            locked_events(&c),
            vec![serde_json::json!({ "reason": "manual" })]
        );
    }
}
