//! Texts and item cards, independent of the Discord library.
//!
//! Lengths are counted in UTF-16 units, as Discord counts them.

use keystead_core::discord::{BotFile, BotItem, BotItemKind};
use keystead_core::totp::{self, TotpCode};

// Embed limits (Discord): title 256, description 4096, field value 1024,
// all text together 6000. The per-part limits below keep a full card under
// 6000.
pub const TITLE_MAX: usize = 256;
const FOLDER_MAX: usize = 100;
const USERNAME_MAX: usize = 256;
const PASSWORD_MAX: usize = 1024;
const SSO_MAX: usize = 300;
const URLS_MAX: usize = 1024;
pub const NOTES_MAX: usize = 2800;
/// Notes of a login (a field, not the description).
const LOGIN_NOTES_MAX: usize = 700;
const FIELD_NAME_MAX: usize = 64;
const FIELD_VALUE_MAX: usize = 200;
/// Custom fields shown on a card; the rest is counted.
const FIELDS_SHOWN: usize = 5;
/// Labels of select options and autocomplete choices.
pub const LABEL_MAX: usize = 100;

pub const NO_ACCESS: &str = "Kein Zugriff.";
pub const NOT_FOR_YOU: &str = "Das ist nicht für dich.";
pub const SHARE_EXPIRED: &str = "Diese Freigabe ist abgelaufen.";
pub const SHARE_UNKNOWN: &str =
    "Diese Freigabe ist abgelaufen (oder der Bot wurde inzwischen neu gestartet).";
pub const ITEM_GONE: &str = "Dieser Eintrag ist nicht mehr freigegeben.";
pub const NO_FILE: &str =
    "Die Bot-Datei konnte noch nicht gelesen werden. Prüfe in Keystead den Ordner des Discord-Bots und den Schlüssel.";
pub const NOT_FOUND: &str = "Kein passender Eintrag gefunden.";
pub const SERVER_ONLY: &str = "„Im Server“ geht nur in einem Server-Kanal. Nimm „Per DM“.";
pub const NO_BOTS: &str = "An Bots kann nichts geteilt werden.";
pub const DM_FAILED: &str = "Die DM konnte nicht zugestellt werden (der Empfänger erlaubt vermutlich keine DMs von Server-Mitgliedern). Teile den Eintrag stattdessen „Im Server“.";
pub const NEW_NO_NAME: &str = "Ohne Namen kann nichts angelegt werden.";
pub const NEW_FAILED: &str = "Der Eintrag konnte nicht abgelegt werden (der Eingangsordner des Bots ist nicht beschreibbar). Es wurde nichts gespeichert.";
pub const NEW_OPTIONS_LOST: &str = "Hinweis: Der Bot wurde zwischendurch neu gestartet – die Zusatzangaben aus dem Befehl (Ordner, Tags, TOTP, Felder …) fehlen und müssen in Keystead nachgetragen werden.";
pub const ERROR: &str = "Da ist etwas schiefgegangen. Bitte versuche es noch einmal.";

/// Length in UTF-16 units.
/// Bot permissions in the invite link: Send Messages (2048). Everything the
/// bot posts is an answer to an interaction, so this is all it ever needs.
pub const INVITE_PERMISSIONS: u64 = 2048;

/// The link that adds the bot (application `app_id`) to a server, with the
/// scopes `bot` and `applications.commands`.
pub fn invite_url(app_id: u64) -> String {
    format!(
        "https://discord.com/oauth2/authorize?client_id={app_id}&scope=bot%20applications.commands&permissions={INVITE_PERMISSIONS}"
    )
}

pub fn utf16_len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

fn escape_char(c: char, out: &mut String) {
    if c.is_ascii_punctuation() {
        out.push('\\');
    }
    out.push(c);
}

/// Escapes Discord markdown: a backslash before every ASCII punctuation
/// character (Discord drops a backslash before any such character).
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    s.chars().for_each(|c| escape_char(c, &mut out));
    out
}

