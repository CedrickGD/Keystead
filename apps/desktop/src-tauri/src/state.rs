//! Shared backend state: the vault store, the unlocked vault, settings, the
//! auto-lock clock and the browser bridge. Used by the Tauri commands, the
//! bridge backend, the tray and the monitor thread.
//!
//! Locking rule: `Core::state` is never held while calling into the window
//! system or emitting events (those may need the main thread, which itself
//! may be waiting for the state), nor across a blocking pairing wait.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

#[cfg(desktop)]
use keystead_bridge::{Dispatcher, ServerHandle};
use keystead_core::model::VaultInfo;
use keystead_core::settings::Settings;
use keystead_core::{clipboard, Error as CoreError, UnlockedVault, VaultStore};
use serde::Serialize;
#[cfg(desktop)]
use tauri::Manager;
use tauri::{AppHandle, Emitter};
use zeroize::Zeroizing;

use crate::error::{AppError, AppResult};
#[cfg(desktop)]
use crate::import_flow::ImportSlot;
use crate::monitor::MonitorSignal;
#[cfg(desktop)]
use crate::tray::TrayMenu;
#[cfg(desktop)]
use crate::update::UpdateInfo;

/// `vault://locked` – payload `{ reason }`.
pub const EVENT_LOCKED: &str = "vault://locked";
/// `vault://changed` – payload `{}`.
pub const EVENT_CHANGED: &str = "vault://changed";
/// `vault://unlocked` – payload `VaultInfo` (unlocked outside the UI).
pub const EVENT_UNLOCKED: &str = "vault://unlocked";
/// `bridge://pairing-request` – payload `{ requestId, clientName, code }`.
#[cfg(desktop)]
pub const EVENT_PAIRING_REQUEST: &str = "bridge://pairing-request";
/// `bridge://pairing-closed` – payload `{ requestId }`: a pairing request
/// ended without the user's decision (cancelled in the browser, replaced by a
/// newer one, timed out); its dialog can be closed.
#[cfg(desktop)]
pub const EVENT_PAIRING_CLOSED: &str = "bridge://pairing-closed";
/// `bridge://unlock-request` – payload `{}`.
#[cfg(desktop)]
pub const EVENT_UNLOCK_REQUEST: &str = "bridge://unlock-request";
/// `app://suspended` – payload `{}`: the phone app left the foreground
/// (Android `onPause`); the UI hides revealed values.
#[cfg(mobile)]
pub const EVENT_SUSPENDED: &str = "app://suspended";

/// Label of the main window.
pub const MAIN_WINDOW: &str = "main";

/// Why the vault was locked (payload of `vault://locked`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LockReason {
    Manual,
    Timeout,
    /// Desktop: the computer was locked or went to sleep.
    #[cfg_attr(mobile, allow(dead_code))]
    System,
    /// Phone: the app stayed in the background for
    /// `lockInBackgroundSeconds` (see `monitor`).
    #[cfg_attr(desktop, allow(dead_code))]
    Background,
    /// Phone: the cloud-folder sync brought a copy of the open vault with a
    /// new master password (changed on the PC); the session's key no longer
    /// opens it (`folder_sync`).
    #[cfg_attr(all(desktop, not(test)), allow(dead_code))]
    #[serde(rename = "keyChanged")]
    KeyChanged,
}

#[derive(Debug, Clone, Serialize)]
struct LockedPayload {
    reason: LockReason,
}

#[derive(Debug, Clone, Serialize)]
struct EmptyPayload {}

#[cfg(desktop)]
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PairingClosedPayload {
    request_id: String,
}

/// Writes a diagnostic line to stderr. Never pass secrets. A missing or
/// broken stderr (Windows GUI subsystem) is ignored.
pub fn log(message: impl std::fmt::Display) {
    use std::io::Write as _;
    let _ = writeln!(std::io::stderr().lock(), "[keystead] {message}");
}

/// Everything guarded by the state mutex.
pub struct AppState {
    pub store: VaultStore,
    pub vault: Option<UnlockedVault>,
    pub settings: Settings,
    /// Last user activity (UI input, user commands, browser actions).
    pub last_activity: Instant,
    /// Wall-clock time of the last activity: unlike `Instant` on Linux it
    /// keeps running while the computer sleeps.
    pub last_activity_wall: SystemTime,
    #[cfg(desktop)]
    pub bridge: Option<ServerHandle>,
    #[cfg(desktop)]
    pub dispatcher: Option<Arc<Dispatcher>>,
}

impl AppState {
    /// Resets the auto-lock timer.
    pub fn touch(&mut self) {
        self.last_activity = Instant::now();
        self.last_activity_wall = SystemTime::now();
    }

    /// Time since the last activity, including time the computer slept.
    pub fn idle_for(&self) -> Duration {
        let monotonic = self.last_activity.elapsed();
        let wall = SystemTime::now()
            .duration_since(self.last_activity_wall)
            .unwrap_or_default();
        monotonic.max(wall)
    }

    pub fn vault(&self) -> AppResult<&UnlockedVault> {
        self.vault.as_ref().ok_or(AppError::Locked)
    }

    // The phone's commands all work on the page's vault (`mutate_for_page`).
    #[cfg_attr(mobile, expect(dead_code))]
    pub fn vault_mut(&mut self) -> AppResult<&mut UnlockedVault> {
        self.vault.as_mut().ok_or(AppError::Locked)
    }

    /// The open vault if it is `page_vault_id`, the vault the UI page works
    /// on (see [`Core::mutate_for_page`]); `locked` otherwise.
    pub fn page_vault(&self, page_vault_id: Option<&str>) -> AppResult<&UnlockedVault> {
        self.vault
            .as_ref()
            .filter(|v| Some(v.id()) == page_vault_id)
            .ok_or(AppError::Locked)
    }

    fn page_vault_mut(&mut self, page_vault_id: Option<&str>) -> AppResult<&mut UnlockedVault> {
        self.vault
            .as_mut()
            .filter(|v| Some(v.id()) == page_vault_id)
            .ok_or(AppError::Locked)
    }

    /// Remembers `vault_id` as the last used vault (persisted).
    fn remember_vault(&mut self, vault_id: &str) {
        if self.settings.last_vault_id.as_deref() == Some(vault_id) {
            return;
        }
        self.settings.last_vault_id = Some(vault_id.to_owned());
        self.save_settings();
    }

