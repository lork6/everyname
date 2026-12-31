//! SPEC 4: search keys and matching.

use crate::fold::fold_word;
use crate::name::PersonName;
use std::collections::BTreeSet;

/// Version of the key rules. Must be increased if the key of any name changes.
pub const KEY_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyKind {
    NameFull,
    NameFullExpanded,
    NamePair,
    NamePairExpanded,
    NameToken,
    NameTokenExpanded,
    ReadingFull,
    ReadingFullExpanded,
    ReadingPair,
    ReadingPairExpanded,
    ReadingToken,
    ReadingTokenExpanded,
}

impl KeyKind {
    /// The keys of single words. All searched words must match within one of these kinds.
    pub const TOKENS: [Self; 4] =
        [Self::NameToken, Self::NameTokenExpanded, Self::ReadingToken, Self::ReadingTokenExpanded];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::NameFull => "name_full",
            Self::NameFullExpanded => "name_full_expanded",
            Self::NamePair => "name_pair",
            Self::NamePairExpanded => "name_pair_expanded",
            Self::NameToken => "name_token",
            Self::NameTokenExpanded => "name_token_expanded",
            Self::ReadingFull => "reading_full",
            Self::ReadingFullExpanded => "reading_full_expanded",
            Self::ReadingPair => "reading_pair",
            Self::ReadingPairExpanded => "reading_pair_expanded",
            Self::ReadingToken => "reading_token",
            Self::ReadingTokenExpanded => "reading_token_expanded",
        }
    }

    /// The group within which all searched words must match together.
    fn group(self) -> usize {
        match self {
            Self::NameFull | Self::NamePair | Self::NameToken => 0,
            Self::NameFullExpanded | Self::NamePairExpanded | Self::NameTokenExpanded => 1,
            Self::ReadingFull | Self::ReadingPair | Self::ReadingToken => 2,
            Self::ReadingFullExpanded | Self::ReadingPairExpanded | Self::ReadingTokenExpanded => 3,
        }
    }

    fn is_token(self) -> bool {
        Self::TOKENS.contains(&self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key {
    pub kind: KeyKind,
    pub key: String,
}

fn is_hyphen(c: char) -> bool {
    matches!(c, '-' | '\u{2010}'..='\u{2014}' | '\u{30FB}' | '\u{00B7}')
}

/// The words of the text as keys; for a hyphenated word both the whole and its pieces.
fn tokens(text: &str, expanded: bool) -> BTreeSet<String> {
    text.split_whitespace()
        .flat_map(|w| std::iter::once(w).chain(w.split(is_hyphen)))
        .map(|w| fold_word(w, expanded))
        .filter(|k| !k.is_empty())
        .collect()
}

fn words(text: &str, expanded: bool) -> Vec<String> {
    text.split_whitespace().map(|w| fold_word(w, expanded)).filter(|k| !k.is_empty()).collect()
}

/// The keys of a name, sorted and without duplicates.
pub(crate) fn keys(name: &PersonName) -> Vec<Key> {
    use KeyKind::*;
    let mut out = BTreeSet::new();
    let mut add = |kind, key: String| {
        out.insert(Key { kind, key });
    };
    let sources = [
        (Some(name.full_name()), [[NameFull, NamePair, NameToken], [NameFullExpanded, NamePairExpanded, NameTokenExpanded]]),
        (name.reading(), [[ReadingFull, ReadingPair, ReadingToken], [ReadingFullExpanded, ReadingPairExpanded, ReadingTokenExpanded]]),
    ];
    for (text, kinds) in sources {
        let Some(text) = text else { continue };
        let plain = words(text, false).concat();
        for (expanded, [full, pair, token]) in [false, true].into_iter().zip(kinds) {
            let ws = words(text, expanded);
            let joined = ws.concat();
            if expanded && joined == plain {
                continue;
            }
            add(full, joined);
            ws.windows(2).for_each(|w| add(pair, w.concat()));
            tokens(text, expanded).into_iter().for_each(|t| add(token, t));
        }
    }
    let p = name.parts();
    for part in [&p.given, &p.given2, &p.surname, &p.surname2].into_iter().flatten() {
        let plain = tokens(part, false);
        let expanded = tokens(part, true);
        if expanded != plain {
            expanded.into_iter().for_each(|t| add(NameTokenExpanded, t));
        }
        plain.into_iter().for_each(|t| add(NameToken, t));
    }
    out.into_iter().collect()
}

/// A prepared search. Adapters turn `joined` and `words` into SQL parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    joined: String,
    words: Vec<String>,
}

impl Query {
    pub fn new(text: &str) -> Self {
        let words = words(text, false);
        Self { joined: words.concat(), words }
    }

    pub fn joined(&self) -> &str {
        &self.joined
    }

    pub fn words(&self) -> &[String] {
        &self.words
    }

    /// True if the search has no letter or number; it then matches nothing.
    pub fn is_empty(&self) -> bool {
        self.joined.is_empty()
    }

    /// SPEC 4.4.
    pub fn matches(&self, keys: &[Key]) -> bool {
        !self.is_empty()
            && (keys.iter().any(|k| k.key.starts_with(&self.joined))
                || (0..4).any(|g| {
                    self.words.iter().all(|w| {
                        keys.iter().any(|k| {
                            k.kind.is_token() && k.kind.group() == g && k.key.starts_with(w.as_str())
                        })
                    })
                }))
    }
}
