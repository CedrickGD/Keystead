//! Configuration from environment variables.

use std::fmt;
use std::path::PathBuf;

use keystead_core::crypto::SecretKey;
use keystead_core::discord;
use zeroize::Zeroizing;

/// Default path of the bot file inside the container.
pub const DEFAULT_BOT_FILE: &str = "/data/keystead-discord.ksbot";
/// Default lifetime of a server share in hours.
pub const DEFAULT_SHARE_TTL_HOURS: u32 = 24;
/// Longest allowed share lifetime (30 days).
pub const MAX_SHARE_TTL_HOURS: u32 = 720;

pub struct Config {
    pub token: String,
    pub key: SecretKey,
    pub bot_file: PathBuf,
    /// Folder `/new` writes new items into (the desktop app reads it).
    pub inbox: PathBuf,
    pub owner_ids: Vec<u64>,
    pub guild_id: Option<u64>,
    pub share_ttl_hours: u32,
}

// Never print the token or the key.
impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("bot_file", &self.bot_file)
            .field("inbox", &self.inbox)
            .field("owner_ids", &self.owner_ids)
            .field("guild_id", &self.guild_id)
            .field("share_ttl_hours", &self.share_ttl_hours)
            .finish_non_exhaustive()
    }
}

/// A configuration error, German and English.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError(pub String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

fn err(de: &str, en: &str) -> ConfigError {
    ConfigError(format!("{de} / {en}"))
}

fn parse_id(s: &str) -> Option<u64> {
    s.trim().parse::<u64>().ok().filter(|id| *id != 0)
}

impl Config {
    /// Reads the configuration from the process environment.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    /// Reads the configuration through `get` (testable).
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let non_empty = |name: &str| get(name).filter(|v| !v.trim().is_empty());

        let token = non_empty("DISCORD_TOKEN")
            .ok_or_else(|| {
                err(
                    "DISCORD_TOKEN fehlt (Bot-Token aus dem Discord Developer Portal)",
                    "DISCORD_TOKEN is missing (bot token from the Discord Developer Portal)",
                )
            })?
            .trim()
            .to_owned();

        let key_text = Zeroizing::new(non_empty("KEYSTEAD_BOT_KEY").ok_or_else(|| {
            err(
                "KEYSTEAD_BOT_KEY fehlt (Schlüssel aus Keystead → Discord-Bot)",
                "KEYSTEAD_BOT_KEY is missing (key from Keystead → Discord bot)",
            )
        })?);
        let key = discord::parse_key(&key_text).map_err(|_| {
            err(
                "KEYSTEAD_BOT_KEY ist ungültig (erwartet: der Schlüssel aus Keystead → Einstellungen → Discord-Bot → „Schlüssel kopieren“)",
                "KEYSTEAD_BOT_KEY is invalid (expected: the key from Keystead → Settings → Discord bot → “Copy key”)",
            )
        })?;

        let bot_file = non_empty("KEYSTEAD_BOT_FILE")
            .map(|p| PathBuf::from(p.trim()))
            .unwrap_or_else(|| PathBuf::from(DEFAULT_BOT_FILE));

        // The desktop app looks next to the bot file.
        let inbox = non_empty("KEYSTEAD_BOT_INBOX")
            .map(|p| PathBuf::from(p.trim()))
            .unwrap_or_else(|| {
                bot_file
                    .parent()
                    .unwrap_or_else(|| std::path::Path::new(""))
                    .join(discord::BOT_INBOX_DIR)
            });

        let owners_raw = non_empty("KEYSTEAD_OWNER_IDS").ok_or_else(|| {
            err(
                "KEYSTEAD_OWNER_IDS fehlt (kommagetrennte Discord-Benutzer-IDs)",
                "KEYSTEAD_OWNER_IDS is missing (comma-separated Discord user ids)",
            )
        })?;
        let mut owner_ids = Vec::new();
        for part in owners_raw.split(',').filter(|p| !p.trim().is_empty()) {
            let id = parse_id(part).ok_or_else(|| {
                err(
                    &format!("KEYSTEAD_OWNER_IDS: „{}“ ist keine Discord-ID", part.trim()),
                    &format!(
                        "KEYSTEAD_OWNER_IDS: \"{}\" is not a Discord id",
                        part.trim()
                    ),
                )
            })?;
            if !owner_ids.contains(&id) {
                owner_ids.push(id);
            }
        }
        if owner_ids.is_empty() {
            return Err(err(
                "KEYSTEAD_OWNER_IDS enthält keine ID",
                "KEYSTEAD_OWNER_IDS contains no id",
            ));
        }

        let guild_id = match non_empty("KEYSTEAD_GUILD_ID") {
            None => None,
            Some(v) => Some(parse_id(&v).ok_or_else(|| {
                err(
                    "KEYSTEAD_GUILD_ID ist keine Server-ID",
                    "KEYSTEAD_GUILD_ID is not a server (guild) id",
                )
            })?),
        };

