//! A névtároló réteg közös magja. A szabályok leírása: `spec/SPEC.hu.md`.
//!
//! A mag nem ír adatbázisba és nem használ hálózatot. A megadott nevet soha nem módosítja.

mod fold;
mod keys;
mod name;
mod validate;

pub use keys::{Key, KeyKind, Query, KEY_VERSION};
pub use name::{LegacyName, NameOrder, Origin, Parts, PersonName};
pub use validate::{decode, flags, validate, Flag, NameError, MAX_LENGTH, MAX_STACKED_MARKS};