    /// Persists `settings` (`<data_dir>/settings.json`), logging failures.
    pub fn save_settings(&self) {
        if let Err(e) = self.write_settings(&self.settings) {
            log(format_args!("could not save the settings: {}", e.code()));
        }
    }

    /// Writes `settings` to `settings.json` (atomically). Unit tests keep it
    /// next to their temporary store, never in the real data directory.
    pub fn write_settings(&self, settings: &Settings) -> keystead_core::Result<()> {
        if cfg!(test) {
            settings.save_to(&self.store.root().join("settings.json"))
        } else {
            settings.save()
        }
    }
}

/// The app's own prompt is open until this is dropped
/// ([`Core::begin_own_prompt`]). Android only: the fingerprint prompt is the
/// only such prompt.
#[cfg(target_os = "android")]
pub struct OwnPrompt<'a> {
    core: &'a Core,
}

#[cfg(target_os = "android")]
impl Drop for OwnPrompt<'_> {
    fn drop(&mut self) {
        lock_mutex(&self.core.own_prompt).closed = Some(Instant::now());
    }
}

/// Where events and window requests go.
enum Frontend {
    /// The app's webview (the only variant outside unit tests).
    App(AppHandle),
    /// Unit tests: no window; emitted events are recorded.
    #[cfg(test)]
    Recorder(Mutex<Vec<(String, serde_json::Value)>>),
}

/// What the update checks found (see `crate::update`).
#[cfg(desktop)]
#[derive(Default)]
struct UpdateMemory {
    /// The newest update found on the current channel (`pending_update`,
    /// e.g. for a page that reloaded after a lock).
    pending: Option<UpdateInfo>,
    /// The version last announced with `update://available` (or shown by a
    /// manual check): announced once per version.
    announced: Option<String>,
}

/// The backend shared by all threads (`Arc<Core>` is managed Tauri state).
pub struct Core {
    frontend: Frontend,
    /// The version shown to the user and the browser (`app_info`, bridge
    /// `status`).
    version: String,
    state: Mutex<AppState>,
    /// Mirror of `settings.minimize_to_tray` for the main thread (window
    /// close handling must not wait for the state lock).
    #[cfg(desktop)]
    minimize_to_tray: AtomicBool,
    /// A tray icon exists (otherwise hiding the window would strand the app).
    #[cfg(desktop)]
    tray_available: AtomicBool,
    /// The app is shutting down.
    exiting: AtomicBool,
    /// The webview (re)loaded: the next `session_state` re-sends pending
    /// pairing requests the fresh page could not have received.
    page_loaded: AtomicBool,
    /// Tray menu entries (labels follow the language setting).
    #[cfg(desktop)]
    tray: Mutex<Option<TrayMenu>>,
    /// Wakes the monitor thread (e.g. the Windows session was locked).
    monitor: Mutex<Option<Sender<MonitorSignal>>>,
    /// Phone: when the app's own fingerprint prompt was opened and closed –
    /// the `onPause` it causes is not the user leaving the app (see
    /// `monitor::prompt_covers_pause`).
    #[cfg(mobile)]
    own_prompt: Mutex<crate::monitor::PromptSpan>,
    /// A secret copied with `clipboardClearSeconds` = 0. The core only
    /// remembers secrets that have a clear timer running, so this one is
    /// cleared here on lock and quit (if the clipboard still holds it).
    untimed_secret: Mutex<Option<Zeroizing<String>>>,
    /// Results of the update checks.
    #[cfg(desktop)]
    updates: Mutex<UpdateMemory>,
    /// `install_update` is running.
    #[cfg(desktop)]
    update_installing: AtomicBool,
    /// The vault was closed for an update installation
    /// (`lock_for_update`): no vault may be opened until the process ends,
    /// or the installation failed (`resume_after_failed_update`). Never set
    /// on the phone (no in-app updates there).
    update_locked: AtomicBool,
    /// Wakes the background update check (settings changed).
    #[cfg(desktop)]
    update_wake: Mutex<Option<Sender<()>>>,
    /// The analysed import waiting for the user's decision (holds the
    /// file's secrets; dropped when its vault closes, see `import_flow`).
    /// Lock order: `state` before `import_slot`.
    #[cfg(desktop)]
    import_slot: Mutex<ImportSlot>,
    /// Website icon fetcher: told when a vault opens, closes or changes
    /// (see `crate::icons`). Never locked together with `state`.
    icons: crate::icons::IconTracker,
    /// The sync server's password (see `crate::credentials`).
    credentials: crate::credentials::Credentials,
    /// "Kopie im Cloud-Ordner aktuell halten": told when a vault opens,
    /// changes or is deleted (see `crate::mirror`); the copies are written
    /// on its own thread.
    #[cfg(desktop)]
    mirror: crate::mirror::MirrorTracker,
    /// Incremented by every lock (any reason – also while no vault is open,
    /// e.g. during an unlock's key derivation), when the portable-mode move
    /// or `delete_vault` closes the vault, and when another vault replaces
    /// the open one. An unlock whose key derivation started before such a
    /// step must not open its vault afterwards ([`Core::install_vault_since`]),
    /// and a secret read before it is not copied afterwards
    /// ([`Core::copy_to_clipboard_since`]). Incremented only under the
    /// `state` lock ([`Core::begin_lock`]).
    lock_epoch: AtomicU64,
}

