//! SPEC 2, 5.2 and 6.1: the name record and the forms derived from it.

use crate::keys::{keys, Key, Query};
use crate::titles::without_titles;
use crate::validate::{flags, validate, Flag, NameError};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NameOrder {
    GivenFirst,
    SurnameFirst,
}

impl NameOrder {
    pub const ALL: [Self; 2] = [Self::GivenFirst, Self::SurnameFirst];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::GivenFirst => "givenFirst",
            Self::SurnameFirst => "surnameFirst",
        }
    }
}

/// What the person uses this name for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NameUse {
    Official,
    #[default]
    Usual,
    Nickname,
    /// A former name. It can be sensitive, so searches leave it out unless asked.
    Old,
    Temporary,
}

impl NameUse {
    pub const ALL: [Self; 5] = [Self::Official, Self::Usual, Self::Nickname, Self::Old, Self::Temporary];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Official => "official",
            Self::Usual => "usual",
            Self::Nickname => "nickname",
            Self::Old => "old",
            Self::Temporary => "temporary",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Origin {
    /// Given or confirmed by the person.
    #[default]
    Person,
    /// Carried over from old data, not confirmed yet.
    Migrated,
}

impl Origin {
    pub const ALL: [Self; 2] = [Self::Person, Self::Migrated];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Migrated => "migrated",
        }
    }
}

/// Optional name parts. The system never fills them in by guessing.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Parts {
    pub title: Option<String>,
    pub given: Option<String>,
    pub given2: Option<String>,
    pub surname_prefix: Option<String>,
    pub surname: Option<String>,
    pub surname2: Option<String>,
    pub generation: Option<String>,
    pub credentials: Option<String>,
}

impl Parts {
    fn all(&self) -> [&Option<String>; 8] {
        [
            &self.title, &self.given, &self.given2, &self.surname_prefix,
            &self.surname, &self.surname2, &self.generation, &self.credentials,
        ]
    }
}

/// Derived values for the old `first_name` and `last_name` columns.
#[derive(Clone, PartialEq, Eq)]
pub struct LegacyName {
    pub first_name: String,
    pub last_name: String,
}

/// One name of one person. Can only hold validated text.
#[derive(Clone, PartialEq, Eq)]
pub struct PersonName {
    full_name: String,
    locale: Option<String>,
    name_order: Option<NameOrder>,
    name_use: NameUse,
    parts: Parts,
    call_me: Option<String>,
    reading: Option<String>,
    sort_as: Option<String>,
    origin: Origin,
}

fn checked(text: impl Into<String>) -> Result<String, NameError> {
    let text = text.into();
    validate(&text)?;
    Ok(text)
}

/// The text without titles (SPEC 4.5), or the text itself if it has none.
fn untitled(text: &str) -> String {
    without_titles(text).unwrap_or_else(|| text.into())
}

fn join(parts: &[&Option<String>]) -> String {
    parts.iter().filter_map(|p| p.as_deref()).collect::<Vec<_>>().join(" ")
}

impl PersonName {
    /// The full name is the only required value. The text is kept unchanged.
    pub fn new(full_name: impl Into<String>) -> Result<Self, NameError> {
        Ok(Self {
            full_name: checked(full_name)?,
            locale: None,
            name_order: None,
            name_use: NameUse::Usual,
            parts: Parts::default(),
            call_me: None,
            reading: None,
            sort_as: None,
            origin: Origin::Person,
        })
    }

    pub fn with_locale(mut self, locale: impl Into<String>) -> Self {
        self.locale = Some(locale.into());
        self
    }

    pub fn with_order(mut self, order: NameOrder) -> Self {
        self.name_order = Some(order);
        self
    }

    pub fn with_use(mut self, name_use: NameUse) -> Self {
        self.name_use = name_use;
        self
    }

    pub fn with_origin(mut self, origin: Origin) -> Self {
        self.origin = origin;
        self
    }

    pub fn with_parts(mut self, parts: Parts) -> Result<Self, NameError> {
        parts.all().into_iter().flatten().try_for_each(|p| validate(p))?;
        self.parts = parts;
        Ok(self)
    }

    pub fn with_call_me(mut self, text: impl Into<String>) -> Result<Self, NameError> {
        self.call_me = Some(checked(text)?);
        Ok(self)
    }

    pub fn with_reading(mut self, text: impl Into<String>) -> Result<Self, NameError> {
        self.reading = Some(checked(text)?);
        Ok(self)
    }

    pub fn with_sort_as(mut self, text: impl Into<String>) -> Result<Self, NameError> {
        self.sort_as = Some(checked(text)?);
        Ok(self)
    }

    pub fn full_name(&self) -> &str {
        &self.full_name
    }

    pub fn locale(&self) -> Option<&str> {
        self.locale.as_deref()
    }

    pub fn order(&self) -> Option<NameOrder> {
        self.name_order
    }

    pub fn name_use(&self) -> NameUse {
        self.name_use
    }

    pub fn origin(&self) -> Origin {
        self.origin
    }

    pub fn parts(&self) -> &Parts {
        &self.parts
    }

    pub fn call_me(&self) -> Option<&str> {
        self.call_me.as_deref()
    }

    pub fn reading(&self) -> Option<&str> {
        self.reading.as_deref()
    }

    /// The sort form set by hand, if any. `sort_as` gives the form to use.
    pub fn manual_sort_as(&self) -> Option<&str> {
        self.sort_as.as_deref()
    }

    pub fn flags(&self) -> Vec<Flag> {
        flags(&self.full_name)
    }

    pub fn keys(&self) -> Vec<Key> {
        keys(self)
    }

    pub fn matches(&self, query: &str) -> bool {
        Query::new(query).matches(&self.keys())
    }

    /// SPEC 5.2: the text to sort by; comparing it by a language's alphabet comes afterwards.
    pub fn sort_as(&self) -> String {
        if let Some(s) = &self.sort_as {
            return s.clone();
        }
        if let Some(s) = &self.reading {
            return untitled(s);
        }
        let language = self.locale.as_deref().and_then(|l| l.split('-').next()).unwrap_or("");
        let p = &self.parts;
        let full = untitled(&self.full_name);
        if p.surname.is_none()
            || full.split_whitespace().nth(1).is_none()
            || ["is", "th"].iter().any(|l| language.eq_ignore_ascii_case(l))
        {
            return full;
        }
        let parts = [&p.surname, &p.surname2, &p.given, &p.given2, &p.surname_prefix];
        parts.into_iter().flatten().map(|p| untitled(p)).collect::<Vec<_>>().join(" ")
    }

    /// SPEC 6.1.
    pub fn legacy(&self) -> LegacyName {
        let p = &self.parts;
        if p.given.is_none() || p.surname.is_none() {
            return LegacyName { first_name: String::new(), last_name: self.full_name.clone() };
        }
        LegacyName {
            first_name: join(&[&p.given, &p.given2]),
            last_name: join(&[&p.surname_prefix, &p.surname, &p.surname2]),
        }
    }
}

// Names are personal data, so they do not appear in debug output either.
impl fmt::Debug for PersonName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PersonName").field("locale", &self.locale).finish_non_exhaustive()
    }
}

impl fmt::Debug for Parts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Parts { .. }")
    }
}

impl fmt::Debug for LegacyName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LegacyName { .. }")
    }
}