        let share_ttl_hours = match non_empty("KEYSTEAD_SHARE_TTL_HOURS") {
            None => DEFAULT_SHARE_TTL_HOURS,
            Some(v) => v
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|h| (1..=MAX_SHARE_TTL_HOURS).contains(h))
                .ok_or_else(|| {
                    err(
                        &format!(
                            "KEYSTEAD_SHARE_TTL_HOURS muss eine Zahl von 1 bis {MAX_SHARE_TTL_HOURS} sein"
                        ),
                        &format!(
                            "KEYSTEAD_SHARE_TTL_HOURS must be a number from 1 to {MAX_SHARE_TTL_HOURS}"
                        ),
                    )
                })?,
        };

        Ok(Config {
            token,
            key,
            bot_file,
            inbox,
            owner_ids,
            guild_id,
            share_ttl_hours,
        })
    }

    pub fn is_owner(&self, user_id: u64) -> bool {
        self.owner_ids.contains(&user_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn key() -> String {
        discord::new_key().unwrap()
    }

    fn cfg(vars: &[(&str, &str)]) -> Result<Config, ConfigError> {
        let map: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Config::from_lookup(|name| map.get(name).cloned())
    }

    #[test]
    fn minimal_config_uses_defaults() {
        let k = key();
        let c = cfg(&[
            ("DISCORD_TOKEN", " tok "),
            ("KEYSTEAD_BOT_KEY", &k),
            ("KEYSTEAD_OWNER_IDS", "123, 456,123,"),
        ])
        .unwrap();
        assert_eq!(c.token, "tok");
        assert_eq!(c.bot_file, PathBuf::from(DEFAULT_BOT_FILE));
        assert_eq!(c.inbox, PathBuf::from("/data").join(discord::BOT_INBOX_DIR));
        assert_eq!(c.owner_ids, [123, 456]);
        assert_eq!(c.guild_id, None);
        assert_eq!(c.share_ttl_hours, 24);
        assert!(c.is_owner(456) && !c.is_owner(789));
        let dbg = format!("{c:?}");
        assert!(!dbg.contains("tok") && !dbg.contains(&k));
    }

    #[test]
    fn all_options() {
        let k = key();
        let c = cfg(&[
            ("DISCORD_TOKEN", "tok"),
            ("KEYSTEAD_BOT_KEY", &k),
            ("KEYSTEAD_OWNER_IDS", "1"),
            ("KEYSTEAD_BOT_FILE", "/x/y.ksbot"),
            ("KEYSTEAD_GUILD_ID", "999"),
            ("KEYSTEAD_SHARE_TTL_HOURS", "48"),
        ])
        .unwrap();
        assert_eq!(c.bot_file, PathBuf::from("/x/y.ksbot"));
        assert_eq!(c.inbox, PathBuf::from("/x").join(discord::BOT_INBOX_DIR));
        assert_eq!(c.guild_id, Some(999));
        assert_eq!(c.share_ttl_hours, 48);
    }

    #[test]
    fn errors_are_clear_and_secret_free() {
        let k = key();
        let base = [
            ("DISCORD_TOKEN", "tok"),
            ("KEYSTEAD_BOT_KEY", k.as_str()),
            ("KEYSTEAD_OWNER_IDS", "1"),
        ];
        let without = |name: &str| -> Vec<(&str, &str)> {
            base.iter().copied().filter(|(k, _)| *k != name).collect()
        };
        assert!(cfg(&without("DISCORD_TOKEN"))
            .unwrap_err()
            .0
            .contains("DISCORD_TOKEN fehlt"));
        assert!(cfg(&without("KEYSTEAD_BOT_KEY"))
            .unwrap_err()
            .0
            .contains("KEYSTEAD_BOT_KEY fehlt"));
        assert!(cfg(&without("KEYSTEAD_OWNER_IDS"))
            .unwrap_err()
            .0
            .contains("KEYSTEAD_OWNER_IDS fehlt"));

        let mut bad_key = without("KEYSTEAD_BOT_KEY");
        bad_key.push(("KEYSTEAD_BOT_KEY", "geheim-falsch"));
        let e = cfg(&bad_key).unwrap_err().0;
        assert!(e.contains("ungültig") && !e.contains("geheim-falsch"));

        let mut bad_owner = without("KEYSTEAD_OWNER_IDS");
        bad_owner.push(("KEYSTEAD_OWNER_IDS", "1,abc"));
        assert!(cfg(&bad_owner).unwrap_err().0.contains("abc"));
        let mut no_owner = without("KEYSTEAD_OWNER_IDS");
        no_owner.push(("KEYSTEAD_OWNER_IDS", " , "));
        assert!(cfg(&no_owner).unwrap_err().0.contains("keine ID"));

        let mut bad_guild = base.to_vec();
        bad_guild.push(("KEYSTEAD_GUILD_ID", "x"));
        assert!(cfg(&bad_guild).unwrap_err().0.contains("KEYSTEAD_GUILD_ID"));

        for ttl in ["0", "721", "-1", "zwei"] {
            let mut bad_ttl = base.to_vec();
            bad_ttl.push(("KEYSTEAD_SHARE_TTL_HOURS", ttl));
            assert!(cfg(&bad_ttl)
                .unwrap_err()
                .0
                .contains("KEYSTEAD_SHARE_TTL_HOURS"));
        }
    }
}
