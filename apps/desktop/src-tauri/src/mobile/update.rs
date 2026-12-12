//! The phone's in-app update: the Kotlin plugin `KeysteadUpdatePlugin`
//! (gen/android) names the folder the APK is downloaded into
//! (`<cache>/updates/`, emptied first and at every start) and hands the
//! downloaded APK to Android's package installer – only if it is this app,
//! newer and signed with the installed app's certificates. The download is
//! `crate::update::phone_install_update`'s (Rust, GitHub only).
//!
//! Called from Rust only: no capability grants `keystead-update:*` to the
//! webview (a unit test in `gui.rs` checks the capability files), so the
//! page can neither name a file nor start an installation.

use std::path::Path;

use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Wry};

use crate::error::{AppError, AppResult};

/// The plugin's name (`plugin:keystead-update|…` – never granted to the
/// webview).
pub const PLUGIN_NAME: &str = "keystead-update";

/// The Tauri plugin that loads the Kotlin side (Android).
pub fn plugin() -> TauriPlugin<Wry> {
    tauri::plugin::Builder::new(PLUGIN_NAME)
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            {
                use tauri::Manager as _;
                app.manage(android::UpdatePlugin(api.register_android_plugin(
                    "io.github.cedrickgd.keystead",
                    "KeysteadUpdatePlugin",
                )?));
            }
            // iOS: no in-app update (the App Store would do it).
            #[cfg(not(target_os = "android"))]
            let _ = (app, api);
            Ok(())
        })
        .build()
}

/// The folder to download the APK into (made and emptied by the plugin).
pub fn update_dir(app: &AppHandle) -> AppResult<String> {
    #[cfg(target_os = "android")]
    {
        android::update_dir(app)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err(AppError::unsupported("platform"))
    }
}

/// Hands the APK at `path` (inside [`update_dir`]) to the package installer.
pub fn install(app: &AppHandle, path: &Path) -> AppResult<()> {
    #[cfg(target_os = "android")]
    {
        android::install(app, path)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, path);
        Err(AppError::unsupported("platform"))
    }
}

/// The plugin's rejection codes as the app's error codes.
#[cfg(target_os = "android")]
fn error_for(code: Option<&str>) -> AppError {
    match code {
        Some("not_this_app") => AppError::unsupported("update_not_this_app"),
        Some("not_newer") => AppError::unsupported("update_not_newer"),
        Some("signature") => AppError::unsupported("update_signature"),
        Some("no_installer") => AppError::unsupported("update_no_installer"),
        _ => AppError::unsupported("update_download"),
    }
}

#[cfg(target_os = "android")]
mod android {
    use std::path::Path;

    use serde::{Deserialize, Serialize};
    use tauri::plugin::mobile::PluginInvokeError;
    use tauri::plugin::PluginHandle;
    use tauri::{AppHandle, Manager as _, Wry};

    use crate::error::{AppError, AppResult};

    /// `KeysteadUpdatePlugin` (gen/android/app/src/main/java/…), registered
    /// by [`super::plugin`].
    pub struct UpdatePlugin(pub PluginHandle<Wry>);

    #[derive(Deserialize)]
    struct Dir {
        path: String,
    }

    #[derive(Serialize)]
    struct InstallArgs<'a> {
        path: &'a str,
    }

    fn plugin_error(e: PluginInvokeError) -> AppError {
        match e {
            PluginInvokeError::InvokeRejected(r) => super::error_for(r.code.as_deref()),
            _ => AppError::unsupported("update_download"),
        }
    }

    fn handle(app: &AppHandle) -> AppResult<tauri::State<'_, UpdatePlugin>> {
        app.try_state::<UpdatePlugin>()
            .ok_or_else(|| AppError::unsupported("platform"))
    }

    pub fn update_dir(app: &AppHandle) -> AppResult<String> {
        let dir = handle(app)?
            .0
            .run_mobile_plugin::<Dir>("updateDir", serde_json::json!({}))
            .map_err(plugin_error)?;
        Ok(dir.path)
    }

    pub fn install(app: &AppHandle, path: &Path) -> AppResult<()> {
        let path = path
            .to_str()
            .ok_or_else(|| AppError::unsupported("update_download"))?;
        handle(app)?
            .0
            .run_mobile_plugin::<serde_json::Value>("install", InstallArgs { path })
            .map(drop)
            .map_err(plugin_error)
    }
}
