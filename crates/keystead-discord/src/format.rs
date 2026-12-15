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
const TAGS_MAX: usize = 200;
/// A value shown for copying (message content limit is 2000).
const COPY_MAX: usize = 1800;
/// Labels of select options and autocomplete choices.
pub const LABEL_MAX: usize = 100;

pub const NO_ACCESS: &str = "This bot is private. You don't have access.";
pub const NOT_FOR_YOU: &str = "This share isn't for you.";
pub const SHARE_EXPIRED: &str = "This share has expired.";
pub const SHARE_UNKNOWN: &str = "This share has expired (or the bot was restarted since).";
pub const ITEM_GONE: &str = "This entry is no longer shared with the bot.";
pub const NO_FILE: &str =
    "The bot file could not be read yet. Check the Discord bot folder and key in Keystead.";
pub const NOT_FOUND: &str = "No matching entry found.";
pub const SERVER_ONLY: &str = "“In this chat” needs a chat the other person can see: a server channel, or your DM with them. Run `/share` there.";
pub const NO_BOTS: &str = "You can't share with a bot.";
pub const DM_FAILED: &str = "The DM could not be delivered: the bot can only write to people it shares a server with, and only if they allow DMs. Open your own DM with them, run `/share` there and pick “In this chat”.";
pub const FORM_EXPIRED: &str =
    "This form has expired (the bot was restarted). Run the command again.";
pub const EDIT_TOO_LONG: &str =
    "This entry holds more text than a Discord form can take. Edit it in Keystead.";
pub const IMPORT_BAD_TYPE: &str = "I can import a `.csv` (Chrome, Edge, Firefox, Bitwarden or a plain table) or a Bitwarden `.json` export.";
pub const IMPORT_TOO_LARGE: &str = "This file is too large (5 MB at most).";
pub const IMPORT_FAILED: &str = "The file could not be fetched from Discord. Nothing was imported.";
pub const NOTHING_LISTED: &str = "No entries match.";
pub const QUEUE_FAILED: &str = "The request could not be stored (the bot's inbox folder is not writable). Nothing was changed.";
/// When a queued request takes effect.
pub const WHEN: &str = "It takes effect as soon as Keystead on your PC is open and unlocked.";
pub const NEW_NO_NAME: &str = "An entry needs a name. Nothing was saved.";
pub const NEW_FAILED: &str =
    "The entry could not be stored (the bot's inbox folder is not writable). Nothing was saved.";
pub const NEW_OPTIONS_LOST: &str = "The bot was restarted while the form was open, so the extras from the command (folder, tags, TOTP, fields …) are missing. Add them in Keystead.";
pub const NO_PASSWORD: &str = "This entry has no password.";
pub const NO_TOTP: &str = "This entry has no valid one-time code key.";
pub const ERROR: &str = "Something went wrong. Please try again.";

/// How an answer is coloured and marked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Ok,
    Info,
    Warn,
    Error,
}

impl Tone {
    pub fn icon(self) -> &'static str {
        match self {
            Tone::Ok => "✅",
            Tone::Info => "ℹ️",
            Tone::Warn => "⚠️",
            Tone::Error => "⛔",
        }
    }

    /// Embed colour (RGB).
    pub fn colour(self) -> u32 {
        match self {
            Tone::Ok => 0x2e_a0_43,
            Tone::Info => 0x2f_6f_ed,
            Tone::Warn => 0xd2_99_22,
            Tone::Error => 0xda_36_33,
        }
    }
}

/// A short answer: icon and text.
pub fn notice(tone: Tone, text: &str) -> String {
    format!("{} {text}", tone.icon())
}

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

/// "Sign-in with Microsoft · account · organisation" (escaped), if any.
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
        format!("Sign-in with SSO · {}", parts.join(" · "))
    } else {
        format!("Sign-in with {}", parts.join(" · "))
    };
    Some(escape_max(&text, SSO_MAX))
}

/// Where a card is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardFor {
    /// The owner (`/show`, `/search`): with folder and tags.
    Owner,
    /// A share recipient: without the owner's folder.
    Recipient,
}

