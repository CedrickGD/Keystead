# Übergabe – Stand Keystead (2026-11-05)

Kurzfassung für eine neue (lokale) Claude-Sitzung. Projektregeln stehen in
[`CLAUDE.md`](../CLAUDE.md), die technischen Verträge in
[`ARCHITECTURE.md`](ARCHITECTURE.md).

## Repository & Branches

| | |
|---|---|
| Repo | `CedrickGD/Keystead` (öffentlich; früher `Vault-X`, alte URLs leiten weiter) |
| `main` | **Keystead 2.0.0** (Tag `v2.0.0`, 2026-10-15, PR #12 als Merge-Commit mit voller Historie). VaultX 1.x ist auf Wunsch des Besitzers vollständig entfernt (`legacy/`, `version.yml`). |
| Entwicklung | **Seit 2026-10-23 direkt auf `main`** (Wunsch des Besitzers, steht auch in `CLAUDE.md`): keine Feature-Branches, keine Pull Requests. Zwischenstände tragen `[skip ci]`; ob und wann eine Beta (`[release]`) oder ein Tag `vX.Y.Z` veröffentlicht wird, entscheidet der Besitzer. Gepushte Commits nicht umschreiben. Die früheren Branches (`claude/mobile-android`, `claude/generator`, `claude/beta-phone`, `claude/releases-link`, `claude/mobile-2b`, `claude/quirky-archimedes-i4qa3j`) waren vollständig in `main` enthalten und sind am 2026-10-29 auf GitHub und lokal gelöscht; PR #13 ist gemergt. |
| Generator | erledigt und in `main` (Beta-Zusammenführung); der Branch `claude/generator` und sein Worktree `Keystead-generator` sind am 2026-10-29 gelöscht. |
| Schlüssel | privates Repo `CedrickGD/keys`, Ordner `keystead/` (Update-Signaturschlüssel, Erweiterungs-Schlüssel, Android-Keystore `keystead-android-release.jks` mit Passwortdatei, README) |
| GitHub-Secrets | `TAURI_SIGNING_PRIVATE_KEY` (Inhalt von `keys/keystead/tauri-updater.key`); für die APK `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` (= `keystead`) – alle im Keystead-Repo gesetzt (die Android-Secrets am 2026-10-16) |

Lokal starten:
```sh
git clone https://github.com/CedrickGD/Keystead
cd Keystead
cd apps/desktop && npm ci && npx tauri dev
```
Voraussetzungen unter Windows: Rust (rustup, Version kommt aus
`rust-toolchain.toml`), Node 22, Visual Studio Build Tools (MSVC + Windows SDK),
WebView2 (ist auf Win 10/11 vorhanden).

## Releases & Updates

- Commit auf dem Branch mit **`[release]`** in der Commit-Nachricht → GitHub Actions
  (`.github/workflows/build.yml`) baut auf `windows-latest`, versioniert als
  `<version aus tauri.conf.json>-beta.<Run-Nummer>` (seit v2.0.0 also
  `2.0.1-beta.…`), signiert das Setup und veröffentlicht eine
  **Pre-Release** (portable ZIP, Setup, Erweiterungs-ZIP, `.sig`, `latest.json`).
  Außerdem wird `latest.json` im festen Pre-Release `updater-beta` ersetzt –
  daraus holen installierte Apps ihre Updates (Beta-Kanal).
- Ab dem nächsten veröffentlichten Build hängt an jedem Release zusätzlich
  `Keystead-<version>-android.apk` (Job `android`, mit dem Release-Keystore
  signiert; CI bricht ab, wenn das Zertifikat nicht
  `B7:3D:75:…:3C:AA` ist). `versionCode` = Run-Nummer – deshalb
  `.github/workflows/build.yml` **nie umbenennen**. Seit Stufe 2e
  (2026-11-05) sucht die Android-App selbst nach Updates (`latest.json`) und
  zeigt ein Banner – auch ohne geöffneten Tresor; seit 2026-12-12
  (beta.35) „Aktualisieren“: die App lädt die APK selbst
  (`phone_install_update`), `KeysteadUpdatePlugin` prüft Paket, versionCode
  und Zertifikat und öffnet Androids Installer
  (`REQUEST_INSTALL_PACKAGES`); vorher öffnete „Herunterladen“ die APK im
  Browser. Eine neue Beta bekommt ein
  Handy erst ab beta.31 angeboten (bis beta.30 las es den stabilen Kanal;
  `update::phone_channel`). „Über Keystead“ verlinkt die
  Releases. Release-Notes und README nennen sie
  „frühe Vorschau“: nur lesen, die Tresore kommen über den Cloud-Ordner
  (PC-Einstellung „Kopie im Cloud-Ordner aktuell halten“), einen Tresor
  anlegen kann sie nicht. **Seit Stufe 2b (2026-10-23, noch nicht
  veröffentlicht)** bearbeitet die App und gleicht in beide Richtungen ab –
  das README sagt das schon; die Release-Notes der nächsten Beta müssen es
  auch sagen, samt „beide Geräte aktualisieren“.
- **`[skip ci]`** für Zwischenstände (kein Build, keine Discord-Meldung).
- Stabile Version: Tag `vX.Y.Z` → Release als „Latest“. Danach `version` in
  `apps/desktop/src-tauri/tauri.conf.json` hochzählen (sonst sortieren spätere
  Betas darunter; CI warnt).
  Zeigt der Tag auf einen `[skip ci]`-Commit, startet GitHub keinen Lauf:
  dann `gh workflow run build.yml --ref vX.Y.Z` (so bei v2.0.1,
  2026-12-16: API-Schlüssel samt Review-Fixes).
- Betas sind Pre-Releases (nie „Latest“); der Stabil-Kanal – seit 2.0.0 der
  Standard für neue Installationen – sieht sie nicht. Bestehende
  Installationen behalten ihren gespeicherten Kanal.
- Prüfen eines Releases: `latest.json` von
  `https://github.com/CedrickGD/Keystead/releases/download/updater-beta/latest.json`
  laden; Signatur gegen `keys/keystead/tauri-updater.key.pub` prüfen (minisign,
  Ed25519 über BLAKE2b-512 der Datei).
- Die App legt die Browser-Erweiterung selbst nach
  `%LOCALAPPDATA%\Keystead\browser-extension` (Version `<x.y.z>.<Run>`) und die
  Erweiterung lädt sich nach App-Updates selbst neu. Der Besitzer hat sie seit
  beta.7 aus diesem Ordner geladen.

Veröffentlicht: beta.2 … **beta.11** (beta.7: Sicherheits-Block, beta.8: Plugin
smarter, beta.9: Tags, Assistenten-Schalter, Windows-Bridge-Fixes, beta.10:
Dateianhänge, beta.11: Prüfung auf geleakte Passwörter) und **v2.0.0** als
stabiles Release (2026-10-15, „Latest“). Der Besitzer testet unter Windows
(Installer-Version, Brave/Chromium-Browser) und bekommt neue Versionen per
In-App-Update (sein Kanal: wie in den Einstellungen gespeichert).

## Was fertig ist

- Desktop-App: Tresore (Logins, Karten, Identitäten, Notizen, Ordner, Favoriten,
  Papierkorb, Zusatzfelder, Passwortverlauf), Generator, Sicherheitsbericht,
  Auto-Sperre, Tray, Wiederherstellungsschlüssel, mehrere Tresore,
  portabler Modus, Deutsch/Englisch, hell/dunkel.
- Import per Drag & Drop mit Formaterkennung (Chrome/Edge/Firefox/Bitwarden CSV,
  Bitwarden JSON, Keystead-Export, VaultX 1.x), Vorschau, Duplikat-/Konflikt-
  Behandlung (überspringen/aktualisieren/beide behalten); vereinfachter Export.
- Website-Icons (direkt von den Websites, verschlüsselt im Tresor, abschaltbar
  unter Einstellungen → Allgemein und beim allerersten Start im Schritt „Tresor“
  des Einrichtungsassistenten; bei Proxy „fail closed“).
- Tags zusätzlich zu Ordnern: freie Schlagwörter je Eintrag (höchstens 20 à
  50 Zeichen; der Core trimmt, entfernt leere und doppelte – ohne Rücksicht
  auf Groß-/Kleinschreibung, die erste Schreibweise bleibt). Sidebar-Gruppe
  „Tags“ mit Zähler als Filter (Schreibweisen „Bank“/„bank“ sind eine Zeile
  und ein Filter, wie im Core), Umbenennen/Löschen eines Tags über alle
  Einträge inkl. Papierkorb (ein offener Editor übernimmt die Änderung),
  Chips in der Detailansicht (klickbar → Filter; im Papierkorb nur Anzeige)
  und im Editor (Enter/Komma, Vorschläge, Limits inline; Strg+S übernimmt
  noch getippten Text wie der Speichern-Knopf), die Suche findet Tags, ein
  neuer Eintrag im Tag-Filter startet mit dem Tag. Keystead-Export nimmt
  Tags mit, CSV/Bitwarden-JSON nicht. Die TUI zeigt sie nur an (Zeile
  „Tags: …“ unter der Typzeile) und bewahrt sie beim Bearbeiten.
  Veröffentlicht mit beta.9.
- Verschlüsselte Dateianhänge an Einträgen (Block 3, D2–D6; Entscheidungen
  des Besitzers vom 2026-10-10): bis zu 10 Dateien à 20 MiB je Eintrag, jede
  als eigene verschlüsselte Datei (`KSAT1` + Nonce + XChaCha20-Poly1305,
  eigener Zufallsschlüssel je Anhang im Tresor-Payload – eine Schlüsselrotation
  des Tresors fasst die Dateien nicht an) im Ordner
  `vaults/<id>.keystead.attachments/<anhang-id>.bin`; die Tresordatei trägt
  Version 2, solange Anhänge da sind, danach wieder 1. Der Core schreibt den
  Blob vor der Payload-Änderung und räumt ihn bei jedem Fehler (auch
  `Conflict`) wieder ab, löscht Einträge gelöschter Elemente bei jedem
  Speichern (Papierkorb behält seine), fegt verwaiste Dateien älter als 1 h
  beim Entsperren weg und entfernt den Ordner mit dem Tresor. Desktop:
  Abschnitt „Anhänge“ in der Detailansicht (Bildvorschau bis 8 MiB wie ein
  aufgedecktes Geheimnis – nach 30 s, bei Fokusverlust, Sperre und
  Elementwechsel wieder weg; „Speichern unter …“ und „Datei anhängen …“ nur
  über die nativen Dialoge, die Seite reicht nur Pfade weiter; „Entfernen“
  mit Rückfrage; Büroklammer-Chip mit Anzahl; Papierkorb nur lesend; kein
  Editor-Teil), Hinweis im Export-Dialog, Zeile mit Anzahl/Gesamtgröße plus
  Sicherungshinweis unter Einstellungen → Tresor; Mock-Backend mit
  Beispieldaten („Telekom Kundencenter“). Die TUI zeigt nur „Anhänge: N“
  unter der Tags-Zeile. Vertrag in `ARCHITECTURE.md` (Abschnitt
  „Attachments“). Veröffentlicht mit beta.10 und vom Besitzer am 2026-10-15
  in der echten App mit einer echten Datei geprüft (anhängen, Vorschau,
  „Speichern unter …“, Entfernen – funktioniert). Review-Fixes
  (2026-10-11): `save_attachment` lehnt relative Pfade und `.`/`..`-Bestandteile
  ab und löst den tiefsten existierenden Ordner auf (Symlinks, Groß-/
  Kleinschreibung, 8.3-Namen – vorher ließ sich mit `..` hinter einem noch
  nicht existierenden Ordner ein Blob im Tresor-Ordner überschreiben);
  `add_attachment` lehnt Dateien aus dem Datenordner ab
  (`invalid_input:attachment_source`), damit eine kompromittierte Seite die
  Tresordatei nicht über Anhängen + „Speichern unter …“ ohne Master-Passwort
  herauskopieren kann; `delete_vault` räumt `.bak`, Temp-Dateien und den
  Anhang-Ordner nach der Tresordatei best effort mit kurzem Retry ab – der
  Tresor gilt mit seiner Datei als gelöscht, die App schließt ihn auch, wenn
  der Ordner (Virenscanner) noch widersteht; Mock-Vorschau je Dateiname.
  Offen für den Besitzer: die Seite benennt weiterhin die Dialog-Pfade (so
  entschieden); wer das weiter einengen will, öffnet die Dialoge aus Rust
  (`tauri_plugin_dialog::DialogExt`, Befehle ohne `path`) oder verlangt für
  „Speichern unter …“ das Master-Passwort wie beim Export.
- Prüfung auf geleakte Passwörter (Block 3, D5/D6; Have I Been Pwned,
  k-Anonymität): nur auf Knopfdruck, kein Setting, nichts läuft automatisch.
  Core `crates/keystead-core/src/pwned.rs` (SHA-1 in Präfix 5 / Suffix 35,
  Hasher-Zustand und Digest werden genullt – `sha1` mit Feature `zeroize`;
  `Debug` zeigt nur den Präfix; Antwort-Parser mit Vergleich in konstanter
  Zeit über alle Zeilen, `Option<u64>`: `None`, wenn keine einzige Zeile
  `SUFFIX:COUNT` ist, also gar keine Range-Antwort vorliegt; Kandidaten je
  unterschiedlichem Passwort der nicht gelöschten Logins; ohne Netzwerk).
  Desktop `src-tauri/src/pwned.rs`: je Kommando ein neuer `reqwest::Client`
  wie beim Updater – reqwest liest den System-Proxy beim Bauen des Clients,
  ein gecachter Client würde also eine später ein- oder ausgeschaltete
  Proxy-Einstellung ignorieren, während die Proxy-Prüfung sie frisch liest
  (User-Agent `Keystead/<version>`, `Add-Padding: true`, `Accept:
  text/plain`, 10 s, 512-KiB-Deckel auch ohne `Content-Length`, keine
  Redirects, keine Cookies, kein Referer), System-Proxy mit „fail closed“
  bei PAC/unklarer Konfiguration (`unsupported:pwned_proxy`, geprüft vor der
  ersten Anfrage über `icons::proxy_setup_unclear`), Nicht-2xx →
  `io:HTTP <n>` ohne Retry, Netzfehler → `io:<detail>` ohne URL, ein 2xx
  ohne Trefferliste (Sperrseite, leerer Body) → `io:not a range answer`
  statt „nicht geleakt“;
  `check_pwned_password(password)` → Zähler und `check_pwned_vault(pageVaultId)`
  → `PwnedReport { checkedAt, checked, leaked: [{ itemId, count }], failed }`
  (Kandidaten + Lock-Epoche unter dem State-Lock, dann höchstens 4 parallele
  Anfragen je unterschiedlichem Präfix, Abbruch bei Sperre/Tresorwechsel/
  App-Ende (`locked`) und beim ersten HTTP-Fehler; ein Netzfehler vor der
  ersten Antwort bricht ab, einer danach zählt nur `failed` hoch; nach dem
  Lauf wird die Epoche erneut geprüft). UI: erste Karte „Geleakte Passwörter“
  im Sicherheitsbericht (Zustände nicht geprüft / prüfend / Ergebnis mit
  Zeilen nach Treffern sortiert / sauber / teilweise geprüft (gelb, wenn
  `failed` > 0 und kein Treffer; „{n} geprüft“ zählt nur beantwortete) /
  Fehler; Urteil, Zähler und Chip „{n} geleakt“ folgen dem Report – ein seit
  der Prüfung geänderter, markierter oder gelöschter Treffer verschwindet
  aus der Liste, die Karte bleibt rot mit Hinweis „… seit der Prüfung
  geändert oder gelöscht – prüfe erneut“; „Erneut prüfen“, „Zuletzt
  geprüft“, Hinweis bei `failed` > 0),
  Bestätigungsdialog vor jedem tresorweiten Lauf mit „Nicht mehr fragen“
  nur in `localStorage` (`keystead.pwnedConfirmed`), roter Callout mit
  „Passwort ändern“ in der Detailansicht, Link „Auf Leaks prüfen“ unter dem
  Stärke-Meter im Editor (Ergebnis hängt am geprüften Passwort). Ergebnis
  nur im Seitenspeicher je Tresor (`state/breaches.tsx`): verfällt je
  Element, sobald sich sein `updatedAt` ändert, und ganz beim Sperren oder
  Tresorwechsel; nichts wird gecacht oder in den Tresor geschrieben, Logs
  enthalten nur Zähler. Mock mit fester Treffertabelle
  (`src/lib/demo/pwned.ts`). Fehlertexte: `io:` → „Have I Been Pwned ist
  nicht erreichbar: …“, Proxy-Fall mit eigener Erklärung. Vertrag: Abschnitt
  „Leaked-password check“ in `ARCHITECTURE.md`. Geprüft: Core- und
  Desktop-Tests gegen einen lokalen Server (der einzige Live-Test ist
  `#[ignore]`), einmal lokal live gegen api.pwnedpasswords.com („password“:
  52.372.427 Treffer), Mock-Ablauf im Browser durchgeklickt. Review-Befunde
  (Proxy-Snapshot im gecachten Client, SHA-1-Zustand ungenullt, 2xx ohne
  Liste als „sauber“, grüne Karte trotz `failed` bzw. nach Änderung eines
  Treffers, Deckel-Test nur über `Content-Length`, Einleitungssatz in
  `ARCHITECTURE.md`) am 2026-10-15 behoben. Veröffentlicht mit beta.11 und
  vom Besitzer am 2026-10-15 in der echten App geprüft – funktioniert.
- **Generator-Überarbeitung** (Branch `claude/generator`, noch nicht gemergt
  und nicht veröffentlicht). Anlass: Beschwerde des Besitzers vom 2026-10-17 –
  der Generator erzeugte bei jedem Öffnen, jeder Optionsänderung und jedem
  Klick ein Passwort und speicherte es (bis zu 50 unbenutzte im Verlauf), der
  Verlauf stand im Klartext in der Oberfläche (verstieß gegen die
  Block-1-Regel), und es fehlte Anpassung. Die Entscheidungen des Besitzers
  dazu sind umgesetzt – nicht erneut aufmachen:
  - **Nichts automatisch**: Die Generator-Seite zeigt kein Passwort, bis
    „Generieren“ geklickt wird (auch Enter oder Strg+G, solange der Fokus auf
    der Seite liegt und kein Dialog offen ist). Eine Optionsänderung erzeugt
    nichts; eine ältere Vorschau bekommt den Hinweis „Die Optionen haben sich
    geändert …“. Das angezeigte Passwort ist eine Vorschau
    (`generate_password` mit `remember: false`) und wird nicht gespeichert.
    Der Editor-Popover (Link „Generieren“ am Passwortfeld) arbeitet genauso.
  - **Verlauf nur für benutzte Passwörter** (höchstens 50, im Tresor): In den
    Verlauf kommt ein Passwort nur, wenn es kopiert (Seite, Popover) oder per
    „Verwenden“ in einen Eintrag übernommen wurde (`remember_generated`); in
    der Erweiterung nach Kopieren, Ausfüllen (Popup, Kontextmenü,
    Strg+Umschalt+9 – nur wenn ein Feld es genommen hat), „Verwenden“ eines
    Vorschlags und „Login hinzufügen“ mit dem Passwort des Zauberstabs.
    Dasselbe Passwort wie der neueste Eintrag wird nicht noch einmal
    gespeichert (zweimal kopiert = eine Benutzung).
  - **Verlauf nie im Klartext in der Oberfläche**: `generator_history`
    liefert nur `{ id, createdAt }`, die Zeilen sind maskiert. Das Auge holt
    ein Passwort per `reveal_generated` (wieder weg nach 30 s, bei
    Fokusverlust, Sperre und beim Verlassen der Seite), Kopieren läuft über
    `copy_generated` (sensibler Zwischenablage-Pfad, der Wert erreicht die
    Seite nicht). Einträge bestehender Tresore bekommen beim Öffnen eine ID,
    gespeichert mit dem nächsten Speichern.
  - **Anpassung**: Länge 4–128 (`PASSWORD_MIN_LEN` jetzt 4), eigene
    Sonderzeichen (Standard `!#$%&*+-=?@^_`, „Standard wiederherstellen“),
    „Diese Zeichen nie verwenden“ (für alle Gruppen), Mindestanzahl für
    Groß-, Kleinbuchstaben, Ziffern und Sonderzeichen (je 0 … Länge, Summe
    ≤ Länge, zählt nur bei eingeschalteter Gruppe), „Mit einem Buchstaben
    beginnen“, „Verwechselbare Zeichen vermeiden“; Passphrase: 3–20 Wörter,
    Trennzeichen bis 8 Zeichen, Wortliste Englisch/Deutsch, Großschreibung,
    Zahl. Probleme stehen am Feld (dieselben Codes in derselben Reihenfolge
    wie im Core, `src/lib/generatorRules.ts`) und sperren „Generieren“;
    darunter eine Entropie-Schätzung (Passphrasen mit den echten
    Listengrößen 7776 / 7724).
  - **Vorlagen**: eingebaut „Standard“, „Nur Buchstaben und Ziffern“, „PIN“
    (6 Ziffern), „Lang und stark“ (32 Zeichen, je Gruppe mindestens 2),
    „Passphrase“ (5 englische Wörter); eigene über das „…“-Menü der Seite
    (Als Vorlage speichern, Änderungen speichern, Umbenennen, Löschen; bis
    50, Name 1–40 Zeichen, kein Name doppelt) in `settings.json` (nicht
    geheim, nicht im Tresor). Eine Vorlage ist der Standard – gewählt nur auf
    der Generator-Seite („Als Standard verwenden“, keine Zeile in den
    Einstellungen); ihn nutzen der Editor-Popover und die Erweiterung
    (Vorschläge, Kontextmenü/Kürzel, Popup ohne eigene Optionen). Eine
    gelöschte Standard-Vorlage fällt auf „Standard“ zurück. Nur die
    Vorlagen-Befehle ändern Vorlagen und Standard; `save_settings` behält sie.
  - **Erweiterung**: Der Popup-Generator verhält sich wie die App (nur auf
    Klick, Vorschau-Hinweis, Kopieren/Ausfüllen). Ohne eigene Optionen gilt
    die Standard-Vorlage der App; „Anpassen“ legt eigene Optionen für diesen
    Browser an (`chrome.storage.local` `generatorOptions`, nur solange
    gültig), „App-Vorlage nutzen“ entfernt sie. Gespeicherte Optionen werden
    überall gleich über die Generator-Standards ergänzt (Popup und
    Hintergrund-Anfragen). Jede Vorschau kommt nur einmal in den Verlauf
    (Kopieren und danach Ausfüllen meldet sie nicht noch einmal).
  - **Kompatibilität**: Die neuen `GeneratorOptions`-Felder haben
    Serde-Standardwerte. `generate_password` der Bridge ohne Optionen nimmt
    die Standard-Vorlage, gesendete Felder gelten darüber; vollständige
    Optionen älterer Erweiterungen funktionieren weiter (notfalls über die
    Generator-Standards). `remember_generated` und `generate_password` mit
    `remember: true` bleiben. `status` meldet jetzt `generatorVersion: 2`;
    gegen eine ältere App (z. B. 2.0.0, ohne das Feld) schickt die neue
    Erweiterung keine Optionen, die jene übergehen oder ablehnen würde (Länge
    unter 5, eigene Sonderzeichen, ausgeschlossene Zeichen, Buchstabe am
    Anfang, mehr als 1 Groß-/Kleinbuchstabe, deutsche Wortliste): Das Popup
    erklärt es und sperrt „Generieren“, Kontextmenü und Vorschläge sagen,
    dass die App zu alt ist.
  - **Deutsche Wortliste – gefunden und eingebettet**: `de-7776-v1.txt` aus
    <https://github.com/dys2p/wordlists-de>. Lizenz an der Quelle geprüft:
    Unlicense, CC0 oder BSD-3 nach Wahl; Keystead nutzt CC0 1.0, das passt
    zur proprietären Lizenz. 52 Wörter wurden entfernt, damit Passphrasen
    familientauglich bleiben (vulgär, sexuell, gewalttätig, NS-belastet,
    abwertend) → 7724 Wörter ohne Umlaute/ß, log2 ≈ 12,915 Bit je Wort (EFF:
    12,925). Herkunft, Commit-Stände, Prüfsummen und die entfernten Wörter
    stehen in `crates/keystead-core/src/wordlist/README.md`, die Credits im
    README.
  - Geprüft (2026-10-17): fmt, clippy, `cargo test --workspace`,
    `npm run build`, `node --test` grün; Desktop-Oberfläche und
    Erweiterungs-Popup wurden in ihren Stufen im Browser mit Mock-Backend
    durchgeklickt (Deutsch/Englisch). **Noch nicht in der echten App**
    (Tauri + echte Erweiterung) geprüft. Das README-Bild
    `docs/screenshots/keystead-generator.png` ist neu (Mock-Backend:
    Vorschau, Vorlagen, maskierter Verlauf). Vertrag in `ARCHITECTURE.md`
    (Core-API „generator“, „Settings“, Command-Tabelle, „Secrets and the
    webview → Generator“, Bridge `generate_password` / `remember_generated`,
    Erweiterung „Password suggestion“ / „Generator“, UI/UX „Generator“).
  - Review-Fixes (2026-10-17): Sperren zählt die Sperr-Epoche jetzt unter dem
    State-Lock hoch (vorher konnte ein Kopieren, das genau beim Sperren lief –
    `copy_generated`, ebenso `copy_secret_field` und `copy_field` –, das
    Passwort nach dem Sperren in der Zwischenablage hinterlassen; Test mit
    zwei Threads); Erweiterung wie oben (vollständige gespeicherte Optionen,
    `generatorVersion`, jede Vorschau einmal); ein selten (≈ 0,2 %) roter
    Bridge-Test wegen EFF-Wörtern mit Bindestrich („drop-down“) zählt jetzt
    Großbuchstaben; das Menü überspringt deaktivierte Einträge (die
    Vorlagen-Aktionen sind wieder per Tastatur erreichbar, auch wenn „Als
    Vorlage speichern“ gesperrt ist); EFF-Namensnennung (CC BY 4.0) jetzt auch
    in den ausgelieferten Dateien: Einstellungen → Über Keystead und
    `docs/LIESMICH.txt` im ZIP.
- Browser-Erweiterung: Kopplung mit Code, Entsperren, Tresor-Auswahl/-Wechsel,
  Ausfüllen (Popup, Inline-Menü, Strg+Umschalt+L), Speichern-/Aktualisieren-
  Leiste, Generator, Clickjacking-Schutz.
- Signierte In-App-Updates (Beta-/Stabil-Kanal), Erweiterung wird von der App
  ausgeliefert.
- Terminal-Version (`keystead-cli`, `Keystead.exe --cli`).
- Zwei Sicherheitsprüfungen mit gegengeprüften Funden, alle bestätigten behoben.
  Block 1 („Sicherheit vertiefen“): keine Geheimnisse mehr dauerhaft in der
  Oberfläche (redigierte Liste, Anzeigen/Kopieren/Bearbeiten auf Abruf),
  Schlüsselrotation beim Master-Passwort-Wechsel inkl. neuem
  Wiederherstellungsschlüssel.

## Abgeschlossen: Block 2 „Plugin smarter machen“ (beta.8)

Passwortvorschlag auf Registrierungs- und Passwort-ändern-Seiten,
2FA-Code nach dem Ausfüllen kopieren + „2FA-Code einfügen“ am Code-Feld,
Erkennung in offenen Shadow Roots (Web-Components), sichtbare Rückmeldung bei zu
frühen/verdeckten Klicks, 2FA-Countdown + Tastatursteuerung im Popup,
Plugin-Einstellungen (Popup → Einstellungen); Bridge:
`generate_password.remember`, `remember_generated`.

Erkennung Registrierung vs. Login (`extension/chrome/lib/forms.js`, Tests in
`extension/tests/forms.test.mjs`): Ein einzelnes Benutzer-/E-Mail-Feld ist
kein Login-Schritt, wenn sein Container schon ein Passwortfeld eines erkannten
Formulars hält (GitHub-artige Registrierung) oder wenn sich der Schritt nach
Registrierung liest. Es entscheiden die nächsten Wörter (Login-Wörter gewinnen
bei beidem): eigene Wörter des Schritts → seine Überschriften → die Überschrift
direkt über ihm auf seiner eigenen Vorfahren-Kette (nicht aus Seitenleisten,
`<aside>`/`<header>`-Promos oder Nachbarspalten) → Seitentitel/Pfad.
Popup-„Ausfüllen“ füllt auf ausdrücklichen Wunsch auch ein als Registrierung
erkanntes Formular; Inline-Menü und `Strg+Umschalt+L` bleiben dort aus.

Bekannte Grenze: Die Erkennung ist heuristisch. Fehlklassifizierte Seiten
lassen sich immer über das Popup ausfüllen.

## Lokal verifiziert (Windows, 2026-10-10)

Die Arbeit läuft seit beta.8 lokal auf dem Windows-PC des Besitzers (Rust
1.97.0 aus `rust-toolchain.toml`, MSVC aus Visual Studio Community 2026,
Node 22). Erster vollständiger Lauf der Prüfkette unter Windows: fmt, clippy,
`cargo test --workspace`, `npm run build`, `node --test` – grün, nachdem zwei
Windows-Fehler in `crates/keystead-bridge` behoben wurden (veröffentlicht mit
beta.9):

1. **Verbindungs-Timeout wurde ignoriert** (`socket.rs`): Die Local-Socket-
   Schicht von `interprocess` 2.4.4 verwirft unter Windows den Wait-Modus und
   wartet unbegrenzt (`WaitNamedPipe` mit `NMPWAIT_WAIT_FOREVER`). Hält die
   einzige Pipe-Instanz eine Verbindung, die der Server noch nicht angenommen
   hat, blockiert jeder weitere Verbindungsversuch – Host und Browser hingen
   bei einer eingefrorenen App endlos; drei Tests hingen deshalb. Jetzt wird
   über die typisierte Named-Pipe-API mit Timeout verbunden
   (`socket::connect_named_pipe`).
2. **Neustart des Bridge-Servers schlug fehl** (`server.rs`): Offene
   Host-Verbindungen halten unter Windows ihre Pipe-Instanz und damit den
   Namen (`FILE_FLAG_FIRST_PIPE_INSTANCE`); `stop()` + `start_server()`
   (Browser-Integration aus/ein, Portable-Modus, fehlgeschlagenes Update)
   endete mit „possible hijack“ und die Bridge blieb aus. `stop()` trennt
   offene Verbindungen unter Windows jetzt sofort (`DisconnectNamedPipe` über
   ein Handle-Duplikat) und wartet bis zu 2 s auf ihr Ende.

Die Entscheidungen des Besitzers zu Block 3 (D1–D8: Dateiversion, Limits,
Vorschau, Exporte, Auslösen und Netzwerkregel der Leak-Prüfung, Tag-Verwaltung,
Assistent) stehen als Protokoll in `docs/BLOCK3-DESIGN.md`; die Verträge dazu
in `ARCHITECTURE.md` (Abschnitte „Attachments“ und „Leaked-password check“,
Tags im Modell- und Command-Teil). Nicht erneut aufmachen.

## Nächste Schritte (vom Besitzer so priorisiert)

3. **Block 3 „Neue Funktionen“** ist abgeschlossen und veröffentlicht: Tags
   zusätzlich zu Ordnern (beta.9), verschlüsselte Dateianhänge an Einträgen
   (beta.10, vom Besitzer am 2026-10-15 in der echten App geprüft) und die
   Prüfung auf geleakte Passwörter (beta.11). Alles vom Besitzer in der
   echten App geprüft; nichts mehr offen.
4. **Block 4 „Stabile 2.0“ ist erledigt** (2026-10-15, Entscheidungen des
   Besitzers): PR #12 als Merge-Commit mit voller Historie nach `main`, Tag
   `v2.0.0` → stabiles Release („Latest“, auch auf dem Beta-Kanal), VaultX 1.x
   komplett entfernt (kein Hinweis-Release für 1.x-Nutzer; deren Updater
   findet keine `version.yml` mehr und meldet still kein Update, der Umstieg
   läuft über den Import), Standard-Update-Kanal „stabil“, danach `version`
   in `tauri.conf.json` auf 2.0.1.
5. **Block 5 „Mobile“** (Wunsch des Besitzers vom 2026-10-10, Entscheidungen
   vom 2026-10-16 in `BLOCK5-DESIGN.md`): Android-App, Stand und nächste
   Schritte im nächsten Abschnitt.
6. **Generator-Überarbeitung** (2026-10-17, Branch `claude/generator`,
   siehe „Was fertig ist“): fertig bis auf die Prüfung in der echten App
   (Tauri + Erweiterung). Danach entscheidet der Besitzer über PR nach
   `main` und eine Beta mit `[release]`. Möglicher Folgeschritt: den
   Generator der Terminal-Version angleichen (siehe „Bekannte Grenzen“).

## In Arbeit: Block 5 „Mobile“ (seit 2026-10-23 direkt auf `main`)

Entwurf und Entscheidungen des Besitzers: [`BLOCK5-DESIGN.md`](BLOCK5-DESIGN.md)
(Paketname `io.github.cedrickgd.keystead`, minSdk 29, Handy nur lesend,
Sperre im Hintergrund, `allowBackup=false`, Sync nur über den eigenen
Cloud-Ordner). **Stufen 1a, 1b und 2a sind fertig** (Commits `WIP: mobile
1a/1b/2a – … [skip ci]`, Stand 2026-10-17: bis `47e9aab` auf
`origin/claude/mobile-android`, `02005c3` und die Doku nur lokal – vor
jedem Umschreiben der Historie `git status -sb` prüfen, gepushte Commits
nicht umschreiben; der Vertrag steht in `ARCHITECTURE.md`, Abschnitt
„Mobile (Android)“, mit einer Übersichtstabelle am Anfang).

**Was die Handy-App jetzt kann** (Android 10+; ab dem nächsten
veröffentlichten Build hängt die APK an jedem Release – bisher hat noch
kein Release sie):
Tresore aus einem Ordner der eigenen Cloud übernehmen (nur lesend, nur in
Richtung Handy; der PC füllt den Ordner mit „Kopie im Cloud-Ordner aktuell
halten“), entsperren per Master-Passwort oder – opt-in – per Fingerabdruck,
suchen und filtern, aufdecken und kopieren, 2FA-Codes, Bildvorschau von
Anhängen, Sicherheitsbericht, Sperre im Hintergrund; eigenes Handy-Layout
mit Zurück-Geste. Ohne `INTERNET`-Berechtigung, ohne Android-Backup, mit
`FLAG_SECURE`. **Nicht**: bearbeiten (Stufe 2b), Autofill (Stufe 3, als
Nächstes), Update-Prüfung, Icons laden, Leak-Prüfung. (Stand 1a–2a – seit
Stufe 2b bearbeitet die App und gleicht in beide Richtungen ab, siehe
„Stufe 2b“ unten.)

**Bitte bestätigen** (in den Läufen so entschieden bzw. umgesetzt, in
`BLOCK5-DESIGN.md` vermerkt):
* Die Handy-App bleibt **ohne `INTERNET`-Berechtigung** – auch keine
  Update-Prüfung über ein Kotlin-Plugin, wie E6 sie für Stufe 2 vorsah;
  „Über Keystead“ bietet „Releases auf GitHub öffnen“ (der Browser öffnet
  sich, dafür braucht Keystead keine Berechtigung).
* Das Handy verknüpft einen **Ordner** statt einer einzelnen Datei (damit
  die Anhänge mitkommen); der geplante Einzeldatei-Import
  `import_vault_file` entfällt.
* PC-Spiegel: nur Tresore, die in der App geöffnet werden, kommen in den
  Ordner; Löschen eines Tresors entfernt seine Kopie dort (das Handy behält
  seine); Ausschalten oder ein Ordnerwechsel lässt die bisherigen Kopien
  liegen; eine höhere Revision im Ordner wird nie überschrieben.

Die Stufen im Einzelnen (Stufe 1a in Punkt 1–6, Stufe 1b in 7 und 10,
Stufe 2a in 8 und 9):

1. **Core** (Commit `80ff650`): Clipboard-Backend-Trait (arboard nur auf dem
   Desktop), `paths::set_data_dir_override`, Settings-Felder für das Handy.
2. **App-Crate** (`ab87cc9`): `keystead_lib` (lib + bin), `cfg(desktop)`/
   `cfg(mobile)`-Gates, Handy-Kommandoliste (read-only), `src/mobile.rs`
   (Datenordner, Clipboard über `tauri-plugin-clipboard-manager`, Links
   über `tauri-plugin-opener`).
3. **Android-Projekt** (`97a389b`): `tauri.android.conf.json`,
   `gen/android` aus `npx tauri android init` (Gradle 9.6.1, AGP 9.3.1,
   Kotlin 2.2.10, SDK 37) committet und gehärtet – kein `INTERNET` im
   Hauptmanifest (nur `src/debug/` für `tauri android dev`),
   `allowBackup=false` + `dataExtractionRules`, `FLAG_SECURE`,
   WebView ohne Datei-/Content-Zugriff, Zurück-Geste als DOM-Event
   `keystead:back` (sonst `moveTaskToBack`), Release-Signatur aus
   `gen/android/keystore.properties` (gitignored; Fallback Debug-Key),
   Capabilities nach Plattform getrennt (`capabilities/mobile.json`);
   Guard-Tests in `gui.rs`. Debug-APK für den Emulator:
   `cd apps/desktop && npx tauri android build --apk --debug --target x86_64`
   (JAVA_HOME = JDK 17, ANDROID_HOME, NDK_HOME gesetzt; Ausgabe
   `gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk`,
   ~200 MB wegen Debug-Symbolen; `adb install` über Streamed Install schlug
   mit leerer Meldung fehl – `adb push … /data/local/tmp/` + `pm install -r`
   funktioniert). Im Emulator MB_S26 (API 36, x86_64) startet die App und
   zeigt den Willkommensbildschirm (noch Desktop-Layout, Englisch nach
   Systemsprache); `adb screencap` liefert wegen `FLAG_SECURE` schwarz,
   `adb emu screenrecord screenshot <Ordner>` zeigt das Bild.
4. **Lebenszyklus** (`11b6cb4`): `WindowEvent::Suspended`/`Resumed`
   (`onPause`/`onResume`) → `MonitorSignal::Background`/`Foreground`;
   Sperre nach `lockInBackgroundSeconds` (Standard 60 s, 0 = sofort,
   null = nie) mit Grund `background` (Toast „Tresor gesperrt, weil
   Keystead im Hintergrund war“), aber nie bevor der Clear-Timer eines
   kopierten Geheimnisses abgelaufen ist (`monitor::background_lock_due`,
   reine Funktion mit Tests; Hintergrundzeit wie `idle_for` auf beiden
   Uhren); `Resumed` holt zuerst ein verschlafenes Leeren nach
   (`clipboard::clear_overdue_secret`, Wanduhr), prüft die Sperre ein
   letztes Mal und setzt dann zurück; jeder Monitor-Tick holt ein
   überfälliges Leeren ebenfalls nach. Event `app://suspended` blendet
   aufgedeckte Werte aus (`useRevealedValue`, jetzt auch während ein
   Aufdecken noch lädt). Android-Clipboard-Backend: im Hintergrund erst
   Leertext schreiben, dann `clear` (das Plugin-`clear` prüft
   `hasPrimaryClip()`, das ohne Fokus false ist, und täte sonst nichts).
   Einstellungszeile „Sperren im Hintergrund“ (Sofort / 1 min / 5 min /
   Nie) nur auf dem Handy; Mock: `?platform=android` (Sichtbarkeit der
   Seite = Vorder-/Hintergrund, `__keysteadMock.simulateBackgroundLock()`).
   (Das Leeren der Zwischenablage wurde in Punkt 6 geändert: jetzt immer
   erst Leertext, nicht nur im Hintergrund.)
   **Im Emulator geprüft** (MB_S26, Debug-APK, Test-Tresor per `run-as` in
   `/data/user/0/io.github.cedrickgd.keystead/vaults/` gelegt, Befehle per
   WebView-DevTools): Home → `app://suspended` sofort, `vault://locked
   {background}` nach der eingestellten Zeit (10 s bzw. 30 s, auch mit
   anderen Apps im Vordergrund); „Sofort“ + kopiertes Passwort mit 20 s
   Timer → Sperre erst nach 20,8 s, die Zwischenablage ist dann leer (das
   Leeren aus dem Hintergrund wirkt); Rückkehr vor Ablauf → keine Sperre;
   nach ~60–70 s im Hintergrund friert Android den Prozess ein
   (`isFrozen=true`), die Sperre (150 s) kam dann direkt bei der Rückkehr;
   Toast „Vault locked because Keystead was in the background“ (Englisch
   nach Systemsprache) sichtbar. Desktop-Kette grün, APK baut.

5. **CI + Doku** (`e9c9a06`): neuer Job `android` in
   `.github/workflows/build.yml` (ubuntu-latest, bei jedem Push und PR wie
   `windows`): dieselbe Version wie der Windows-Job (`release-version.mjs
   --write`, neu `android_version_code` = Run-Nummer →
   `bundle.android.versionCode` in `tauri.android.conf.json`; Tests:
   monoton, 1 … 2,1 Mrd., Fehler bei 0/NaN/Bruch), Temurin 17
   (`actions/setup-java` v5.7.0, SHA-gepinnt), Android-SDK des Runners plus
   NDK 28.2.13676358, Plattform `android-37.0` und Build-Tools 36.0.0 per
   `sdkmanager`, falls das Image sie nicht hat, Rust 1.97.0 mit beiden
   Android-Targets, `rust-cache` (Key `android`), Frontend, `cargo clippy -p
   keystead-core -p keystead-desktop --target aarch64-linux-android -- -D
   warnings`, Keystore nur bei der Publish-Bedingung (`android-apk.mjs
   keystore`: Secrets nur aus der Umgebung, Keystore nach `$RUNNER_TEMP`,
   `keystore.properties` mit `java.util.Properties`-Escaping, beides 0600
   und nach dem Build gelöscht; fehlt ein Secret, bricht der Build ab),
   `npx tauri android build --apk --target aarch64 --ci`, dann die Prüfungen
   `android-apk.mjs verify` (apksigner – bei Publish genau das Zertifikat
   `B7:3D:…:3C:AA` –, `zipalign -c -P 16 -v 4`, `aapt2 dump badging`: Paket,
   versionName/versionCode, minSdk 29, kein `INTERNET`, nicht debuggable,
   `arm64-v8a`; APK-SHA-256 und Zertifikat in der Job-Zusammenfassung) und
   das Artefakt `Keystead-<version>-android`. Release-Job: braucht jetzt auch
   `android`, lädt die APK, vergleicht die Versionen beider Builds und
   nennt die APK samt Fingerabdruck in den Release-Notes.
   `discord-notify.yml` verlinkt das Windows-Setup statt des ersten Assets
   (das wäre alphabetisch jetzt die APK) und die APK in einer eigenen
   Zeile. Ein Node-Test hält Fingerabdruck (Workflow, README de/en,
   ARCHITECTURE), Paketname und minSdk über alle Dateien gleich. Doku:
   ARCHITECTURE neuer Abschnitt „Mobile (Android)“ (der bisherige Teil
   „Android project“ ist dorthin umgezogen) plus Releases, Settings,
   Datenorte, Updates, Repository-Layout; README de/en Abschnitt
   „Android-App (Vorschau)“, Datenorte, Build from source, Project layout
   (veraltete `legacy`-Zeile entfernt); CLAUDE.md (Layout, Befehle, Regel
   „`build.yml` nie umbenennen“).
   **Lokal geprüft:** den CI-Ablauf nachgestellt – `release-version.mjs
   --write` mit Run 4242, `gen/android` ohne alle gitignorierten Dateien (wie
   ein frischer Checkout), `npx tauri android build --apk --target aarch64
   --ci` → grün in 16 min, `app-universal-release.apk` 11 MB (R8, ohne
   Debug-Symbole); `android-apk.mjs verify` darauf: versionCode 4242 und
   versionName 2.0.1-beta.4242 (das CLI liest `versionCode` aus
   `tauri.android.conf.json`), minSdk 29, targetSdk 37, nur `arm64-v8a`,
   16-KB-Ausrichtung in Ordnung, keine `INTERNET`-Berechtigung, nicht
   debuggable; mit dem lokalen Debug-Schlüssel signiert → ohne `--signer`
   grün, mit dem Release-Fingerabdruck wie gewollt abgelehnt. Das Escaping
   von `keystore.properties` ist mit Javas `Properties.load` gegengeprüft
   (Leerzeichen vorn, Backslash am Ende, `=`, `:`, `#`, Umlaute, Emoji).
   Der Publish-Weg mit einem **Wegwerf-Keystore** (PKCS12, Passwort mit
   Leerzeichen, Backslash und `=`, nicht der echte Schlüssel): `android-apk.mjs
   keystore` aus den Umgebungsvariablen → `gen/android/keystore.properties` →
   Gradle signiert die Release-APK damit → `verify --signer <Wegwerf-Fingerabdruck>`
   grün, dieselbe APK gegen `B7:3D:…` abgelehnt; Wegwerf-Keystore und
   `keystore.properties` danach gelöscht. Ein fehlendes Secret bricht mit
   klarer Meldung ab.
   **Nicht im Emulator geprüft:** der Emulator hing diesmal beim Start an
   einem Dialog, der die Einwilligung zu einem Absturzbericht (von einem
   früheren Emulator-Absturz) verlangt – ob die mit R8 gebaute Release-APK
   startet, ist deshalb offen (Punkt 2 der Checkliste); die Debug-APK für
   x86_64 baut weiter grün.
   **Nicht lokal prüfbar:** der echte CI-Lauf (Runner-Image, Laufzeit,
   Gradle-Cache, Paketnamen im `sdkmanager` des Images) und die Signatur
   mit den echten Secrets – das zeigt der erste Push ohne `[skip ci]` bzw.
   der erste `[release]`-Commit.

6. **Review-Fixes** (dieser Stand, `WIP: mobile 1a - review fixes`):
   * Zwischenablage: `PluginClipboard::clear` schreibt **immer** erst einen
     Leertext und ruft dann `clear` – nicht mehr nur im Hintergrund.
     Android erlaubt den Zugriff nach **Fensterfokus**, nicht nach
     Pause/Resume: gleich nach `Resumed` (vor dem Fokus – genau dann holt
     der Monitor ein verschlafenes Leeren nach), im geteilten Bildschirm
     mit der anderen App im Fokus und unter der Benachrichtigungsleiste
     ist die App „resumed“, aber ohne Fokus, und das Plugin-`clear` täte
     still nichts (das Geheimnis wäre danach nie mehr geleert worden).
     Preis: Android 13+ zeigt im Vordergrund evtl. seine „Kopiert“-Blase
     für den Leertext. `mobile::set_in_background` ist weg.
   * Links auf dem Handy: `platform::open_url` ruft das Opener-Plugin in
     einem eigenen Thread – der Navigations-Hook läuft auf dem UI-Thread,
     und der Plugin-Aufruf wartet auf genau diesen Thread (Deadlock/ANR
     beim Antippen einer Website). Der JS-Klick-Hook des Opener-Plugins ist
     aus (`open_js_links_on_click(false)`), sonst liefen
     `target="_blank"`-Links ins Leere (die Webview darf das Plugin nicht
     aufrufen).
   * Zurück-Geste: `MainActivity` setzt ihren Callback in
     `onWebViewCreate` erneut ganz nach oben – Tauris `AppPlugin` hat einen
     eigenen, der sonst zuerst liefe und bei vorhandener WebView-Historie
     `goBack()` machte statt `keystead:back` zu schicken.
   * `data_extraction_rules.xml`: statt der ungültigen Domain `device`
     jetzt `device_root`, `device_file`, `device_database`,
     `device_sharedpref` (Liste aus AGP-Lint `FullBackupContentDetector`).
   * Keystore: `*.jks`, `*.keystore`, `*.p12` in `.gitignore` (Wurzel und
     `gen/android`); `app/build.gradle.kts` bricht ab, wenn `storeFile`
     im Repository liegt.
   * APK-Gate: `android-apk.mjs` erkennt auch `uses-permission-sdk-23`
     (z. B. `INTERNET` aus einer Bibliothek) – mit Test.
   * `reveal_attachment` (Bildvorschau, nur lesend) ist jetzt auch auf dem
     Handy registriert (`attachments.rs` ist pro Funktion gegatet; Design
     „Stufe 1 – Drin“).
   * „Über Keystead“ zeigt „Android“/„iOS“ statt „Linux“.
   * Release-Notes und README de/en: die APK heißt „frühe Vorschau“ und
     sagt klar, dass sie noch keinen Tresor anlegen oder übernehmen kann;
     „Was schon geht“ steht jetzt unter „Sobald ein Tresor auf dem Handy
     liegt“.

   **Im Emulator geprüft** (MB_S26, API 36, Debug-APK x86_64, Test-Tresor
   mit Website und PNG-Anhang per `run-as`, Befehle per WebView-DevTools):
   Benachrichtigungsleiste heruntergezogen (Fokus bei `NotificationShade`,
   Keystead bleibt `topResumedActivity`), Passwort mit 8-s-Timer kopiert →
   danach ist die Zwischenablage leer; ebenso im Vordergrund und nach der
   Home-Taste (Gegenprobe: direkt nach dem Kopieren liefert Einfügen das
   Geheimnis). Website-Knopf und ein `<a target="_blank">` öffnen Chrome,
   Keystead reagiert weiter, kein ANR. Zurück-Geste mit WebView-Historie
   (`pushState`): mit Listener kommt sie als `keystead:back` an, die
   Historie bleibt unberührt; ohne Listener geht die App in den
   Hintergrund, der Prozess lebt, der Tresor ist bei der Rückkehr offen.
   Bildvorschau des Anhangs erscheint (`data:image/png`). „Über Keystead“
   zeigt „Android · …“. Gradle: `storeFile` im Repository → Abbruch mit
   Meldung, außerhalb → Konfiguration läuft. Nicht geprüft: geteilter
   Bildschirm/Freiform (gleiche Fokus-Lage wie die Benachrichtigungsleiste),
   der Release-Build (R8) mit diesen Änderungen.

7. **Handy-Layout** (`WIP: mobile 1b - phone layout`, Vertrag:
   ARCHITECTURE „Mobile (Android)“ → „Phone layout“): dieselbe React-App,
   `data-layout="phone"` auf `<html>` bei `platform` android/ios oder
   Fenster ≤ 700 px (`src/lib/layout.mjs` + Node-Test
   `apps/desktop/tests/layout.test.mjs`, Hooks in `src/lib/phone.ts`, Stile
   nur unter dem Attribut in `src/styles/phone.css`). Einspaltig:
   Seitenleiste als Schublade (Menü-Knopf vor der Suche bzw. in der Leiste
   der Seiten, Scrim, schließt bei jeder Auswahl, Escape und Zurück), Detail
   über der Liste gestapelt (Zurück-Pfeil; die Liste behält ihre
   Scrollposition), Tippflächen ≥ 44 px, Kopierknöpfe der Liste immer
   sichtbar, Hover-Hintergründe der gemeinsamen Stylesheets in
   `@media (hover: hover)` (mit Maus unverändert), Dialoge unten in voller
   Breite, Menüs bleiben im Fenster, kein Autofokus auf Textfelder.
   **Zurück-Geste** (`keystead:back`): `lib/layers.ts` behandelt sie wie
   Escape (Dialog/Menü/Schublade zuerst), dann `useBackHandler` der
   Hauptansicht: Editor → Detail → Suche leeren → von Seite/Filter zu „Alle
   Elemente“ → sonst Android (App in den Hintergrund). **Nur lesen**
   (`readOnly`): kein Neu/Bearbeiten/Favorit-Schalter (stattdessen Chip
   „Favorit“)/Papierkorb-Aktionen/Ordner- und Tag-Verwaltung/Anhänge
   ändern/Generator/Import, kein Master-Passwort, Wiederherstellungsschlüssel,
   Tresor umbenennen/löschen, auf dem Entsperrbildschirm kein „Passwort
   vergessen?“/„Neuen Tresor erstellen“; Chip „Nur lesen“ in der Schublade;
   jede Schreibaktion in `MainScreen` kehrt zusätzlich früh zurück.
   **Nur Desktop** (Plattform): Browser-Integration, Import/Export,
   Erweitert, Infobereich-Schalter, „Beim Sperren des Computers sperren“,
   Website-Icons, HIBP-Karte, „Speichern unter …“, Update-Banner/-Prüfung
   (auch `pending_update` beim Start). „Über Keystead“: „Android · Daten im
   App-Speicher“ und **„Releases auf GitHub öffnen“** (Entscheidung dieses
   Laufs: die App bleibt **ohne `INTERNET`-Berechtigung**, also keine
   Update-Prüfung auf dem Handy; der Link öffnet den Browser, dafür braucht
   die App keine Berechtigung). Willkommen ohne Tresor: Erklärung plus
   markierter Platz (`data-slot="vault-source"`) für „Tresor vom PC holen“
   der nächsten Stufe (seit Punkt 8 steht dort „Tresor aus Cloud-Ordner
   holen“). **Android-Shell**: `MainActivity` polstert die
   Content-View um Statusleiste, Gestenleiste, Kamera-Aussparung und
   Tastatur (Insets-Listener, verbraucht die Insets) – die Webview sah sie
   nicht (`env()` lieferte nur die Aussparung, 0 für die Gestenleiste) und
   `adjustResize` wirkt bei Edge-to-Edge nicht; Fensterhintergrund =
   `--bg-app` hell/dunkel (`res/values*/themes.xml`, `colors.xml`);
   Guard-Test in `gui.rs`. Mock: `?platform=android` lehnt jedes
   Nicht-Handy-Kommando ab wie Tauri („Command … not found“, Warnung in der
   Konsole), `__keysteadMock.simulateBack()`.
   **Im Emulator geprüft** (MB_S26, Debug-APK x86_64, zweiter Test-Tresor
   „Handy-Demo“ mit 9 erfundenen Einträgen, Ordnern, Tags und TOTP per
   `run-as` – Passwort `demo`; „Handy-Test“ ist unverändert da):
   Kopfzeile unter der Statusleiste, Webview 360×724 CSS-px, mit offener
   Tastatur 449 px – das Passwortfeld bleibt sichtbar; kein Tastatur-Popup
   beim Öffnen; Entsperren per Tippen; Liste, Schublade, Detail (Aufdecken,
   2FA-Code kopieren, Toast), Einstellungen (nur Allgemein, Sicherheit,
   Über); echte Zurück-Taste: Schublade zu → Detail zu → von den
   Einstellungen zur Liste → an der Wurzel geht die App in den Hintergrund
   (Prozess lebt). Screenshots `phone-1b-*.png` im Scratchpad des Laufs.
   Auffällig: Androids eigene „Kopiert“-Blase (Android 13+) lag über dem
   Toast – Toasts sitzen auf dem Handy deshalb höher. **Nicht geprüft:**
   TalkBack (nicht eingeschaltet); `uiautomator dump` zeigte die per echtem
   Tippen geöffnete Schublade nicht, obwohl Chromiums Accessibility-Baum
   (DevTools) sie enthält und eine per Skript geöffnete auch im
   Android-Baum erscheint – vermutlich Chromes automatisches Abschalten der
   Accessibility bei Touch-Eingaben ohne Screenreader; mit TalkBack
   gegenprüfen. Querformat, Tablets, iOS.

8. **Cloud-Ordner-Sync, Handy-Seite** (Stufe 2a, `WIP: mobile 2a - folder
   sync`; Vertrag: ARCHITECTURE „Mobile (Android)“ → „Cloud-folder sync
   (phone)“): Das Handy verknüpft **einen Ordner** (nicht eine Datei) der
   eigenen Cloud über den System-Ordnerdialog (`ACTION_OPEN_DOCUMENT_TREE`,
   Nextcloud/OneDrive-App als DocumentsProvider) mit dauerhafter
   **Lese**-Freigabe – so kommen `<id>.keystead` **und** der Anhang-Ordner
   `<id>.keystead.attachments/` mit (die offene Frage zu den Anhängen ist
   damit gelöst). Nur Kopieren nach innen, nie zurück.
   * **Kotlin-Plugin** `KeysteadFolderPlugin.kt` in `gen/android`
     (`pickFolder`, `releaseFolder`, `listChildren`, `copyFile`;
     Provider-Arbeit auf eigenem Thread, Kopien nur nach
     `<app>/sync/incoming/`, kein Schreibzugriff auf den Ordner), aus Rust
     registriert als Plugin `keystead-folder` (`src/mobile/sync.rs`) – die
     Webview darf es nicht aufrufen (keine Capability, Tauri prüft die ACL
     für jedes `plugin:`-Kommando). Statt Base64 kopiert das Plugin die
     Dateien in einen Eingangsordner, Rust liest, prüft und löscht sie dort
     (Anhänge bis 20 MiB ohne JNI-Riesenstrings).
   * **Engine** `src/folder_sync.rs` (plattformneutral, Tests laufen auf dem
     PC): Tresordatei ≤ 64 MiB, Name `<id>.keystead` passend zur ID im
     Header, `VaultFile::parse` vor jedem Schreiben; Entscheidung
     `keystead_core::sync::decide_copy_in` (rein, getestet): unbekannt →
     neu, höhere Revision → atomar ersetzen, gleich → nichts, niedriger →
     Handy behält seine („Kopie am PC ist älter“), anderer Tresor an der
     Stelle → nie anfassen. Anhänge: fehlende Blobs (bzw. andere Größe)
     werden **vor** dem Ersetzen der Tresordatei gespeichert; nur `<id>.bin`
     mit Blob-Form (`attachments::looks_like_blob`). Offener Tresor: Datei
     unter dem State-Lock ersetzen und `reload_if_changed` →
     `vault://changed`; neues Master-Passwort → Sperre mit neuem Grund
     `keyChanged` (Toast „am PC geändert“); ein geändertes KDF-Salz markiert
     die Datei `passwordChanged` → der Entsperrbildschirm erklärt ein
     „falsches Passwort“.
   * **Wann**: beim Start, bei `Resumed` (höchstens alle 60 s, eigener
     Thread), nach dem Verknüpfen und auf „Jetzt synchronisieren“. Zustand
     in `<data>/sync/link.json` (Ordner-URI, Name, Zeiten, letzter Fehler,
     Ergebnis je Datei – keine Geheimnisse). Kommandos (nur Handy):
     `folder_status`, `link_folder`, `sync_now`, `unlink_folder`; Event
     `sync://status`.
   * **UI**: Willkommen (Platz `data-slot="vault-source"`): drei Schritte
     (PC-Einstellung „Kopie im Cloud-Ordner aktuell halten“, Cloud-App,
     Ordner wählen) + „Cloud-Ordner wählen“; verknüpft ohne Tresor: Hinweis,
     Ergebnisliste, „Jetzt synchronisieren“/„Anderen Ordner wählen“. Kommt
     ein Tresor an, wechselt die App zum Entsperren. Entsperren: Statuszeile
     (zuletzt synchronisiert + Knopf; Ordner verloren → „Ordner neu wählen“;
     nicht verbunden → „Verbinden“ – das ist auch der Weg zu weiteren
     Tresoren: sie liegen einfach im selben Ordner). Einstellungen →
     „Synchronisierung“ (nur Handy): Ordner, letzte Synchronisierung, Tresore
     im Ordner mit Ergebnis, „Jetzt synchronisieren“, „Ordner ändern“,
     „Verbindung trennen“ (mit Rückfrage; Kopien bleiben). Mock:
     `?platform=android` (+ `?mock=empty` / `?sync=linked`),
     `__keysteadMock.simulatePcSave()`, `simulatePcPasswordChange()` (neues
     Passwort `demo2`), `simulateFolderLost()`.
   * **Entscheidung dieses Laufs** (für den Besitzer): Die Handy-App bleibt
     **ohne `INTERNET`-Berechtigung** – keine Update-Prüfung auf Android,
     auch nicht über ein Kotlin-Plugin (E6 sah das für Stufe 2 vor);
     „Über Keystead“ bietet weiter „Releases auf GitHub öffnen“ (der Browser
     öffnet sich, keine Berechtigung nötig).
   **Im Emulator geprüft** (MB_S26, Debug-APK x86_64, Test-Tresor
   „Cloud-Test“ – Passwort `demo`, danach `demo2` – mit PNG-Anhang am PC
   erzeugt und nach `/sdcard/Download/KeysteadSync/` gelegt; „Handy-Test“
   und „Handy-Demo“ bleiben unverändert): Entsperren ohne Verknüpfung zeigt
   „Kein Cloud-Ordner verbunden · Verbinden“ → System-Dialog → Download →
   KeysteadSync → „Diesen Ordner verwenden“ → „Zulassen“ → Tresor und
   Anhang kopiert (`link.json`: `imported`, 1 Anhang), Bildvorschau des
   Anhangs funktioniert. Neue Revision am PC, App kurz verlassen und zurück
   → automatischer Sync lädt den offenen Tresor neu (neuer Eintrag
   sichtbar). Master-Passwort am PC geändert → „Jetzt synchronisieren“ →
   Sperre mit Toast; altes Passwort → Hinweis „am PC geändert“, neues
   entsperrt. Ordner verschoben → „Keystead kann den Cloud-Ordner nicht
   mehr lesen“ + „Ordner neu wählen“; zurückgeschoben und App beendet
   (`force-stop`) → der Start-Sync liest mit der dauerhaften Freigabe, der
   Fehler ist weg. „Verbindung trennen“ → `link.json` weg, Freigabe
   zurückgegeben, Tresore bleiben. Dialog abbrechen → nichts ändert sich.
   Screenshots `phone-2a-*.png` im Scratchpad. **Nicht geprüft:** echte
   Nextcloud/OneDrive-Apps (das Emulator-Image hat keinen Play Store – nur
   der eingebaute Speicher-Provider), das Entziehen der Freigabe über die
   Android-Einstellungen, Querformat, der R8-Release-Build mit dem Plugin
   (die Consumer-ProGuard-Regeln von tauri-android behalten
   `@TauriPlugin`/`@InvokeArg`-Klassen).
   **Bekannt:** Der Ordnerdialog ist eine andere Activity – mit „Sperren im
   Hintergrund: Sofort“ sperrt ein offener Tresor beim Ordnerwechsel in den
   Einstellungen (Verknüpfen und Sync laufen trotzdem zu Ende). Der Toast
   „Synchronisiert …“ geht verloren, wenn derselbe Sync den Tresor wegen
   `keyChanged` sperrt (die Seite lädt neu; der Sperr-Toast bleibt).
   Verknüpft man einen anderen Ordner, bleiben die Tresore des alten auf dem
   Handy (ohne „nicht mehr im Ordner“-Eintrag).

9. **Cloud-Ordner-Sync, PC-Seite** (Stufe 2a, E7, `WIP: mobile 2a - desktop
   mirror`; Vertrag: ARCHITECTURE „Cloud-folder mirror (desktop) and phone
   link“): neue Einstellung `mirrorFolder` – **„Kopie im Cloud-Ordner aktuell
   halten“** unter Einstellungen → **Handy** (neuer Abschnitt, nur Desktop):
   Schalter → Ordnerdialog (`open({ directory: true })` mit der vorhandenen
   Berechtigung `dialog:allow-open`; abgebrochen → bleibt aus), Ordner mit
   „Ordner ändern“, Status (zuletzt aktualisiert bzw. der Fehler), drei
   Schritte zum Handy (Ordner im Nextcloud-/OneDrive-Ordner, Cloud-App am
   Handy, Ordner in der Handy-App verbinden – mit „Releases auf GitHub
   öffnen“) und was der Cloud-Anbieter sieht.
   * **Engine** `src-tauri/src/mirror.rs` (`#[cfg(desktop)]`, eigener Thread
     `keystead-mirror`): ein Auftrag nach jedem erfolgreichen Speichern
     (`Core::mutate_with` – UI, Erweiterung, Icon-Abruf, Import, Umbenennen,
     Master-Passwort, Wiederherstellungsschlüssel), beim Öffnen eines Tresors
     (`install_vault_since`, holt auch nach, was die TUI oder ein früherer
     Start geändert hat), wenn der Monitor die Änderung eines anderen
     Prozesses übernimmt (auch bei `KeyChanged`) und beim Setzen des Ordners;
     `delete_vault` entfernt die Kopie (nur `<id>.keystead` mit dieser ID im
     Kopf und die `<id>.bin` des Anhang-Ordners). Ein Durchgang:
     Tresordatei lesen und prüfen → Blobs des Datenordners listen →
     fehlende bzw. andere Blobs kopieren → Tresordatei per `write_atomic`
     (die Bytes wie auf der Platte, nichts wird entschlüsselt) → **erst
     danach** Blobs entfernen, die der Datenordner nicht mehr hat. Gleiche
     Revision → nur die Blobs (kein unnötiger Upload); höhere Revision im
     Ordner → `unsupported:mirror_newer`, nichts wird angefasst. Nie `.bak`,
     `.lock` oder Exporte.
   * **Prüfungen** (`check_folder`): ein Ordner im Datenordner oder ein
     Keystead-`vaults`-Ordner (heißt `vaults` und hat `settings.json` daneben,
     oder enthält `*.keystead.bak`/`.lock`, z. B. der eines portablen Sticks)
     → `invalid_input:mirror_folder_data_dir`; fehlt er →
     `unsupported:mirror_folder_missing` (wird nie angelegt). `save_settings`
     prüft nur einen **geänderten** Ordner (ein gerade nicht erreichbares
     Laufwerk blockiert sonst das Speichern des Designs), jeder Durchgang
     prüft erneut.
   * **Fehler blockieren das Speichern nie**: je Code einmal geloggt, Event
     `mirror://status` (dazu das Kommando `mirror_status`), ein Toast je
     **neuem** Fehler („Kopie im Cloud-Ordner nicht aktualisiert: …“, nicht
     nach einem Neuladen der Seite wiederholt), der nächste Speichervorgang
     versucht es erneut. Beim Beenden wartet die App höchstens 3 s auf offene
     Kopien.
   * **Texte** (Doku-Pflicht aus BLOCK5-DESIGN): „Deine Daten verlassen nie
     dieses Gerät“ ist in Willkommen („Lokal & offline“) und „Über Keystead“
     ersetzt (de/en: „Deine Daten bleiben verschlüsselt bei dir – kein
     Keystead-Server, kein Konto …“); README de/en: Einleitung, Funktion
     „Aufs Handy“, Schritte PC → Cloud-App → Handy, was der Anbieter sieht
     (verschlüsselte Daten, Dateinamen = Tresor-IDs, Klartext-Kopf mit
     Tresorname/Revision/Zeiten), Datenorte, Sicherheit; Release-Notes-Zeile
     in `build.yml`. ARCHITECTURE: neuer Abschnitt, Settings, Kommandotabelle
     (`mirror_status`), Events, Datenorte, Mock, Intro.
   * **Mock**: `?mirror=on` (Ordner schon gesetzt), der Ordnerdialog liefert
     `C:\Users\Demo\Nextcloud\Keystead`, jede Änderung „kopiert“ nach
     ~0,4 s, `__keysteadMock.simulateMirrorFolderLost(lost?)`.
   * **Tests**: 11 neue Rust-Tests in `mirror.rs` (Tresordatei und Anhänge
     byte-genau, keine Hilfsdateien im Ordner, veraltete Blobs entfernt,
     fremde Dateien bleiben, ein nicht schreibbarer Blob hält die alte
     Tresordatei, fehlender Ordner einmal gemeldet und danach wieder heil,
     Datenordner/`vaults` verweigert, neuere Kopie nie ersetzt, Löschen
     entfernt nur die eigene Kopie, Ordnerwechsel, Worker-Thread samt Warten
     beim Beenden, und ein **Vertragstest**: das `folder_sync` des Handys
     übernimmt, was der PC geschrieben hat – Import samt Anhang, dann die
     neue Revision); Core-Test für `mirrorFolder` (nachsichtig, leer = aus).
   **Im Browser geprüft** (Mock, `npm run dev`): Abschnitt „Handy“ mit
   Schalter, Ordner, Status, Schritten und Datenschutz-Hinweis; Fehler →
   genau ein Toast, Status zeigt den Fehler, danach wieder „Zuletzt
   aktualisiert“; aus/an mit Ordnerdialog; mit `?platform=android` kein
   Abschnitt „Handy“ und kein Aufruf von `mirror_status`.
   **Entscheidung dieses Laufs** (für den Besitzer): die Handy-App bleibt
   **ohne `INTERNET`-Berechtigung** – keine Update-Prüfung auf Android;
   „Über Keystead“ bietet „Releases auf GitHub öffnen“ (der Browser öffnet
   sich, keine Berechtigung nötig); das Hauptmanifest bleibt ohne jede
   Berechtigung.
   **So umgesetzt, bitte bestätigen:** Nur Tresore, die in der App geöffnet
   werden, kommen in den Ordner (nicht von selbst alle im Datenordner).
   Löschen eines Tresors entfernt auch seine Kopie im Ordner (das Handy
   behält seine, Status „nicht mehr im Ordner“). Ausschalten oder ein
   Ordnerwechsel lässt die bisherigen Kopien liegen.
   **Nicht geprüft:** mit einer echten Nextcloud-/OneDrive-App am PC (Tests
   und Mock nutzen lokale Ordner) und Ende-zu-Ende echte Desktop-App →
   Emulator (der Vertragstest deckt Format und Reihenfolge ab, die
   Handy-Seite wurde in Punkt 8 im Emulator geprüft). Eine Änderung, die die
   TUI an einem Tresor macht, den die App gerade nicht offen hat, kommt erst
   beim nächsten Öffnen in der App in den Ordner.

10. **Entsperren per Fingerabdruck** (Stufe 1b, E5, `WIP: mobile 1b -
    fingerprint unlock`; Vertrag: ARCHITECTURE „Mobile (Android)“ →
    „Fingerprint unlock (phone)“): Opt-in unter Einstellungen → Sicherheit →
    **„Mit Fingerabdruck entsperren“** (nur Handy, für den offenen Tresor),
    Standard aus, **kein PIN/Muster-Ersatz** (`allowDeviceCredential =
    false`).
    * **Plugin geprüft** (Quellen von `tauri-plugin-biometric` 2.5.0 in der
      Cargo-Registry gelesen): `biometric_cipher` verschlüsselt/entschlüsselt
      mit einem AES-256-GCM-Schlüssel im Android-Keystore
      (`setUserAuthenticationRequired(true)` ohne Gültigkeitsdauer → jede
      Nutzung braucht einen **starken** Fingerabdruck über `BiometricPrompt`
      mit `CryptoObject`; ein neu eingerichteter Fingerabdruck oder eine
      entfernte Displaysperre machen ihn ungültig). Damit gilt E5 (a): das
      offizielle Plugin, nur aus Rust gerufen (keine `biometric:`-Berechtigung
      für die Webview, Guard-Test), nur unter `cfg(target_os = "android")`.
      Was es **nicht** kann (für eine spätere Härtung mit eigenem
      Kotlin-Plugin, E5 b – z. B. zusammen mit Autofill): StrongBox,
      `setUnlockedDeviceRequired`, ein eigener Schlüssel-Alias; es nimmt und
      liefert Text, deshalb läuft der KEK als Base64 über JSON/JNI in
      Kotlin-Strings und als Intent-Extra in die Plugin-Activity (über
      Androids Activity-Manager) – nicht löschbar, aber nie auf der Platte,
      nie in der Webview.
    * **Gespeichert**: `<data>/device-unlock/<vault-id>.json` mit dem vom
      Keystore versiegelten `keystead-device-unlock:1:<id>:<KEK>` (die ID
      bindet den KEK an seinen Tresor) und dem KDF-Salz des Tresorkopfs
      (neu: `UnlockedVault::kdf_salt`, Core-Test). Entsperren: Salz prüfen →
      Prompt → KEK → `unlock_with_master_kek` → `install_vault_since`.
    * **Zurückgesetzt** (Blob gelöscht, Fehler
      `unsupported:device_unlock_invalid`, Hinweis auf dem Entsperrbildschirm,
      nach dem nächsten Passwort-Entsperren das Angebot „Fingerabdruck wieder
      einrichten?“): anderes Salz in der Tresordatei (Master-Passwort am PC
      geändert – geprüft nach jeder Sync-Kopie, bei `KeyChanged` im Monitor,
      im Status und vor jedem Prompt), Keystore-Schlüssel ungültig (neuer
      Fingerabdruck), beschädigter/fremder Blob, KEK öffnet den Tresor nicht.
      Abbrechen, nicht erkannter Finger und Sperre des Sensors behalten ihn.
      Ein gelöschter Tresor verliert seinen Blob. Der Wiederherstellungsweg
      existiert auf dem Handy nicht (am PC setzt er ein neues Passwort →
      neues Salz → zurückgesetzt).
    * **Hintergrund-Sperre**: der Prompt ist eine eigene Activity und
      pausiert `MainActivity`; solange der eigene Prompt offen ist (max.
      120 s) und 2 s danach startet das kein Hintergrund-Timer
      (`monitor::prompt_covers_pause`, getestet). Verlässt man die App aus
      dem Prompt heraus, läuft der Timer ab dessen Schließen.
    * **UI**: Entsperrbildschirm mit „Mit Fingerabdruck entsperren“ und
      automatischem Prompt (einmal je Entsperrbildschirm, sobald die App
      sichtbar ist – beim Start und bei der Rückkehr nach der
      Hintergrund-Sperre; **nicht** nach „Sperren“ von Hand); Schließen des
      Prompts ist kein Fehler. Texte de/en (Du-Form), Prompt-Texte aus der UI.
    * **Mock**: `?platform=android&fingerprint=on` (bzw. `none` /
      `notEnrolled`), `__keysteadMock.setFingerprintResult("cancel" | "fail" |
      "lockout")`, `simulateNewFingerprint()`, `simulatePcPasswordChange()`
      setzt die Einrichtung des Tresors zurück.
    * **Tests**: 10 Rust-Tests in `device_unlock.rs` (Blob-Dateien inkl.
      manipulierter/fremder/beschädigter Blobs, Bindung an die Tresor-ID,
      Einrichten + Entsperren, abgebrochener Prompt behält alles, neuer
      Fingerabdruck/manipulierte Daten/falscher KEK setzen zurück, am PC
      geändertes Passwort ohne Prompt, Ausschalten, gelöschter Tresor,
      Sperre während des Prompts, Einordnung der Plugin-Antworten), dazu
      `folder_sync` (Sync mit neuem Passwort löscht den Blob), `monitor`
      (Prompt-Fenster), `commands` (`save_settings` ändert `deviceUnlock`
      nicht), Core-Test für `kdf_salt`, Guard-Tests (Kommandoliste,
      keine `biometric:`-Berechtigung).
    **Im Emulator geprüft** (MB_S26, API 36, Debug-APK x86_64, Test-Tresor
    „Handy-Test“, Passwort `demo`): Displaysperre per `locksettings set-pin
    1234`, Fingerabdruck über `am start -a android.settings.FINGERPRINT_ENROLL`
    + PIN + `adb -e emu finger touch 1` (automatisierbar, ~6 Berührungen);
    Einstellungen → Sicherheit → Schalter → System-Prompt „Fingerabdruck
    einrichten“ → Finger → Toast, Blob liegt in `device-unlock/` (Salz und
    versiegelter Text, kein KEK im Klartext), `deviceUnlock: true`; `force-stop` + Start →
    Prompt öffnet sich von selbst → Finger → Tresor offen; „Sperren“ von
    Hand → kein Prompt, Knopf da → Knopf → Prompt → Abbrechen ohne
    Fehlermeldung; Ausschalten löscht Blob und Ordner; mit „Sperren im
    Hintergrund: Sofort“ bleibt der Tresor beim Einrichten (Prompt 5 s
    offen) offen, Home → gesperrt, zurück → Prompt → Finger → offen; zweiten
    Fingerabdruck eingerichtet → zurück in Keystead → Hinweis „…
    zurückgesetzt“, Blob weg → Passwort → „Fingerabdruck wieder
    einrichten?“ → Einrichten → Finger 2 → wieder aktiv. Screenshots
    `phone-1b-bio-*.png` im Scratchpad. Danach „Sperren im Hintergrund“
    wieder 1 min, Fingerabdruck an (PIN des Emulators: 1234).
    **Gefunden und behoben**: nach „Sperren“ von Hand öffnete sich der
    Prompt doch (die Notiz wurde vom Entsperrbildschirm vor dem Neuladen der
    Seite verbraucht) – jetzt trägt sie die Seitenladung, die sie schrieb.
    **Nicht geprüft**: ein echtes Gerät (Sensor, StrongBox-lose Geräte mit
    nur schwacher Gesichtserkennung), Android 10, der R8-Release-Build mit
    dem Plugin (seine Activity steht im Manifest, R8 behält sie), ein am PC
    geändertes Passwort Ende-zu-Ende (Unit-Tests decken es ab), TalkBack.
    **Auffällig**: der System-Prompt zeigt das Launcher-Icon der App – das
    ist noch Tauris Standard-Icon (`gen/android/app/src/main/res/mipmap-*`),
    nicht das Keystead-Logo. Während des Tests kamen zusätzliche Eingaben
    auf den Emulator, die nicht von mir stammten (Ordnerdialog geöffnet,
    Zurück-Wischen, Theme auf Dunkel) – ich habe jeden Schritt per Screenshot
    gegengeprüft.

11. **Review-Fixes 1b/2a** (`WIP: mobile 1b/2a - review fixes`; nach dem
    PC-Reset aus den Transkripten rekonstruiert und am 2026-10-22 fertig
    gemacht). Die 12 Funde des Reviews: Kopien aus dem Cloud-Ordner sind
    „auf Probe“, bis sie am Handy aufgehen (`folder_sync::Trial`,
    `UnlockedVault::check_copy`, `unlock_copy`); Größenlimit 64 MiB auch im
    PC-Spiegel, Byte-Vergleich bei gleicher Revision, Wiederholung
    fehlgeschlagener Löschungen; Klartext-KEK im Biometric-Plugin wird
    überschrieben; Start-Sync-Race im Willkommensbildschirm; Mock mit
    Auto-Sync; README/Release-Notes: OneDrive/Nextcloud am Handy ungeprüft;
    `cfg(target_os = "android")` statt `cfg(mobile)`; CLAUDE.md und
    ARCHITECTURE (Crate-API). Dazu aus einem zweiten Review: eine Kopie auf
    Probe setzt die Fingerabdruck-Einrichtung nicht mehr zurück
    (`device_unlock_needs_password`, Rücksetzen erst nach dem Öffnen mit
    dem Passwort), eine gefälschte Schlüsselhülle mit gleichem Salz wird
    über die behaltene Kopie erkannt (`kept_copy_opens`), und die Sperre
    einer abgelehnten Kopie wird vor dem Speichern noch einmal geprüft.
    **Geprüft** (Windows): fmt, clippy `-D warnings`, `cargo test
    --workspace`, `node --test` (70/70), `npm run build`, `cargo clippy -p
    keystead-core -p keystead-desktop --target aarch64-linux-android -D
    warnings`, Debug-APK x86_64.
    **Im Emulator geprüft** (2026-10-22, neu angelegtes AVD `MB_S26`:
    Pixel-9-Profil, API 36 google_apis x86_64, Sprache Englisch; Test-Tresor
    „Cloud-Test“, Passwort `demo2`, mit einem Hilfsprogramm über
    `keystead-core` erzeugt, Fälschungen per Header-Änderung): Willkommen →
    Ordner verbinden → Import → Entsperrbildschirm erscheint von selbst;
    Passwort → Kopie bestätigt (`sync/trial/` leer). Gefälschte Revision
    (50) bei gesperrtem Tresor → auf Probe, behaltene Rev. 3 → Passwort →
    „the previous copy is back“, Rev. 50 `rejected`. Gefälschte
    Schlüsselhülle bei gleichem Salz (60): falsches Passwort bleibt falsch
    (nichts ändert sich), richtiges öffnet die behaltene Kopie, Rev. 60
    `rejected`, `sync/probe` wieder weg. Echte Rev. 4 bei offenem Tresor →
    sofort in der Liste, kein Probe-Eintrag. Fingerabdruck eingerichtet
    (Prompt, Blob, kein Log „may not be cleared“ → Scrub des Plugins wirkt),
    Neustart → Prompt von selbst → Finger → offen. Gefälschte Schlüsselhülle
    (70) + Finger → behaltene Kopie offen, Einrichtung bleibt. Gefälschtes
    Salz (80) → Hinweis `device_unlock_needs_password`, Einrichtung bleibt;
    das Passwort öffnet diese Kopie nicht („am PC geändert“ – bekannte
    Grenze); die nächste echte Speicherung des PCs (Rev. 5) → „Jetzt
    synchronisieren“ → Finger → offen, bestätigt, Einrichtung weiter da.
    Keine Panik im Log. **Nicht geprüft**: Release-APK (R8), echtes Gerät,
    echte Nextcloud-/OneDrive-App, PC-Spiegel gegen einen echten
    Cloud-Ordner. **Auffällig**: Einstellungen → Synchronisierung zeigt
    nach einer beim Entsperren abgelehnten Kopie bis zum nächsten Sync
    weiter „Updated“ (das Ergebnis des Syncs, nicht des Entsperrens).

12. **Beta zum Testen am Handy** (2026-10-23, Branch `claude/beta-phone`,
    auf Wunsch des Besitzers): `claude/mobile-android` mit `claude/generator`
    und `claude/releases-link` (PR #13) zusammengeführt und mit `[release]`
    als Beta veröffentlicht (APK + Windows + Erweiterung). Konflikte:
    Einstellungen (Spiegel/Fingerabdruck und Generator-Vorlagen – Speichern
    über `change_settings`, `from_the_page` behält `deviceUnlock` und die
    Vorlagen), Befehlsliste (`#[cfg(desktop)]` für die Generator-Befehle),
    Einstellungsseite (Releases-Knopf: Handy eigener, PC „Manuell
    herunterladen“), Doku. Geprüft: fmt, clippy (Windows + aarch64-Android),
    `cargo test --workspace`, `node --test` (95/95), `tsc`, `npm run build`.
    `main` und die drei Feature-Branches sind unverändert; PR #13 ist
    weiterhin offen.

### Stufe 2b – Bearbeiten am Handy und Zwei-Wege-Sync (2026-10-23)

Auf `main` (Commits `a3cbe41` … `5bbf5b6`, dazu die Re-Review-Fixes
`Mobile 2b: re-review fixes` und diese Doku; alle `[skip ci]`, nichts
veröffentlicht). Vertrag: `ARCHITECTURE.md` – „Cloud-folder sync (phone)“,
„Cloud-folder mirror (desktop) and phone link“, „Sync conflicts“ und unter
„Vault file format“ „Sync proof“ und „Sync decision rule“. Entscheidungen
und Abweichungen vom Entwurf: `BLOCK5-DESIGN.md`, „Stufe 2b“ und E4, E11,
E14–E16.

**Was fertig ist:**
* **Bearbeiten am Handy**: Einträge anlegen/ändern/Papierkorb/wiederherstellen/
  endgültig löschen, Favoriten, Ordner, Tags, Tresor umbenennen und neu
  anlegen (auch ohne verbundenen Ordner – dann `localOnly`, geschrieben,
  sobald ein beschreibbarer Ordner verbunden ist). Anhänge nur ansehen;
  Master-Passwort, Wiederherstellungsschlüssel, Tresor löschen,
  Import/Export bleiben am PC.
* **Zwei-Wege-Sync**: Das Handy schreibt jede Änderung 3 s später (beim
  Verlassen der App sofort) als `<id>.keystead` in den Ordner, liest sie
  zurück und vergleicht die Bytes; der PC-Spiegel zieht Handy-Stände
  (offener Tresor: geprüft und neu geladen; gesperrt: „auf Probe“, geprüft
  beim Entsperren). Entscheidung auf beiden Seiten mit derselben Regel
  (`keystead_core::sync::decide`): Basis je Tresor und Ordner
  (`sync/base/`), Digest jeder Schreibung, **`syncProof`** (authentifizierte
  Herkunft im Dateikopf, HMAC unter einem Schlüssel aus dem
  Tresorschlüssel, bis zu 512 Vorgänger) – eine höhere Revision allein
  ersetzt nie etwas.
* **Konflikte**: beide Seiten geändert (oder nichts beweist die Abstammung)
  → nichts wird überschrieben, Dialog am Handy und am PC („Stand vom PC
  übernehmen“ / „Stand vom Handy behalten“ / „Später“; mit Anhangszahlen;
  mit anderem Master-Passwort nur „vom PC übernehmen“). Die verlierende
  Seite bleibt in `<data>/conflicts/` (mit Blobs).
* **Konfliktkopien im Ordner**: das Handy legt die verlierende Seite
  zusätzlich als `<id>.keystead.conflict-<Zeit>-phone` in den Cloud-Ordner
  (nur anlegen, nie überschreiben; bei nicht beschreibbarem Ordner wartet
  sie in `sync/outbox.json`); der PC listet sie unter Einstellungen → Handy
  und bietet „Wiederherstellen“ (über den Import, ohne Anhänge) und
  „Ausblenden“.
* **Angebote am PC**: ein Tresor im Ordner, den der PC nicht hat (am Handy
  angelegt), wird angeboten („Übernehmen“ / „Nicht übernehmen“), nie still
  übernommen.
* **Schreibfreigabe**: Links aus 2a dürfen nur lesen – Hinweis „Änderungen
  kommen noch nicht zum PC“ mit „Ordner erneut wählen“.
* **Re-Review-Fixes** (nach `5bbf5b6`): das Handy nimmt eine Kopie mit
  anderem Master-Passwort nur noch über einen Stand ohne eigene Änderungen
  (die Basis) auf Probe, sonst Konflikt wie am PC; eine beim Entsperren
  beiseitegelegte Handy-Kopie geht zusätzlich in den Ordner, und die App
  sagt es (`sync://notice`, Toast); eine Kopie auf Probe mit fremdem Salz
  sperrt niemanden aus (das bisherige Passwort bzw. der Fingerabdruck öffnet
  die behaltene Kopie, die Ordnerkopie wird ein Konflikt, Toast);
  veraltete Probe-Einträge nach einem Absturz werden erkannt und
  aufgeräumt; `syncProof` bis 512 Vorgänger, Grenze vor dem Kopieren
  geprüft; Blobs einer Konfliktkopie begrenzt (10 000 Dateien / ~2 GiB,
  sonst `sync_conflict_blobs_too_many`). Blobs der Konfliktkopie kommen
  bewusst **nicht** in den Ordner (der Import trägt keine Anhänge – in
  ARCHITECTURE und im Dialogtext dokumentiert).

**Verifiziert:**
* Unit-Tests (Stand nach den Re-Review-Fixes, 2026-10-23): `cargo test -p
  keystead-core` 241 grün (1 ignoriert), `-p keystead-desktop --lib` 244
  grün (4 ignoriert), `-p keystead-tui` 68 grün, `node --test` 99 grün;
  fmt, clippy `-D warnings` (Windows und aarch64-Android), `tsc`, `npm run
  build`.
* **Emulator-Lauf am 2026-10-23** (AVD `MB_S26`, Debug-APK x86_64, Ordner
  per `adb push` statt Cloud-App): Speichern am Handy scheiterte zuerst mit
  „try_lock() not supported“ – Android hat in `std` keine Dateisperren;
  behoben (`6e3d51b`: auf Android ohne Sperre, nur die App erreicht ihren
  Datenordner, Schreiben unter der Zustandssperre). Danach: Eintrag am Handy
  anlegen → in den Ordner geschrieben; Änderung am PC → am Handy
  übernommen; beide Seiten geändert → Konfliktdialog → aufgelöst;
  gesperrt gezogene Kopie → beim Entsperren geprüft und bestätigt.

**Nicht verifiziert:**
* ein echtes Handy; die echte Nextcloud- oder OneDrive-App als
  Ordner-Anbieter (Schreibfreigabe, Upload-Verhalten, Konfliktkopien der
  Cloud-App);
* die echte PC-App Ende-zu-Ende mit dem Desktop-Spiegel gegen dasselbe
  Handy (der PC-Teil ist nur per Unit-Tests geprüft);
* die Re-Review-Fixes im Emulator (nur Unit-Tests).
* **Wichtig für Nutzer:** Clients 2.0.x synchronisieren weiter nach der
  alten Regel (der PC-Spiegel überschreibt nie eine höhere Revision, zieht
  aber nichts; ein 2.0.x-PC behält den `syncProof` nur bis zu seinem
  nächsten Speichern) – **beide Geräte aktualisieren**, zuerst den PC.

### Stufe 2c – Abgleich über einen WebDAV-Server (2026-10-23/24)

Wunsch des Besitzers: Abgleich für jeden, viele Anbieter, über WLAN und
mobile Daten, ohne Cloud-App (BLOCK5-DESIGN E6 revidiert, E17–E22). Vertrag:
ARCHITECTURE „Remote backends“, „Server sync (WebDAV)“, „Server
credentials“, „Network (stage 2c)“. Commits `a37d3e6` (I/O-Schicht,
WebDAV-Client), `622f821` (Zugangsdaten, Verdrahtung Handy/PC, Manifest),
`1e9ec38` (Oberfläche, Mock, Texte), `d167555` (Review-Fixes, Doku) und der
Abschluss-Commit danach.

**Was fertig ist:**
* **WebDAV auf beiden Seiten**, unter den unveränderten Engines
  (Entscheidungsregel, `syncProof`, Probe, Konflikte): Handy
  `link_webdav` (statt oder anstelle des Cloud-Ordners), PC
  `set_sync_server` / `clear_sync_server` (eine Methode je PC: Ordner
  **oder** Server). Gleiches Layout wie der Ordner – gemischt geht (PC über
  den Nextcloud-Ordner, Handy per WebDAV).
* **Eigener Client** (reqwest, eigene kleine Runtime): PROPFIND mit
  Grenzen, GET/PUT mit `If-Match`/`If-None-Match`, MKCOL, DELETE; nur
  https (Debug: auch http zu localhost/10.0.2.2); keine Weiterleitungen;
  Obergrenze je Anfrage (120 s + 16 KiB/s). **TLS**: System-Vertrauen oder
  genau ein bestätigtes Zertifikat (Pin, SHA-256), Wechsel → erneut fragen.
* **Passwort** (`credentials.rs`): Windows DPAPI, Android eigener
  Keystore-Schlüssel (`KeysteadSecretPlugin.kt`), Linux/macOS nur im
  Speicher; nie in `settings.json`/`link.json`/Log/Oberfläche.
* **Wann**: Handy wie beim Ordner plus Pause nach Serverfehlern (1/2/5/15
  min) und „Nur über WLAN synchronisieren“ (Standard aus); PC alle 60 s
  plus Fokus/Entsperren, gleiche Pause.
* **Oberfläche**: Formular `WebDavForm.tsx` (Testen, Zertifikat vertrauen,
  Ordner anlegen, vorgeschlagene Adresse); Handy: Einstellungen →
  Synchronisierung und Willkommensbildschirm „Mit Server verbinden
  (WebDAV)“; PC: Einstellungen → Synchronisierung „Abgleich über“ Kein
  Abgleich / Cloud-Ordner / WebDAV-Server (seit 2d auch Dropbox und Google
  Drive, sobald eingebaut; sonst „bald“).
* **Android**: Manifest genau `INTERNET` + `ACCESS_NETWORK_STATE`,
  `network_security_config.xml` ohne Klartext; das APK-Gate in CI ist jetzt
  eine Positivliste (`ANDROID_PERMISSIONS`: dazu die zwei
  Fingerabdruck-Rechte und die Empfänger-Berechtigung von androidx).
* **Unabhängiges Review** (Sicherheit, feindlicher Server) – behoben: ein
  feindlicher Server konnte vorhandene Anhänge über eine andere Größe
  ersetzen (jetzt: ein intakter Anhang wird nie ersetzt, Handy und PC);
  Aufträge des PC-Spiegels gingen verloren, wenn kein Server-Zugang da war;
  eine veraltete Seite konnte die Server-Wahl rückgängig machen; ein
  tröpfelnder Server konnte Abgleich und Trennen endlos blockieren;
  „Ordner anlegen“ scheiterte an 201-Antworten mit Text (rclone, Apache);
  die CAS-Probe schrieb bei jedem Abgleich; Weiterleitungsvorschlag nur
  bei gleichem Ursprung; Keystore-Fehler beim Versiegeln blockiert das
  Verbinden nicht mehr (dann nur im Speicher); VPN über WLAN zählt als WLAN.
  **Nachgezogen (2026-10-29):** der PC liest bei einem Server ohne
  `If-Match` (rclone) direkt vor dem Schreiben noch einmal nach; ein
  gelöschter Server-Ordner meldet „Ordner fehlt“; das Backoff-Rennen nach
  einem Serverwechsel ist weg (Epoche, Start-über-Flag vor den
  Einstellungen gelesen). **Bewusst offen:** der Schlüssel `webdav:<URL>`
  enthält den Benutzer nicht (eine Änderung würde bestehende Verbindungen
  und Basen ungültig machen; der `syncProof` verhindert falsches Ziehen).

**Verifiziert (2026-10-24):**
* Unit-Tests: `keystead-core` 242 grün, `keystead-tui` 68 grün,
  `keystead-desktop --lib` 293 grün (5 ignoriert, davon 1 der manuelle
  Servertest; neu u. a. Anhang-Tausch, wartende Aufträge,
  Keystore-Fallback, veraltete Seite), `node --test` 99 grün;
  fmt, clippy `-D warnings` (Windows und aarch64-Android), `tsc`,
  `npm run build`. Der eingebaute Testserver antwortet jetzt wie rclone
  (201 mit Text). Der erste Release-Lauf (`5b088f2`) hing unter Linux im
  Test `remote::webdav::tests::hostile_answers`: der Testserver schrieb die
  9-MiB-Antwort unter seiner Sperre, Linux' Socket-Puffer sind kleiner –
  Verklemmung (unter Windows unsichtbar). Behoben; der Linux-Testjob hat
  jetzt `timeout-minutes: 30`.
* **Emulator gegen einen echten WebDAV-Server** (`rclone serve webdav`
  v1.75.1 mit selbst signiertem Zertifikat, `https://10.0.2.2:8443`, Debug-
  APK x86_64 über die alte installiert): bestehende Ordner-Verbindung nach
  dem Update weiter gültig; Wechsel auf den Server im Formular –
  Zertifikats-Dialog zeigt genau den Fingerabdruck von openssl, „Ordner
  anlegen“, „Verbinden“; Handy schreibt seinen Tresor (byte-gleich);
  Passwort nur versiegelt in `sync/credentials/`, nirgends im Klartext;
  `cas: false` richtig erkannt; PC-Änderung auf dem Server (echter Core) →
  „Updated“, Notiz sichtbar; Handy-Änderung → am Server lesbar; beide
  geändert → Konfliktdialog → „Stand vom Handy behalten“ → Revision 16 auf
  dem Server, PC-Stand als `…conflict-…-phone` daneben; App-Neustart →
  Passwort aus dem Keystore, Abgleich ohne Fehler; Server aus →
  „Server nicht erreichbar“, Pause 1 min; „Nur über WLAN“ + mobile Daten →
  übersprungen ohne Anfrage; falsches Passwort → `sync_auth_failed`,
  falscher Pin → Zertifikat erneut bestätigen, `http://` zu fremdem Host →
  abgelehnt. Keine CAS-Probe beim normalen Abgleich.
* **PC-Spiegel gegen denselben rclone-Server**: der manuelle Test
  `mirror::tests::over_a_server::the_pc_against_a_real_webdav_server`
  (`--ignored`, Umgebungsvariablen `KEYSTEAD_TEST_DAV_*`) – Tresor mit
  Anhang hoch, Änderung eines anderen Geräts gezogen, Anhang entfernt
  (DELETE), aufgeräumt.

**Nicht verifiziert:**
* ein echtes Handy; echte Anbieter (Nextcloud, Synology, Koofr, GMX,
  WEB.DE, MagentaCLOUD – Verhalten bei `If-Match`, ETags, Rechten);
* die echte Desktop-App mit Oberfläche gegen einen Server (nur der
  Spiegel-Code per Test – die Dev-App hätte die echte Browser-Registrierung
  und die laufende Instanz des Besitzers berührt);
* der R8-Release-Build mit dem neuen Keystore-Plugin (die Tauri-Regeln
  behalten `@TauriPlugin`-Klassen, wie beim Ordner-Plugin);
* Linux/macOS (Passwort nur im Speicher) nur per Unit-Test.

**Für den Besitzer zum Ausprobieren:** am PC Einstellungen →
Synchronisierung → „WebDAV-Server“ (bei Nextcloud: Server-Adresse,
Benutzer, App-Passwort aus Einstellungen → Sicherheit), am Handy „Mit
Server verbinden (WebDAV)“ mit denselben Angaben. Testserver lokal:
`rclone serve webdav <ordner> --addr 127.0.0.1:8443 --cert cert.pem --key
key.pem --user … --pass …` (rclone per winget installiert, 2026-10-23); der
Emulator erreicht den PC unter `https://10.0.2.2:8443/`.

**Nächste Schritte:** echte Handy-Tests; dann Google Drive und Dropbox als
weitere `Remote` (OAuth – der Besitzer registriert kostenlose
Entwickler-Apps), OneDrive; danach Autofill (Stufe 3).

### Stufe 2d – Dropbox (2026-10-29)

Vertrag: ARCHITECTURE „Cloud accounts (Dropbox)“; Entscheidung E23. Plan
(auch Google Drive): `C:\Users\cedri\.ai\handoffs\projects\keystead\plan-2d.md`.

**Was fertig ist:** `remote/http.rs` (gemeinsamer Transport mit den
Zeitgrenzen für WebDAV und Dropbox), `remote/dropbox.rs` (App-Ordner über
die API v2: PKCE-Login ohne Weiterleitung, Refresh-Token versiegelt wie das
Server-Passwort, `rev` als ETag mit `update`/`add` – atomar, Listen
begrenzt, nur Fehlercodes), Fake-Dropbox für die Tests, Einstellung
`syncCloud` (PC), Verbindungsart `dropbox` (Handy), Befehle `dropbox_login`,
`link_dropbox`, `set_sync_dropbox`, `clear_sync_cloud`, Abmelden widerruft
den Token; Oberfläche `DropboxDialog.tsx` („Bei Dropbox anmelden“ → Code
einfügen → „Verbinden“), PC: „Abgleich über … Dropbox“, Handy:
Einstellungen und Willkommensbildschirm „Mit Dropbox verbinden“; Mock (Code
„demo“).

**Noch nicht aktiv:** Die App bietet Dropbox erst an, wenn ein App-Schlüssel
eingebaut ist. **Für den Besitzer (5 Minuten):**
1. <https://www.dropbox.com/developers/apps> → „Create app“ → **Scoped
   access** → **App folder** → Name **„Keystead“** (Dropbox nennt den Ordner
   nach der App: `Apps/Keystead`, wie die Texte der App sagen; ist der Name
   vergeben, einen anderen nehmen und unter Settings → „App folder name“
   „Keystead“ eintragen, bevor sich jemand verbindet).
2. Reiter **Permissions**: `files.metadata.read`, `files.content.read`,
   `files.content.write` ankreuzen → „Submit“.
3. Reiter **Settings**: „Allow public clients (Implicit Grant & PKCE)“ auf
   **Allow**; Redirect-URIs bleiben leer. Unter „Development users“
   **„Enable additional users“** – sonst kann sich nur dein eigenes Konto
   verbinden.
4. Den **App key** (nicht das App secret!) im Repo als Variable anlegen:
   GitHub → Settings → Secrets and variables → Actions → **Variables** →
   `KEYSTEAD_DROPBOX_APP_KEY` (oder Claude geben, der setzt sie mit
   `gh variable set`). Lokal: `export KEYSTEAD_DROPBOX_APP_KEY=…` vor dem
   Build. Die nächste Beta bietet dann Dropbox an; README danach ergänzen.
5. Später: Bevor 50 Konten verbunden sind, im App Console kostenlos die
   **Production**-Freigabe beantragen (spätestens zwei Wochen nach dem
   50. Konto, sonst nimmt die App keine neuen Konten mehr an).

**Verifiziert:** Unit-Tests gegen den Fake (Login mit falschem/richtigem
Code, Token-Erneuerung, widerrufener Token, Revisions-Konflikte, feindliche
Antworten, Handy-Import und PC-Spiegel über Dropbox); Klick-Test im Mock
(Handy und PC). **Nicht verifiziert:** echtes Dropbox-Konto (es fehlt der
App-Schlüssel).

### Stufe 2d – Google Drive (2026-10-29)

Vertrag: ARCHITECTURE „Cloud accounts (Dropbox, Google Drive)“ → „Google
Drive“; Entscheidung E24.

**Was fertig ist:** `remote/gdrive.rs` (Drive v3, Bereich `drive.file`:
Ordner „Keystead“ in „Meine Ablage“, Anhänge als Unterordner; Login am PC
mit PKCE und `state`, Rückleitung an den Loopback-Listener
`serve_loopback`; am Handy der **Geräte-Code-Ablauf** – Keystead zeigt einen
Code, der auf google.com/device eingegeben wird, keine Rückleitung in die
App, kein Intent-Filter; doppelte Namen: die älteste Datei gilt, eine
verlorene Neuanlage wird wieder gelöscht, Löschen nimmt alle gleichnamigen;
kein CAS – Version direkt vor dem Schreiben verglichen; Ordner bei jedem
`probe` neu gesucht; Abmelden vergisst nur den Zugang des Geräts, weil
Googles Widerruf alle Geräte träfe), Fake-Drive für die Tests,
`CloudProvider::Gdrive`, Verbindungsart `gdrive`, Befehle `gdrive_login`,
`gdrive_login_ready`, `link_gdrive`, `set_sync_gdrive`; Oberfläche
`GdriveDialog.tsx` („Bei Google anmelden“ → wartet → verbindet selbst; am
Handy mit Code), PC: „Abgleich über … Google Drive“, Handy: Einstellungen
und Willkommensbildschirm „Mit Google Drive verbinden“; Mock (Anmeldung
gilt nach 2 s als erlaubt).

**Review 2026-10-29** (Workflow: 8 Prüfer, je Fund 3 Gegenprüfer; 27 Funde,
22 nach Zusammenführen, 17 bestätigt, keiner kritisch) – alle behoben:
Google-Abmelden widerrief den Zugang aller Geräte (jetzt nur lokal
vergessen); das Warten auf Google zählte als Aktivität (Auto-Sperre griff
nicht); Fehlertexte ohne Gesamt-Zeitgrenze und die Download-Rate zählte die
Upload-Zeit mit (`remote/http.rs`); Dialoge konnten eine laufende
Anmeldung nicht fortsetzen (jetzt fortgesetzt, „Seite erneut öffnen“
verwirft nichts mehr); fehlender Drive-Ordner ohne „Erneut anmelden“;
Willkommensbildschirm für Cloud-Konten; Loopback-Frist pro Anfrage;
Löschen nahm nur die älteste von mehreren gleichnamigen Dateien;
Seitenlimit für Listings (Dropbox und Drive); WebDAV-Fehlertexte bei
Cloud-Konten; Abmelden per Pfeiltaste ohne Rückfrage; Backoff-Race;
Dropbox-Schritte („Enable additional users“, App-Name); Doku. Dazu der
verworfene, aber sachlich richtige Hinweis, dass Google eigene URI-Schemata
für Android nicht mehr unterstützt → Handy auf Geräte-Code umgebaut.

**Noch nicht aktiv:** Die App bietet Google Drive erst an, wenn Client-ID
und -Secret eingebaut sind. **Für den Besitzer (ca. 15 Minuten,
kostenlos):**
1. <https://console.cloud.google.com/> → neues Projekt „Keystead“.
2. „APIs & Dienste“ → „Bibliothek“ → **Google Drive API** aktivieren.
3. „Google Auth Platform“ (OAuth-Zustimmungsbildschirm): Typ **Extern**,
   App-Name „Keystead“, Support-E-Mail; unter „Datenzugriff“ den Bereich
   `.../auth/drive.file` hinzufügen (nicht vertraulich, keine Prüfung
   nötig). Unter „Zielgruppe“ **„App veröffentlichen“** (Status „In
   Produktion“) – sonst verfallen die Anmeldungen nach 7 Tagen. Kein Logo
   hochladen (das würde eine Markenprüfung auslösen).
4. „Clients“ → „Client erstellen“ → **Desktop-App** („Keystead PC“) →
   Client-ID und Client-Schlüssel notieren.
5. „Clients“ → „Client erstellen“ → **TVs und Geräte mit eingeschränkter
   Eingabe** („Keystead Handy“) → Client-ID und Client-Schlüssel notieren.
   (Kein „Android“-Client: Google unterstützt dessen eigenes URI-Schema
   nicht mehr.)
6. Im Repo eintragen (GitHub → Settings → Secrets and variables →
   Actions, oder Claude mit `gh variable set` / `gh secret set`):
   **Variablen** `KEYSTEAD_GDRIVE_DESKTOP_CLIENT_ID`,
   `KEYSTEAD_GDRIVE_DEVICE_CLIENT_ID`, **Secrets**
   `KEYSTEAD_GDRIVE_DESKTOP_CLIENT_SECRET`,
   `KEYSTEAD_GDRIVE_DEVICE_CLIENT_SECRET`. Die nächste Beta bietet dann
   Google Drive an; README danach ergänzen.

**Verifiziert:** Unit-Tests gegen den Fake (Login-Adresse, Rückleitung mit
fremdem/richtigem `state`, abgelehnte Anmeldung, Loopback-Listener gegen
einen echten Browser-Request, Geräte-Code: wartend, „langsamer“, erlaubt,
abgelehnt, abgelaufen, verbraucht; abgelehnter Code und unbekannter Client;
Token-Erneuerung, widerrufener Token, Fehlercodes, doppelte Namen und
verlorene Neuanlage, Löschen aller gleichnamigen, endlose Seiten, veraltete
Version, Paging, verschwundener Ordner, Handy-Import und PC-Spiegel über
Drive); Clippy Desktop und Android; Klick-Test im Mock (PC und Handy).
**Nicht verifiziert:** echtes Google-Konto (es fehlen die Clients).
Bekannte Grenze: Wird die App am Handy während der Anmeldung von Android
beendet, ist die Anmeldung verloren („abgelaufen“ – einfach neu starten).

### Stufe 2e – SMB-Freigabe, Update am Handy, App-Icon (2026-11-05)

Anlass: Andere Agenten (6e93e60 … 4b5a3b8) hatten auf Wunsch „raus aus dem
Handyspeicher, z. B. SMB“ stattdessen Vollzugriff auf den Speicher
(`MANAGE_EXTERNAL_STORAGE` u. a.) und einen freien Pfad-Browser gebaut.

- **Revert** (`81e2a5f`): Speicher-Berechtigungen, `requestLegacyExternalStorage`,
  `DOCUMENTS_PROVIDER`-Query, Pfad-/Ordner-Browser (`storage_access`,
  `browse_phone_path`, `create_phone_folder`, `link_path`,
  `webdav_list_folders`) entfernt. Behalten: die dead_code-Attribute aus
  `6adbd24` und im System-Ordnerpicker die `SHOW_ADVANCED`-Extras (zeigen
  Gerätespeicher, SD-Karte, USB – ohne Berechtigung). Ein mit-zurückgedrehter
  Clippy-Fix in `device_unlock.rs` (`ct.clone()`) ist wiederhergestellt.
- **Update am Handy ohne Tresor** (`c094f0b`): `update::phone_check_update`
  (liest `latest.json` des Kanals, semver-Vergleich, höchstens 3 Redirects und
  nur zu GitHub-Hosts, respektiert die Einstellung „nach Updates suchen“ außer
  bei manueller Prüfung); `PhoneUpdateBanner` auf Willkommens-, Entsperr- und
  Hauptbildschirm, „Herunterladen“ öffnet `Keystead-<version>-android.apk`.
  Installieren macht weiterhin Android (APK öffnen → „Aktualisieren“).
- **App-Icon** (`c094f0b`): adaptives Launcher-Icon (Verlauf + Schild,
  monochrom für Themen-Icons), mipmap-PNGs aus `keystead-1024.png`.
- **SMB** (Vertrag: ARCHITECTURE „SMB shares (phone)“): `remote/smb.rs`
  (`SmbRemote`, Crate `smb2` 0.42, reines Rust, SMB2/3 mit NTLM; Schreiben
  über Temp-Datei + Umbenennen; kein CAS, ETag = Änderungszeit + Größe),
  `LinkKind::Smb`, `LinkState.smb`, `sync_server::link_smb`, Befehle
  `smb_test`, `smb_create_folder`, `link_smb` (nur Handy); Passwort über
  `core.credentials()` unter `smb://user@server/share/folder`, nie in
  `link.json`. Oberfläche `SmbDialog.tsx` – seit 2026-11-06 vereinfacht
  (Besitzer: „viel zu kompliziert“): **eine Adresszeile** wie in der
  Datei-App (`192.168.1.10/Daten/Keystead`, `\\nas\Daten\Keystead` oder
  `smb://…`, zerlegt von `lib/smbAddress.mjs`, Node-Tests
  `tests/smbAddress.test.mjs`; darunter live „Server … · Freigabe … ·
  Ordner …“), Benutzer, Passwort, Domäne nur unter „Erweitert“;
  „Verbindung testen“, „Ordner anlegen“),
  Einträge im Willkommensbildschirm und in den Handy-Einstellungen; Mock
  (Server `demo` klappt, `fail` lehnt die Anmeldung ab). Am 2026-11-05
  (beta.28) **ohne neue Android-Berechtigung** (INTERNET war schon da); seit
  2026-11-06 (beta.30) kommt `ACCESS_LOCAL_NETWORK` dazu – die
  Laufzeit-Berechtigung fürs Heimnetz unter Android 17+, siehe „Server nicht
  erreichbar“ unten. Der Anmeldefehler-Text
  sagt jetzt neutral „Benutzername und Passwort“ (vorher „App-Passwort“).
- **2026-11-06 nachmittags:** Adresszeile lehnt ein PC-Laufwerk (`Z:\…`) mit
  Hinweis ab (Besitzer: „Ja, Hinweis einbauen“); `SmbConfig::share()` lehnt
  einen Server mit leerem/ungültigem Port (auch `Z:`) als `smb_config` ab.
- **„Server nicht erreichbar“ am Handy (Besitzer, 2026-11-06):**
  Vom PC aus sind 192.168.2.201:445 offen und `smb2` 0.42.1 handelt mit dem
  NAS SMB 3.1.1 aus (Negotiate-Probe ohne Login) – Crate und NAS passen.
  Ursache (sehr wahrscheinlich, Android-Version des Handys noch unbestätigt):
  **Android 17 Local Network Protection** – `targetSdk = 37`, ohne
  `ACCESS_LOCAL_NETWORK` läuft TCP ins LAN laut Google in einen Timeout →
  `OFFLINE`. **Behoben (Besitzer: „Ja, einbauen“):** Manifest +
  APK-Gate + `gui.rs`-Test um `ACCESS_LOCAL_NETWORK` erweitert;
  `KeysteadFolderPlugin` `localNetwork` / `requestLocalNetwork` (Tauri-
  Berechtigungs-Alias, vor Android 17 immer „granted“); `smb_test`,
  `smb_create_folder`, `link_smb` fragen vorher; abgelehnt →
  `unsupported:smb_local_network` statt `sync_offline` (auch beim Sync,
  pausiert wie offline). Verifiziert: `cargo test --lib` 333 grün, Clippy
  Windows + aarch64-Android, fmt, `tsc`, `node --test`, Gradle
  `compileUniversalDebugKotlin`. **Nicht verifiziert:** auf einem echten
  Android-17-Gerät (Dialog, Freigabe erreichbar).
  **Veröffentlicht als v2.0.1-beta.30** (Commit `b3278d1` `[release]`,
  CI-Lauf 42255436398 grün; APK-Berechtigungen laut Gate inkl.
  `ACCESS_LOCAL_NETWORK`; `updater-beta/latest.json` = 2.0.1-beta.30).
- **2026-11-13 – am Gerät durchgespielt (Besitzer: „geh via adb auf mein
  S26“; WLAN-adb, Galaxy S26 Ultra SM-S948B, Android 17 / One UI 9):**
  - Auf dem Handy lief noch **beta.29** – das Handy hat keine Kanal-Auswahl
    und las deshalb den stabilen Kanal (2.0.0): beta.30 wurde nie angeboten.
    Das „Nein, Fehler“ des Besitzers zu „beta.30“ war beta.29.
    **Behoben:** `update::phone_channel` – ein Beta-Build liest den
    Beta-Kanal.
  - beta.29: „Verbindung testen“ (Gast) → nach 15 s „Server nicht
    erreichbar“, während die adb-Shell desselben Handys das NAS erreicht
    (Ping, TCP 445) → Android-17-Sperre bestätigt. Das System kennt
    `ACCESS_LOCAL_NETWORK` („Zugriff auf Geräte im lokalen Netzwerk“,
    dangerous).
  - beta.30 (mit OK des Besitzers per `adb install -r`, Signatur gegen
    `build.yml` geprüft): Dialog „Zulassen, dass Keystead Geräte in der Nähe
    finden … kann?“ erscheint, nach „Erlauben“ in 4 s „Der Server hat die
    Anmeldung abgelehnt“ (Gast, erwartet) → **die App erreicht das NAS**.
  - **Mit echten Zugangsdaten (vom Besitzer selbst getippt, 18:55):**
    „Verbindung klappt – Keystead kann in den Ordner schreiben.“ Danach hat
    der Besitzer verbunden und bestätigt: „hat geklappt“ – der Tresor ist am
    Handy offen. **Damit ist SMB erstmals gegen eine echte Freigabe belegt**
    (UGREEN-NAS, SMB 3.1.1, Ordner `Personal Data/VaultSync`): Login,
    Freigabe, Listing, Schreibtest, erster Abgleich. Zugangsdaten nie von
    einer Session eingeben lassen.
  - „Cloud-Ordner wählen“ (System-Picker) bietet auf diesem Handy nur den
    Gerätespeicher und Termux an – der Netzwerkspeicher der Samsung-Datei-App
    ist dort nicht erreichbar (die alte offene Frage: geklärt, nein).
  - App-Logs landen am Handy in logcat (`adb logcat -s RustStdoutStderr`,
    tao leitet stderr um); Screenshots der App sind schwarz (FLAG_SECURE) –
    die Oberfläche über `adb exec-out uiautomator dump /dev/tty` lesen.
- **2026-11-13 – Code-Durchsicht des SMB-Ablaufs** (Workflow, 4 Blickwinkel,
  8 Befunde gegengeprüft, alle bestätigt; Pfade/Freigabe/Login-Pfad für den
  Ordner des Besitzers ohne Befund). **Eingearbeitet (veröffentlicht als
  v2.0.1-beta.31, s. u.):**
  - `remote/smb.rs`: Fehler nach Schritt (`code(e, step)`): „Zugriff
    verweigert“ ist nur beim Login ein falsches Passwort, sonst
    `smb_share_denied` / `sync_not_readable` / `sync_not_writable`;
    `sync_offline` nur noch für einen Server, der sich nicht anwählen oder
    auflösen lässt (und eine während einer Anfrage abgerissene Verbindung),
    sonst `smb_no_answer`; `smb_not_a_folder`. Jeder Fehler einer Anfrage
    wird als Schritt + Art + Kommando/NT-Status notiert (Log und
    `SmbTest.detail`, im Formular „Technische Angabe“) – nie smb2s eigener
    Text (Namen). Ausnahmen: Eine erwartete fehlende Datei und ein schon
    vergebener Name stehen nur in der Angabe, nicht im Log;
    `smb_not_a_folder` bekommt weder Logzeile noch Angabe.
    `CONNECT_LIMIT` 75 s (vorher 30 s, unter smb2s eigenen Fristen). Der
    Schreibtest meldet nur ein verweigertes Schreiben als „nur lesbar“;
    `put` prüft die geschriebene Länge vor dem Umbenennen und räumt die
    Temp-Datei nach einem fehlgeschlagenen Schreiben weg, solange die
    Verbindung steht; `NAS\max` wird in Domäne und Benutzer geteilt;
    Ordnername mit Punkt am Ende abgelehnt; ein Servername mit Umlaut
    (`Büro-PC`) lässt `share()` nicht mehr abstürzen (Byte-Schnitt, schon in
    beta.28–30).
  - Neue Codes in `remote::ends_sync` und `sync_server::backs_off`
    (`sync_not_readable` nur in `backs_off`: der Ordner selbst nicht
    lesbar).
  - Berechtigung: `KeysteadFolderPlugin` richtet sich nach Androids eigenem
    Zustand (nicht nach Tauris Cache, der einen nur geschlossenen Dialog als
    „denied“ führt → nie wieder gefragt); erste Ablehnung über eigenes Flag
    gemerkt (immer wenn Android eine Begründung anbietet), nach der
    nächsten keine Anfrage mehr. **Kein Sofort-Ablehnen nach Adresse:** Das
    hatte ich zuerst eingebaut (`SyncSmb::is_local`) und nach der
    Gegenprüfung wieder entfernt – Android sperrt nach Route (eigenes
    Subnetz des Handys), eine Freigabe hinter VPN/Tailscale oder in einem
    anderen Subnetz geht auch ohne Berechtigung. Weiterhin: erst wählen,
    bei „offline“ ohne Berechtigung → `smb_local_network`. **Bewusst kein**
    `begin_own_prompt` (der Systemdialog bleibt offen, während der Nutzer
    weg ist – der Tresor darf dahinter nicht offen bleiben; wie beim
    Ordner-Picker sperrt „Sofort“).
  - `KeysteadSecretPlugin`: ein leeres (Gast-)Passwort lässt sich wieder
    öffnen (`<` statt `<=`).
  - Oberfläche: fehlgeschlagene Tresor-Datei mit Grund (Zeile unter der
    Datei, Fehler-Toast statt „noch kein Tresor“ / „alles aktuell“, und –
    weil ein automatischer Abgleich keinen Toast zeigt – Warnung mit Grund
    in der Sync-Zeile des Entsperr-Bildschirms). Die Pausen-Notiz heißt
    jetzt neutral „Der letzte Abgleich ist fehlgeschlagen …“.
  - **Gegenprüfung des Diffs** (Workflow `wf_ae26cf95-3ed`, 16 Agenten, 4
    Blickwinkel, 12 Befunde gegengeprüft: 11 bestätigt, 1 widerlegt – die
    Pause bei endgültiger Ablehnung, s. u.): eingearbeitet sind das
    VPN-Problem (s. o.), die unsichtbaren Datei-Fehler nach automatischem
    Abgleich, der Verweis auf eine „technische Angabe darunter“, die es nur
    im Formular gibt, `not_found` einer Cloud-Ordner-Datei als eigener
    Text, die fehlende Pause bei nicht lesbarem Ordner, die liegen
    gebliebene Temp-Datei, „Ordner anlegen“ nur bei Beweis abbrechen.
  - **Veröffentlicht als v2.0.1-beta.31** (Code `1e5b6f8`, Release-Commit
    `cf7b257`, CI-Lauf 43481499687 komplett grün – auch die Linux-Tests, auf
    denen der neue Code zum ersten Mal lief; APK
    `Keystead-2.0.1-beta.31-android.apk`, SHA-256 `c3ac91c5…5a1e`, Signatur
    = `build.yml`; `updater-beta/latest.json` = 2.0.1-beta.31). Mit OK des
    Besitzers per `adb install -r` auf dem S26 installiert (19:43); die
    Berechtigung blieb erteilt. **Am Gerät bestätigt (20:12):** Nach dem
    Update bleibt die Freigabe verbunden, der automatische Abgleich beim
    Start läuft mit dem neuen SMB-Code („Zuletzt synchronisiert gerade
    eben“), und im Log (`adb logcat -s RustStdoutStderr`) steht keine
    `[keystead] smb …`-Zeile. beta.30 → beta.31 musste noch von Hand aufs
    Handy (beta.30 las den stabilen Kanal); ab beta.31 bietet das Handy
    Betas selbst an – **am Gerät bestätigt (2026-11-14):** Das Handy mit
    beta.31 zeigt nach dem Öffnen das Banner für die beta.32, und
    „Herunterladen“ und die Installation über die alte Version haben
    geklappt (beides Meldung des Besitzers; keine Session hat es selbst
    gesehen).
  - **Doku-Abgleich nach beta.31** (2026-11-13 abends; Workflow
    `wf_b10f939e-3d6`, 12 Agenten, 3 Blickwinkel: 9 Befunde gegengeprüft
    bestätigt, 9 Nebenbefunde danach am Code nachgelesen – alle zutreffend).
    **Eingearbeitet in `3bde010` (nur Doku und Kommentare, kein Code):** Das
    Handy **sucht nach Updates** (seit 2026-11-05, kurz nach dem Start, eine
    Abfrage von `latest.json` bei GitHub; ohne Schalter am Handy) –
    ARCHITECTURE („Mobile (Android)“, Einstellungen, Befehlsliste), README
    (de/en), `CLAUDE.md`, Manifest-Kopf, `Cargo.toml` und ein Kommentar in
    `SettingsPage.tsx` sagten noch das Gegenteil oder nannten den Abgleich
    „den einzigen Netzwerk-Code“. Dazu: die dritte Berechtigung
    `ACCESS_LOCAL_NETWORK` in README und oben; die `ends_sync`-Liste,
    `sync_not_readable` und `FolderStatus` mit `smb` in ARCHITECTURE;
    `smb_local_network` entsteht bei jedem `sync_offline` einer SMB-Freigabe
    ohne Berechtigung (auch nach einer abgerissenen Verbindung); Moduldoku
    von `smb.rs` (was „offline“ ist, was notiert wird).
  - **App-Texte nach dem Abgleich** (Besitzer am 2026-11-13: „Ja, mit
    beta.32“). „Über Keystead“ am Handy sagt jetzt, dass Keystead kurz nach
    dem Start bei GitHub nach einer neueren Version sieht
    (`about.releasesDesc`); denselben falschen Satz hatte „Lokal & offline“
    auf dem Willkommensbildschirm („die App spricht nur mit deinem eigenen
    Server“, `welcome.phoneFeatLocalDesc` – erst beim Klicktest gefunden).
    Eine SMB-Freigabe, die nicht erreichbar ist, heißt „Die Freigabe ist
    nicht erreichbar – das Handy ist nicht im Heimnetz, …“ statt „keine
    Internetverbindung“ (`sync.smbError.offline`; `errorSourceOf` und
    `useSyncErrorText` in `lib/syncErrors.ts` – in Sync-Zeile,
    Einstellungen, Willkommensbildschirm, Toasts und Formular). Die
    Pausen-Notiz nennt den frühesten Zeitpunkt („… der nächste automatische
    Versuch ist frühestens {when} möglich“; zu diesem Zeitpunkt läuft nichts
    von selbst) und unter einer Minute „in weniger als einer Minute“ statt
    „gerade eben“ (`formatUntil`, auch für die Pause am PC).
    `smb_no_answer` nennt den Weg über „Freigabe ändern“ (Passwort dort neu
    eingeben); eine fehlgeschlagene Datei heißt neutral „Konnte nicht
    abgeglichen werden“ (`sync.outcome.failed`, `sync.linkedFailed*` – das
    gilt auch, wenn das Schreiben in den Ordner scheiterte). Fester
    Release-Text in `build.yml`: „geht für den Abgleich nur zu diesem
    Server“ und ein Satz zum Update-Check. Mock: `?sync=offline`
    (`&retry=<Sekunden>`). Nicht geändert: der veröffentlichte Text von
    beta.31 („nicht erreichbar nur noch, wenn sich der Server nicht
    anwählen lässt“ – der Code meldet das auch für einen nicht auflösbaren
    Namen und eine im Betrieb abgerissene Verbindung).
    **Veröffentlicht als v2.0.1-beta.32** (Texte `cef6270`, Release-Commit
    `6295cf5`, CI-Lauf 43520105637 komplett grün; APK
    `Keystead-2.0.1-beta.32-android.apk`, SHA-256 `b74bfa4d…4dd1`,
    versionCode 32, Signatur = `build.yml`; `updater-beta/latest.json` =
    2.0.1-beta.32). Vor dem Release lokal grün (Windows): `npm run build`,
    fmt, Clippy `-D warnings` (Windows und aarch64-Android), `cargo test
    --workspace` (Desktop-Lib 337 / 6 ignoriert), `node --test` 104,
    Klicktest im Mock (Handy, de/en: Entsperr-Bildschirm, Einstellungen,
    Toast nach „Jetzt synchronisieren“, Willkommensbildschirm mit
    fehlgeschlagener Datei, SMB-Formular). Nicht im Mock gesehen: die
    Pausenzeile am PC (der Mock kennt dort keine Pause). **Am Gerät
    bestätigt (2026-11-14):** Der Besitzer meldet, dass sein Handy mit
    beta.31 nach dem Öffnen das Banner für die beta.32 zeigt und dass
    „Herunterladen“ und die Installation über die alte Version geklappt
    haben. Update-Angebot und Update-Weg für Betas sind damit am Gerät
    bestätigt – durch seine Meldung; keine Session hat es selbst gesehen,
    und per adb wurde nichts installiert. **Nicht nachgelesen:** die
    Version auf dem Handy (`versionName`; adb sah am 2026-11-14 kein
    Gerät).
  - **Nicht umgesetzt (offen):** `probe()` meldet immer `writable: true`
    (nur-lesbare Freigabe kippt nach dem ersten Sync auf schreibbar); der
    Verbindungstest übt `stat`/Lesen/Umbenennen nicht; echter anonymer Login
    (smb2 kann nur „leerer Benutzer → Gast-Mapping“); Temp-Dateien nach
    abgerissener Verbindung bleiben liegen (Aufräumlauf alter `.*.tmp`
    fehlt); eine endgültige Ablehnung, die das Plugin nicht kommen sah (zwei
    Ablehnungen unter beta.30, Geräterichtlinie), bleibt „prompt“ – laut
    Gegenprüfung harmlos, weil Android 17 so eine Anfrage in der App
    beantwortet, ohne die Aktivität zu pausieren (auf One UI 9 nicht am Gerät
    geprüft; bewusst keine Zeit-Regel); ein voller Datenträger lässt sich
    nicht mehr verbinden (der Schreibtest scheitert mit „Speicher voll“,
    beta.30 hätte nur-lesend verbunden); die technische Angabe gibt es nur beim
    Verbindungstest, nicht bei „Ordner anlegen“/„Verbinden“/Sync (dort nur
    im Log).

**Verifiziert (Windows, Stand beta.28 vom 2026-11-05 – seither kamen fünf
Node-Tests (2026-11-06) und mit beta.31 vier Lib-Tests dazu; am 2026-11-13
nach dem Doku-Abgleich: 337 Lib-Tests grün / 6 ignoriert, `node --test` 104
grün, fmt, `tsc`):** `cargo test --lib` (src-tauri) 333 grün, Core/
Bridge/TUI grün, fmt, Clippy `-D warnings` (Windows und aarch64-Android),
`tsc`, `node --test` 99 grün, Gradle `compileUniversalDebugKotlin`;
Debug-APK baut, installiert im Emulator, Berechtigungen im APK nur die
erlaubten; Klick-Test im Mock (Handy): Update-Banner ohne Tresor, SMB-Test →
Ordner anlegen → Verbinden → 2 Tresore, abgelehnte Anmeldung.
**Damals nicht verifiziert, seit 2026-11-13 am Gerät belegt (s. o.):** SMB
gegen eine echte Freigabe (impacket als
Testserver wurde von Windows Defender als HackTool gesperrt – nicht
umgangen; Docker fehlt). Test für den Besitzer: in der App mit der eigenen
Freigabe, oder `cargo test -p keystead-desktop --lib against_a_real_share --
--ignored` mit `KEYSTEAD_TEST_SMB_SERVER`, `_SHARE`, `_USER`, `_PASSWORD`,
`_FOLDER`. Icon/Banner in der laufenden APK nicht angesehen (Emulator hing am
Geräte-PIN). Die Beta mit diesem Stand muss einmal per Hand installiert
werden. Betas bot das Banner danach aber nicht an: Bis beta.30 las das Handy
den stabilen Kanal (2.0.0). Erst ab beta.31 liest ein Beta-Build den
Beta-Kanal (`update::phone_channel`) – ein Handy mit beta.28–30 braucht
deshalb noch einmal eine Installation von Hand. Veröffentlicht als
`v2.0.1-beta.28` (2026-11-05).

**Wunsch des Besitzers (2026-11-06):** lieber die SMB-Verbindung nutzen,
die schon in seiner Datei-App am Handy eingerichtet ist. Das geht ohne
Codeänderung über „Cloud-Ordner wählen“ (System-Ordnerpicker, SAF) – aber
nur, wenn die Datei-App ihr Netzlaufwerk als DocumentsProvider mit
Ordnerauswahl anbietet; für Samsung „Eigene Dateien“ (Netzwerkspeicher)
ist das seit 2026-11-13 geklärt: nein – der Picker bietet auf dem S26 nur
den Gerätespeicher und Termux an (s. o.). Es bleibt beim vereinfachten
SMB-Dialog oben.

### Mehrere Geräte: neuer PC holt den Tresor vom Handy (2026-12-12)

Anlass: Der Besitzer hatte einen frisch aufgesetzten PC, der einzige Tresor
lag auf dem Handy – und der Willkommensbildschirm des PCs bot nur
„Neuen Tresor erstellen“ und „Von VaultX umsteigen“. Der Abgleich selbst
konnte schon beliebig viele Geräte (jedes hat je Tresor seine eigene Basis,
die Entscheidungsregel und der `syncProof` prüfen gegen die Kopie im
Ordner, egal wer sie schrieb), aber an die Einstellung „Synchronisierung“
und die Übernahme-Angebote kam man nur mit einem offenen Tresor – also nur
über einen Wegwerf-Tresor.

* **Neu**: dritte Karte „Tresor von einem anderen Gerät holen“ am PC
  (`WelcomeScreen.tsx`, `JoinFromSync`; auch über „Neuen Tresor erstellen“
  vom Entsperren aus, für weitere Tresore). Drei Schritte, derselbe
  „Abgleich über“-Wähler wie in den Einstellungen (`DesktopSyncSection`,
  jetzt exportiert), darunter die gefundenen Tresore (`FolderOfferList`,
  aus Einstellungen → Handy herausgezogen). „Übernehmen“ → Entsperren mit
  dem Master-Passwort des Tresors. Netzwerkfreigabe/NAS: am PC als
  „Cloud-Ordner“ mit UNC-Pfad (`\\NAS\Freigabe\Ordner`).
* Kein neuer Befehl, keine Änderung am Backend: der Worker scannt auch ohne
  Tresor (alle 20 s bzw. 60 s), Einstellungen und `set_sync_*` brauchen
  keinen entsperrten Tresor. Mock: `?mock=empty` → Karte → eine Methode
  wählen → „Handy-Tresor“ (Passwort `demo`) wird angeboten.
* Neuer Test `mirror::tests::fresh_pcs_join_the_phones_vault_and_all_three_converge`:
  Tresor nur auf dem Handy → zwei PCs ohne Tresor finden ihn beim
  periodischen Scan, übernehmen und entsperren ihn; Änderungen von PC 1,
  PC 2 und Handy kommen ohne Konflikt auf allen drei an.
* Geprüft (lokal, Windows, 2026-12-12): `cargo fmt --check`, `clippy -D
  warnings`, `cargo test --workspace`, `npm run build`, Node-Tests, im
  Browser-Mock der ganze Weg (Karte → Cloud-Ordner → Angebot → Übernehmen
  → Entsperren). **Am Gerät bestätigt (2026-12-12, beta.34):** frisch
  aufgesetzter PC holt den Handy-Tresor über die NAS-Freigabe
  (`Y:\Personal Data\VaultSync`, SMB) – Übernehmen und Entsperren klappen
  (Meldung des Besitzers).

* **Nachtrag (Wunsch des Besitzers, gleicher Tag):** Bei der Einrichtung
  taucht VaultX nicht mehr auf. Der Willkommensbildschirm am PC hat nur
  noch „Neuen Tresor erstellen“ und „Tresor von einem anderen Gerät
  holen“; die Karte „Von VaultX umsteigen“, der Import-Schritt des
  Assistenten und die Variante `wizard` von `ImportFlow` sind weg. Der
  Import (auch VaultX 1.x) bleibt unter Einstellungen → Import & Export,
  wenn ein Tresor offen ist; die Hinweise beim Ablegen einer Datei ohne
  Tresor und die Startseite nennen VaultX nicht mehr.

### Emulator-Checkliste für den Besitzer

Ohne Handy prüfst du die App im Emulator `MB_S26` (API 36, x86_64). Befehle
in Git Bash; vorher `ANDROID_HOME="$LOCALAPPDATA/Android/Sdk"` setzen,
`adb` liegt in `$ANDROID_HOME/platform-tools`. Befehle mit Pfaden auf dem
Gerät (`/data/…`, `/sdcard/…`) brauchen in Git Bash `MSYS_NO_PATHCONV=1`
davor.

Stand des Emulators nach den Läufen vom 2026-10-17 (laut deren Berichten):
in der App liegen die Test-Tresore „Handy-Test“ und „Handy-Demo“ (Passwort
`demo`) und „Cloud-Test“ (Passwort `demo2`, aus dem Ordner
`/sdcard/Download/KeysteadSync`); Displaysperre-PIN `1234`, Fingerabdrücke
1 und 2 eingerichtet, Entsperren per Fingerabdruck für „Handy-Test“ an,
„Sperren im Hintergrund“ 1 min, Sprache Deutsch, Design dunkel. Ob der
Cloud-Ordner gerade verbunden ist, zeigt Einstellungen → Synchronisierung.

1. Emulator starten: `"$ANDROID_HOME/emulator/emulator.exe" -avd MB_S26
   -no-snapshot-load` – der Kaltstart dauert hier mehrere Minuten; fertig,
   wenn `adb shell getprop sys.boot_completed` `1` liefert. Fragt der
   Emulator nach einem Absturzbericht, erst den Dialog beantworten – vorher
   bootet er nicht weiter.
2. APK wählen: die selbst gebaute Debug-APK (`npx tauri android build
   --apk --debug --target x86_64`, Pfad
   `apps/desktop/src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk`)
   oder – für den echten Release-Weg – `Keystead-<version>-android.apk`
   aus dem Release bzw. dem CI-Artefakt (arm64 – ob das x86_64-Image ARM-Apps übersetzt, zeigt
   `adb shell getprop ro.product.cpu.abilist`: steht dort `arm64-v8a`,
   läuft sie; das ist auch der Test, ob der R8-optimierte Release-Build
   startet).
3. Bei einem Wechsel zwischen lokal gebauter, CI- und Release-APK erst
   deinstallieren (andere Signatur; lokale Builds haben außerdem den
   höheren versionCode 2000001): `adb uninstall io.github.cedrickgd.keystead`
   – das löscht die Daten der App im Emulator.
4. Installieren: `adb push <apk> /data/local/tmp/keystead.apk` und
   `adb shell pm install -r /data/local/tmp/keystead.apk` (`adb install`
   scheiterte hier mit leerer Meldung).
5. Tresor aufs Handy holen (Cloud-Ordner-Sync; nimm einen
   **Test-Tresor**, nicht deinen echten): am PC unter Einstellungen → Handy
   „Kopie im Cloud-Ordner aktuell halten“ einschalten und einen Ordner wählen
   – Keystead legt `<id>.keystead` und ggf. den Ordner
   `<id>.keystead.attachments` hinein. Der Emulator hat keine Cloud-App, also
   diese Dateien von Hand in einen Ordner auf dem Emulator legen, z. B.
   `adb shell mkdir -p /sdcard/Download/KeysteadSync` und `adb push
   <id>.keystead /sdcard/Download/KeysteadSync/` (Git Bash:
   `MSYS_NO_PATHCONV=1` davor). In der App „Cloud-Ordner wählen“ (bzw.
   „Verbinden“ auf dem Entsperrbildschirm) → Download → KeysteadSync →
   „Diesen Ordner verwenden“ → „Zulassen“. Eine neuere Kopie pushen und die
   App kurz verlassen (oder Einstellungen → Synchronisierung → „Jetzt
   synchronisieren“) – die App übernimmt sie. Geht mit Debug- und
   Release-APK; den Ordner `Download` selbst lässt Android nicht freigeben,
   nur einen Unterordner.
6. Durchklicken: Start → Willkommen/Entsperren (die Tastatur springt nicht
   von selbst auf) → Liste und Suche → Menü-Knopf öffnet die Seitenleiste
   als Schublade (Ordner, Tags, Typen; Chip „Nur lesen“) → Eintrag antippen
   (Detail über der Liste, Zurück-Pfeil) → Passwort aufdecken (nach 30 s
   wieder verborgen) → kopieren (die Zwischenablage des PCs spiegelt die des
   Emulators; nach 30 s leer) → 2FA-Code → Website eines Eintrags antippen
   (der Browser öffnet sich, Keystead friert nicht ein) → Bildanhang ansehen
   (nur wenn der Ordner `<id>.keystead.attachments` mitkopiert wurde) →
   Sicherheitsbericht → Einstellungen (nur Allgemein, Sicherheit,
   Synchronisierung, Über; nirgends ein Bearbeiten-Knopf) → „Sperren im
   Hintergrund“ (Sofort / 1 min / 5 min / Nie) → „Über Keystead“ zeigt
   „Android · Daten im App-Speicher“, „Releases auf GitHub öffnen“ öffnet
   den Browser. Zurück-Taste (`adb shell input keyevent 4`): schließt
   Dialog/Schublade, dann das Detail, geht von den Einstellungen zur Liste,
   an der Wurzel in den Hintergrund.
   Fingerabdruck: Displaysperre (`adb shell locksettings set-pin 1234`) und
   Fingerabdruck einrichten (Android-Einstellungen → Sicherheit, oder `adb
   shell am start -a android.settings.FINGERPRINT_ENROLL`; der Emulator
   „berührt“ den Sensor mit `adb -e emu finger touch 1`, mehrmals) → in
   Keystead Einstellungen → Sicherheit → „Mit Fingerabdruck entsperren“ →
   `adb -e emu finger touch 1` → App beenden und starten: der Prompt kommt
   von selbst, `finger touch 1` entsperrt. Ein zweiter Fingerabdruck setzt
   das Entsperren zurück (Hinweis, danach Passwort und Angebot zum neuen
   Einrichten).
7. Home-Taste: nach 1 Minute ist der Tresor gesperrt (Toast beim
   Zurückkehren); die Zurück-Geste schickt die App in den Hintergrund, statt
   sie zu schließen; die Vorschau in „Zuletzt verwendet“ und ein Screenshot
   (`adb exec-out screencap -p > shot.png`) sind schwarz (`FLAG_SECURE`).
   Ein Bild für Fehlerberichte: `adb emu screenrecord screenshot <Ordner>`.
8. Logs: `adb logcat -s RustStdoutStderr:* Tauri:*` – erwartet sind nur
   Chromium-Zeilen des WebView, keine Panik.

Erwartete Grenzen in dieser Stufe: bearbeiten geht nur am PC (die
Handy-Oberfläche zeigt keine Bearbeiten-Knöpfe); im Emulator ersetzt `adb
push` die Cloud-App (auf einem echten Handy synchronisiert die Nextcloud-
oder OneDrive-App den Ordner, den der PC füllt).

### Nächste Schritte (laut Design, Reihenfolge des Besitzers)

Stufe 1a ist mit Punkt 6 fertig, 1b mit den Punkten 7 und 10, 2a mit den
Punkten 8 (Handy) und 9 (PC) – ein eigener Einzeldatei-Import
`import_vault_file` ist damit überflüssig. Vorher: die Punkte unter „Bitte
bestätigen“ oben mit dem Besitzer klären, und einmal Ende-zu-Ende mit der
echten Desktop-App und dem Emulator prüfen (Checkliste oben, Schritt 5).

1. ~~**2b**~~ Bearbeiten am Handy + Zwei-Wege-Sync: **fertig** (2026-10-23,
   Abschnitt „Stufe 2b“ oben; der Besitzer hat die Reihenfolge E11 auf
   „2b vor Autofill“ geändert). Offen: Prüfung mit echtem Handy, echter
   Cloud-App und der echten PC-App Ende-zu-Ende; danach eine Beta.
2. ~~**2c**~~ Abgleich über einen WebDAV-Server: **fertig** (2026-10-24,
   Abschnitt „Stufe 2c“ oben). ~~**2d**~~ Dropbox und Google Drive: **Code
   fertig** (2026-10-29, Abschnitte „Stufe 2d“ oben) – aktiv erst, wenn der
   Besitzer die App bei Dropbox bzw. Google registriert und die Schlüssel
   als Repo-Variablen einträgt (Anleitungen dort). Später: OneDrive, evtl.
   PC↔Handy direkt im WLAN.
3. **Autofill** (Stufe 3, E11):
   ein Android-`AutofillService` in Kotlin (gleicher Prozess wie die
   Rust-Bibliothek, JNI), zuerst die Minimalvariante – nur Browser/Domain,
   Benutzername + Passwort, kein Speichern; ohne offene App entsperrt eine
   eigene Activity per Fingerabdruck (Keystore-KEK aus Stufe 1b) – siehe
   `BLOCK5-DESIGN.md`, „Stufe 3“. Dabei sinnvoll: der Fingerabdruck als
   eigenes Kotlin-Plugin (E5 b: StrongBox, eigener Alias, `ByteArray` statt
   Text), weil Autofill denselben Keystore-KEK braucht.
4. Kleinere offene Punkte: das Launcher-Icon von `gen/android` (noch
   Tauris Standard, auch im Fingerabdruck-Prompt sichtbar) durch das
   Keystead-Logo ersetzen; Zwischenablage mit langem Timer härten
   (Kotlin-`AlarmManager`, siehe „Bekannte Grenzen“ unten); TalkBack und
   der R8-Release-Build mit Ordner-, Keystore- und Biometrie-Plugin im
   Emulator.
5. Update-Hinweis auf dem Handy: **erledigt in Stufe 2e** (2026-11-05:
   `phone_check_update` und Banner; seit beta.31 liest ein Beta-Build den
   Beta-Kanal). **Am Gerät bestätigt (2026-11-14):** Das Handy mit beta.31
   zeigt nach dem Öffnen das Banner für die beta.32, und „Herunterladen“
   und die Installation über die alte Version haben geklappt (beides
   Meldung des Besitzers; keine Session hat es selbst gesehen).
6. **iOS-Simulator-Job** in CI (E13, kostenloser macOS-Runner, ohne
   Signatur, nur Screenshots).

Bekannte Grenzen: Zwischenablage auf dem Handy – wird der Prozess
eingefroren (nach ~1 min im Hintergrund) oder vom System beendet, läuft
der Clear-Timer nicht; ein Geheimnis mit langem Timer bleibt bis zur
Rückkehr, zum nächsten Kopieren oder bis Android es selbst verwirft (ab
Android 13 nach einer Stunde); der Standard (30 s) ist nicht betroffen
(Härtung: Kotlin-`AlarmManager`-Receiver). Die Tests des App-Crates
kompilieren für Android nicht (`--all-targets` scheitert an Desktop-Tests
in `update.rs`, `commands.rs`, `secrets.rs`, `state.rs`, `error.rs`) –
der CI-Job lintet deshalb ohne `--all-targets`. Jede nicht
veröffentlichende CI-APK ist mit dem Debug-Schlüssel des Runners signiert,
der von Lauf zu Lauf wechseln kann: zwischen zwei solchen APKs ggf.
deinstallieren.

## Neu (2026-12-15): Bitwarden-Bezüge, SSO, Google-Export, Discord-Bot

Wunsch des Besitzers (Sprachanruf, im Chat bestätigt): kein Verweis mehr auf
Bitwarden als Vorbild (README, CLAUDE.md, ARCHITECTURE angepasst; Import und
Export von Bitwarden-Dateien bleiben als Funktion). Dazu:

- **Single Sign-On**: `LoginData.sso` (Anbieter, Konto, Organisation), im
  Editor als Schalter unter den Zugangsdaten, in der Ansicht als eigener
  Abschnitt; `ItemSummary.sso` gibt der Erweiterung den Anbieter.
- **Google Passwortmanager**: keine eigene Anbindung (Besitzer: „nicht
  doppelt“), nur ein Link zu `https://passwords.google.com/options` im
  Import; die CSV liest der vorhandene Chrome-Import.
- **Discord-Bot**: Haken „Für den Discord-Bot freigeben“ an Logins/Notizen
  (`VaultItem.discord`), Einstellungen → Discord-Bot (Schlüssel kopieren,
  Ordner wählen), der Desktop schreibt `keystead-discord.ksbot` in den
  Ordner; der Bot in `crates/keystead-discord` (Docker auf dem NAS) liest
  ihn. Vertrag: „Discord bot“ in ARCHITECTURE. Teilen im Server (Button nur
  für den Empfänger, läuft ab) oder per DM; Freigaben nur im Speicher.
- **Bot läuft (2026-12-15)** auf dem NAS des Besitzers
  (`/volume1/docker/keystead-discord`, Image auf dem PC gebaut und per
  `docker save | ssh nas docker load` übertragen). Schalter „Alle Einträge
  freigeben“ (`DiscordBotConfig.share_all`). **`/new`** legt Logins und
  Notizen über Discord an (Optionen + Formular → `BotRequest`-Datei im
  Ordner `keystead-discord-inbox`, der Desktop übernimmt sie beim
  30-s-Check in den offenen Tresor, `discord_bot::import_inbox`); der Bot
  kann nur hinzufügen. Die Karte zeigt jetzt auch Notizen eines Logins und
  eigene Felder. Der Datenordner ist dafür im Container beschreibbar
  eingehängt. Befehle und Texte des Bots sind Englisch (Wunsch des
  Besitzers): `/search`, `/show`, `/share`, `/new`, `/generate`,
  `/status`, `/help`; Karte mit Buttons (Passwort kopieren, neuer Code,
  Teilen, Webseite öffnen). **Auto-Update:** der Release-Lauf hängt das
  Bot-Image an (`keystead-discord-linux-amd64.tar.gz`), auf dem NAS holt
  `update.sh` (systemd-Timer des Benutzers, alle 30 min) das neueste und
  startet neu. **Ausbau:** `/edit`, `/delete` (Papierkorb), `/import`
  (CSV/Bitwarden-JSON als Anhang), `/code`, `/list`; Aufträge als
  `BotRequest.action` (Version 2), der Desktop führt sie einzeln aus
  (`apply_discord_request`). Befehle sind auch für die Installation am
  Benutzerkonto angemeldet: dann gehen sie in jedem Chat, und `/share` „In
  this chat“ erreicht Leute außerhalb der Server (im eigenen DM mit ihnen).
  Offen (Entscheidung des Besitzers): Tresor anlegen/wechseln über Discord –
  bräuchte das Master-Passwort in Discord.
- **Update startet die App wieder sichtbar:** das Setup startet nach einem
  In-App-Update mit `--updated` (statt mit den Argumenten des alten
  Prozesses, z. B. `--background` vom Browser) – das Fenster kommt auch bei
  „Im Tray starten“. Wirkt ab dem Update, das eine Version mit dieser
  Änderung ausführt.
- Offen: am Gerät mit echtem Bot-Token prüfen; ältere App-Versionen (Handy
  vor diesem Stand) verlieren `discord`/`sso` eines Eintrags, wenn sie ihn
  speichern.

## Neu (2026-12-16): API-Schlüssel als eigener Eintragstyp

- Typ `apiKey` („API-Schlüssel“): Schlüssel (geheim, nur per Anzeigen /
  Kopieren), Schlüssel-ID, URL, Ablaufdatum (abgelaufen = rot markiert),
  dazu Notizen, Tags, Felder, Anhänge wie gewohnt. Eigener Eintrag in der
  Seitenleiste und im „Neu“-Menü, Browser-Dashboard und TUI/CLI zeigen ihn
  (`keystead-cli get … password` kopiert den Schlüssel).
- **Kompatibilität:** ein Tresor mit API-Schlüssel ist Dateiformat 3.
  Ältere Builds lehnen ihn sauber ab („neuere Version“) statt ihn für
  beschädigt zu halten und beim Sync zu überschreiben (Fund aus den
  Gemini-/GPT-Reviews gegen beta.45, das noch Format 1/2 schrieb). Trotzdem:
  erst alle Geräte updaten, dann den ersten Schlüssel anlegen.
- Export nach CSV/Bitwarden-JSON als sichere Notiz mit Feldern („API key“
  verborgen zuerst); beide Importe machen daraus wieder einen API-Schlüssel.
- Die Erweiterung bekommt bei `search` nur noch Logins (vorher alle Typen,
  ohne Geheimnisse).

## Bekannte Grenzen / offene Punkte

- **Zwei-Wege-Sync (Stufe 2b)**:
  - Nicht auf echter Hardware geprüft (echtes Handy, Nextcloud-/OneDrive-App,
    echte PC-App mit Spiegel Ende-zu-Ende) – siehe „Stufe 2b“.
  - 2.0.x-Clients gleichen nach der alten Regel ab; beide Geräte
    aktualisieren. Ein 2.0.x-PC, der speichert, macht den `syncProof`
    ungültig – das nächste Ziehen am Handy wird dann ein Konflikt statt
    eines stillen Ziehens (gewollt).
  - Kein Zusammenführen: bei einem Konflikt gewinnt eine Seite, die andere
    bleibt als Konfliktkopie; deren Anhänge kommen beim „Wiederherstellen“
    am PC nicht mit (der Keystead-Import trägt keine Anhänge), sie bleiben
    bei der Kopie auf dem Handy.
  - `Trial.rejected` merkt sich nur eine abgelehnte Schreibung – wer den
    Ordner schreiben kann und die Nonce ständig ändert, bekommt jede Variante
    erneut auf Probe (kostet je einen Rückfall beim Entsperren, nichts geht
    verloren).
  - Wer das Master-Passwort am PC ändert und am Handy das alte eintippt,
    landet beim alten Stand des Handys mit Konflikt („nur übernehmen, wenn
    du das neue Passwort kennst“) – gewollt, damit eine fremde Kopie im
    Ordner niemanden aussperrt.
  - Konfliktkopien in `<data>/conflicts/` werden nie automatisch gelöscht.

- EXE ist nicht code-signiert → SmartScreen-Warnung. Der Besitzer will nichts
  Kostenpflichtiges; eine kostenlose Option für Open-Source-Projekte wäre
  SignPath Foundation (Antrag durch den Besitzer nötig).
- Windows-spezifischer Code wurde in der Cloud nur per Cross-Clippy geprüft.
  Seit 2026-10-10 läuft die komplette Prüfkette (fmt, clippy, alle Tests, npm,
  node) auch lokal auf dem Windows-PC des Besitzers – dabei kamen zwei reine
  Windows-Fehler der Bridge zum Vorschein, beide behoben (siehe „Lokal
  verifiziert“). CI testet weiterhin nur unter Linux; Windows-Tests laufen nur
  lokal.
- Website-Icons verraten Netzwerk-Mitlesern die Liste der Websites (dokumentiert,
  Schalter vorhanden); hinter Firmen-Proxys werden bewusst keine Icons geladen.
- Prüfung auf geleakte Passwörter: nur auf Knopfdruck, keine automatische
  Prüfung und kein Setting dafür; Have I Been Pwned ist nur direkt oder über
  einen Proxy erreichbar, dessen Konfiguration die App auswerten kann – bei
  PAC-Skript oder unverständlicher Proxy-Einstellung sendet sie nichts
  (`unsupported:pwned_proxy`); das Ergebnis wird nicht gespeichert (nach dem
  Sperren oder einem Tresorwechsel wieder weg); nicht in TUI und Erweiterung;
  „Nicht mehr fragen“ lässt sich nur durch Löschen der WebView-Daten
  zurücksetzen.
- Verschlüsselte Bitwarden-Exporte, 1Password-/KeePass-Formate: nicht unterstützt.
- TUI: Ordner, Tags, Zusatzfelder, mehrere Websites, Papierkorb nicht
  bearbeitbar (Tags werden angezeigt und beim Bearbeiten bewahrt); Anhänge
  nur als Anzahl („Anhänge: N“), kein Anhängen/Speichern.
- Anhänge: in keinem Export enthalten (Sicherung = Datenordner, also
  Tresordatei plus Ordner `<id>.keystead.attachments`); kein „Öffnen mit“ –
  nur die Bildvorschau in der App (PNG/JPEG/GIF/WebP bis 8 MiB) und
  „Speichern unter …“ über den nativen Dialog; ältere Keystead-Versionen vor
  beta.9 öffnen einen Tresor mit Anhängen nicht (Dateiversion 2,
  `unsupported:vault format version 2`), beta.9 öffnet ihn und bewahrt die
  ihr unbekannten Einträge; keine Gesamtgrenze je Tresor, 20 MiB je Datei,
  10 je Eintrag.
- `Keystead.exe --cli <Unterbefehl>` öffnet eine Konsole, die sich sofort
  schließt – für Skripte `keystead-cli.exe` in einem Terminal nutzen.
- Generator (Branch `claude/generator`):
  - Die Terminal-Version ist nicht mit überarbeitet: Ihr Generator (`g`)
    erzeugt beim Öffnen und bei jeder Optionsänderung einen Wert (nur im
    Terminal sichtbar, nicht gespeichert) und speichert beim Kopieren (`c`)
    ohne die Prüfung auf den neuesten Eintrag. Sie kennt weder Vorlagen noch
    die Standard-Vorlage noch die neuen Optionen (eigene Sonderzeichen,
    Ausschlüsse, Mindestanzahlen, Buchstabe am Anfang, deutsche Wortliste)
    und nimmt die Generator-Standards; `keystead-cli generate --length`
    erlaubt 5–128 (Core: 4–128).
  - Der Verlauf auf der Generator-Seite aktualisiert sich nicht von selbst,
    wenn die Erweiterung ein Passwort speichert (die Bridge sendet dafür
    kein `vault://changed`); sichtbar nach erneutem Öffnen der Seite.
  - „Verwenden“ im Editor-Popover speichert das Passwort sofort im Verlauf,
    auch wenn der Eintrag danach nicht gespeichert wird („Verwenden“ zählt
    als Benutzung, so entschieden).
  - Vorlagen gehören zum Gerät (`settings.json`), nicht zum Tresor: kein
    Export, kein Import. Versionen bis 2.0.0 verwerfen beim Speichern der
    Einstellungen die eigenen Vorlagen und die Standard-Wahl; die IDs des
    Verlaufs lassen sie beim Speichern des Tresors weg (die neue Version
    vergibt beim Öffnen neue – harmlos).
  - Die Erweiterung bekommt keine Vorlagenliste (die Bridge hat keine
    Nachricht dafür): Das Popup nennt nur „Standard-Vorlage der App“, eigene
    Optionen gelten je Browser.
  - Erweiterungen, deren 2.0.0-Popup Generator-Optionen gespeichert hat (das
    alte Popup speicherte jede Änderung, ohne „Anpassen“), gelten nach dem
    Update als „Eigene Einstellungen“ und gehen der Standard-Vorlage der App
    vor – für Vorschläge, Kontextmenü/Kürzel und „Login hinzufügen“, wie
    schon in 2.0.0. „App-Vorlage nutzen“ im Popup setzt zurück. So
    entschieden statt die alten Optionen still zu verwerfen; der Hinweis zur
    Standard-Vorlage in der App sagt es.
  - Gegen eine App vor der Überarbeitung (kein `generatorVersion` im
    `status`) sind die neuen Optionen in der Erweiterung gesperrt, nicht
    nachgebildet.
  - `LICENSE` beansprucht „the Software“ ohne Ausnahme für Fremdbestandteile
    (EFF-Wortliste CC BY 4.0, dys2p CC0); die Namensnennung steht in der App
    (Über Keystead), in `docs/LIESMICH.txt` und im README. Ob `LICENSE` einen
    Satz zu Drittanbieter-Inhalten bekommt, entscheidet der Besitzer.
  - Die deutsche Wortliste hat 7724 statt 7776 Wörter (52 entfernt) – pro
    Wort 0,01 Bit weniger als die EFF-Liste; die Anzeige rechnet mit der
    echten Größe.
- Erweiterung: geschlossene Shadow Roots sind nicht erreichbar (technische
  Grenze); Klicks in den ersten 500 ms nach Erscheinen werden bewusst ignoriert
  (mit Rückmeldung).
- CI: GitHub warnt wegen Node-20-Actions (`actions/checkout@v4`,
  `actions/setup-node@v4`) – irgendwann auf neuere Major-Versionen heben.
- Die Ende-zu-Ende-Testskripte (Playwright + echter Chromium + Debug-App) lagen
  nur im Scratch-Verzeichnis der Cloud-Sitzung und sind nicht im Repo. Für
  künftige Arbeit ggf. neu unter `tests/e2e/` anlegen.
