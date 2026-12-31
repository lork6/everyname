//! Tables and queries that store names in PostgreSQL.
//!
//! This crate only writes SQL. The application runs it on its own connection, so its transactions
//! and permissions stay in place. User text never becomes part of the SQL; it is always a parameter.

use everyname_core::{validate, KeyKind, NameError, Parts, PersonName, Query, KEY_VERSION, MAX_LENGTH};
use std::fmt;

/// Number of characters of a key that are indexed. Four bytes each still fit into a B-tree entry.
const KEY_LENGTH: usize = 256;
/// Unassigned forever and dropped from every key, so it sorts after any continuation of a prefix.
const LAST_CHAR: char = '\u{10FFFF}';
/// PostgreSQL silently cuts longer identifiers.
const MAX_IDENTIFIER: usize = 63;

/// How parameters are written in the SQL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ParamStyle {
    /// `$1`: the server's own form, for example for asyncpg and most Rust drivers.
    #[default]
    Numbered,
    /// `%s`: for psycopg.
    Format,
}

/// Every parameter is a text or a list of texts; the SQL converts them to the right type.
#[derive(Clone, PartialEq, Eq)]
pub enum Param {
    Text(Option<String>),
    TextArray(Vec<String>),
}

/// One SQL statement with its parameters. A single statement is atomic even without a transaction.
#[derive(Clone, PartialEq, Eq)]
pub struct Statement {
    pub sql: String,
    pub params: Vec<Param>,
}

// Parameters hold names, so they stay out of debug output.
impl fmt::Debug for Param {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Param { .. }")
    }
}

impl fmt::Debug for Statement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Statement").field("sql", &self.sql).finish_non_exhaustive()
    }
}

/// The type of the key column of the existing table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeyType {
    SmallInt,
    Integer,
    #[default]
    BigInt,
    Uuid,
    Text,
}

impl KeyType {
    pub const ALL: [Self; 5] = [Self::SmallInt, Self::Integer, Self::BigInt, Self::Uuid, Self::Text];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::SmallInt => "smallint",
            Self::Integer => "integer",
            Self::BigInt => "bigint",
            Self::Uuid => "uuid",
            Self::Text => "text",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// Empty, too long, or contains characters that cannot be used safely.
    BadIdentifier(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self::BadIdentifier(name) = self;
        write!(f, "not usable as a PostgreSQL identifier: {name:?}")
    }
}

impl std::error::Error for ConfigError {}

fn quote(identifier: &str) -> Result<String, ConfigError> {
    let bad = identifier.is_empty()
        || identifier.len() > MAX_IDENTIFIER
        || identifier.contains(['\0', '$'])
        || identifier.contains(char::is_control);
    match bad {
        true => Err(ConfigError::BadIdentifier(identifier.into())),
        false => Ok(format!("\"{}\"", identifier.replace('"', "\"\""))),
    }
}

/// A name together with the values that only matter for storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub name: PersonName,
    /// The id of the original name, if this is another written form of it.
    pub variant_of: Option<i64>,
    /// ISO 8601 dates.
    pub valid_from: Option<String>,
    pub valid_to: Option<String>,
}