/// The card of `item`. Secrets (password, TOTP code, notes) are spoilers.
pub fn item_card(item: &BotItem, totp: &TotpView, target: CardFor) -> Card {
    let mut fields = Vec::new();
    if target == CardFor::Owner && !item.folder.trim().is_empty() {
        fields.push(field(
            "📁 Folder",
            escape_max(&item.folder, FOLDER_MAX),
            true,
        ));
    }
    if !item.username.is_empty() {
        fields.push(field(
            "👤 Username",
            escape_max(&item.username, USERNAME_MAX),
            true,
        ));
    }
    if item.kind == BotItemKind::Login {
        let pw = if item.password.is_empty() {
            "*(empty)*".to_owned()
        } else {
            spoiler(&item.password, PASSWORD_MAX)
        };
        fields.push(field("🔒 Password", pw, false));
    }
    match totp {
        TotpView::None => {}
        TotpView::Code(code) => fields.push(field(
            "⏱️ One-time code",
            format!(
                "{} · expires in {} s",
                spoiler(&code.code, 64),
                code.remaining
            ),
            false,
        )),
        TotpView::Invalid => fields.push(field(
            "⏱️ One-time code",
            "*The stored TOTP key is invalid.*".to_owned(),
            false,
        )),
    }
    if let Some(sso) = sso_line(item) {
        fields.push(field("🪪 Sign-in", sso, false));
    }
    if !item.uris.is_empty() {
        let name = if item.uris.len() == 1 {
            "🌐 Website"
        } else {
            "🌐 Websites"
        };
        fields.push(field(name, urls_text(&item.uris, URLS_MAX), false));
    }
    if item.kind == BotItemKind::Login && !item.notes.trim().is_empty() {
        fields.push(field(
            "🗒️ Notes",
            spoiler(item.notes.trim(), LOGIN_NOTES_MAX),
            false,
        ));
    }
    for f in item.fields.iter().take(FIELDS_SHOWN) {
        let name = if f.name.trim().is_empty() {
            "Field".to_owned()
        } else {
            truncate(f.name.trim(), FIELD_NAME_MAX)
        };
        let value = if f.value.is_empty() {
            "*(empty)*".to_owned()
        } else if f.hidden {
            spoiler(&f.value, FIELD_VALUE_MAX)
        } else {
            escape_max(&f.value, FIELD_VALUE_MAX)
        };
        fields.push(field(&name, value, false));
    }
    if item.fields.len() > FIELDS_SHOWN {
        fields.push(field(
            "More fields",
            format!("{} more in Keystead", item.fields.len() - FIELDS_SHOWN),
            false,
        ));
    }
    let description = (item.kind == BotItemKind::Note && !item.notes.trim().is_empty())
        .then(|| spoiler(&item.notes, NOTES_MAX));
    if target == CardFor::Owner && !item.tags.is_empty() {
        fields.push(field(
            "🏷️ Tags",
            escape_max(&item.tags.join(", "), TAGS_MAX),
            false,
        ));
    }
    let icon = match item.kind {
        BotItemKind::Login => "🔑",
        BotItemKind::Note => "📝",
    };
    let star = if target == CardFor::Owner && item.favorite {
        " ⭐"
    } else {
        ""
    };
    // Embed titles render little markdown; keep the name readable.
    let title = format!("{icon} {}{star}", item_label_max(item, TITLE_MAX - 8));
    Card {
        title,
        description,
        fields,
        footer: "Keystead · hidden values: tap to reveal".to_owned(),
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
        "🔑 <@{recipient_id}>, <@{owner_id}> shared **{}** with you.\nAvailable until {}.",
        escape_max(item_name, LABEL_MAX),
        discord_time(expires_at, 'f'),
    )
}

/// The header of a share sent by DM.
pub fn share_dm_text(owner_id: u64, item_name: &str) -> String {
    format!(
        "🔑 <@{owner_id}> shared **{}** with you. Store it somewhere safe and delete this message afterwards.",
        escape_max(item_name, LABEL_MAX)
    )
}

/// The owner's confirmation of a server share.
pub fn share_confirm_server(recipient_id: u64, item_name: &str, expires_at: i64) -> String {
    format!(
        "**{}** is shared with <@{recipient_id}> until {} ({}). Shares live only in the bot's memory and also end when it restarts.",
        escape_max(item_name, LABEL_MAX),
        discord_time(expires_at, 'f'),
        discord_time(expires_at, 'R'),
    )
}

/// The owner's confirmation of a DM share.
pub fn share_confirm_dm(recipient_id: u64, item_name: &str) -> String {
    format!(
        "**{}** was sent to <@{recipient_id}> by DM.",
        escape_max(item_name, LABEL_MAX)
    )
}

/// The answer of the item card's "Share" button.
pub fn share_hint(item_name: &str) -> String {
    format!(
        "To share it, use `/share` with the entry **{}**, the recipient and how: “In this chat” or “By DM”.",
        escape_max(item_name, LABEL_MAX)
    )
}