/// [`escape`]d text of at most `max` UTF-16 units; cut text ends with "…".
pub fn escape_max(s: &str, max: usize) -> String {
    let full = escape(s);
    if utf16_len(&full) <= max {
        return full;
    }
    let budget = max.saturating_sub(1);
    let mut out = String::new();
    let mut len = 0;
    for c in s.chars() {
        let mut part = String::new();
        escape_char(c, &mut part);
        let l = utf16_len(&part);
        if len + l > budget {
            break;
        }
        len += l;
        out.push_str(&part);
    }
    out.push('…');
    out
}

/// Plain text cut to `max` UTF-16 units (for labels, no markdown).
pub fn truncate(s: &str, max: usize) -> String {
    if utf16_len(s) <= max {
        return s.to_owned();
    }
    let mut out = String::new();
    let mut len = 0;
    for c in s.chars() {
        if len + c.len_utf16() > max.saturating_sub(1) {
            break;
        }
        len += c.len_utf16();
        out.push(c);
    }
    out.push('…');
    out
}

/// `s` as a Discord spoiler `||…||`, escaped so that `|` or `` ` `` in it
/// cannot end the spoiler early, at most `max` UTF-16 units in total.
pub fn spoiler(s: &str, max: usize) -> String {
    format!("||{}||", escape_max(s, max.saturating_sub(4)))
}

/// A URL as is if it is safe to show unescaped (keeps it clickable),
/// otherwise escaped.
fn url_text(u: &str) -> String {
    let plain = (u.starts_with("https://") || u.starts_with("http://"))
        && !u
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '|' | '`' | '>' | '<'));
    if plain {
        u.to_owned()
    } else {
        escape(u)
    }
}

/// The URLs as lines, cut to `max` (whole lines only, then "…").
fn urls_text(uris: &[String], max: usize) -> String {
    let mut out = String::new();
    for u in uris {
        let line = url_text(u);
        let extra = if out.is_empty() { 0 } else { 1 };
        if utf16_len(&out) + extra + utf16_len(&line) > max.saturating_sub(2) {
            if out.is_empty() {
                return escape_max(u, max);
            }
            out.push_str("\n…");
            break;
        }
        if extra == 1 {
            out.push('\n');
        }
        out.push_str(&line);
    }
    out
}

/// TOTP state of an item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TotpView {
    None,
    Code(TotpCode),
    Invalid,
}

impl TotpView {
    /// The current code of `seed` ("" = none).
    pub fn now(seed: &str) -> Self {
        if seed.trim().is_empty() {
            return TotpView::None;
        }
        match totp::totp_now(seed) {
            Ok(code) => TotpView::Code(code),
            Err(_) => TotpView::Invalid,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub value: String,
    pub inline: bool,
}

/// An embed without Discord types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub title: String,
    pub description: Option<String>,
    pub fields: Vec<Field>,
    pub footer: String,
}

impl Card {
    /// All text of the card in UTF-16 units (Discord's 6000 limit).
    pub fn text_len(&self) -> usize {
        utf16_len(&self.title)
            + self.description.as_deref().map_or(0, utf16_len)
            + self
                .fields
                .iter()
                .map(|f| utf16_len(&f.name) + utf16_len(&f.value))
                .sum::<usize>()
            + utf16_len(&self.footer)
    }
}

fn field(name: &str, value: String, inline: bool) -> Field {
    Field {
        name: name.to_owned(),
        value,
        inline,
    }
}

/// "Anmeldung über Microsoft · konto · Organisation" (escaped), if any.
pub fn sso_line(item: &BotItem) -> Option<String> {
    let sso = item.sso.as_ref()?;
    let parts: Vec<&str> = [&sso.provider, &sso.account, &sso.organization]
        .into_iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        return None;
    }
    let text = if sso.provider.trim().is_empty() {
        format!("Anmeldung über SSO · {}", parts.join(" · "))
    } else {
        format!("Anmeldung über {}", parts.join(" · "))
    };
    Some(escape_max(&text, SSO_MAX))
}

/// Where a card is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardFor {
    /// The owner (`/zeige`, `/suche`): with folder.
    Owner,
    /// A share recipient: without the owner's folder.
    Recipient,
}

