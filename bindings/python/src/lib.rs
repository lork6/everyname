//! The everyname core and its PostgreSQL adapter, callable from Python.
//! Only converts between Python and Rust values; name rules belong in the core.

use everyname_core as core;
use everyname_postgresql as pg;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDate, PyDict, PyList, PyString, PyTuple};

pyo3::import_exception!(everyname._errors, InvalidName);

fn invalid(code: &str) -> PyErr {
    InvalidName::new_err((code.to_owned(),))
}

/// Python texts can hold unpaired surrogates. The error of pyo3 would carry the whole text with it.
fn text(value: &Bound<'_, PyString>) -> PyResult<String> {
    value.to_str().map(String::from).map_err(|_| invalid("invalid_encoding"))
}

/// Forms send empty fields as "", so that means the same as leaving the field out.
fn optional(value: Option<&Bound<'_, PyString>>) -> PyResult<Option<String>> {
    Ok(value.map(text).transpose()?.filter(|t| !t.is_empty()))
}

fn choice<T: Copy>(field: &str, all: &[T], name: fn(T) -> &'static str, value: &str) -> PyResult<T> {
    all.iter().copied().find(|v| name(*v) == value).ok_or_else(|| {
        let names: Vec<_> = all.iter().map(|v| name(*v)).collect();
        PyValueError::new_err(format!("{field} must be one of: {}", names.join(", ")))
    })
}

fn date(value: Option<&Bound<'_, PyDate>>) -> PyResult<Option<String>> {
    // A datetime is also a date in Python, so only the date part is used.
    value.map(|d| d.call_method1("strftime", ("%Y-%m-%d",))?.extract::<String>()).transpose()
        .map(|d| d.map(|d| format!("{d:0>10}")))
}

const PARTS: [&str; 8] =
    ["title", "given", "given2", "surname_prefix", "surname", "surname2", "generation", "credentials"];

fn parts(dict: Option<&Bound<'_, PyDict>>) -> PyResult<core::Parts> {
    let mut out = core::Parts::default();
    for (key, value) in dict.into_iter().flatten() {
        let unknown = || PyValueError::new_err(format!("parts can only contain: {}", PARTS.join(", ")));
        let key = key.cast::<PyString>().map_err(|_| unknown())?;
        let slot = match key.to_str().unwrap_or("") {
            "title" => &mut out.title,
            "given" => &mut out.given,
            "given2" => &mut out.given2,
            "surname_prefix" => &mut out.surname_prefix,
            "surname" => &mut out.surname,
            "surname2" => &mut out.surname2,
            "generation" => &mut out.generation,
            "credentials" => &mut out.credentials,
            _ => return Err(unknown()),
        };
        if !value.is_none() {
            let value = value.cast::<PyString>().map_err(|_| PyTypeError::new_err("every part must be a str"))?;
            *slot = optional(Some(value))?;
        }
    }
    Ok(out)
}

/// One name of one person, exactly as they write it. Only the full name is required.
#[pyclass(frozen, eq, module = "everyname")]
#[derive(PartialEq)]
struct PersonName {
    record: pg::Record,
}

impl PersonName {
    fn name(&self) -> &core::PersonName {
        &self.record.name
    }
}