fn lock_mutex<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // Poisoning only happens after a panic in another thread; the guarded
    // data stays consistent (single assignments), so keep going.
    m.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Core {
    pub fn new(app: AppHandle, store: VaultStore, settings: Settings) -> Arc<Core> {
        let version = crate::update::version_label(&app.package_info().version.to_string());
        Self::with_frontend(Frontend::App(app), version, store, settings)
    }

    fn with_frontend(
        frontend: Frontend,
        version: String,
        store: VaultStore,
        settings: Settings,
    ) -> Arc<Core> {
        #[cfg(desktop)]
        let minimize_to_tray = settings.minimize_to_tray;
        Arc::new(Core {
            frontend,
            version,
            state: Mutex::new(AppState {
                store,
                vault: None,
                settings,
                last_activity: Instant::now(),
                last_activity_wall: SystemTime::now(),
                #[cfg(desktop)]
                bridge: None,
                #[cfg(desktop)]
                dispatcher: None,
            }),
            #[cfg(desktop)]
            minimize_to_tray: AtomicBool::new(minimize_to_tray),
            #[cfg(desktop)]
            tray_available: AtomicBool::new(false),
            exiting: AtomicBool::new(false),
            page_loaded: AtomicBool::new(false),
            #[cfg(desktop)]
            tray: Mutex::new(None),
            monitor: Mutex::new(None),
            #[cfg(mobile)]
            own_prompt: Mutex::new(crate::monitor::PromptSpan::default()),
            untimed_secret: Mutex::new(None),
            #[cfg(desktop)]
            updates: Mutex::new(UpdateMemory::default()),
            #[cfg(desktop)]
            update_installing: AtomicBool::new(false),
            update_locked: AtomicBool::new(false),
            #[cfg(desktop)]
            update_wake: Mutex::new(None),
            #[cfg(desktop)]
            import_slot: Mutex::new(ImportSlot::default()),
            icons: crate::icons::IconTracker::default(),
            credentials: crate::credentials::Credentials::platform(),
            #[cfg(desktop)]
            mirror: crate::mirror::MirrorTracker::default(),
            lock_epoch: AtomicU64::new(0),
        })
    }

    /// The website icon fetcher's session tracker.
    pub fn icons(&self) -> &crate::icons::IconTracker {
        &self.icons
    }

    /// The sync server's stored password (both platforms).
    pub fn credentials(&self) -> &crate::credentials::Credentials {
        &self.credentials
    }

    /// The cloud-folder mirror's queue and status (desktop).
    #[cfg(desktop)]
    pub fn mirror(&self) -> &crate::mirror::MirrorTracker {
        &self.mirror
    }

    /// After a change of vault `vault_id` and on unlock. Desktop: lets the
    /// cloud-folder mirror copy it (see `crate::mirror`; without a mirror
    /// folder the worker does nothing). Phone: the cloud-folder sync pushes
    /// it – or checks its conflict – a few seconds later
    /// (`mobile::sync::push_soon`; without a linked folder it stays
    /// `localOnly`).
    pub fn request_mirror(&self, vault_id: &str) {
        #[cfg(desktop)]
        self.mirror
            .request(crate::mirror::Job::Vault(vault_id.to_owned()));
        #[cfg(mobile)]
        match &self.frontend {
            Frontend::App(app) => crate::mobile::sync::push_soon(app, vault_id),
            #[cfg(test)]
            Frontend::Recorder(_) => {}
        }
    }

    /// The app version shown to the user and to the browser extension.
    pub fn app_version(&self) -> &str {
        &self.version
    }

    /// Locks the shared state. See the module docs for the locking rule.
    pub fn state(&self) -> MutexGuard<'_, AppState> {
        lock_mutex(&self.state)
    }

    /// The waiting import plan (`import_flow`). May be locked while the
    /// state is held, never the other way round.
    #[cfg(desktop)]
    pub fn import_slot(&self) -> MutexGuard<'_, ImportSlot> {
        lock_mutex(&self.import_slot)
    }

    // -----------------------------------------------------------------
    // Flags
    // -----------------------------------------------------------------

    #[cfg(desktop)]
    pub fn minimize_to_tray(&self) -> bool {
        self.minimize_to_tray.load(Ordering::SeqCst)
    }

    #[cfg(desktop)]
    pub fn set_minimize_to_tray(&self, value: bool) {
        self.minimize_to_tray.store(value, Ordering::SeqCst);
    }

    #[cfg(desktop)]
    pub fn tray_available(&self) -> bool {
        self.tray_available.load(Ordering::SeqCst)
    }

    #[cfg(desktop)]
    pub fn set_tray(&self, menu: Option<TrayMenu>) {
        self.tray_available.store(menu.is_some(), Ordering::SeqCst);
        *lock_mutex(&self.tray) = menu;
    }

    /// Runs `f` with the tray menu (if any). Do not hold the state lock.
    #[cfg(desktop)]
    pub fn with_tray(&self, f: impl FnOnce(&TrayMenu)) {
        let tray = lock_mutex(&self.tray);
        if let Some(menu) = tray.as_ref() {
            f(menu);
        }
    }

    pub fn is_exiting(&self) -> bool {
        self.exiting.load(Ordering::SeqCst)
    }

    pub fn mark_page_loaded(&self) {
        self.page_loaded.store(true, Ordering::SeqCst);
    }

    /// True once after each page load.
    pub fn take_page_loaded(&self) -> bool {
        self.page_loaded.swap(false, Ordering::SeqCst)
    }

    pub fn set_monitor(&self, sender: Sender<MonitorSignal>) {
        *lock_mutex(&self.monitor) = Some(sender);
    }

    /// Sends a signal to the monitor thread (ignored if it is gone).
    /// Senders: the Windows session watcher and the phone's lifecycle hook.
    #[cfg_attr(not(any(windows, mobile)), allow(dead_code))]
    pub fn signal_monitor(&self, signal: MonitorSignal) {
        if let Some(tx) = lock_mutex(&self.monitor).as_ref() {
            let _ = tx.send(signal);
        }
    }

    /// Android: the app's own system prompt (the fingerprint's activity)
    /// opens now; it counts as closed when the guard is dropped. The monitor
    /// does not take the `onPause` it causes for the user leaving the app.
    #[cfg(target_os = "android")]
    pub fn begin_own_prompt(&self) -> OwnPrompt<'_> {
        *lock_mutex(&self.own_prompt) = crate::monitor::PromptSpan {
            opened: Some(Instant::now()),
            closed: None,
        };
        OwnPrompt { core: self }
    }

    /// Phone: whether an `onPause` now belongs to the app's own prompt.
    #[cfg(mobile)]
    pub fn own_prompt_covers_pause(&self) -> bool {
        crate::monitor::prompt_covers_pause(*lock_mutex(&self.own_prompt), Instant::now())
    }

    // -----------------------------------------------------------------
    // Events & window
    // -----------------------------------------------------------------

    pub(crate) fn emit<S: Serialize + Clone>(&self, event: &str, payload: S) {
        match &self.frontend {
            Frontend::App(app) => {
                if let Err(e) = app.emit(event, payload) {
                    log(format_args!("could not emit {event}: {e}"));
                }
            }
            #[cfg(test)]
            Frontend::Recorder(events) => {
                let payload = serde_json::to_value(payload).unwrap_or_default();
                lock_mutex(events).push((event.to_owned(), payload));
            }
        }
    }

    pub fn emit_locked(&self, reason: LockReason) {
        self.emit(EVENT_LOCKED, LockedPayload { reason });
    }

    pub fn emit_changed(&self) {
        self.emit(EVENT_CHANGED, EmptyPayload {});
    }

    /// Phone: the app left the foreground. The UI drops revealed values on
    /// it, as it does on `blur`/`visibilitychange` (a second net in case
    /// the webview is paused before its own events run).
    #[cfg(mobile)]
    pub fn emit_suspended(&self) {
        self.emit(EVENT_SUSPENDED, EmptyPayload {});
    }

    pub fn emit_unlocked(&self, info: &VaultInfo) {
        self.emit(EVENT_UNLOCKED, info.clone());
    }

    #[cfg(desktop)]
    pub fn emit_unlock_request(&self) {
        self.emit(EVENT_UNLOCK_REQUEST, EmptyPayload {});
    }

    #[cfg(desktop)]
    pub fn emit_pairing_request<S: Serialize + Clone>(&self, request: S) {
        self.emit(EVENT_PAIRING_REQUEST, request);
    }

    #[cfg(desktop)]
    pub fn emit_pairing_closed(&self, request_id: &str) {
        self.emit(
            EVENT_PAIRING_CLOSED,
            PairingClosedPayload {
                request_id: request_id.to_owned(),
            },
        );
    }

    /// Shows, restores and focuses the main window.
    #[cfg(desktop)]
    pub fn show_main_window(&self) {
        match &self.frontend {
            Frontend::App(app) => show_main_window(app),
            #[cfg(test)]
            Frontend::Recorder(_) => {}
        }
    }

    // -----------------------------------------------------------------
    // Activity, lock & unlock
    // -----------------------------------------------------------------

    /// Resets the auto-lock timer.
    pub fn touch_activity(&self) {
        self.state().touch();
    }

    /// The current lock epoch (see the field). Read it together with what
    /// it protects – under the state lock, before a slow unlock or with a
    /// secret that is about to be copied.
    pub fn lock_epoch(&self) -> u64 {
        self.lock_epoch.load(Ordering::SeqCst)
    }

    /// Starts a new lock epoch: unlocks in flight will not open their vault,
    /// secrets read before are not copied. Call it while holding the state
    /// lock, in the same critical section that takes the vault: then an
    /// epoch read under that lock together with a secret is always older
    /// than the epoch of the lock that closes the secret's vault. (Started
    /// before waiting for the state lock, a copy holding it could read the
    /// new epoch with the old vault's secret, pass
    /// [`Core::copy_to_clipboard_since`] after the lock's clipboard clear
    /// and leave the secret on the clipboard.)
    pub fn begin_lock(&self) {
        self.lock_epoch.fetch_add(1, Ordering::SeqCst);
    }

    /// Locks the vault (drops – and thereby wipes – the decrypted data) and
    /// clears a secret still pending in the clipboard. Emits
    /// `vault://locked` with `reason` if given and a vault was open.
    /// Returns whether a vault was open. Starts a new lock epoch even when
    /// no vault is open, so an unlock whose key derivation is running right
    /// now does not open its vault afterwards.
    pub fn lock(&self, reason: Option<LockReason>) -> bool {
        let vault = {
            let mut st = self.state();
            // Under the state lock, see `begin_lock`.
            self.begin_lock();
            st.vault.take()
        };
        self.finish_lock(vault, reason)
    }

    /// Completes locking for a vault already taken out of the state (call
    /// it without holding the state lock): wipes it, clears a copied secret
    /// still in the clipboard and emits `vault://locked` with `reason` if
    /// given. No-op for `None`. Returns whether a vault was closed.
    pub fn finish_lock(&self, vault: Option<UnlockedVault>, reason: Option<LockReason>) -> bool {
        let was_open = vault.is_some();
        #[cfg(desktop)]
        if let Some(closed) = &vault {
            // An import analysed for this vault must not outlive it.
            self.import_slot().drop_for_vault(closed.id());
        }
        drop(vault);
        if was_open {
            // A running icon fetch stops and writes nothing.
            self.icons.vault_closed();
            self.clear_copied_secret();
            if let Some(reason) = reason {
                self.emit_locked(reason);
            }
        }
        was_open
    }

    /// Copies `text` to the clipboard. A `sensitive` text is kept out of
    /// clipboard history, cleared after `clipboardClearSeconds` (if the
    /// clipboard still holds it) and in any case on lock and quit.
    pub fn copy_to_clipboard(&self, text: &str, sensitive: bool) -> AppResult<()> {
        self.copy_to_clipboard_since(text, sensitive, None)
    }

    /// [`Core::copy_to_clipboard`] for a secret read from the vault at lock
    /// epoch `epoch`: if a lock or vault switch happened since, nothing is
    /// copied (`locked`) – its clipboard clear may already have run, and the
    /// closed vault's secret would stay on the clipboard. Checked while
    /// holding the clipboard-secret lock, which the lock's clear also takes:
    /// a copy is either refused here or cleared there.
    pub fn copy_to_clipboard_since(
        &self,
        text: &str,
        sensitive: bool,
        epoch: Option<u64>,
    ) -> AppResult<()> {
        let seconds = self.state().settings.clipboard_clear_seconds;
        // Held across the copy so concurrent copies cannot interleave.
        let mut untimed = lock_mutex(&self.untimed_secret);
        if epoch.is_some_and(|e| e != self.lock_epoch()) {
            return Err(AppError::Locked);
        }
        if sensitive {
            let clear_after = (seconds > 0).then(|| Duration::from_secs(u64::from(seconds)));
            clipboard::copy_secret(text, clear_after)?;
            *untimed = clear_after
                .is_none()
                .then(|| Zeroizing::new(text.to_owned()));
        } else {
            clipboard::copy_text(text)?;
            *untimed = None;
        }
        Ok(())
    }

    /// Clears a secret copied through the app if the clipboard still holds
    /// it: the one with a pending clear timer (core) and the one copied
    /// without a timer (`clipboardClearSeconds` = 0).
    fn clear_copied_secret(&self) {
        // Held across both clears: a copy in flight (`copy_to_clipboard_since`
        // holds it) has either finished – and is cleared here – or sees the
        // new lock epoch afterwards and copies nothing.
        let mut untimed = lock_mutex(&self.untimed_secret);
        if let Err(e) = clipboard::clear_pending_secret() {
            log(format_args!("could not clear the clipboard: {}", e.code()));
        }
        if let Some(secret) = untimed.take() {
            if let Err(e) = clipboard::clear_if_equals(&secret) {
                log(format_args!("could not clear the clipboard: {}", e.code()));
            }
        }
    }

    /// Makes `vault` the open vault, resets the auto-lock timer and
    /// remembers it as the last used vault. A vault that was open before
    /// (the browser extension switched vaults) is closed like on lock – its
    /// data wiped, a secret it copied cleared from the clipboard – without a
    /// `vault://locked` event (the caller announces the new vault).
    ///
    /// Every unlock (UI, browser extension, recovery key, new vault) ends
    /// here, with the lock epoch read before its key derivation
    /// ([`Core::unlock_ticket`]). Refused, `vault` wiped:
    /// * `invalid_input:update_in_progress` once [`Core::lock_for_update`]
    ///   closed the vault for an update;
    /// * `locked` if anything locked since `epoch` – a system lock or
    ///   suspend, the auto-lock, the tray, the extension, the portable-mode
    ///   move, an update – so such a lock is never undone.
    pub fn install_vault_since(&self, vault: UnlockedVault, epoch: u64) -> AppResult<VaultInfo> {
        match self.install_vault_checked(vault, epoch, |_| true)? {
            Ok(info) => Ok(info),
            // `still_current` always agrees.
            Err(_) => Err(AppError::Locked),
        }
    }

    /// [`Core::install_vault_since`] that first asks `still_current` –
    /// under the state lock, after the update and epoch checks – whether
    /// `vault` is still what should be installed (the unlock of a copy on
    /// trial checks that the file on disk is still the write it opened,
    /// `sync_trial::unlock_copy`). If not, nothing is installed and the
    /// vault comes back as `Ok(Err(vault))`.
    pub fn install_vault_checked(
        &self,
        vault: UnlockedVault,
        epoch: u64,
        still_current: impl FnOnce(&UnlockedVault) -> bool,
    ) -> AppResult<Result<VaultInfo, UnlockedVault>> {
        let info = vault.info();
        let previous = {
            let mut st = self.state();
            // Read under the state lock: `lock_for_update` sets the flag
            // before it takes the vault under this lock, so a vault opened
            // concurrently is either refused here or closed there.
            if self.update_locked.load(Ordering::SeqCst) {
                drop(st);
                drop(vault);
                return Err(AppError::invalid("update_in_progress"));
            }
            // Same for the lock epoch: every lock starts a new one before it
            // takes the vault under this lock.
            if epoch != self.lock_epoch() {
                drop(st);
                drop(vault);
                return Err(AppError::Locked);
            }
            if !still_current(&vault) {
                return Ok(Err(vault));
            }
            let previous = st.vault.replace(vault);
            if previous.is_some() {
                // A switch: secrets read from the old vault are not copied
                // any more, other unlocks in flight do not replace this one.
                self.begin_lock();
            }
            st.touch();
            st.remember_vault(&info.id);
            previous
        };
        self.finish_lock(previous, None);
        self.icons.vault_opened();
        // Once per opening: the copy in the cloud folder catches up with
        // changes made while the app was closed or by another process.
        self.request_mirror(&info.id);
        // Desktop: and the folder is looked through (the phone's edits of
        // other vaults, vaults made on the phone).
        #[cfg(desktop)]
        self.mirror.request(crate::mirror::Job::Scan);
        Ok(Ok(info))
    }

    /// The lock epoch and a clone of the store, read together before a slow
    /// unlock or vault creation (key derivation without the state lock);
    /// pass the epoch to [`Core::install_vault_since`].
    pub fn unlock_ticket(&self) -> (u64, VaultStore) {
        let st = self.state();
        (self.lock_epoch(), st.store.clone())
    }

    /// Unlocks `vault_id` with its master password. The key derivation runs
    /// without holding the state lock; a lock meanwhile wins (`locked`, see
    /// [`Core::install_vault_since`]).
    pub fn unlock(&self, vault_id: &str, master_password: &str) -> AppResult<VaultInfo> {
        // A copy the cloud-folder sync stored is on trial until it opens
        // (`sync_trial::unlock_copy`); any other vault opens as it is.
        crate::sync_trial::unlock_copy(self, vault_id, |store| {
            store.unlock(vault_id, master_password)
        })
    }

    /// Clone of the store (for slow operations outside the state lock).
    pub fn store(&self) -> VaultStore {
        self.state().store.clone()
    }

    /// The data directory of the store.
    pub fn data_dir(&self) -> PathBuf {
        self.state().store.root().to_path_buf()
    }

    /// Runs `f` on the unlocked vault (`locked` if none).
    pub fn read<T>(&self, f: impl FnOnce(&UnlockedVault) -> T) -> AppResult<T> {
        let st = self.state();
        Ok(f(st.vault()?))
    }

    /// Runs a mutating operation on the unlocked vault. On
    /// `Error::Conflict` (another process saved the file) the vault is
    /// reloaded and `f` retried once; the UI then gets `vault://changed`.
    #[cfg_attr(mobile, expect(dead_code))]
    pub fn mutate<T>(
        &self,
        f: impl FnMut(&mut UnlockedVault) -> keystead_core::Result<T>,
    ) -> AppResult<T> {
        self.mutate_with(AppState::vault_mut, f)
    }

    /// [`Core::mutate`] for a command of the UI page that works on
    /// `page_vault_id`. Any other open vault is `locked` for it: the browser
    /// extension may have replaced the page's vault with another one
    /// (`install_vault_since`) a moment before the page learns of it and reloads,
    /// and an edit meant for the old vault (an item saved under an id the
    /// new vault does not know becomes a new item) must not land in the new
    /// one. Checked under the same state lock as the operation itself.
    pub fn mutate_for_page<T>(
        &self,
        page_vault_id: Option<&str>,
        f: impl FnMut(&mut UnlockedVault) -> keystead_core::Result<T>,
    ) -> AppResult<T> {
        self.mutate_with(|st| st.page_vault_mut(page_vault_id), f)
    }

    fn mutate_with<T>(
        &self,
        select: impl FnOnce(&mut AppState) -> AppResult<&mut UnlockedVault>,
        mut f: impl FnMut(&mut UnlockedVault) -> keystead_core::Result<T>,
    ) -> AppResult<T> {
        let (result, reloaded, vault_id) = {
            let mut st = self.state();
            let data_dir = st.store.root().to_path_buf();
            let vault = select(&mut st)?;
            let vault_id = vault.id().to_owned();
            let revision = vault.revision();
            let (result, reloaded) = match f(vault) {
                Err(CoreError::Conflict) => {
                    let reloaded = vault.reload_if_changed()?;
                    (f(vault), reloaded)
                }
                other => (other, false),
            };
            if result.is_ok() && vault.revision() != revision {
                // A write of the open vault's own: a copy the sync left on
                // trial is no longer what the file holds.
                crate::sync_trial::after_save(&data_dir, vault);
            }
            (result, reloaded, vault_id)
        };
        if reloaded {
            self.emit_changed();
        }
        if result.is_ok() {
            // Maybe a login with a website that has no icon yet.
            self.icons.vault_changed();
        }
        if result.is_ok() || reloaded {
            // A new revision (ours, or another process's we reloaded); an
            // operation that changed nothing costs the mirror one header
            // read.
            self.request_mirror(&vault_id);
        }
        #[cfg(desktop)]
        if result.is_ok() || reloaded {
            // The Discord bot's file, if the revision changed.
            crate::discord_bot::refresh(self);
        }
        Ok(result?)
    }

    /// Before an update is installed – on Windows the process then ends with
    /// `exit(0)`, without `RunEvent::Exit` and [`Core::shutdown`]: from now on
    /// no vault can be opened ([`Core::install_vault_since`]), the browser bridge
    /// stops (no extension request during the install; waiting pairings are
    /// denied), the vault is closed (no event: the UI shows the update
    /// progress) and a copied secret still in the clipboard is cleared.
    /// Idempotent (it runs again right before the setup starts). Returns
    /// whether a vault was open.
    #[cfg(desktop)]
    pub fn lock_for_update(&self) -> bool {
        self.update_locked.store(true, Ordering::SeqCst);
        crate::bridge::stop(self);
        let was_open = self.lock(None);
        if !was_open {
            self.clear_copied_secret();
        }
        was_open
    }

    /// The installation failed after [`Core::lock_for_update`]: vaults can
    /// be opened again, and the bridge runs again if browser integration is
    /// on.
    #[cfg(desktop)]
    pub fn resume_after_failed_update(self: &Arc<Self>) {
        self.update_locked.store(false, Ordering::SeqCst);
        if !self.is_exiting() {
            crate::bridge::start_if_enabled(self);
        }
    }

    // -----------------------------------------------------------------
    // Updates
    // -----------------------------------------------------------------

    /// Records the result of an update check. Returns true if it found a
    /// version not announced before (→ `update://available`).
    #[cfg(desktop)]
    pub fn remember_update(&self, info: &UpdateInfo) -> bool {
        let mut memory = lock_mutex(&self.updates);
        if !info.available {
            memory.pending = None;
            return false;
        }
        memory.pending = Some(info.clone());
        let new = memory.announced.as_deref() != info.version.as_deref();
        memory.announced = info.version.clone();
        new
    }

    /// The update the last check found, if any.
    #[cfg(desktop)]
    pub fn pending_update(&self) -> Option<UpdateInfo> {
        lock_mutex(&self.updates).pending.clone()
    }

    #[cfg(desktop)]
    pub fn set_update_wake(&self, sender: Sender<()>) {
        *lock_mutex(&self.update_wake) = Some(sender);
    }

    /// Lets the background update check run now (setting turned on,
    /// channel changed). The result of the old channel is dropped, and what
    /// it finds is announced again (the UI forgot it with the old channel).
    #[cfg(desktop)]
    pub fn wake_update_checker(&self) {
        {
            let mut memory = lock_mutex(&self.updates);
            memory.pending = None;
            memory.announced = None;
        }
        if let Some(tx) = lock_mutex(&self.update_wake).as_ref() {
            let _ = tx.send(());
        }
    }

    /// Marks an update installation as started; false if one is running.
    #[cfg(desktop)]
    pub fn begin_update_install(&self) -> bool {
        !self.update_installing.swap(true, Ordering::SeqCst)
    }

    #[cfg(desktop)]
    pub fn end_update_install(&self) {
        self.update_installing.store(false, Ordering::SeqCst);
    }

    #[cfg(desktop)]
    pub fn update_installing(&self) -> bool {
        self.update_installing.load(Ordering::SeqCst)
    }

    /// Marks the app as shutting down: stops the bridge, locks the vault and
    /// clears a pending clipboard secret (on Windows the clipboard outlives
    /// the process).
    pub fn shutdown(&self) {
        if self.exiting.swap(true, Ordering::SeqCst) {
            return;
        }
        #[cfg(desktop)]
        crate::bridge::stop(self);
        if !self.lock(None) {
            // Copied while no vault was open (or the vault was locked
            // before): still clear it.
            self.clear_copied_secret();
        }
        *lock_mutex(&self.monitor) = None;
        #[cfg(desktop)]
        {
            *lock_mutex(&self.update_wake) = None;
            // The copies of the last changes (bounded wait).
            self.mirror.shutdown();
        }
        self.icons.stop();
    }
}

