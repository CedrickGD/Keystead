//! Search and ranking over the items of the bot file.

use keystead_core::discord::BotItem;

/// Most results Discord shows in a select menu or autocomplete list.
pub const MAX_RESULTS: usize = 25;

/// Score of `item` for one lower-case search word, 0 = no match.
fn word_score(item: &BotItem, word: &str) -> u32 {
    let name = item.name.to_lowercase();
    let mut score = 0;
    if name == word {
        score = 100;
    } else if name.starts_with(word) {
        score = 60;
    } else if name
        .split(|c: char| !c.is_alphanumeric())
        .any(|part| part.starts_with(word))
    {
        score = 40;
    } else if name.contains(word) {
        score = 30;
    }
    let contains = |s: &str| s.to_lowercase().contains(word);
    if contains(&item.username) {
        score = score.max(15);
    }
    if item.uris.iter().any(|u| contains(u)) {
        score = score.max(12);
    }
    if contains(&item.folder) || item.tags.iter().any(|t| contains(t)) {
        score = score.max(8);
    }
    if let Some(sso) = &item.sso {
        if contains(&sso.provider) || contains(&sso.account) || contains(&sso.organization) {
            score = score.max(8);
        }
    }
    score
}

/// Score of `item` for the whole query: every word must match somewhere.
pub fn score(item: &BotItem, query: &str) -> Option<u32> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Some(1);
    }
    let mut total = 0;
    for w in &words {
        let s = word_score(item, w);
        if s == 0 {
            return None;
        }
        total += s;
    }
    Some(total)
}

/// Items matching `query` (case-insensitive over name, username, URIs,
/// folder, tags and SSO details), best first, at most `limit`. An empty
/// query lists favourites first, then by name.
pub fn search<'a>(items: &'a [BotItem], query: &str, limit: usize) -> Vec<&'a BotItem> {
    let mut hits: Vec<(u32, &BotItem)> = items
        .iter()
        .filter_map(|i| score(i, query).map(|s| (s, i)))
        .collect();
    hits.sort_by(|(sa, a), (sb, b)| {
        sb.cmp(sa)
            .then(b.favorite.cmp(&a.favorite))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    hits.into_iter().take(limit).map(|(_, i)| i).collect()
}

/// Resolves the value of an `eintrag` option: an item id (picked from the
/// autocomplete list) or free text (the best search match).
pub fn resolve<'a>(items: &'a [BotItem], value: &str) -> Option<&'a BotItem> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    items
        .iter()
        .find(|i| i.id == value)
        .or_else(|| search(items, value, 1).into_iter().next())
}

#[cfg(test)]
mod tests {
    use super::*;
    use keystead_core::model::SsoData;

    fn item(id: &str, name: &str) -> BotItem {
        BotItem {
            id: id.into(),
            name: name.into(),
            ..Default::default()
        }
    }

    fn items() -> Vec<BotItem> {
        let mut netflix = item("1", "Netflix");
        netflix.username = "max@mail.de".into();
        netflix.uris = vec!["https://netflix.com".into()];
        let mut net = item("2", "Net");
        net.folder = "Arbeit".into();
        let mut office = item("3", "Office 365");
        office.sso = Some(SsoData {
            provider: "Microsoft".into(),
            account: "max@firma.de".into(),
            organization: "Firma GmbH".into(),
        });
        office.tags = vec!["work".into()];
        let mut planet = item("4", "Planet Netz");
        planet.favorite = true;
        vec![netflix, net, office, planet]
    }

    fn names(hits: Vec<&BotItem>) -> Vec<&str> {
        hits.into_iter().map(|i| i.name.as_str()).collect()
    }

    #[test]
    fn ranks_exact_then_prefix_then_word_then_other_fields() {
        let items = items();
        assert_eq!(
            names(search(&items, "NET", 25)),
            ["Net", "Netflix", "Planet Netz"]
        );
        assert_eq!(names(search(&items, "netz", 25)), ["Planet Netz"]);
        assert_eq!(names(search(&items, "max", 25)), ["Netflix", "Office 365"]);
        assert_eq!(names(search(&items, "microsoft", 25)), ["Office 365"]);
        assert_eq!(names(search(&items, "firma gmbh", 25)), ["Office 365"]);
        assert_eq!(names(search(&items, "WORK", 25)), ["Office 365"]);
        assert_eq!(names(search(&items, "arbeit", 25)), ["Net"]);
        assert_eq!(names(search(&items, "netflix.com", 25)), ["Netflix"]);
        assert!(search(&items, "net xyz", 25).is_empty());
    }

    #[test]
    fn empty_query_lists_favourites_first_and_limits() {
        let items = items();
        assert_eq!(
            names(search(&items, "  ", 25)),
            ["Planet Netz", "Net", "Netflix", "Office 365"]
        );
        assert_eq!(search(&items, "", 2).len(), 2);
        let many: Vec<_> = (0..40).map(|n| item(&n.to_string(), "x")).collect();
        assert_eq!(search(&many, "x", MAX_RESULTS).len(), 25);
    }

    #[test]
    fn resolve_by_id_or_text() {
        let items = items();
        assert_eq!(resolve(&items, "3").unwrap().name, "Office 365");
        assert_eq!(resolve(&items, " netf ").unwrap().name, "Netflix");
        assert!(resolve(&items, "").is_none());
        assert!(resolve(&items, "gibtsnicht").is_none());
    }
}
