# Keystead Discord-Bot

`keystead-discord` ist ein kleiner Discord-Bot, der auf deinem NAS in Docker
läuft. Er liest die versiegelte **Bot-Datei** `keystead-discord.ksbot`, die
die Keystead-Desktop-App nach jeder Änderung in einen Ordner deiner Wahl
schreibt, und lässt dich in Discord Logins suchen, anzeigen und mit anderen
teilen.

Der Bot sieht nie deinen Tresor und nie dein Master-Passwort. In der Bot-Datei
stehen nur die Einträge (Logins und Notizen), die du in Keystead als
mit **„Für den Discord-Bot freigeben“** markiert hast – verschlüsselt mit einem eigenen, zufälligen
Bot-Schlüssel (XChaCha20-Poly1305).

## Befehle

Alle Antworten sind auf Deutsch. Nur die Discord-Konten in
`KEYSTEAD_OWNER_IDS` dürfen den Bot benutzen; alle anderen bekommen
„Kein Zugriff.“ (Ausnahme: der Empfänger einer Freigabe klickt seinen Button).

| Befehl | Was passiert |
| --- | --- |
| `/suche begriff:<text>` | Sucht in Name, Benutzername, Webseiten, Ordner, Tags und SSO-Angaben (beste Treffer zuerst, höchstens 25) und zeigt eine Auswahlliste. Ein Treffer öffnet die Eintragskarte. |
| `/zeige eintrag:<…>` | Zeigt die Eintragskarte. Das Feld schlägt beim Tippen passende Einträge vor. |
| `/teilen eintrag:<…> empfaenger:<@user> art:<Im Server\|Per DM> [stunden:<1–720>]` | Teilt einen Eintrag (siehe unten). |
| `/neu [typ:<Login\|Notiz>] [ordner] [tags] [favorit] [totp] [sso_anbieter] [sso_konto] [felder] [geheime_felder]` | Legt einen neuen Eintrag an (siehe unten). |
| `/status` | Tresorname, Anzahl Einträge, wann die Datei geschrieben wurde, aktive Freigaben, neu angelegte Einträge, die noch auf Keystead warten. |

Alle Antworten an dich sind **ephemer** (nur für dich sichtbar). Auf der
Eintragskarte sind Passwort, Einmalcode (TOTP, mit Restsekunden), Notizen
und verdeckte eigene Felder als Spoiler verdeckt – zum Anzeigen antippen.
Der Button „Teilen“ auf der Karte erklärt den `/teilen`-Befehl.

### Neue Einträge anlegen (`/neu`)

`/neu` öffnet ein Formular: Name, Benutzername, Passwort, Webseite(n) und
Notizen (bei `typ: Notiz` nur Name und Notiz). Alles Weitere gibst du schon
im Befehl an – jede Angabe ist freiwillig:

| Option | Bedeutung |
| --- | --- |
| `typ` | Login (Standard) oder Notiz. |
| `ordner` | Ordner; gibt es ihn noch nicht, wird er angelegt. |
| `tags` | Tags, mit Komma getrennt. |
| `favorit` | Als Favorit markieren. |
| `totp` | Schlüssel für Einmalcodes oder `otpauth://`-Link. |
| `sso_anbieter`, `sso_konto` | Anmeldung über Microsoft, Google … und das Konto dafür. |
| `felder` | Eigene Felder: `Name=Wert; Name2=Wert2`. |
| `geheime_felder` | Wie `felder`, aber verdeckt wie ein Passwort. |

Der Bot kennt deinen Tresor nicht und kann ihn nicht ändern. Er legt den
neuen Eintrag verschlüsselt (mit dem Bot-Schlüssel) im Unterordner
`keystead-discord-inbox` neben der Bot-Datei ab. **Keystead am PC übernimmt
ihn**, sobald der Tresor dort geöffnet und entsperrt ist (innerhalb von
etwa 30 Sekunden), gibt ihn für den Bot frei und löscht die Datei. Bis
dahin wartet der Eintrag; `/status` zeigt, wie viele warten. Der Bot kann
nur hinzufügen – nichts ändern oder löschen.

### Teilen