#[pymethods]
impl PersonName {
    #[new]
    #[pyo3(signature = (full_name, *, locale=None, name_order=None, name_use="usual", parts=None, call_me=None,
        reading=None, sort_as=None, valid_from=None, valid_to=None, origin="person"))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        full_name: &Bound<'_, PyString>,
        locale: Option<&Bound<'_, PyString>>,
        name_order: Option<&str>,
        name_use: &str,
        parts: Option<&Bound<'_, PyDict>>,
        call_me: Option<&Bound<'_, PyString>>,
        reading: Option<&Bound<'_, PyString>>,
        sort_as: Option<&Bound<'_, PyString>>,
        valid_from: Option<&Bound<'_, PyDate>>,
        valid_to: Option<&Bound<'_, PyDate>>,
        origin: &str,
    ) -> PyResult<Self> {
        let err = |e: core::NameError| invalid(e.code());
        let mut name = core::PersonName::new(text(full_name)?)
            .map_err(err)?
            .with_parts(self::parts(parts)?)
            .map_err(err)?
            .with_use(choice("name_use", &core::NameUse::ALL, core::NameUse::as_str, name_use)?)
            .with_origin(choice("origin", &core::Origin::ALL, core::Origin::as_str, origin)?);
        if let Some(l) = optional(locale)? {
            if !core::is_locale(&l) {
                return Err(PyValueError::new_err("locale must be a BCP 47 language tag, such as hu or zh-Latn"));
            }
            name = name.with_locale(l);
        }
        if let Some(o) = name_order.filter(|o| !o.is_empty()) {
            name = name.with_order(choice("name_order", &core::NameOrder::ALL, core::NameOrder::as_str, o)?);
        }
        if let Some(t) = optional(call_me)? {
            name = name.with_call_me(t).map_err(err)?;
        }
        if let Some(t) = optional(reading)? {
            name = name.with_reading(t).map_err(err)?;
        }
        if let Some(t) = optional(sort_as)? {
            name = name.with_sort_as(t).map_err(err)?;
        }
        let (valid_from, valid_to) = (date(valid_from)?, date(valid_to)?);
        Ok(Self { record: pg::Record { name, variant_of: None, valid_from, valid_to } })
    }

    #[getter]
    fn full_name(&self) -> &str {
        self.name().full_name()
    }

    #[getter]
    fn locale(&self) -> Option<&str> {
        self.name().locale()
    }

    #[getter]
    fn name_order(&self) -> Option<&str> {
        self.name().order().map(|o| o.as_str())
    }

    #[getter]
    fn name_use(&self) -> &str {
        self.name().name_use().as_str()
    }

    #[getter]
    fn origin(&self) -> &str {
        self.name().origin().as_str()
    }

    #[getter]
    fn parts<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let p = self.name().parts();
        let values = [&p.title, &p.given, &p.given2, &p.surname_prefix, &p.surname, &p.surname2, &p.generation, &p.credentials];
        let out = PyDict::new(py);
        for (key, value) in PARTS.into_iter().zip(values) {
            if let Some(v) = value {
                out.set_item(key, v)?;
            }
        }
        Ok(out)
    }

    #[getter]
    fn call_me(&self) -> Option<&str> {
        self.name().call_me()
    }

    #[getter]
    fn reading(&self) -> Option<&str> {
        self.name().reading()
    }

    /// The sort form set by hand, if any.
    #[getter]
    fn sort_as(&self) -> Option<&str> {
        self.name().manual_sort_as()
    }

    #[getter]
    fn valid_from<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        to_date(py, &self.record.valid_from)
    }

    #[getter]
    fn valid_to<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        to_date(py, &self.record.valid_to)
    }

    /// Things the application may want to draw attention to. Never a reason to reject a name.
    #[getter]
    fn flags(&self) -> Vec<&'static str> {
        self.name().flags().into_iter().map(|f| f.code()).collect()
    }

    /// The text to sort by.
    #[getter]
    fn sort_text(&self) -> String {
        self.name().sort_as()
    }

    /// The search keys, as (kind, key) pairs.
    #[getter]
    fn keys(&self) -> Vec<(&'static str, String)> {
        self.name().keys().into_iter().map(|k| (k.kind.as_str(), k.key)).collect()
    }

    /// (first_name, last_name) for programs that need the old columns.
    #[getter]
    fn legacy(&self) -> (String, String) {
        let l = self.name().legacy();
        (l.first_name, l.last_name)
    }

    /// Whether a search for this text finds the name.
    fn matches(&self, query: &Bound<'_, PyString>) -> PyResult<bool> {
        Ok(self.name().matches(&text(query)?))
    }

    /// Names are personal data, so they do not appear in logs and error reports by accident.
    fn __repr__(&self) -> &'static str {
        "<PersonName>"
    }

    fn __str__(&self) -> &str {
        self.name().full_name()
    }
}

fn to_date<'py>(py: Python<'py>, value: &Option<String>) -> PyResult<Option<Bound<'py, PyAny>>> {
    let class = py.import("datetime")?.getattr("date")?;
    value.as_ref().map(|v| class.call_method1("fromisoformat", (v,))).transpose()
}

/// `(sql, params)`, ready for `cursor.execute`.
type Sql<'py> = (String, Bound<'py, PyTuple>);