/// The header of a shared login the recipient opened.
pub fn share_opened(owner_id: u64, expires_at: i64) -> String {
    format!(
        "Shared by <@{owner_id}>, available until {}.",
        discord_time(expires_at, 'f')
    )
}

/// A secret for copying: a code block (the app's copy button takes it
/// as is); a value with a backtick cannot be fenced safely and comes as a
/// spoiler instead.
pub fn copy_block(value: &str) -> String {
    if value.contains('`') || utf16_len(value) > COPY_MAX {
        spoiler(value, COPY_MAX)
    } else {
        format!("```\n{value}\n```")
    }
}

/// `<t:…:style>` – Discord shows the time in the viewer's time zone.
pub fn discord_time(unix_ms: i64, style: char) -> String {
    format!("<t:{}:{style}>", unix_ms.div_euclid(1000))
}

fn plain_card(title: &str, description: Option<String>, fields: Vec<Field>) -> Card {
    Card {
        title: title.to_owned(),
        description,
        fields,
        footer: "Keystead".to_owned(),
    }
}

/// The `/status` answer.
pub fn status_card(file: Option<&BotFile>, active_shares: usize, waiting: usize) -> Card {
    let mut fields = Vec::new();
    let mut description = None;
    match file {
        None => description = Some(notice(Tone::Warn, NO_FILE)),
        Some(f) => {
            fields.push(field(
                "🗄️ Vault",
                escape_max(&f.vault_name, LABEL_MAX),
                true,
            ));
            fields.push(field("🔑 Entries", f.items.len().to_string(), true));
            fields.push(field(
                "🔄 Last update from Keystead",
                format!(
                    "{} ({})",
                    discord_time(f.exported_at, 'f'),
                    discord_time(f.exported_at, 'R')
                ),
                false,
            ));
        }
    }
    fields.push(field("🤝 Active shares", active_shares.to_string(), true));
    fields.push(field(
        "📥 Waiting for Keystead",
        if waiting == 0 {
            "nothing".to_owned()
        } else {
            format!("{waiting} new – open Keystead on your PC")
        },
        true,
    ));
    plain_card("Keystead bot", description, fields)
}

/// The `/help` answer.
pub fn help_card() -> Card {
    let line = |cmd: &str, what: &str| format!("`{cmd}` – {what}");
    let text = [
        line("/search", "find logins and notes, pick one from the list"),
        line("/show", "open one entry (suggests names while you type)"),
        line("/list", "browse by folder, tag or favorites"),
        line("/code", "the current one-time code of an entry"),
        line("/new", "add a login or note to Keystead"),
        line("/edit", "change an entry"),
        line("/delete", "move an entry to the trash"),
        line("/import", "drop in a CSV or Bitwarden JSON file"),
        line("/share", "give a login to someone: in this chat or by DM"),
        line("/generate", "make a strong password"),
        line("/status", "vault, entries, shares, what is waiting"),
    ]
    .join("\n");
    plain_card(
        "Keystead bot",
        Some(format!(
            "{text}\n\nEverything I answer is visible only to you. Passwords, codes and notes are hidden until you tap them. Add me to your account (not just a server) and the commands work in every chat – so you can share with people outside your servers from your DM with them."
        )),
        Vec::new(),
    )
}

/// The answer after `/new` took an item. Shows no secret.
pub fn new_item_card(item: &BotItem) -> Card {
    let mut fields = Vec::new();
    let kind = match item.kind {
        BotItemKind::Login => "Login",
        BotItemKind::Note => "Note",
    };
    fields.push(field("Type", kind.to_owned(), true));
    if !item.folder.is_empty() {
        fields.push(field(
            "📁 Folder",
            escape_max(&item.folder, FOLDER_MAX),
            true,
        ));
    }
    if !item.username.is_empty() {
        fields.push(field(
            "👤 Username",
            escape_max(&item.username, USERNAME_MAX),
            true,
        ));
    }
    if item.kind == BotItemKind::Login {
        let pw = if item.password.is_empty() {
            "none"
        } else {
            "set"
        };
        fields.push(field("🔒 Password", pw.to_owned(), true));
    }
    if !item.totp.is_empty() {
        fields.push(field("⏱️ One-time code", "set".to_owned(), true));
    }
    if let Some(sso) = sso_line(item) {
        fields.push(field("🪪 Sign-in", sso, false));
    }
    if !item.uris.is_empty() {
        fields.push(field("🌐 Websites", urls_text(&item.uris, 300), false));
    }
    if !item.tags.is_empty() {
        fields.push(field(
            "🏷️ Tags",
            escape_max(&item.tags.join(", "), TAGS_MAX),
            false,
        ));
    }
    let mut extras = Vec::new();
    if !item.notes.is_empty() {
        extras.push("notes".to_owned());
    }
    if !item.fields.is_empty() {
        extras.push(format!("{} extra field(s)", item.fields.len()));
    }
    if item.favorite {
        extras.push("favorite".to_owned());
    }
    if !extras.is_empty() {
        fields.push(field("Also saved", extras.join(", "), false));
    }
    Card {
        title: format!("✅ Saved: {}", item_label_max(item, TITLE_MAX - 12)),
        description: Some(
            "It shows up in Keystead as soon as the app on your PC is open and unlocked – and here shortly after."
                .to_owned(),
        ),
        fields,
        footer: "Keystead".to_owned(),
    }
}

