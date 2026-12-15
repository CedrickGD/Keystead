//! Loading and reloading the sealed bot file.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use keystead_core::crypto::SecretKey;
use keystead_core::discord::{self, BotFile};

/// What a [`BotSource::refresh`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refresh {
    /// Same modification time and size as last time: nothing read.
    Unchanged,
    /// The file was read and opened; this many items.
    Loaded(usize),
    /// Reading or opening failed (error code without secrets); the last
    /// good copy, if any, stays.
    Failed(String),
}

/// The bot file on disk and its last good content.
pub struct BotSource {
    path: PathBuf,
    key: SecretKey,
    /// Modification time and size of the last attempt.
    seen: Option<(Option<SystemTime>, u64)>,
    current: Option<Arc<BotFile>>,
}

impl BotSource {
    pub fn new(path: PathBuf, key: SecretKey) -> Self {
        BotSource {
            path,
            key,
            seen: None,
            current: None,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The last good content, if any.
    pub fn current(&self) -> Option<Arc<BotFile>> {
        self.current.clone()
    }

    /// Reads the file again if its modification time or size changed.
    pub fn refresh(&mut self) -> Refresh {
        let meta = match std::fs::metadata(&self.path) {
            Ok(m) => m,
            Err(e) => {
                let state = (None, u64::MAX);
                if self.seen == Some(state) {
                    return Refresh::Unchanged;
                }
                self.seen = Some(state);
                return Refresh::Failed(format!("io:{:?}", e.kind()));
            }
        };
        let state = (meta.modified().ok(), meta.len());
        if self.seen == Some(state) {
            return Refresh::Unchanged;
        }
        // Remember the attempt even if it fails, so a broken file is not
        // read (and logged) again until it changes.
        self.seen = Some(state);
        let bytes = match std::fs::read(&self.path) {
            Ok(b) => b,
            Err(e) => return Refresh::Failed(format!("io:{:?}", e.kind())),
        };
        match discord::open_bot_file(&self.key, &bytes) {
            Ok(file) => {
                let n = file.items.len();
                self.current = Some(Arc::new(file));
                Refresh::Loaded(n)
            }
            Err(e) => Refresh::Failed(e.code()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use keystead_core::discord::BotItem;

    fn file(names: &[&str]) -> BotFile {
        BotFile {
            version: discord::BOT_FILE_VERSION,
            vault_name: "Privat".into(),
            exported_at: 1,
            items: names
                .iter()
                .map(|n| BotItem {
                    id: n.to_string(),
                    name: n.to_string(),
                    password: "geheim".into(),
                    ..Default::default()
                })
                .collect(),
        }
    }

    #[test]
    fn loads_reloads_on_change_and_keeps_last_good() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(discord::BOT_FILE_NAME);
        let key = discord::new_key().unwrap();
        let mut src = BotSource::new(path.clone(), discord::parse_key(&key).unwrap());

        // Missing file: failure once, then quiet.
        assert_eq!(src.refresh(), Refresh::Failed("io:NotFound".into()));
        assert_eq!(src.refresh(), Refresh::Unchanged);
        assert!(src.current().is_none());

        std::fs::write(&path, discord::seal_bot_file(&key, &file(&["a"])).unwrap()).unwrap();
        assert_eq!(src.refresh(), Refresh::Loaded(1));
        assert_eq!(src.refresh(), Refresh::Unchanged);

        // Different size → reloaded even if the mtime is the same.
        std::fs::write(
            &path,
            discord::seal_bot_file(&key, &file(&["a", "bb"])).unwrap(),
        )
        .unwrap();
        assert_eq!(src.refresh(), Refresh::Loaded(2));

        // Garbage: failure, the last good copy stays.
        std::fs::write(&path, b"kaputt").unwrap();
        assert_eq!(
            src.refresh(),
            Refresh::Failed("corrupt:not_a_bot_file".into())
        );
        assert_eq!(src.current().unwrap().items.len(), 2);

        // Wrong key: failure without secrets.
        let other = discord::new_key().unwrap();
        std::fs::write(
            &path,
            discord::seal_bot_file(&other, &file(&["x"])).unwrap(),
        )
        .unwrap();
        match src.refresh() {
            Refresh::Failed(code) => assert!(!code.contains("geheim")),
            r => panic!("unexpected {r:?}"),
        }
        assert_eq!(src.current().unwrap().items.len(), 2);
        assert_eq!(src.path(), path.as_path());
    }
}