/// The card of `item`. Secrets (password, TOTP code, notes) are spoilers.
pub fn item_card(item: &BotItem, totp: &TotpView, target: CardFor) -> Card {
    let mut fields = Vec::new();
    if target == CardFor::Owner && !item.folder.trim().is_empty() {
        fields.push(field("Ordner", escape_max(&item.folder, FOLDER_MAX), true));
    }
    if !item.username.is_empty() {
        fields.push(field(
            "Benutzername",
            escape_max(&item.username, USERNAME_MAX),
            true,
        ));
    }
    if item.kind == BotItemKind::Login {
        let pw = if item.password.is_empty() {
            "*(leer)*".to_owned()
        } else {
            spoiler(&item.password, PASSWORD_MAX)
        };
        fields.push(field("Passwort", pw, false));
    }
    match totp {
        TotpView::None => {}
        TotpView::Code(code) => fields.push(field(
            "Einmalcode (TOTP)",
            format!(
                "{} · noch {} s gültig",
                spoiler(&code.code, 64),
                code.remaining
            ),
            false,
        )),
        TotpView::Invalid => fields.push(field(
            "Einmalcode (TOTP)",
            "*Der gespeicherte TOTP-Schlüssel ist ungültig.*".to_owned(),
            false,
        )),
    }
    if let Some(sso) = sso_line(item) {
        fields.push(field("Anmeldung", sso, false));
    }
    if !item.uris.is_empty() {
        let name = if item.uris.len() == 1 {
            "Webseite"
        } else {
            "Webseiten"
        };
        fields.push(field(name, urls_text(&item.uris, URLS_MAX), false));
    }
    if item.kind == BotItemKind::Login && !item.notes.trim().is_empty() {
        fields.push(field(
            "Notizen",
            spoiler(item.notes.trim(), LOGIN_NOTES_MAX),
            false,
        ));
    }
    for f in item.fields.iter().take(FIELDS_SHOWN) {
        let name = if f.name.trim().is_empty() {
            "Feld".to_owned()
        } else {
            truncate(f.name.trim(), FIELD_NAME_MAX)
        };
        let value = if f.value.is_empty() {
            "*(leer)*".to_owned()
        } else if f.hidden {
            spoiler(&f.value, FIELD_VALUE_MAX)
        } else {
            escape_max(&f.value, FIELD_VALUE_MAX)
        };
        fields.push(field(&name, value, false));
    }
    if item.fields.len() > FIELDS_SHOWN {
        fields.push(field(
            "Weitere Felder",
            format!("{} weitere in Keystead", item.fields.len() - FIELDS_SHOWN),
            false,
        ));
    }
    let description = (item.kind == BotItemKind::Note && !item.notes.trim().is_empty())
        .then(|| spoiler(&item.notes, NOTES_MAX));
    let title = if item.name.trim().is_empty() {
        "(ohne Namen)".to_owned()
    } else {
        // Embed titles render little markdown; keep the name readable.
        truncate(item.name.trim(), TITLE_MAX)
    };
    Card {
        title,
        description,
        fields,
        footer: "Keystead · Geheimes ist verdeckt – zum Anzeigen antippen".to_owned(),
    }
}

/// The public message of a server share. Contains no secret.
pub fn share_announcement(
    owner_id: u64,
    recipient_id: u64,
    item_name: &str,
    expires_at: i64,
) -> String {
    format!(
        "<@{recipient_id}>, <@{owner_id}> hat dir „{}“ geteilt.\nGültig bis {}.",
        escape_max(item_name, LABEL_MAX),
        discord_time(expires_at, 'f'),
    )
}

/// The header of a share sent by DM.
pub fn share_dm_text(owner_id: u64, item_name: &str) -> String {
    format!(
        "<@{owner_id}> hat dir „{}“ geteilt. Bitte speichere die Daten an einem sicheren Ort und lösche diese Nachricht danach.",
        escape_max(item_name, LABEL_MAX)
    )
}

/// The owner's confirmation of a server share.
pub fn share_confirm_server(recipient_id: u64, item_name: &str, expires_at: i64) -> String {
    format!(
        "„{}“ ist für <@{recipient_id}> freigegeben – bis {} ({}). Freigaben liegen nur im Speicher des Bots und verfallen auch, wenn er neu startet.",
        escape_max(item_name, LABEL_MAX),
        discord_time(expires_at, 'f'),
        discord_time(expires_at, 'R'),
    )
}

/// The owner's confirmation of a DM share.
pub fn share_confirm_dm(recipient_id: u64, item_name: &str) -> String {
    format!(
        "„{}“ wurde <@{recipient_id}> per DM geschickt.",
        escape_max(item_name, LABEL_MAX)
    )
}

