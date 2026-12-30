//! A közös tesztkészlet (`testdata/`) lefuttatása a magon.

use everyname_core::*;
use serde_json::Value;

fn load(file: &str) -> Value {
    let path = format!("{}/../testdata/{file}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn text(v: &Value) -> Option<String> {
    v.as_str().map(String::from)
}

fn list(v: &Value) -> Vec<&str> {
    v.as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect()
}

fn build(n: &Value) -> PersonName {
    let p = &n["parts"];
    let mut name = PersonName::new(n["full_name"].as_str().unwrap())
        .unwrap()
        .with_parts(Parts {
            title: text(&p["title"]),
            given: text(&p["given"]),
            given2: text(&p["given2"]),
            surname_prefix: text(&p["surname_prefix"]),
            surname: text(&p["surname"]),
            surname2: text(&p["surname2"]),
            generation: text(&p["generation"]),
            credentials: text(&p["credentials"]),
        })
        .unwrap();
    if let Some(l) = text(&n["locale"]) {
        name = name.with_locale(l);
    }
    if let Some(r) = text(&n["reading"]) {
        name = name.with_reading(r).unwrap();
    }
    name
}

fn codes(text: &str) -> Vec<&'static str> {
    flags(text).into_iter().map(Flag::code).collect()
}

#[test]
fn names() {
    let (data, golden) = (load("names.json"), load("keys.json"));
    assert_eq!(golden["key_version"], KEY_VERSION);
    let cases = data["cases"].as_array().unwrap();
    assert!(cases.len() >= 55, "a tesztnevek száma nem csökkenhet");
    for c in cases {
        let (id, e, name) = (c["id"].as_str().unwrap(), &c["expected"], build(&c["name"]));
        assert_eq!(name.full_name(), c["name"]["full_name"], "{id}");
        assert_eq!(codes(name.full_name()), list(&e["flags"]), "{id} jelzések");
        assert_eq!(name.sort_as(), e["sort_as"], "{id} rendezés");
        let legacy = name.legacy();
        assert_eq!(legacy.first_name, e["legacy"]["first_name"], "{id}");
        assert_eq!(legacy.last_name, e["legacy"]["last_name"], "{id}");
        let keys: Vec<Value> =
            name.keys().iter().map(|k| serde_json::json!([k.kind.as_str(), k.key])).collect();
        assert_eq!(Value::Array(keys), golden["keys"][id], "{id} kulcsok");
        for q in list(&e["found_by"]) {
            assert!(name.matches(q), "{id}: nem találja: {q}");
        }
        for q in list(&e["not_found_by"]) {
            assert!(!name.matches(q), "{id}: tévesen találja: {q}");
        }
    }
}

#[test]
fn invalid_input_is_rejected() {
    for c in load("invalid.json")["cases"].as_array().unwrap() {
        let raw = if let Some(hex) = c["input_hex"].as_str() {
            (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect()
        } else if let Some(r) = c["input_repeat"].as_array() {
            r[0].as_str().unwrap().repeat(r[1].as_u64().unwrap() as usize).into_bytes()
        } else {
            c["input"].as_str().unwrap().as_bytes().to_vec()
        };
        let got = decode(&raw).and_then(validate).unwrap_err();
        assert_eq!(got.code(), c["expected_error"], "{}", c["id"]);
    }
}

#[test]
fn hostile_text_is_stored_unchanged() {
    for c in load("hostile.json")["cases"].as_array().unwrap() {
        let input = c["input"].as_str().unwrap();
        assert_eq!(PersonName::new(input).unwrap().full_name(), input);
        assert_eq!(codes(input), list(&c["flags"]), "{}", c["id"]);
    }
}

#[test]
fn debug_output_hides_the_name() {
    let name = PersonName::new("Titkos Anna").unwrap().with_locale("hu");
    assert!(!format!("{name:?} {:?} {:?}", name.parts(), name.legacy()).contains("Titkos"));
}
