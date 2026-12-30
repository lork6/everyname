//! SPEC 3: a bemenet ellenőrzése.

use crate::fold::{category, script};
use icu_normalizer::DecomposingNormalizerBorrowed;
use icu_properties::props::{GeneralCategory as Gc, GeneralCategoryGroup as Group, Script};
use std::fmt;

/// Leghosszabb elfogadott név, Unicode-kódpontban.
pub const MAX_LENGTH: usize = 1000;
/// Egy betűn ennél több egymásra halmozott jel már jelzést ad.
pub const MAX_STACKED_MARKS: usize = 5;

/// Visszautasítás oka. Szándékosan nem tartalmazza a nevet, hogy az ne kerüljön naplóba.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NameError {
    InvalidEncoding,
    ControlCharacter,
    TooLong,
    Empty,
}

impl NameError {
    pub fn code(self) -> &'static str {
        match self {
            Self::InvalidEncoding => "invalid_encoding",
            Self::ControlCharacter => "control_character",
            Self::TooLong => "too_long",
            Self::Empty => "empty",
        }
    }
}

impl fmt::Display for NameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for NameError {}

/// Jelzés: a név eltárolható, de az alkalmazás figyelmet kérhet rá.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Flag {
    BidiControl,
    FormulaLike,
    MarkupLike,
    MixedScript,
    ReplacementCharacter,
    StackedMarks,
    SurroundingSpace,
}

impl Flag {
    pub fn code(self) -> &'static str {
        match self {
            Self::BidiControl => "bidi_control",
            Self::FormulaLike => "formula_like",
            Self::MarkupLike => "markup_like",
            Self::MixedScript => "mixed_script",
            Self::ReplacementCharacter => "replacement_character",
            Self::StackedMarks => "stacked_marks",
            Self::SurroundingSpace => "surrounding_space",
        }
    }
}

/// Bájtok értelmezése szigorú UTF-8-ként.
pub fn decode(raw: &[u8]) -> Result<&str, NameError> {
    std::str::from_utf8(raw).map_err(|_| NameError::InvalidEncoding)
}

/// SPEC 3.1. Siker esetén a szöveg változatlanul tárolható.
pub fn validate(text: &str) -> Result<(), NameError> {
    // A hosszt nézzük először, hogy óriási bemenet se kerüljön sok munkába,
    // de a hibakódok sorrendje a leírást követi.
    let too_long = text.chars().nth(MAX_LENGTH).is_some();
    let mut has_content = false;
    for c in text.chars() {
        match category(c) {
            Gc::Control | Gc::LineSeparator | Gc::ParagraphSeparator => {
                return Err(NameError::ControlCharacter)
            }
            gc => has_content |= Group::Letter.contains(gc) || Group::Number.contains(gc),
        }
    }
    if too_long {
        Err(NameError::TooLong)
    } else if !has_content {
        Err(NameError::Empty)
    } else {
        Ok(())
    }
}

/// SPEC 3.2. Az eredmény rendezett és ismétlés nélküli.
pub fn flags(text: &str) -> Vec<Flag> {
    let mut out = Vec::new();
    if text.chars().any(|c| matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')) {
        out.push(Flag::BidiControl);
    }
    if text.starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠']) {
        out.push(Flag::FormulaLike);
    }
    let markup = |(i, _)| {
        text[i + 1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!')
    };
    if text.match_indices('<').any(markup) {
        out.push(Flag::MarkupLike);
    }
    if text.split_whitespace().any(is_mixed) {
        out.push(Flag::MixedScript);
    }
    if text.contains('\u{FFFD}') {
        out.push(Flag::ReplacementCharacter);
    }
    if has_stacked_marks(text) {
        out.push(Flag::StackedMarks);
    }
    if text.trim() != text {
        out.push(Flag::SurroundingSpace);
    }
    out
}

fn is_mixed(word: &str) -> bool {
    let mut seen = None;
    word.chars()
        .filter(|&c| Group::Letter.contains(category(c)))
        .map(script)
        .filter(|s| matches!(*s, Script::Latin | Script::Greek | Script::Cyrillic))
        .any(|s| *seen.get_or_insert(s) != s)
}

fn has_stacked_marks(text: &str) -> bool {
    let mut run = 0;
    DecomposingNormalizerBorrowed::new_nfd().normalize(text).chars().any(|c| {
        run = match category(c) {
            Gc::NonspacingMark | Gc::EnclosingMark => run + 1,
            _ => 0,
        };
        run > MAX_STACKED_MARKS
    })
}