fn sql(py: Python<'_>, statement: pg::Statement) -> PyResult<Sql<'_>> {
    let params = statement
        .params
        .into_iter()
        .map(|p| match p {
            pg::Param::Text(t) => Ok(t.into_pyobject(py)?.into_any()),
            pg::Param::TextArray(t) => Ok(PyList::new(py, t)?.into_any()),
        })
        .collect::<PyResult<Vec<_>>>()?;
    Ok((statement.sql, PyTuple::new(py, params)?))
}

/// Writes SQL for one pair of name tables. The Python class `Store` builds on it.
#[pyclass(frozen, subclass, module = "everyname._everyname")]
struct BaseStore {
    store: pg::Store,
}

impl BaseStore {
    fn record(name: &PersonName, variant_of: Option<i64>) -> pg::Record {
        pg::Record { variant_of, ..name.record.clone() }
    }
}

fn person(id: &Bound<'_, PyAny>) -> PyResult<String> {
    text(&id.str()?)
}

#[pymethods]
impl BaseStore {
    #[new]
    #[pyo3(signature = (table="person_name", *, schema="public", key_type="bigint", collation="und-x-icu", paramstyle="format"))]
    fn new(table: &str, schema: &str, key_type: &str, collation: &str, paramstyle: &str) -> PyResult<Self> {
        let key_type = choice("key_type", &pg::KeyType::ALL, pg::KeyType::as_str, key_type)?;
        let styles = [pg::ParamStyle::Format, pg::ParamStyle::Numbered];
        let style_name = |s| if s == pg::ParamStyle::Format { "format" } else { "numeric_dollar" };
        let style = choice("paramstyle", &styles, style_name, paramstyle)?;
        let store = pg::Store::new(schema, table, key_type, collation, style).map_err(config)?;
        Ok(Self { store })
    }

    /// The SQL that creates the name tables next to an existing table. Run it in one transaction.
    #[pyo3(signature = (people, people_key="id", *, people_schema="public"))]
    fn install_sql(&self, people: &str, people_key: &str, people_schema: &str) -> PyResult<String> {
        self.store.install(people_schema, people, people_key).map_err(config)
    }

    /// Stores a new name. The query returns the id of the name.
    #[pyo3(signature = (person_id, name, *, variant_of=None))]
    fn save<'py>(&self, py: Python<'py>, person_id: &Bound<'_, PyAny>, name: &PersonName, variant_of: Option<i64>) -> PyResult<Sql<'py>> {
        sql(py, self.store.save(&person(person_id)?, &Self::record(name, variant_of)))
    }

    /// Replaces a stored name. The query returns its id, or no row if there is no such name.
    #[pyo3(signature = (name_id, name, *, variant_of=None))]
    fn update<'py>(&self, py: Python<'py>, name_id: i64, name: &PersonName, variant_of: Option<i64>) -> PyResult<Sql<'py>> {
        sql(py, self.store.update(name_id, &Self::record(name, variant_of)))
    }

    /// Deletes a name and its keys. The query returns its id, or no row if there is no such name.
    fn delete<'py>(&self, py: Python<'py>, name_id: i64) -> PyResult<Sql<'py>> {
        sql(py, self.store.delete(name_id))
    }

    /// Reads one name.
    fn get<'py>(&self, py: Python<'py>, name_id: i64) -> PyResult<Sql<'py>> {
        sql(py, self.store.get(name_id))
    }

    /// Reads every name of one person, former names included.
    fn names_of<'py>(&self, py: Python<'py>, person_id: &Bound<'_, PyAny>) -> PyResult<Sql<'py>> {
        sql(py, self.store.names_of(&person(person_id)?))
    }

    /// Finds names, sorted by the store's collation. Former names are left out unless asked for.
    #[pyo3(signature = (text, *, limit=50, include_old=false))]
    fn search<'py>(&self, py: Python<'py>, text: &Bound<'_, PyString>, limit: u32, include_old: bool) -> PyResult<Sql<'py>> {
        let options = pg::SearchOptions { limit, include_old };
        sql(py, self.store.search(&self::text(text)?, options).map_err(|e| invalid(e.code()))?)
    }

    fn _stale<'py>(&self, py: Python<'py>, after_id: i64, limit: u32) -> PyResult<Sql<'py>> {
        sql(py, self.store.stale(after_id, limit))
    }

    fn _rekey<'py>(&self, py: Python<'py>, name_id: i64, name: &PersonName) -> PyResult<Sql<'py>> {
        sql(py, self.store.rekey(name_id, name.name()))
    }

    fn _clear_keys<'py>(&self, py: Python<'py>, name_id: i64) -> PyResult<Sql<'py>> {
        sql(py, self.store.clear_keys(name_id))
    }
}

fn config(e: pg::ConfigError) -> PyErr {
    PyValueError::new_err(e.to_string())
}

#[pymodule]
fn _everyname(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PersonName>()?;
    m.add_class::<BaseStore>()?;
    m.add("COLUMNS", pg::COLUMNS.to_vec())?;
    m.add("KEY_VERSION", core::KEY_VERSION)
}