impl From<PersonName> for Record {
    fn from(name: PersonName) -> Self {
        Self { name, variant_of: None, valid_from: None, valid_to: None }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchOptions {
    pub limit: u32,
    /// Also search names that are marked `old` or are no longer valid.
    pub include_old: bool,
}

/// The columns returned by `get`, `names_of`, `search` and `stale`, in this order.
pub const COLUMNS: [&str; 16] = [
    "id", "person_id", "full_name", "locale", "name_order", "name_use", "parts", "call_me", "reading",
    "sort_as", "variant_of", "valid_from", "valid_to", "origin", "needs_review", "key_version",
];

/// Writes the SQL for one pair of name tables.
#[derive(Debug, Clone)]
pub struct Store {
    names: String,
    keys: String,
    set_keys: String,
    collation: String,
    schema: String,
    table: String,
    key_type: KeyType,
    style: ParamStyle,
}

impl Store {
    /// The table names and the collation must come from configuration, never from users.
    pub fn new(
        schema: &str,
        table: &str,
        key_type: KeyType,
        collation: &str,
        style: ParamStyle,
    ) -> Result<Self, ConfigError> {
        // The longest name made from the table name; if this fits, the others do too.
        quote(&format!("{table}_key_search"))?;
        let s = quote(schema)?;
        let sql = |name: &str| Ok::<_, ConfigError>(format!("{s}.{}", quote(name)?));
        Ok(Self {
            names: sql(table)?,
            keys: sql(&format!("{table}_key"))?,
            set_keys: sql(&format!("{table}_set_keys"))?,
            collation: quote(collation)?,
            schema: schema.into(),
            table: table.into(),
            key_type,
            style,
        })
    }

    /// Creates the tables next to an existing one. Has no parameters; run it in a transaction.
    pub fn install(&self, people_schema: &str, people: &str, people_key: &str) -> Result<String, ConfigError> {
        let own = |suffix: &str| quote(&format!("{}{suffix}", self.table));
        let values = [
            ("{names}", self.names.clone()),
            ("{keys}", self.keys.clone()),
            ("{set_keys}", self.set_keys.clone()),
            ("{track}", format!("{}.{}", quote(&self.schema)?, own("_track")?)),
            ("{track_trigger}", own("_track")?),
            ("{names_person}", own("_person")?),
            ("{names_variant}", own("_variant")?),
            ("{names_version}", own("_version")?),
            ("{names_unkeyed}", own("_unkeyed")?),
            ("{keys_search}", own("_key_search")?),
            ("{people}", format!("{}.{}", quote(people_schema)?, quote(people)?)),
            ("{people_key}", quote(people_key)?),
            ("{key_type}", self.key_type.as_str().into()),
            ("{key_length}", KEY_LENGTH.to_string()),
        ];
        // One pass over the template, so a value that looks like a placeholder is not replaced again.
        let mut out = String::new();
        let mut rest = include_str!("install.sql");
        while let Some((at, (mark, value))) =
            values.iter().filter_map(|v| Some((rest.find(v.0)?, v))).min_by_key(|(at, _)| *at)
        {
            out.push_str(&rest[..at]);
            out.push_str(value);
            rest = &rest[at + mark.len()..];
        }
        Ok(out + rest)
    }

    /// Stores a new name. Returns one row with the id of the name.
    pub fn save(&self, person_id: &str, record: &Record) -> Statement {
        let mut b = Builder::new(self.style);
        let person = b.cast(person_id, self.key_type.as_str());
        let fields = b.fields(record);
        let columns: Vec<_> = fields.iter().map(|(c, _)| *c).collect();
        let values: Vec<_> = fields.iter().map(|(_, v)| v.as_str()).collect();
        let sql = format!(
            "WITH n AS (INSERT INTO {} (person_id, {}) VALUES ({person}, {}) RETURNING id) {}",
            b.sql(&self.names), columns.join(", "), values.join(", "), self.write_keys(&mut b, &record.name),
        );
        b.finish(sql)
    }

    /// Replaces a stored name. Returns one row with its id, or no row if there is no such name.
    pub fn update(&self, name_id: i64, record: &Record) -> Statement {
        let mut b = Builder::new(self.style);
        let sets: Vec<_> = b.fields(record).into_iter().map(|(c, v)| format!("{c} = {v}")).collect();
        self.update_and_write_keys(b, name_id, &sets, &record.name)
    }

    /// Recomputes the keys of a name without changing the name. `name` must be what is stored now, so
    /// call this in the same transaction as `stale`, which locks the rows it returns.
    pub fn rekey(&self, name_id: i64, name: &PersonName) -> Statement {
        let mut b = Builder::new(self.style);
        let sets: Vec<_> = b.derived(name).into_iter().map(|(c, v)| format!("{c} = {v}")).collect();
        self.update_and_write_keys(b, name_id, &sets, name)
    }

    fn update_and_write_keys(&self, mut b: Builder, id: i64, sets: &[String], name: &PersonName) -> Statement {
        let id = b.cast(id, "bigint");
        let sql = format!(
            "WITH n AS (UPDATE {} SET {} WHERE id = {id} RETURNING id) {}",
            b.sql(&self.names), sets.join(", "), self.write_keys(&mut b, name),
        );
        b.finish(sql)
    }

    fn write_keys(&self, b: &mut Builder, name: &PersonName) -> String {
        let (mut kinds, mut heads, mut tails) = (vec![], vec![], vec![]);
        for k in name.keys() {
            let (head, tail) = split_key(&k.key);
            kinds.push(k.kind.as_str().into());
            heads.push(head.into());
            tails.push(tail.into());
        }
        let args = [b.array(kinds), b.array(heads), b.array(tails)].join(", ");
        format!("SELECT {}(n.id, {args}) AS id FROM n", b.sql(&self.set_keys))
    }

    /// Removes the keys of a name that cannot be indexed, so that nothing of an earlier name remains.
    pub fn clear_keys(&self, name_id: i64) -> Statement {
        let mut b = Builder::new(self.style);
        let id = b.cast(name_id, "bigint");
        let sql = format!("DELETE FROM {} WHERE name_id = {id}", b.sql(&self.keys));
        b.finish(sql)
    }

    /// Deletes a name together with its keys. Returns one row with its id, or no row.
    pub fn delete(&self, name_id: i64) -> Statement {
        let mut b = Builder::new(self.style);
        let id = b.cast(name_id, "bigint");
        let sql = format!("DELETE FROM {} WHERE id = {id} RETURNING id", b.sql(&self.names));
        b.finish(sql)
    }

    fn select(&self, b: &Builder) -> String {
        format!("SELECT {} FROM {} n", COLUMNS.map(|c| format!("n.{c}")).join(", "), b.sql(&self.names))
    }

    /// One name by its id.
    pub fn get(&self, name_id: i64) -> Statement {
        let mut b = Builder::new(self.style);
        let id = b.cast(name_id, "bigint");
        let sql = format!("{} WHERE n.id = {id}", self.select(&b));
        b.finish(sql)
    }

    /// Every name of one person, former names included, in the order they were stored.
    pub fn names_of(&self, person_id: &str) -> Statement {
        let mut b = Builder::new(self.style);
        let id = b.cast(person_id, self.key_type.as_str());
        let sql = format!("{} WHERE n.person_id = {id} ORDER BY n.id", self.select(&b));
        b.finish(sql)
    }

    /// Names whose keys are missing or were made by older rules, locked for `rekey`.
    /// Rows that another transaction is changing are left out.
    pub fn stale(&self, after_id: i64, limit: u32) -> Statement {
        let mut b = Builder::new(self.style);
        let (version, after, limit) = (b.cast(KEY_VERSION, "integer"), b.cast(after_id, "bigint"), b.cast(limit, "bigint"));
        let sql = format!(
            "{} WHERE (n.key_version IS NULL OR n.key_version < {version}) AND n.id > {after} \
             ORDER BY n.id LIMIT {limit} FOR NO KEY UPDATE SKIP LOCKED",
            self.select(&b),
        );
        b.finish(sql)
    }

    /// SPEC 4.4. A name without up-to-date keys is found only by its exact full form.
    pub fn search(&self, text: &str, options: SearchOptions) -> Result<Statement, NameError> {
        if text.chars().nth(MAX_LENGTH).is_some() {
            return Err(NameError::TooLong);
        }
        let mut b = Builder::new(self.style);
        let query = Query::new(text);
        let keys = b.sql(&self.keys);
        let mut found = Vec::new();
        if !query.is_empty() {
            let whole: Vec<_> = query.joined().iter().map(|j| format!("({})", b.starts_with("k", j))).collect();
            let mut ids = format!("SELECT k.name_id FROM {keys} k WHERE {}", whole.join(" OR "));
            let mut words = query.words().to_vec();
            // The longest word is usually the rarest, so the search starts from it.
            words.sort_by_key(|w| (std::cmp::Reverse(w.chars().count()), w.clone()));
            words.dedup();
            // With one word, the joined search above already covers the word keys.
            if query.words().len() > 1 {
                let kinds = b.array(KeyKind::TOKENS.map(|k| k.as_str().into()).to_vec());
                let first = b.starts_with("k", &words[0]);
                ids += &format!(" UNION ALL SELECT k.name_id FROM {keys} k WHERE k.kind = ANY ({kinds}) AND {first}");
                if words.len() > 1 {
                    let (mut heads, mut ends, mut tails) = (vec![], vec![], vec![]);
                    for w in &words[1..] {
                        let (head, tail) = split_key(w);
                        heads.push(head.into());
                        ends.push(format!("{head}{LAST_CHAR}"));
                        tails.push(tail.into());
                    }
                    let lists = [b.array(heads), b.array(ends), b.array(tails)].join(", ");
                    ids += &format!(
                        " AND NOT EXISTS (SELECT FROM unnest({lists}) AS w (head, last, tail) WHERE NOT EXISTS \
                         (SELECT FROM {keys} o WHERE o.name_id = k.name_id AND o.kind = k.kind \
                         AND o.key >= w.head AND o.key < w.last AND starts_with(o.rest, w.tail)))"
                    );
                }
            }
            found.push(format!("(n.key_version IS NOT NULL AND n.id IN ({ids}))"));
        }
        // Text that cannot be a name cannot equal a stored name either.
        if validate(text).is_ok() {
            let exact = b.cast(text, "text");
            found.push(format!("(n.key_version IS NULL AND n.full_name = {exact})"));
        }
        if found.is_empty() {
            let sql = format!("{} WHERE false", self.select(&b));
            return Ok(b.finish(sql));
        }
        let current = match options.include_old {
            true => "",
            false => " AND n.name_use <> 'old' AND (n.valid_to IS NULL OR n.valid_to >= CURRENT_DATE)",
        };
        // UNION ALL instead of OR, so that each side can use its own index. They cannot overlap.
        let select = self.select(&b).replacen(" FROM", ", n.sort_text FROM", 1);
        let sides: Vec<_> = found.iter().map(|f| format!("{select} WHERE {f}{current}")).collect();
        let limit = b.cast(options.limit, "bigint");
        let sql = format!(
            "SELECT {} FROM ({}) n ORDER BY coalesce(n.sort_text, n.full_name) COLLATE {}, n.id LIMIT {limit}",
            COLUMNS.map(|c| format!("n.{c}")).join(", "), sides.join(" UNION ALL "), b.sql(&self.collation),
        );
        Ok(b.finish(sql))
    }
}

/// Splits a key into its indexed beginning and the rest.
fn split_key(key: &str) -> (&str, &str) {
    key.split_at(key.char_indices().nth(KEY_LENGTH).map_or(key.len(), |(i, _)| i))
}

/// Collects parameters. The `%s` style has no numbers, so placeholders must be used exactly once and
/// appear in the SQL in the order they were made.
struct Builder {
    style: ParamStyle,
    params: Vec<Param>,
}

impl Builder {
    fn new(style: ParamStyle) -> Self {
        Self { style, params: Vec::new() }
    }

    /// An identifier for use in SQL with parameters.
    fn sql(&self, identifier: &str) -> String {
        match self.style {
            ParamStyle::Numbered => identifier.into(),
            ParamStyle::Format => identifier.replace('%', "%%"),
        }
    }

    fn push(&mut self, param: Param) -> String {
        self.params.push(param);
        match self.style {
            ParamStyle::Numbered => format!("${}", self.params.len()),
            ParamStyle::Format => "%s".into(),
        }
    }

    fn array(&mut self, values: Vec<String>) -> String {
        self.push(Param::TextArray(values)) + "::text[]"
    }

    fn optional(&mut self, value: Option<String>, sql_type: &str) -> String {
        let mark = self.push(Param::Text(value));
        match sql_type {
            "text" => format!("{mark}::text"),
            _ => format!("{mark}::text::{sql_type}"),
        }
    }

    fn cast(&mut self, value: impl ToString, sql_type: &str) -> String {
        self.optional(Some(value.to_string()), sql_type)
    }

    /// A range instead of LIKE: it uses the index with any plan, and `%` and `_` have no meaning in it.
    fn starts_with(&mut self, alias: &str, prefix: &str) -> String {
        let (head, tail) = split_key(prefix);
        let first = self.cast(head, "text");
        let last = self.cast(format!("{head}{LAST_CHAR}"), "text");
        let mut sql = format!("{alias}.key >= {first} AND {alias}.key < {last}");
        if !tail.is_empty() {
            sql += &format!(" AND starts_with({alias}.rest, {})", self.cast(tail, "text"));
        }
        sql
    }

    fn fields(&mut self, r: &Record) -> Vec<(&'static str, String)> {
        let n = &r.name;
        let own = |s: Option<&str>| s.map(String::from);
        let mut out = vec![
            ("full_name", self.cast(n.full_name(), "text")),
            ("locale", self.optional(own(n.locale()), "text")),
            ("name_order", self.optional(own(n.order().map(|o| o.as_str())), "text")),
            ("name_use", self.cast(n.name_use().as_str(), "text")),
            ("parts", self.optional(parts_json(n.parts()), "jsonb")),
            ("call_me", self.optional(own(n.call_me()), "text")),
            ("reading", self.optional(own(n.reading()), "text")),
            ("sort_as", self.optional(own(n.manual_sort_as()), "text")),
            ("variant_of", self.optional(r.variant_of.map(|v| v.to_string()), "bigint")),
            ("valid_from", self.optional(r.valid_from.clone(), "date")),
            ("valid_to", self.optional(r.valid_to.clone(), "date")),
            ("origin", self.cast(n.origin().as_str(), "text")),
            ("needs_review", "false".into()),
        ];
        out.extend(self.derived(n));
        out
    }

    fn derived(&mut self, name: &PersonName) -> Vec<(&'static str, String)> {
        vec![
            ("sort_text", self.cast(name.sort_as(), "text")),
            // Negative: tells the trigger that the keys are written together with the name.
            ("key_version", self.cast(-i64::from(KEY_VERSION), "integer")),
        ]
    }

    fn finish(self, sql: String) -> Statement {
        Statement { sql, params: self.params }
    }
}

fn parts_json(p: &Parts) -> Option<String> {
    let fields = [
        ("title", &p.title),
        ("given", &p.given),
        ("given2", &p.given2),
        ("surname_prefix", &p.surname_prefix),
        ("surname", &p.surname),
        ("surname2", &p.surname2),
        ("generation", &p.generation),
        ("credentials", &p.credentials),
    ];
    let map: serde_json::Map<_, _> =
        fields.into_iter().filter_map(|(k, v)| Some((k.into(), v.clone()?.into()))).collect();
    (!map.is_empty()).then(|| serde_json::Value::Object(map).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: SearchOptions = SearchOptions { limit: 50, include_old: false };

    fn store(style: ParamStyle) -> Store {
        Store::new("public", "person_name", KeyType::BigInt, "und-x-icu", style).unwrap()
    }

    #[test]
    fn placeholders_match_parameters() {
        let record = Record::from(PersonName::new("Kovács Anna").unwrap());
        let long = "x".repeat(300);
        for query in ["anna", "kovacs anna", "Dr. Kovács Anna", "a a", "?", "", &format!("{long} {long}y")] {
            for style in [ParamStyle::Format, ParamStyle::Numbered] {
                let s = store(style);
                for st in [s.save("1", &record), s.update(1, &record), s.rekey(1, &record.name),
                           s.stale(0, 5), s.search(query, ALL).unwrap()] {
                    match style {
                        ParamStyle::Format => assert_eq!(st.sql.matches("%s").count(), st.params.len()),
                        ParamStyle::Numbered => {
                            // each number once, in the order of the text, as the other style needs
                            let mut at = 0;
                            for i in 1..=st.params.len() {
                                let mark = format!("${i}:");
                                assert_eq!(st.sql.matches(&mark).count(), 1);
                                let found = st.sql.find(&mark).unwrap();
                                assert!(found > at, "{mark} in {}", st.sql);
                                at = found;
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn identifiers_are_quoted() {
        let s = Store::new("my \"app\"", "100%s", KeyType::Uuid, "hu-x-icu", ParamStyle::Format).unwrap();
        assert!(s.get(1).sql.contains(r#""my ""app"""."100%%s""#));
        let sql = s.install("public", "{keys}", "id\"; DROP TABLE x; --").unwrap();
        assert!(sql.contains(r#"REFERENCES "public"."{keys}" ("id""; DROP TABLE x; --")"#));
        assert!(sql.contains(r#"CREATE TABLE "my ""app"""."100%s" ("#));
        for bad in ["", "a\0", "a\n", "$everyname$", &"x".repeat(64)] {
            assert!(Store::new("public", bad, KeyType::BigInt, "C", ParamStyle::Format).is_err());
            assert!(s.install("public", "users", bad).is_err());
        }
    }

    #[test]
    fn debug_output_hides_the_name() {
        let record = Record::from(PersonName::new("Secret Anna").unwrap());
        let st = store(ParamStyle::Format).save("1", &record);
        assert!(!format!("{record:?} {st:?} {:?}", st.params).contains("Secret"));
    }
}
