//! SPEC 4.5: titles that searching and sorting ignore. The stored name always keeps them.

use crate::fold::{category, fold_word};
use icu_properties::props::GeneralCategoryGroup as Group;

/// Written in lowercase; case is ignored. A new entry changes the keys, so it needs a new `KEY_VERSION`.
const TITLES: [&str; 6] = ["dr", "prof", "phd", "ph.d", "ifj", "id"];
/// Also a real name, for example Id Mohamed, so it is a title only when a dot follows.
const NEEDS_DOT: &str = "id";

/// If the text starts with a title: what comes after it, and whether a dot or comma ends the title.
fn after_title(text: &str) -> Option<(&str, bool)> {
    TITLES.iter().find_map(|t| {
        let start = text.get(..t.len()).filter(|s| s.eq_ignore_ascii_case(t))?;
        let rest = &text[start.len()..];
        let undotted = rest.strip_prefix('.').unwrap_or(rest);
        if *t == NEEDS_DOT && undotted == rest {
            return None;
        }
        let end = undotted.strip_prefix(',').unwrap_or(undotted);
        Some((end, end != rest))
    })
}

/// A word without the titles in it: "Dr.Kovács" and "Kovács,PhD" are both "Kovács", "dr." is empty.
fn strip_word(mut word: &str) -> &str {
    loop {
        word = match after_title(word) {
            Some((rest, _)) if rest.is_empty() => return rest,
            Some((rest, true)) if rest.starts_with(|c| Group::Letter.contains(category(c))) => rest,
            _ => match word.trim_end_matches(',').rsplit_once(',') {
                Some((name, last)) if !name.is_empty() && after_title(last).is_some_and(|(r, _)| r.is_empty()) => name,
                _ => return word,
            },
        };
    }
}

/// The text without titles. `None` if it has no title, or if nothing else is in it: then it is a name.
pub(crate) fn without_titles(text: &str) -> Option<String> {
    let words = || text.split_whitespace();
    if words().all(|w| strip_word(w) == w) {
        return None;
    }
    let kept: Vec<_> = words().map(strip_word).filter(|w| !w.is_empty()).collect();
    if kept.iter().all(|w| fold_word(w, false).is_empty()) {
        return None;
    }
    Some(kept.join(" ").trim_end_matches(',').into())
}