/// The question of `/delete`.
pub fn delete_confirm(name: &str) -> String {
    format!(
        "Move **{}** to the trash? You can restore it from the trash in Keystead.",
        escape_max(name, LABEL_MAX)
    )
}

/// The answer after a `/delete` was confirmed.
pub fn delete_queued(name: &str) -> String {
    format!(
        "**{}** goes to the trash. {WHEN}",
        escape_max(name, LABEL_MAX)
    )
}

/// The answer after the form of `/edit` was sent.
pub fn edit_queued(name: &str) -> String {
    format!(
        "Your changes to **{}** are saved. {WHEN}",
        escape_max(name, LABEL_MAX)
    )
}

/// The answer after `/import` took a file.
pub fn import_queued(file: &str, bytes: usize) -> String {
    format!(
        "**{}** ({} KB) is queued for import. Entries you already have are skipped. {WHEN}",
        escape_max(file, LABEL_MAX),
        bytes.div_ceil(1024)
    )
}

/// The text above the result list of `/list`.
pub fn list_header(shown: usize, total: usize) -> String {
    if shown == total {
        format!("📋 {total} entries:")
    } else {
        format!("📋 {total} entries, showing the first {shown}:")
    }
}

/// The answer of `/generate`.
pub fn generated_text(password: &str) -> String {
    format!(
        "🎲 Here is a fresh password ({} characters):\n{}",
        password.chars().count(),
        copy_block(password)
    )
}

/// The text above the result list of `/search`.
pub fn search_header(query: &str, shown: usize, total: usize) -> String {
    let q = escape_max(query.trim(), LABEL_MAX);
    match (shown, total) {
        (0, _) => format!("🔍 No results for **{q}**."),
        (1, 1) => format!("🔍 1 result for **{q}**:"),
        (s, t) if s == t => format!("🔍 {t} results for **{q}**:"),
        (s, t) => format!("🔍 {t} results for **{q}**, showing the best {s}:"),
    }
}

fn item_label_max(item: &BotItem, max: usize) -> String {
    let name = if item.name.trim().is_empty() {
        "(no name)"
    } else {
        item.name.trim()
    };
    truncate(name, max)
}

/// Label of an item in a select menu or autocomplete list (plain text).
pub fn item_label(item: &BotItem) -> String {
    item_label_max(item, LABEL_MAX)
}

/// Second line of a select option: username, folder or kind.
pub fn item_hint(item: &BotItem) -> String {
    let mut parts = Vec::new();
    if !item.username.trim().is_empty() {
        parts.push(item.username.trim().to_owned());
    }
    if !item.folder.trim().is_empty() {
        parts.push(format!("Folder: {}", item.folder.trim()));
    }
    if parts.is_empty() {
        parts.push(match item.kind {
            BotItemKind::Login => "Login".to_owned(),
            BotItemKind::Note => "Note".to_owned(),
        });
    }
    truncate(&parts.join(" · "), LABEL_MAX)
}