/// The answer of the item card's "Teilen" button.
pub fn share_hint(item_name: &str) -> String {
    format!(
        "Zum Teilen: `/teilen` mit Eintrag „{}“, Empfänger und Art („Im Server“ oder „Per DM“).",
        escape_max(item_name, LABEL_MAX)
    )
}

/// `<t:…:style>` – Discord shows the time in the viewer's time zone.
pub fn discord_time(unix_ms: i64, style: char) -> String {
    format!("<t:{}:{style}>", unix_ms.div_euclid(1000))
}

/// The `/status` answer.
pub fn status_text(file: Option<&BotFile>, active_shares: usize, waiting: usize) -> String {
    let mut text = match file {
        None => format!("{NO_FILE}\nAktive Freigaben: {active_shares}"),
        Some(f) => format!(
            "**Tresor:** {}\n**Einträge für Discord:** {}\n**Datei geschrieben:** {} ({})\n**Aktive Freigaben:** {}",
            escape_max(&f.vault_name, LABEL_MAX),
            f.items.len(),
            discord_time(f.exported_at, 'f'),
            discord_time(f.exported_at, 'R'),
            active_shares,
        ),
    };
    if waiting > 0 {
        text.push_str(&format!(
            "\n**Neu angelegt, wartet auf Keystead am PC:** {waiting}"
        ));
    }
    text
}

/// The answer after `/neu` took an item.
pub fn new_item_saved(name: &str) -> String {
    format!(
        "„{}“ ist abgelegt. Der Eintrag erscheint in Keystead, sobald die App am PC geöffnet und entsperrt ist – kurz danach findest du ihn auch hier.",
        escape_max(name.trim(), LABEL_MAX)
    )
}

/// The text above the result list of `/suche`.
pub fn search_header(query: &str, shown: usize, total: usize) -> String {
    let q = escape_max(query.trim(), LABEL_MAX);
    match (shown, total) {
        (0, _) => format!("Nichts gefunden für „{q}“."),
        (1, 1) => format!("1 Treffer für „{q}“:"),
        (s, t) if s == t => format!("{t} Treffer für „{q}“:"),
        (s, t) => format!("{t} Treffer für „{q}“, die besten {s}:"),
    }
}

/// Label of an item in a select menu or autocomplete list (plain text).
pub fn item_label(item: &BotItem) -> String {
    let name = if item.name.trim().is_empty() {
        "(ohne Namen)"
    } else {
        item.name.trim()
    };
    truncate(name, LABEL_MAX)
}

/// Second line of a select option: username, folder or kind.
pub fn item_hint(item: &BotItem) -> String {
    let mut parts = Vec::new();
    if !item.username.trim().is_empty() {
        parts.push(item.username.trim().to_owned());
    }
    if !item.folder.trim().is_empty() {
        parts.push(format!("Ordner: {}", item.folder.trim()));
    }
    if parts.is_empty() {
        parts.push(match item.kind {
            BotItemKind::Login => "Login".to_owned(),
            BotItemKind::Note => "Notiz".to_owned(),
        });
    }
    truncate(&parts.join(" · "), LABEL_MAX)
}

