//! The shared core of everyname. The rules are described in `spec/SPEC.md`.
//!
//! The core does not write to databases or use the network. It never changes the name it is given.

mod fold;
mod keys;
mod name;
mod validate;

pub use keys::{Key, KeyKind, Query, KEY_VERSION};
pub use name::{LegacyName, NameOrder, Origin, Parts, PersonName};
pub use validate::{decode, flags, validate, Flag, NameError, MAX_LENGTH, MAX_STACKED_MARKS};
