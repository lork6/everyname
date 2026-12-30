//! SPEC 2, 5.2 és 6.1: a névrekord és a belőle levezetett alakok.

use crate::keys::{keys, Key, Query};
use crate::validate::{flags, validate, Flag, NameError};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NameOrder {
    GivenFirst,
    SurnameFirst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Origin {
    /// Az illető adta meg vagy erősítette meg.
    #[default]
    Person,
    /// Régi adatból átemelt, még nem megerősített.
    Migrated,
}

/// Önkéntes névrészek. A rendszer soha nem tölti ki őket találgatással.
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

/// Levezetett értékek a régi `first_name` és `last_name` oszlopokhoz.
#[derive(Clone, PartialEq, Eq)]
pub struct LegacyName {
    pub first_name: String,
    pub last_name: String,
}

/// Egy személy egy neve. Csak ellenőrzött szöveget tartalmazhat.
#[derive(Clone, PartialEq, Eq)]
pub struct PersonName {
    full_name: String,
    locale: Option<String>,
    name_order: Option<NameOrder>,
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

fn join(parts: &[&Option<String>]) -> String {
    parts.iter().filter_map(|p| p.as_deref()).collect::<Vec<_>>().join(" ")
}

impl PersonName {
    /// Az egyetlen kötelező adat a teljes név. A szöveg változatlanul megmarad.
    pub fn new(full_name: impl Into<String>) -> Result<Self, NameError> {
        Ok(Self {
            full_name: checked(full_name)?,
            locale: None,
            name_order: None,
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

    pub fn flags(&self) -> Vec<Flag> {
        flags(&self.full_name)
    }

    pub fn keys(&self) -> Vec<Key> {
        keys(self)
    }

    pub fn matches(&self, query: &str) -> bool {
        Query::new(query).matches(&self.keys())
    }

    /// SPEC 5.2: a rendezés alapja; a nyelvi ábécé szerinti összehasonlítás ezután jön.
    pub fn sort_as(&self) -> String {
        if let Some(s) = self.sort_as.as_ref().or(self.reading.as_ref()) {
            return s.clone();
        }
        let language = self.locale.as_deref().and_then(|l| l.split('-').next()).unwrap_or("");
        let p = &self.parts;
        if p.surname.is_none()
            || self.full_name.split_whitespace().nth(1).is_none()
            || ["is", "th"].iter().any(|l| language.eq_ignore_ascii_case(l))
        {
            return self.full_name.clone();
        }
        join(&[&p.surname, &p.surname2, &p.given, &p.given2, &p.surname_prefix])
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

// A nevek személyes adatok, ezért hibakereső kiírásban sem jelennek meg.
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
