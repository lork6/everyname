//! The everyname core, callable from browsers and JavaScript.
//! Takes and returns JSON text; name rules belong in the core, never here.

use everyname_core::{Flag, NameError, Parts, PersonName, KEY_VERSION};
use serde_json::{json, Value};
use wasm_bindgen::prelude::wasm_bindgen;

fn build(v: &Value) -> Result<PersonName, NameError> {
    let text = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(String::from);
    let p = &v["parts"];
    let mut name = PersonName::new(v["full_name"].as_str().unwrap_or(""))?.with_parts(Parts {
        title: text(&p["title"]),
        given: text(&p["given"]),
        given2: text(&p["given2"]),
        surname_prefix: text(&p["surname_prefix"]),
        surname: text(&p["surname"]),
        surname2: text(&p["surname2"]),
        generation: text(&p["generation"]),
        credentials: text(&p["credentials"]),
    })?;
    if let Some(l) = text(&v["locale"]) {
        name = name.with_locale(l);
    }
    if let Some(r) = text(&v["reading"]) {
        name = name.with_reading(r)?;
    }
    if let Some(s) = text(&v["sort_as"]) {
        name = name.with_sort_as(s)?;
    }
    if let Some(c) = text(&v["call_me"]) {
        name = name.with_call_me(c)?;
    }
    Ok(name)
}

/// Validates a name and returns everything derived from it.
/// Returns `{"ok": true, ...}` or `{"ok": false, "error": "<code>"}`.
#[wasm_bindgen]
pub fn analyze(name_json: &str) -> String {
    let Ok(input) = serde_json::from_str::<Value>(name_json) else {
        return json!({"ok": false, "error": "invalid_json"}).to_string();
    };
    match build(&input) {
        Err(e) => json!({"ok": false, "error": e.code()}),
        Ok(n) => {
            let legacy = n.legacy();
            json!({
                "ok": true,
                "full_name": n.full_name(),
                "flags": n.flags().into_iter().map(Flag::code).collect::<Vec<_>>(),
                "sort_as": n.sort_as(),
                "legacy": {"first_name": legacy.first_name, "last_name": legacy.last_name},
                "key_version": KEY_VERSION,
                "keys": n.keys().iter().map(|k| json!([k.kind.as_str(), k.key])).collect::<Vec<_>>(),
            })
        }
    }
    .to_string()
}

/// Whether the search finds the name. False for an invalid name.
#[wasm_bindgen]
pub fn matches(name_json: &str, query: &str) -> bool {
    serde_json::from_str::<Value>(name_json).is_ok_and(|v| build(&v).is_ok_and(|n| n.matches(query)))
}
