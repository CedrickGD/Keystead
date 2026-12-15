//! `/neu`: what the owner types becomes a [`BotItem`] for the inbox.
//!
//! Pure text handling, independent of the Discord library.

use keystead_core::discord::{BotField, BotItem, BotItemKind, BOT_FIELDS_MAX};
use keystead_core::model::SsoData;

/// Ids of the inputs in the form (modal).
pub const F_NAME: &str = "name";
pub const F_USERNAME: &str = "username";
pub const F_PASSWORD: &str = "password";
pub const F_URIS: &str = "uris";
pub const F_NOTES: &str = "notes";

/// What the options of the `/new` command carry (the rest comes from the
/// form).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct NewOptions {
    pub kind: BotItemKind,
    pub folder: String,
    pub tags: String,
    pub favorite: bool,
    pub totp: String,
    pub sso_provider: String,
    pub sso_account: String,
    /// "Name=Value; Name2=Value2"
    pub fields: String,
    /// Like `fields`, masked like a password.
    pub hidden_fields: String,
}

// Never print a TOTP seed or a field value.
impl std::fmt::Debug for NewOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewOptions")
            .field("kind", &self.kind)
            .field("has_totp", &!self.totp.is_empty())
            .finish_non_exhaustive()
    }
}

/// What the form carries.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Form {
    pub name: String,
    pub username: String,
    pub password: String,
    pub uris: String,
    pub notes: String,
}

/// "Bank, Familie" → tags (trimmed, no empty ones).
pub fn parse_tags(text: &str) -> Vec<String> {
    text.split([',', ';', '\n'])
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Web addresses separated by spaces, commas or line breaks.
pub fn parse_uris(text: &str) -> Vec<String> {
    text.split(|c: char| c.is_whitespace() || c == ',')
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .map(str::to_owned)
        .collect()
}

/// "PIN=4711; Kundennummer=12" → fields. A part without `=` becomes a
/// field with that name and no value.
pub fn parse_fields(text: &str, hidden: bool) -> Vec<BotField> {
    text.split([';', '\n'])
        .filter_map(|part| {
            let (name, value) = match part.split_once('=') {
                Some((n, v)) => (n.trim(), v.trim()),
                None => (part.trim(), ""),
            };
            (!name.is_empty() || !value.is_empty()).then(|| BotField {
                name: name.to_owned(),
                value: value.to_owned(),
                hidden,
            })
        })
        .collect()
}

/// The item for the inbox. `None` without a name.
pub fn build(options: &NewOptions, form: &Form) -> Option<BotItem> {
    let name = form.name.trim();
    if name.is_empty() {
        return None;
    }
    let mut fields = parse_fields(&options.fields, false);
    fields.extend(parse_fields(&options.hidden_fields, true));
    fields.truncate(BOT_FIELDS_MAX);
    let mut item = BotItem {
        kind: options.kind,
        name: name.to_owned(),
        folder: options.folder.trim().to_owned(),
        tags: parse_tags(&options.tags),
        favorite: options.favorite,
        notes: form.notes.trim().to_owned(),
        fields,
        ..Default::default()
    };
    if options.kind == BotItemKind::Login {
        item.username = form.username.trim().to_owned();
        item.password = form.password.clone();
        item.uris = parse_uris(&form.uris);
        item.totp = options.totp.trim().to_owned();
        let (provider, account) = (options.sso_provider.trim(), options.sso_account.trim());
        if !provider.is_empty() || !account.is_empty() {
            item.sso = Some(SsoData {
                provider: provider.to_owned(),
                account: account.to_owned(),
                ..Default::default()
            });
        }
    }
    Some(item)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_tags_uris_and_fields() {
        assert_eq!(parse_tags(" Bank, Familie ;; x "), ["Bank", "Familie", "x"]);
        assert_eq!(
            parse_uris("https://a.de, b.de\n c.de"),
            ["https://a.de", "b.de", "c.de"]
        );
        let fields = parse_fields("PIN = 47=11; Kundennummer=12 ;; nur name", true);
        let got: Vec<_> = fields
            .iter()
            .map(|f| (f.name.as_str(), f.value.as_str(), f.hidden))
            .collect();
        assert_eq!(
            got,
            [
                ("PIN", "47=11", true),
                ("Kundennummer", "12", true),
                ("nur name", "", true)
            ]
        );
    }

    #[test]
    fn builds_a_login_with_everything() {
        let options = NewOptions {
            folder: " Streaming ".into(),
            tags: "Musik, Abo".into(),
            favorite: true,
            totp: " JBSWY3DPEHPK3PXP ".into(),
            sso_provider: "Google".into(),
            fields: "Plan=Familie".into(),
            hidden_fields: "PIN=4711".into(),
            ..Default::default()
        };
        let form = Form {
            name: " Spotify ".into(),
            username: " max ".into(),
            password: " pw mit rand ".into(),
            uris: "spotify.com open.spotify.com".into(),
            notes: " Zeile 1\nZeile 2 ".into(),
        };
        let item = build(&options, &form).unwrap();
        assert_eq!(item.kind, BotItemKind::Login);
        assert_eq!(
            (item.name.as_str(), item.folder.as_str()),
            ("Spotify", "Streaming")
        );
        assert_eq!(item.username, "max");
        // A password is taken as typed.
        assert_eq!(item.password, " pw mit rand ");
        assert_eq!(item.uris.len(), 2);
        assert_eq!(item.totp, "JBSWY3DPEHPK3PXP");
        assert_eq!(item.notes, "Zeile 1\nZeile 2");
        assert_eq!(item.tags, ["Musik", "Abo"]);
        assert!(item.favorite);
        assert_eq!(item.sso.as_ref().unwrap().provider, "Google");
        assert_eq!(item.fields.len(), 2);
        assert!(item.fields[1].hidden);
        assert!(!format!("{options:?}").contains("JBSWY"));
    }

    #[test]
    fn a_note_has_no_login_data_and_a_name_is_needed() {
        let options = NewOptions {
            kind: BotItemKind::Note,
            totp: "x".into(),
            ..Default::default()
        };
        let form = Form {
            name: "WLAN".into(),
            username: "u".into(),
            password: "p".into(),
            notes: "gast: 1234".into(),
            ..Default::default()
        };
        let item = build(&options, &form).unwrap();
        assert_eq!(item.kind, BotItemKind::Note);
        assert!(item.username.is_empty() && item.password.is_empty() && item.totp.is_empty());
        assert_eq!(item.notes, "gast: 1234");
        assert!(build(&options, &Form::default()).is_none());
    }
}