/// Shows, restores and focuses the main window.
#[cfg(desktop)]
pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[cfg(test)]
impl Core {
    /// [`Core::install_vault_since`] at the current epoch (tests that open
    /// a vault directly).
    pub fn install_vault(&self, vault: UnlockedVault) -> AppResult<VaultInfo> {
        self.install_vault_since(vault, self.lock_epoch())
    }

    /// A core without a window, for unit tests; emitted events are recorded.
    pub fn for_tests(store: VaultStore, settings: Settings) -> Arc<Core> {
        Self::with_frontend(
            Frontend::Recorder(Mutex::new(Vec::new())),
            "2.0.0-test".to_owned(),
            store,
            settings,
        )
    }

    /// The events emitted so far (name, payload).
    pub fn emitted(&self) -> Vec<(String, serde_json::Value)> {
        match &self.frontend {
            Frontend::Recorder(events) => lock_mutex(events).clone(),
            Frontend::App(_) => Vec::new(),
        }
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::path::Path;
    use std::sync::Arc;

    use keystead_core::settings::Settings;
    use keystead_core::{KdfParams, VaultStore};

    use super::Core;

    /// A test core (no bridge, no window) whose store lives in `dir`, with
    /// a freshly created vault open. Never touches the real data directory.
    pub fn core_with_open_vault(dir: &Path, settings: Settings) -> Arc<Core> {
        let store = VaultStore::new(dir.join("data"));
        let vault = store
            .create_vault_with_params("Test", "master", KdfParams::insecure_for_tests())
            .unwrap();
        let settings = Settings {
            browser_integration: false,
            ..settings
        };
        let core = Core::for_tests(store, settings);
        core.state().vault = Some(vault);
        core
    }
}

#[cfg(test)]
mod tests {
    use keystead_core::settings::Settings;
    use keystead_core::KdfParams;

