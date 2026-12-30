//! Reads one `{"name": …, "query": …}` JSON per line and prints everything derived from the name.
//! `tools/compare.py` uses it to compare the core with the Python reference.

use everyname_core::{flags, validate, Flag, NameError, Parts, PersonName};
use serde_json::{json, Value};
use std::io::{BufRead, Write};

fn build(v: &Value) -> Result<PersonName, NameError> {
    let text = |v: &Value| v.as_str().map(String::from);
    let p = &v["parts"];
    let mut name = PersonName::new(v["full_name"].as_str().unwrap_or(""))?.with_parts(Parts {
        given: text(&p["given"]),
        given2: text(&p["given2"]),
        surname_prefix: text(&p["surname_prefix"]),
        surname: text(&p["surname"]),
        surname2: text(&p["surname2"]),
        ..Parts::default()
    })?;
    if let Some(l) = text(&v["locale"]) {
        name = name.with_locale(l);
    }
    if let Some(r) = text(&v["reading"]) {
        name = name.with_reading(r)?;
    }
    Ok(name)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let input: Value = serde_json::from_str(&line?)?;
        let full = input["name"]["full_name"].as_str().unwrap_or("");
        let mut result = json!({
            "error": validate(full).err().map(NameError::code),
            "flags": flags(full).into_iter().map(Flag::code).collect::<Vec<_>>(),
        });
        // An invalid name cannot become a PersonName, so nothing is derived from it.
        if let Ok(name) = build(&input["name"]) {
            let legacy = name.legacy();
            result["keys"] = name.keys().iter().map(|k| json!([k.kind.as_str(), k.key])).collect();
            result["matches"] = name.matches(input["query"].as_str().unwrap_or("")).into();
            result["sort_as"] = name.sort_as().into();
            result["legacy"] = json!({"first_name": legacy.first_name, "last_name": legacy.last_name});
        }
        writeln!(out, "{result}")?;
    }
    Ok(())
}
