# Keystead – notes for Claude

Keystead (formerly VaultX) is a local-only password manager:
Tauri 2 desktop app (Rust + React), terminal UI, and a Chromium MV3 extension that
talks to the app via Native Messaging. **No Keystead server** – vaults sync only
through the user's own cloud folder or WebDAV server (stage 2c). The owner is German;
talk to them in German and ask when a request is ambiguous.

Start with `docs/HANDOFF.md` (current state, open work) and `docs/ARCHITECTURE.md`
(the binding contract: data model, file format, Tauri commands, bridge protocol,
updater, release flow). Keep both in sync with every interface change.

## Layout
- `crates/keystead-core` – crypto (Argon2id + XChaCha20-Poly1305), vault format,
  storage, import/export, generator, TOTP, health, icons model. No networking.
- `crates/keystead-bridge` – native-messaging host, local socket IPC, pairing/auth
  dispatcher, browser registration.
- `crates/keystead-tui` – terminal UI + `keystead-cli` binary.
- `crates/keystead-discord` – the owner's Discord bot (Docker on the NAS); reads
  the sealed bot file (`keystead_core::discord`) the desktop writes.
- `apps/desktop/src-tauri` – Tauri backend (library `keystead_lib` + `Keystead.exe`):
  commands, updater, extension deployment, import flow, icon fetcher, tray,
  auto-lock; `src/mobile.rs` + `tauri.android.conf.json` + `gen/android`
  (committed Android project, hardened) for the phone (Block 5,
  `docs/BLOCK5-DESIGN.md`; contract: "Mobile (Android)" in ARCHITECTURE).
- `apps/desktop/src` – React/TS UI (German-first i18n `src/i18n/de.ts`/`en.ts`,
  mock backend `src/lib/mock.ts` for `npm run dev` in a browser, password `demo`).
- `extension/chrome` – MV3 extension, plain JS, no build step.
- `.github/workflows/build.yml` – CI: tests, Windows build, Android build
  (signed APK on publishing builds, gates in `.github/scripts/android-apk.mjs`),
  releases; `.github/scripts/release-version.mjs` versions every build.

## Commands
```sh
cd apps/desktop && npm ci && npm run dev      # UI with mock backend
cd apps/desktop && npx tauri dev              # real app
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
(cd apps/desktop && npm run build)
node --test extension/tests/*.test.mjs .github/scripts/*.test.mjs apps/desktop/tests/*.test.mjs
# Android (JAVA_HOME = JDK 17, ANDROID_HOME, NDK_HOME = NDK 28.2.13676358 set):
cd apps/desktop && npx tauri android build --apk --debug --target x86_64   # emulator APK
cd apps/desktop && npx tauri android build --apk --target aarch64          # phone APK (release; debug key without keystore.properties)
cd apps/desktop && npx tauri android dev                                   # dev loop on a running emulator (not tried yet)
cargo clippy -p keystead-core -p keystead-desktop --target aarch64-linux-android -- -D warnings   # lints cfg(mobile); needs CC_/AR_/CARGO_TARGET_*_LINKER of the NDK
```
Toolchain is pinned in `rust-toolchain.toml` (1.97.0) – bump deliberately (newer
clippy lints break CI otherwise).

## Rules
- The GitHub repo is **public**. Never commit private keys, tokens or vault files.
  Signing keys live in the private repo `CedrickGD/keys` (folder `keystead/`); CI
  uses the secret `TAURI_SIGNING_PRIVATE_KEY`.
- Work directly on `main` – no feature branches, no pull requests (owner's
  wish, 2026-10-23). Intermediate commits carry `[skip ci]`; the owner decides
  when a beta (`[release]`) or a stable tag is published.
- Commit message markers: `[release]` publishes a signed beta pre-release
  (`v<version in tauri.conf.json>-beta.<run>`, e.g. `v2.0.1-beta.12`; Windows
  setup + ZIPs + release-signed Android APK) that installed desktop apps on
  the beta channel receive via in-app update; `[skip ci]` for
  work-in-progress pushes. Tags `vX.Y.Z` publish stable releases; right after a
  tag, bump `version` in `apps/desktop/src-tauri/tauri.conf.json`.
- The extension ID `imfndemblnaalppnmdplagajjielnaok` is fixed by the `key` in
  `extension/chrome/manifest.json` – never change that key.
- Android: never change the identifier `io.github.cedrickgd.keystead`
  (`tauri.android.conf.json`); `gen/android` is committed (do not re-run
  `tauri android init` over it); the signing keystore and
  `gen/android/keystore.properties` never enter the repo (keystore in
  `CedrickGD/keys/keystead/`, CI secrets `ANDROID_KEYSTORE_BASE64`,
  `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`; certificate SHA-256 in
  `build.yml`/README); the main manifest has exactly `INTERNET` (the phone's
  sync clients – WebDAV, Dropbox, Google Drive, SMB – and the update check
  and download from GitHub, `update::phone_check_update` /
  `phone_install_update`: the only network code on the phone),
  `ACCESS_NETWORK_STATE`, `ACCESS_LOCAL_NETWORK` (SMB in the home network,
  Android 17+, asked for at runtime) and `REQUEST_INSTALL_PACKAGES` (the
  in-app update: `KeysteadUpdatePlugin` installs only a newer APK signed
  like the app), no
  cleartext (`network_security_config.xml`); the APK gate allows only the
  permissions in `ANDROID_PERMISSIONS` (`android-apk.mjs`). The server
  password lives only in `credentials.rs` (DPAPI / Keystore), never in
  settings, logs or the webview. **Never rename `.github/workflows/build.yml`**: its run
  number is the APK `versionCode`, a renamed workflow counts from 1 again and
  installed apps refuse every later APK.
- Security posture to preserve: secrets never reach the webview except on explicit
  reveal/edit; page commands carry `pageVaultId`; extension UI in closed shadow
  roots with isTrusted + visibility/dwell checks; fills only into frames whose own
  URL matches; updates must be signature-verified.
- Every UI string goes through i18n (de + en).
