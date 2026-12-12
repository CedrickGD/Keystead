// The phone's in-app update (see "In-app updates" in docs/ARCHITECTURE.md):
// the Rust side (src-tauri/src/mobile/update.rs, plugin "keystead-update")
// downloads the newer release's APK from GitHub into <cache>/updates/ –
// the folder `updateDir` names – and asks `install` to hand it to Android's
// package installer.
//
// Called from Rust only: no capability grants it to the webview, so the
// page can neither name a file nor start an installation. Before the
// installer starts, the APK must be this app (same package name), newer
// (higher versionCode) and signed with exactly the certificates of the
// installed app – the release key; Android checks that once more. The file
// is handed over through the app's FileProvider (read permission for the
// installer only); nothing outside <cache>/updates/ is accepted. Android
// asks once whether Keystead may install apps
// (REQUEST_INSTALL_PACKAGES, the only use of that permission). Old
// downloads are removed when the app starts. Nothing here is logged. A unit
// test in src-tauri/src/gui.rs guards this file.
package io.github.cedrickgd.keystead

import android.app.Activity
import android.content.Intent
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import androidx.core.content.FileProvider
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File
import java.security.MessageDigest
import java.util.concurrent.Executors

@InvokeArg
class InstallArgs {
  // <cache>/updates/<name>.apk, written by the Rust side.
  lateinit var path: String
}

@TauriPlugin
class KeysteadUpdatePlugin(private val activity: Activity) : Plugin(activity) {
  private val worker = Executors.newSingleThreadExecutor()

  init {
    // A download of an earlier start (installed or not) is not needed any more.
    worker.execute { updatesDir().deleteRecursively() }
  }

  private fun updatesDir(): File = File(activity.cacheDir, UPDATES_DIR)

  // The folder the Rust side downloads into (made, emptied).
  @Command
  fun updateDir(invoke: Invoke) {
    worker.execute {
      val dir = updatesDir()
      dir.deleteRecursively()
      if (!dir.mkdirs() && !dir.isDirectory) {
        invoke.reject("the update folder cannot be made", "io")
        return@execute
      }
      invoke.resolve(JSObject().apply { put("path", dir.canonicalPath) })
    }
  }

  // Rejections carry a code the Rust side maps: io, not_this_app, not_newer,
  // signature, no_installer.
  @Command
  fun install(invoke: Invoke) {
    val args = invoke.parseArgs(InstallArgs::class.java)
    worker.execute {
      val dir = updatesDir().canonicalFile
      val apk = File(args.path).canonicalFile
      if (apk.parentFile != dir || !apk.name.endsWith(".apk") || !apk.isFile) {
        invoke.reject("not a downloaded update", "io")
        return@execute
      }
      val pm = activity.packageManager
      val read = try {
        Pair(
          pm.getPackageInfo(activity.packageName, PackageManager.GET_SIGNING_CERTIFICATES),
          pm.getPackageArchiveInfo(apk.path, PackageManager.GET_SIGNING_CERTIFICATES)
        )
      } catch (e: Exception) {
        null
      }
      if (read == null) {
        invoke.reject("the update cannot be read", "io")
        return@execute
      }
      val installed: PackageInfo = read.first
      val archive: PackageInfo? = read.second
      if (archive == null) {
        invoke.reject("the file is not Keystead", "not_this_app")
        return@execute
      }
      val signer = signers(archive)
      when {
        archive.packageName != activity.packageName ->
          invoke.reject("the file is not Keystead", "not_this_app")
        archive.longVersionCode <= installed.longVersionCode ->
          invoke.reject("the file is not newer", "not_newer")
        signer == null || signer != signers(installed) ->
          invoke.reject("the file is not signed like this app", "signature")
        else -> activity.runOnUiThread { startInstaller(invoke, apk) }
      }
    }
  }

  private fun startInstaller(invoke: Invoke, apk: File) {
    try {
      val uri = FileProvider.getUriForFile(activity, "${activity.packageName}.fileprovider", apk)
      val intent = Intent(Intent.ACTION_VIEW)
        .setDataAndType(uri, APK_TYPE)
        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
      activity.startActivity(intent)
      invoke.resolve(JSObject())
    } catch (e: Exception) {
      invoke.reject("no package installer", "no_installer")
    }
  }

  // The SHA-256 digests of the signing certificates (the current ones of a
  // rotated key), or null when the file names none.
  private fun signers(info: PackageInfo): Set<String>? {
    val signing = info.signingInfo ?: return null
    val certificates = if (signing.hasMultipleSigners()) {
      signing.apkContentsSigners
    } else {
      signing.signingCertificateHistory?.takeLast(1)?.toTypedArray()
    }
    if (certificates.isNullOrEmpty()) return null
    val sha = MessageDigest.getInstance("SHA-256")
    return certificates.map { cert -> sha.digest(cert.toByteArray()).joinToString("") { "%02x".format(it) } }.toSet()
  }

  companion object {
    private const val UPDATES_DIR = "updates"
    private const val APK_TYPE = "application/vnd.android.package-archive"
  }
}