- **Im Server:** Der Bot schreibt eine normale Nachricht in den Kanal:
  „@Empfänger, @du hat dir „Name“ geteilt.“ mit dem Button
  **„Login anzeigen“**. In dieser Nachricht steht **kein Geheimnis**. Nur der
  Empfänger kann den Button benutzen und bekommt Benutzername, Passwort,
  Webseite und den aktuellen Einmalcode als ephemere Antwort; alle anderen
  bekommen „Das ist nicht für dich.“. Nach `stunden` (Standard:
  `KEYSTEAD_SHARE_TTL_HOURS`, 24) heißt es „Diese Freigabe ist abgelaufen.“.
  Die Daten werden erst beim Klick aus der aktuellen Bot-Datei gelesen – ist
  der Eintrag dort nicht mehr (Markierung entfernt, gelöscht), kommt
  „Dieser Eintrag ist nicht mehr freigegeben.“.
- **Per DM:** Der Bot schickt dem Empfänger den Login als Direktnachricht.
  Erlaubt der Empfänger keine DMs, sagt dir der Bot das und schlägt
  „Im Server“ vor. Eine DM bleibt bestehen, bis der Empfänger sie löscht.

**Freigaben liegen nur im Arbeitsspeicher.** Startet der Bot neu (Update,
NAS-Neustart), sind alle „Im Server“-Freigaben ungültig; der Button antwortet
dann „Diese Freigabe ist abgelaufen …“. Einfach neu teilen.

## 1. Discord-Anwendung und Bot anlegen

1. <https://discord.com/developers/applications> → **New Application**, Name
   z. B. „Keystead“.
2. Links **Bot** → **Reset Token** → Token kopieren. Das ist `DISCORD_TOKEN`
   (geheim halten!). **Public Bot** ausschalten, damit nur du ihn einladen
   kannst. Privilegierte Intents (Presence, Server Members, Message Content)
   braucht der Bot **nicht** – alles ausgeschaltet lassen.
3. **Einladen:** Links **General Information** die **Application ID**
   kopieren und diesen Link öffnen (`<APPLICATION_ID>` ersetzen):

   ```
   https://discord.com/oauth2/authorize?client_id=<APPLICATION_ID>&scope=bot%20applications.commands&permissions=2048
   ```

   Server wählen → **Autorisieren**. Der Bot schreibt denselben Link beim
   Start auch ins Log (`invite link …`), du kannst ihn also auch erst starten
   und dann den Link aus `docker logs keystead-discord` nehmen.
4. In Discord unter Einstellungen → Erweitert den **Entwicklermodus**
   einschalten. Dann Rechtsklick auf dich → **Benutzer-ID kopieren**
   (→ `KEYSTEAD_OWNER_IDS`) und Rechtsklick auf deinen Server →
   **Server-ID kopieren** (→ `KEYSTEAD_GUILD_ID`, optional).

Mit `KEYSTEAD_GUILD_ID` sind die Slash-Befehle sofort auf diesem Server da.
Ohne werden sie global angemeldet; das kann bei Discord bis zu einer Stunde
dauern, dafür gehen sie dann auch in der DM mit dem Bot.

## 2. Keystead einrichten

In der Desktop-App den Tresor öffnen, unter **Einstellungen → Discord-Bot**
„Discord-Bot verwenden“ einschalten, mit **Ordner wählen** eine Freigabe deines
NAS wählen (z. B. `\\nas\keystead-bot`) und mit **Schlüssel kopieren** den
Bot-Schlüssel in die Zwischenablage holen (→ `KEYSTEAD_BOT_KEY`; die App zeigt
ihn nie an). Dann bei den Logins und Notizen, die der Bot sehen soll, im Editor
„Für den Discord-Bot freigeben“ anhaken – oder in den Bot-Einstellungen
**„Alle Einträge freigeben“** einschalten, dann sieht der Bot alle Logins und
Notizen des Tresors. Die App schreibt
`keystead-discord.ksbot` nach jeder Änderung neu.

## 3. Bot auf dem NAS starten

Image bauen (im Wurzelordner des Repos, Docker mit BuildKit):

```sh
docker build -f crates/keystead-discord/Dockerfile -t keystead-discord .
```

`docker-compose.example.yml` als `docker-compose.yml` kopieren, den Pfad des
NAS-Ordners bei `volumes` anpassen (er wird nach `/data` eingehängt; der
Bot schreibt dort nur in den Unterordner `keystead-discord-inbox`, für
`/neu`) und die Geheimnisse in eine `.env` daneben schreiben:

```env
DISCORD_TOKEN=…
KEYSTEAD_BOT_KEY=…
KEYSTEAD_OWNER_IDS=123456789012345678
KEYSTEAD_GUILD_ID=987654321098765432
```