/// Name of an autocomplete choice: "Name · username".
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
        assert_eq!(card.title, "🔑 Netflix");
        let get = |n: &str| {
            card.fields
                .iter()
                .find(|f| f.name == n)
                .map(|f| f.value.clone())
        };
        assert_eq!(get("📁 Folder").unwrap(), "Streaming");
        assert_eq!(get("👤 Username").unwrap(), "max\\_mustermann");
        assert_eq!(get("🔒 Password").unwrap(), "||a\\|b\\|\\|c\\`d\\\\e||");
        assert_eq!(
            get("⏱️ One-time code").unwrap(),
            "||123456|| · expires in 17 s"
        );
        assert_eq!(
            get("🪪 Sign-in").unwrap(),
            "Sign\\-in with Microsoft · max\\@firma\\.de · Firma GmbH"
        );
        assert_eq!(get("🌐 Website").unwrap(), "https://netflix.com/login");
        assert!(card.description.is_none());

        let rec = item_card(&item, &TotpView::None, CardFor::Recipient);
        assert!(rec
            .fields
            .iter()
            .all(|f| !f.name.contains("Folder") && !f.name.contains("One-time")));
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
        assert!(card.fields.iter().all(|f| !f.name.contains("Password")));
        assert!(card.text_len() <= 6000, "{}", card.text_len());
        let urls = &card
            .fields
            .iter()
            .find(|f| f.name == "🌐 Websites")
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
        let notes = card.fields.iter().find(|f| f.name == "🗒️ Notes").unwrap();
        assert!(notes.value.starts_with("||") && notes.value.ends_with("||"));
        assert!(card.fields.iter().any(|f| f.value == "7 more in Keystead"));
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
        assert!(value("More fields").is_none());
    }

    #[test]
    fn new_item_card_shows_no_secret() {
        let mut item = login();
        item.totp = "JBSWY3DPEHPK3PXP".into();
        item.notes = "geheime notiz".into();
        item.tags = vec!["Abo".into()];
        item.favorite = true;
        item.fields = vec![keystead_core::discord::BotField {
            name: "PIN".into(),
            value: "4711".into(),
            hidden: true,
        }];
        let card = new_item_card(&item);
        let all = format!("{card:?}");
        assert_eq!(card.title, "✅ Saved: Netflix");
        for secret in ["a|b", "JBSWY", "geheime", "4711"] {
            assert!(!all.contains(secret), "{secret}");
        }
        assert!(all.contains("notes, 1 extra field(s), favorite"));
        assert!(card.text_len() <= 6000);

        let mut owner = item.clone();
        owner.tags = vec!["Abo".into(), "Film".into()];
        let card = item_card(&owner, &TotpView::None, CardFor::Owner);
        assert_eq!(card.title, "🔑 Netflix ⭐");
        assert!(card.fields.iter().any(|f| f.value == escape("Abo, Film")));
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
            "🔑 <@2>, <@1> shared **Net\\*flix** with you.\nAvailable until <t:3600:f>."
        );
        assert!(share_confirm_server(2, "x", 0).contains("<@2>"));
        assert!(share_confirm_dm(2, "x").contains("by DM"));
        assert!(share_dm_text(1, "x").starts_with("🔑 <@1> shared **x** with you."));
        assert!(share_hint("x").contains("/share"));
        assert_eq!(
            share_opened(1, 5000),
            "Shared by <@1>, available until <t:5:f>."
        );
        assert_eq!(search_header("net", 0, 0), "🔍 No results for **net**.");
        assert_eq!(search_header("net", 1, 1), "🔍 1 result for **net**:");
        assert_eq!(
            search_header("net", 25, 30),
            "🔍 30 results for **net**, showing the best 25:"
        );
        assert_eq!(notice(Tone::Warn, "x"), "⚠️ x");
        assert_eq!(copy_block("pw*1"), "```\npw*1\n```");
        assert_eq!(copy_block("a`b"), "||a\\`b||");
        assert!(generated_text("abcd").contains("(4 characters)"));
        let file = BotFile {
            version: 1,
            vault_name: "Privat".into(),
            exported_at: 5000,
            items: vec![login()],
        };
        let card = status_card(Some(&file), 3, 0);
        let s = format!("{card:?}");
        assert!(s.contains("Privat") && s.contains("<t:5:f>") && s.contains("nothing"));
        assert!(card
            .fields
            .iter()
            .any(|f| f.name.contains("Active shares") && f.value == "3"));
        assert!(format!("{:?}", status_card(Some(&file), 3, 2)).contains("2 new"));
        let none = status_card(None, 0, 0);
        assert!(none.description.unwrap().contains("bot file"));
        assert!(help_card().description.unwrap().contains("/import"));
        assert!(delete_confirm("a*b").contains("a\\*b"));
        assert!(import_queued("x.csv", 1500).contains("(2 KB)"));
        assert_eq!(list_header(25, 61), "📋 61 entries, showing the first 25:");
        assert!(!s.contains("a|b"));
    }

    #[test]
    fn labels() {
        let item = login();
        assert_eq!(item_label(&item), "Netflix");
        assert_eq!(item_hint(&item), "max_mustermann · Folder: Streaming");
        assert_eq!(choice_label(&item), "Netflix · max_mustermann");
        let empty = BotItem::default();
        assert_eq!(item_label(&empty), "(no name)");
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