    use super::test_support::core_with_open_vault;
    use super::*;

    #[test]
    fn lock_emits_the_reason_only_when_a_vault_was_open() {
        let dir = tempfile::tempdir().unwrap();
        let core = core_with_open_vault(dir.path(), Settings::default());
        assert!(core.lock(Some(LockReason::Timeout)));
        assert!(core.state().vault.is_none());
        assert!(!core.lock(Some(LockReason::Manual)));
        let events = core.emitted();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].0, EVENT_LOCKED);
        assert_eq!(events[0].1, serde_json::json!({ "reason": "timeout" }));
    }

    #[test]
    fn lock_reasons_are_the_documented_lowercase_names() {
        // The payload of `vault://locked`, see "Events" in docs/ARCHITECTURE.md.
        for (reason, name) in [
            (LockReason::Manual, "manual"),
            (LockReason::Timeout, "timeout"),
            (LockReason::System, "system"),
            (LockReason::Background, "background"),
            (LockReason::KeyChanged, "keyChanged"),
        ] {
            assert_eq!(serde_json::to_value(reason).unwrap(), name);
        }
        let dir = tempfile::tempdir().unwrap();
        let core = core_with_open_vault(dir.path(), Settings::default());
        assert!(core.lock(Some(LockReason::Background)));
        let events = core.emitted();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].1, serde_json::json!({ "reason": "background" }));
    }

    fn update(version: &str, available: bool) -> UpdateInfo {
        UpdateInfo {
            available,
            current_version: "2.0.0-beta.1".into(),
            version: Some(version.into()),
            notes: None,
            date: None,
            can_install: available,
            release_url: crate::update::release_url(Some(version)),
        }
    }

    #[test]
    fn each_update_version_is_announced_once() {
        let dir = tempfile::tempdir().unwrap();
        let core = core_with_open_vault(dir.path(), Settings::default());
        assert_eq!(core.pending_update(), None);
        assert!(core.remember_update(&update("2.0.0-beta.2", true)));
        assert!(!core.remember_update(&update("2.0.0-beta.2", true)));
        assert_eq!(core.pending_update(), Some(update("2.0.0-beta.2", true)));
        assert!(core.remember_update(&update("2.0.0-beta.3", true)));
        // Nothing newer (e.g. other channel): no pending update, no event.
        assert!(!core.remember_update(&update("2.0.0-beta.1", false)));
        assert_eq!(core.pending_update(), None);
        // Settings changed: the old channel's result is dropped and the next
        // find is announced again.
        core.remember_update(&update("2.0.0-beta.4", true));
        core.wake_update_checker();
        assert_eq!(core.pending_update(), None);
        assert!(core.remember_update(&update("2.0.0-beta.4", true)));
    }

    #[test]
    fn only_one_update_installs_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let core = core_with_open_vault(dir.path(), Settings::default());
        assert!(core.begin_update_install());
        assert!(core.update_installing());
        assert!(!core.begin_update_install());
        core.end_update_install();
        assert!(core.begin_update_install());
    }

    #[test]
    fn installing_an_update_closes_the_vault_without_an_event() {
        let dir = tempfile::tempdir().unwrap();
        let core = core_with_open_vault(dir.path(), Settings::default());
        assert!(core.lock_for_update());
        assert!(core.state().vault.is_none());
        assert!(!core.lock_for_update());
        assert!(
            core.emitted().is_empty(),
            "the UI shows the update progress"
        );
        assert_eq!(core.app_version(), "2.0.0-test");
    }

    #[test]
    fn no_vault_opens_while_an_update_installs() {
        let dir = tempfile::tempdir().unwrap();
        let core = core_with_open_vault(dir.path(), Settings::default());
        let id = core.state().vault.as_ref().unwrap().id().to_owned();
        assert!(core.lock_for_update());

        // UI, browser extension (both via `unlock`) and a new vault
        // (`install_vault`) are refused; the vault stays closed.
        let refused = core.unlock(&id, "master").unwrap_err();
        assert_eq!(refused.code(), "invalid_input:update_in_progress");
        let other = core
            .store()
            .create_vault_with_params("Other", "pw", KdfParams::insecure_for_tests())
            .unwrap();
        assert_eq!(
            core.install_vault(other).unwrap_err().code(),
            "invalid_input:update_in_progress"
        );
        assert!(core.state().vault.is_none());
        // Runs again right before the setup starts: still closed, no event.
        assert!(!core.lock_for_update());
        assert!(core.emitted().is_empty());

        // The installation failed: unlocking works again.
        core.resume_after_failed_update();
        assert_eq!(core.unlock(&id, "master").unwrap().id, id);
        assert!(core.state().vault.is_some());
    }

    #[test]
    fn an_unlock_racing_the_update_lock_never_leaves_the_vault_open() {
        use std::sync::atomic::AtomicUsize;

        let dir = tempfile::tempdir().unwrap();
        let core = core_with_open_vault(dir.path(), Settings::default());
        let id = core.state().vault.as_ref().unwrap().id().to_owned();
        let stop = Arc::new(AtomicBool::new(false));
        let refused = Arc::new(AtomicUsize::new(0));
        let unlocker = {
            let (core, stop, refused, id) = (
                Arc::clone(&core),
                Arc::clone(&stop),
                Arc::clone(&refused),
                id.clone(),
            );
            std::thread::spawn(move || {
                while !stop.load(Ordering::SeqCst) {
                    if core.unlock(&id, "master").is_err() {
                        refused.fetch_add(1, Ordering::SeqCst);
                    }
                }
            })
        };
        std::thread::sleep(Duration::from_millis(30));
        core.lock_for_update();
        // Keep unlocking well after the lock (bounded: without the guard
        // nothing is ever refused).
        let deadline = Instant::now() + Duration::from_secs(3);
        while refused.load(Ordering::SeqCst) < 5 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        stop.store(true, Ordering::SeqCst);
        unlocker.join().unwrap();
        assert!(
            core.state().vault.is_none(),
            "an unlock finished after lock_for_update"
        );
        assert!(refused.load(Ordering::SeqCst) >= 5);
    }

    #[test]
    fn a_lock_during_the_key_derivation_wins() {
        let dir = tempfile::tempdir().unwrap();
        let core = core_with_open_vault(dir.path(), Settings::default());
        let id = core.state().vault.as_ref().unwrap().id().to_owned();
        assert!(core.lock(None));

        // `Core::unlock` derives the key without the state lock; a system
        // lock (Win+L, suspend) lands right in it – no vault is open, so it
        // only starts a new lock epoch.
        let (epoch, store) = core.unlock_ticket();
        let vault = store.unlock(&id, "master").unwrap();
        assert!(!core.lock(Some(LockReason::System)));
        assert_eq!(
            core.install_vault_since(vault, epoch).unwrap_err().code(),
            "locked"
        );
        assert!(core.state().vault.is_none(), "the lock was undone");
        assert!(core.emitted().iter().all(|(e, _)| e != EVENT_UNLOCKED));

        // The same for the other lock sources that close no vault: the
        // portable-mode move and delete_vault call begin_lock themselves.
        let (epoch, store) = core.unlock_ticket();
        let vault = store.unlock(&id, "master").unwrap();
        core.begin_lock();
        assert!(core.install_vault_since(vault, epoch).is_err());
        assert!(core.state().vault.is_none());

        // Nothing in between: it opens.
        core.unlock(&id, "master").unwrap();
        assert!(core.state().vault.is_some());

        // A secret read before a lock or a vault switch is not copied
        // afterwards (refused before the clipboard is touched).
        let epoch = core.lock_epoch();
        let other = core
            .store()
            .create_vault_with_params("Other", "pw2", KdfParams::insecure_for_tests())
            .unwrap();
        core.install_vault(other).unwrap();
        assert_eq!(
            core.copy_to_clipboard_since("old-vault-secret", true, Some(epoch))
                .unwrap_err()
                .code(),
            "locked"
        );
        let epoch = core.lock_epoch();
        assert!(core.lock(Some(LockReason::Manual)));
        assert_eq!(
            core.copy_to_clipboard_since("old-vault-secret", true, Some(epoch))
                .unwrap_err()
                .code(),
            "locked"
        );
    }

    #[test]
    fn concurrent_unlocks_and_locks_never_leave_a_vault_open() {
        use std::sync::atomic::AtomicUsize;

        let dir = tempfile::tempdir().unwrap();
        let core = core_with_open_vault(dir.path(), Settings::default());
        let id = core.state().vault.as_ref().unwrap().id().to_owned();
        let stop = Arc::new(AtomicBool::new(false));
        let refused = Arc::new(AtomicUsize::new(0));
        let unlocker = {
            let (core, stop, refused, id) = (
                Arc::clone(&core),
                Arc::clone(&stop),
                Arc::clone(&refused),
                id.clone(),
            );
            std::thread::spawn(move || {
                while !stop.load(Ordering::SeqCst) {
                    if core.unlock(&id, "master").is_err() {
                        refused.fetch_add(1, Ordering::SeqCst);
                    }
                }
            })
        };
        // Lock again and again while the other thread keeps unlocking: some
        // unlocks lose against a lock (refused), and after the last lock –
        // once the unlock running at that moment has finished – no vault is
        // open.
        let deadline = Instant::now() + Duration::from_secs(3);
        while refused.load(Ordering::SeqCst) < 3 && Instant::now() < deadline {
            core.lock(Some(LockReason::System));
            std::thread::sleep(Duration::from_millis(1));
        }
        stop.store(true, Ordering::SeqCst);
        unlocker.join().unwrap();
        assert!(refused.load(Ordering::SeqCst) >= 3);
        // The final lock after the unlocker stopped: nothing re-opens.
        core.lock(Some(LockReason::System));
        assert!(core.state().vault.is_none());
    }

    /// `xvfb-run cargo test -p keystead-desktop -- --ignored clipboard`
    #[test]
    #[ignore = "needs a clipboard (X11 display or Windows desktop)"]
    fn clipboard_secret_without_timer_is_cleared_on_lock_and_quit() {
        let dir = tempfile::tempdir().unwrap();
        let settings = Settings {
            clipboard_clear_seconds: 0,
            ..Settings::default()
        };
        let core = core_with_open_vault(dir.path(), settings.clone());

        core.copy_to_clipboard("lock-zero", true).unwrap();
        assert_eq!(
            clipboard::read_text().unwrap().as_deref(),
            Some("lock-zero")
        );
        assert!(core.lock(None));
        assert_ne!(
            clipboard::read_text().unwrap().as_deref(),
            Some("lock-zero")
        );

        // Something copied afterwards is not the secret: left alone.
        let core = core_with_open_vault(dir.path(), settings.clone());
        core.copy_to_clipboard("secret-a", true).unwrap();
        core.copy_to_clipboard("plain-b", false).unwrap();
        assert!(core.lock(None));
        assert_eq!(clipboard::read_text().unwrap().as_deref(), Some("plain-b"));

        // Quitting clears it even when no vault is open any more.
        let core = core_with_open_vault(dir.path(), settings);
        assert!(core.lock(None));
        core.copy_to_clipboard("quit-zero", true).unwrap();
        core.shutdown();
        assert_ne!(
            clipboard::read_text().unwrap().as_deref(),
            Some("quit-zero")
        );
    }
}