/// Name of an autocomplete choice: "Name · Benutzername".
pub fn choice_label(item: &BotItem) -> String {
    let name = item_label(item);
    if item.username.trim().is_empty() {
        name
    } else {
        truncate(&format!("{name} · {}", item.username.trim()), LABEL_MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use keystead_core::model::SsoData;

    fn login() -> BotItem {
        BotItem {
            id: "1".into(),
            name: "Netflix".into(),
            folder: "Streaming".into(),
            username: "max_mustermann".into(),
            password: "a|b||c`d\\e".into(),
            uris: vec!["https://netflix.com/login".into()],
            ..Default::default()
        }
    }

    #[test]
    fn escape_covers_markdown() {
        assert_eq!(escape("a|b`c*d_e~f\\g>h"), "a\\|b\\`c\\*d\\_e\\~f\\\\g\\>h");
        assert_eq!(escape("äöü ß 123"), "äöü ß 123");
    }

    #[test]
    fn spoiler_cannot_be_broken_out_of() {
        let s = spoiler("x||y`z", 100);
        assert_eq!(s, "||x\\|\\|y\\`z||");
        // Inside the outer markers, every | is escaped.
        let inner = &s[2..s.len() - 2];
        assert!(!inner.replace("\\|", "").contains('|'));
    }

    #[test]
    fn truncation_respects_utf16_limits() {
        let long = "😀".repeat(100); // 200 UTF-16 units
        let s = spoiler(&long, 51);
        assert!(utf16_len(&s) <= 51);
        assert!(s.ends_with("…||"));
        let e = escape_max(&"|".repeat(100), 21);
        assert!(utf16_len(&e) <= 21);
        assert!(!e.ends_with("\\…"), "no dangling escape: {e}");
        assert_eq!(truncate("abcdef", 4), "abc…");
        assert_eq!(truncate("abc", 4), "abc");
        assert_eq!(escape_max("abc", 3), "abc");
    }

    #[test]
    fn owner_card_has_all_parts_and_hides_secrets() {
        let mut item = login();
        item.sso = Some(SsoData {
            provider: "Microsoft".into(),
            account: "max@firma.de".into(),
            organization: "Firma GmbH".into(),
        });
        let totp = TotpView::Code(TotpCode {
            code: "123456".into(),
            period: 30,
            remaining: 17,
        });
        let card = item_card(&item, &totp, CardFor::Owner);
        assert_eq!(card.title, "Netflix");
        let get = |n: &str| {
            card.fields
                .iter()
                .find(|f| f.name == n)
                .map(|f| f.value.clone())
        };
        assert_eq!(get("Ordner").unwrap(), "Streaming");
        assert_eq!(get("Benutzername").unwrap(), "max\\_mustermann");
        assert_eq!(get("Passwort").unwrap(), "||a\\|b\\|\\|c\\`d\\\\e||");
        assert_eq!(
            get("Einmalcode (TOTP)").unwrap(),
            "||123456|| · noch 17 s gültig"
        );
        assert_eq!(
            get("Anmeldung").unwrap(),
            "Anmeldung über Microsoft · max\\@firma\\.de · Firma GmbH"
        );
        assert_eq!(get("Webseite").unwrap(), "https://netflix.com/login");
        assert!(card.description.is_none());

        let rec = item_card(&item, &TotpView::None, CardFor::Recipient);
        assert!(rec
            .fields
            .iter()
            .all(|f| f.name != "Ordner" && !f.name.contains("TOTP")));
    }

    #[test]
    fn note_card_and_limits() {
        let item = BotItem {
            kind: BotItemKind::Note,
            name: "N".repeat(500),
            notes: "|".repeat(10_000),
            username: "u".repeat(5000),
            folder: "f".repeat(500),
            uris: (0..100)
                .map(|n| format!("https://example{n}.com/{}", "p".repeat(50)))
                .collect(),
            sso: Some(SsoData {
                provider: "P".repeat(500),
                ..Default::default()
            }),
            ..Default::default()
        };
        let card = item_card(&item, &TotpView::Invalid, CardFor::Owner);
        let desc = card.description.as_deref().unwrap();
        assert!(desc.starts_with("||\\|") && desc.ends_with("…||"));
        assert!(utf16_len(desc) <= NOTES_MAX);
        assert!(utf16_len(&card.title) <= TITLE_MAX);
        assert!(card.fields.iter().all(|f| utf16_len(&f.value) <= 1024));
        assert!(card.fields.iter().all(|f| f.name != "Passwort"));
        assert!(card.text_len() <= 6000, "{}", card.text_len());
        let urls = &card
            .fields
            .iter()
            .find(|f| f.name == "Webseiten")
            .unwrap()
            .value;
        assert!(urls.ends_with('…'));

        // A full login card stays under the limit as well.
        let mut big = login();
        big.name = "N".repeat(500);
        big.password = "|".repeat(5000);
        big.username = "_".repeat(5000);
        big.folder = "*".repeat(500);
        big.uris = item.uris.clone();
        big.sso = item.sso.clone();
        let totp = TotpView::Code(TotpCode {
            code: "12345678".into(),
            period: 30,
            remaining: 1,
        });
        big.notes = "|".repeat(10_000);
        big.fields = (0..12)
            .map(|n| keystead_core::discord::BotField {
                name: "F".repeat(300),
                value: "|".repeat(3000),
                hidden: n % 2 == 0,
            })
            .collect();
        let card = item_card(&big, &totp, CardFor::Owner);
        assert!(card.text_len() <= 6000, "{}", card.text_len());
        assert!(card.fields.iter().all(|f| utf16_len(&f.value) <= 1024));
        assert!(card.fields.len() <= 25);
        let notes = card.fields.iter().find(|f| f.name == "Notizen").unwrap();
        assert!(notes.value.starts_with("||") && notes.value.ends_with("||"));
        assert_eq!(card.fields.last().unwrap().value, "7 weitere in Keystead");
    }

    #[test]
    fn custom_fields_are_shown_hidden_ones_as_spoilers() {
        let mut item = login();
        item.fields = vec![
            keystead_core::discord::BotField {
                name: "Kundennummer".into(),
                value: "12_34".into(),
                hidden: false,
            },
            keystead_core::discord::BotField {
                name: "PIN".into(),
                value: "4711".into(),
                hidden: true,
            },
        ];
        let card = item_card(&item, &TotpView::None, CardFor::Recipient);
        let value = |name: &str| {
            card.fields
                .iter()
                .find(|f| f.name == name)
                .map(|f| f.value.clone())
        };
        assert_eq!(value("Kundennummer").unwrap(), escape("12_34"));
        assert_eq!(value("PIN").unwrap(), "||4711||");
        assert!(value("Weitere Felder").is_none());
    }

    #[test]
    fn odd_urls_are_escaped() {
        assert_eq!(url_text("https://a.de/x_y"), "https://a.de/x_y");
        assert_eq!(url_text("https://a.de/x|y"), escape("https://a.de/x|y"));
        assert_eq!(
            url_text("android://app"),
            "android://app".replace(':', "\\:").replace('/', "\\/")
        );
    }

    #[test]
    fn texts() {
        let a = share_announcement(1, 2, "Net*flix", 3_600_000);
        assert_eq!(
            a,
            "<@2>, <@1> hat dir „Net\\*flix“ geteilt.\nGültig bis <t:3600:f>."
        );
        assert!(share_confirm_server(2, "x", 0).contains("<@2>"));
        assert!(share_confirm_dm(2, "x").contains("per DM"));
        assert!(share_dm_text(1, "x").starts_with("<@1> hat dir „x“ geteilt."));
        assert!(share_hint("x").contains("/teilen"));
        assert_eq!(search_header("net", 0, 0), "Nichts gefunden für „net“.");
        assert_eq!(search_header("net", 1, 1), "1 Treffer für „net“:");
        assert_eq!(
            search_header("net", 25, 30),
            "30 Treffer für „net“, die besten 25:"
        );
        let file = BotFile {
            version: 1,
            vault_name: "Privat".into(),
            exported_at: 5000,
            items: vec![login()],
        };
        let s = status_text(Some(&file), 3, 0);
        assert!(!s.contains("wartet"));
        assert!(status_text(Some(&file), 3, 2).contains("wartet auf Keystead am PC:** 2"));
        assert!(
            s.contains("Privat") && s.contains("<t:5:f>") && s.contains("**Aktive Freigaben:** 3")
        );
        assert!(status_text(None, 0, 0).contains("Bot-Datei"));
        assert!(!s.contains("a|b"));
    }

    #[test]
    fn labels() {
        let item = login();
        assert_eq!(item_label(&item), "Netflix");
        assert_eq!(item_hint(&item), "max_mustermann · Ordner: Streaming");
        assert_eq!(choice_label(&item), "Netflix · max_mustermann");
        let empty = BotItem::default();
        assert_eq!(item_label(&empty), "(ohne Namen)");
        assert_eq!(item_hint(&empty), "Login");
        let long = BotItem {
            name: "x".repeat(300),
            ..Default::default()
        };
        assert_eq!(utf16_len(&choice_label(&long)), LABEL_MAX);
    }

    #[test]
    fn invite_link() {
        assert_eq!(
            invite_url(123),
            "https://discord.com/oauth2/authorize?client_id=123&scope=bot%20applications.commands&permissions=2048"
        );
    }
}
