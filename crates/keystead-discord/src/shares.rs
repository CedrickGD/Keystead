//! Server shares: in memory only, lost when the bot restarts.
//!
//! A share stores no secret – only which item, who shared it with whom and
//! until when. The values are looked up again in the current bot file when
//! the recipient clicks the button.

use std::collections::HashMap;

/// Expired shares are kept this long (ms) so a late click still gets
/// "abgelaufen" instead of "unbekannt"; afterwards they are dropped.
pub const EXPIRED_GRACE_MS: i64 = 7 * 24 * 3600 * 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Share {
    pub item_id: String,
    pub owner_id: u64,
    pub recipient_id: u64,
    pub created_at: i64,
    /// Unix ms.
    pub expires_at: i64,
}

/// Why a click on a share button gets no login.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareDenied {
    /// Unknown id (expired long ago or the bot was restarted).
    Unknown,
    /// Clicked by someone other than the recipient.
    NotForYou,
    Expired,
}

#[derive(Debug, Default)]
pub struct ShareStore {
    shares: HashMap<String, Share>,
}

impl ShareStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores a share under `id` (a random id from [`new_share_id`]).
    pub fn insert(&mut self, id: String, share: Share, now: i64) {
        self.prune(now);
        self.shares.insert(id, share);
    }

    /// The share `id` if `user_id` is its recipient and it has not expired.
    pub fn check(&self, id: &str, user_id: u64, now: i64) -> Result<&Share, ShareDenied> {
        let share = self.shares.get(id).ok_or(ShareDenied::Unknown)?;
        if share.recipient_id != user_id {
            return Err(ShareDenied::NotForYou);
        }
        if now >= share.expires_at {
            return Err(ShareDenied::Expired);
        }
        Ok(share)
    }

    /// Number of shares that have not expired.
    pub fn active(&self, now: i64) -> usize {
        self.shares.values().filter(|s| now < s.expires_at).count()
    }

    /// Drops shares that expired more than [`EXPIRED_GRACE_MS`] ago.
    pub fn prune(&mut self, now: i64) {
        self.shares
            .retain(|_, s| now < s.expires_at.saturating_add(EXPIRED_GRACE_MS));
    }

    pub fn len(&self) -> usize {
        self.shares.len()
    }

    pub fn is_empty(&self) -> bool {
        self.shares.is_empty()
    }
}

/// A random share id: 32 hex characters (128 bits).
pub fn new_share_id() -> keystead_core::Result<String> {
    let bytes: [u8; 16] = keystead_core::crypto::random_array()?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 3600 * 1000;

    fn share(now: i64) -> Share {
        Share {
            item_id: "item".into(),
            owner_id: 1,
            recipient_id: 2,
            created_at: now,
            expires_at: now + HOUR,
        }
    }

    #[test]
    fn only_the_recipient_until_expiry() {
        let mut store = ShareStore::new();
        store.insert("a".into(), share(0), 0);
        assert_eq!(store.check("a", 2, 10).unwrap().item_id, "item");
        assert_eq!(store.check("a", 1, 10), Err(ShareDenied::NotForYou));
        assert_eq!(store.check("a", 3, 10), Err(ShareDenied::NotForYou));
        assert_eq!(store.check("b", 2, 10), Err(ShareDenied::Unknown));
        assert_eq!(store.check("a", 2, HOUR), Err(ShareDenied::Expired));
        // Someone else still gets "not for you", not a hint about expiry.
        assert_eq!(store.check("a", 3, HOUR), Err(ShareDenied::NotForYou));
        assert_eq!(store.active(10), 1);
        assert_eq!(store.active(HOUR), 0);
    }

    #[test]
    fn prune_keeps_recently_expired() {
        let mut store = ShareStore::new();
        store.insert("old".into(), share(0), 0);
        store.insert("new".into(), share(HOUR), HOUR);
        store.prune(HOUR + EXPIRED_GRACE_MS);
        assert_eq!(store.len(), 1);
        assert_eq!(
            store.check("old", 2, HOUR + EXPIRED_GRACE_MS),
            Err(ShareDenied::Unknown)
        );
        assert_eq!(
            store.check("new", 2, HOUR + EXPIRED_GRACE_MS),
            Err(ShareDenied::Expired)
        );
        assert!(!store.is_empty());
    }

    #[test]
    fn share_ids_are_random_hex() {
        let a = new_share_id().unwrap();
        let b = new_share_id().unwrap();
        assert_eq!(a.len(), 32);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }
}