```sh
docker compose up -d
docker compose logs -f
```

Der Container läuft als Benutzer `10001` ohne Root-Rechte. Meldet das Log
`io:PermissionDenied`, darf dieser Benutzer die Datei nicht lesen – dann in
der Compose-Datei `user:` auf die UID/GID des NAS-Benutzers setzen, dem der
Ordner gehört, oder dem Ordner Leserechte für alle geben.

### Umgebungsvariablen

| Variable | Pflicht | Bedeutung |
| --- | --- | --- |
| `DISCORD_TOKEN` | ja | Bot-Token aus dem Developer Portal. |
| `KEYSTEAD_BOT_KEY` | ja | Bot-Schlüssel aus Keystead. Wird nie geloggt. |
| `KEYSTEAD_OWNER_IDS` | ja | Kommagetrennte Discord-Benutzer-IDs, die den Bot benutzen dürfen. |
| `KEYSTEAD_BOT_FILE` | nein | Pfad der Bot-Datei, Standard `/data/keystead-discord.ksbot`. |
| `KEYSTEAD_BOT_INBOX` | nein | Ordner für neue Einträge (`/neu`), Standard `keystead-discord-inbox` neben der Bot-Datei – dort sucht Keystead. |
| `KEYSTEAD_GUILD_ID` | nein | Server-ID: Befehle nur dort und sofort anmelden. Leer = global. |
| `KEYSTEAD_SHARE_TTL_HOURS` | nein | Standard-Gültigkeit einer „Im Server“-Freigabe in Stunden (1–720, Standard 24). |
| `RUST_LOG` | nein | Log-Stufe, Standard `info,serenity=warn`. |

Fehlt eine Pflichtvariable oder ist sie ungültig, beendet sich der Bot sofort
mit einer deutsch/englischen Meldung.

Der Bot prüft vor jedem Befehl und zusätzlich alle 30 Sekunden, ob sich
Änderungszeit oder Größe der Bot-Datei geändert haben, und liest sie dann neu.
Klappt das nicht (Datei fehlt, falscher Schlüssel, kaputt), behält er die
letzte gute Fassung und schreibt eine Warnung ohne Geheimnisse ins Log.

## Sicherheit

- **Discord ist nicht Ende-zu-Ende-verschlüsselt.** Was der Bot anzeigt oder
  per DM schickt, liegt im Klartext bei Discord. Markiere nur Einträge
  „für Discord“, bei denen dir das recht ist – nicht dein Bankkonto und nicht
  deinen E-Mail-Hauptzugang.
- Ephemere Antworten und Spoiler schützen vor Mitlesern im Kanal, nicht vor
  Discord selbst. DMs bleiben, bis der Empfänger sie löscht.
- Nur die markierten Logins und Notizen stehen in der Bot-Datei, verschlüsselt
  mit dem Bot-Schlüssel. Wer die Datei **und** den Schlüssel hat, kann genau
  diese Einträge lesen – nicht mehr.
- **Schlüssel oder Token verraten?** In Keystead einen neuen Bot-Schlüssel
  erzeugen (die App schreibt die Datei sofort neu, der alte Schlüssel taugt
  dann nichts mehr) und `KEYSTEAD_BOT_KEY` im Container ersetzen. Ein
  verratenes `DISCORD_TOKEN` im Developer Portal mit **Reset Token** ersetzen.
  Betroffene Passwörter ändern.
- `.env` und `docker-compose.yml` mit echten Werten gehören nicht in Git.
- „Im Server“-Freigaben liegen nur im Arbeitsspeicher und speichern keine
  Geheimnisse, nur Eintrags-ID, Besitzer, Empfänger und Ablaufzeit. Ein
  Neustart macht sie ungültig.
- Das Log enthält nur IDs, Anzahlen und Fehlercodes – nie Passwörter,
  TOTP-Schlüssel oder -Codes, Notizen, den Bot-Schlüssel oder das Token.

## Entwicklung

```sh
cargo test -p keystead-discord
cargo clippy -p keystead-discord --all-targets -- -D warnings
```

Suche, Freigaben, Karten/Texte (Spoiler-Escaping, Längenlimits), Konfiguration
und das Nachladen der Datei sind ohne Discord getestet; nur `src/bot.rs`
spricht mit Discord (serenity 0.12, rustls, keine Intents).
