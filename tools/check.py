"""Runs the test data on the reference implementation and on real databases.

Usage: python3 tools/check.py [--pg "host=... dbname=..."]
The PostgreSQL check needs the psycopg package.
"""
import argparse, json, pathlib, sqlite3, sys
import jsonschema
import reference as ref

ROOT = pathlib.Path(__file__).resolve().parent.parent
load = lambda f: json.loads((ROOT / f).read_text(encoding="utf-8"))
names, invalid, hostile = (load(f"testdata/{f}.json")["cases"] for f in ("names", "invalid", "hostile"))
fails, count = [], 0


def check(where, got, want):
    global count
    count += 1
    if got != want:
        fails.append(f"{where}: got {got!r}, expected {want!r}")


def error_of(fn):
    try:
        fn()
    except ref.NameError_ as e:
        return e.code


def rules():
    schema = jsonschema.Draft202012Validator(load("spec/person-name.schema.json"))
    ids = [c["id"] for c in names]
    golden = load("testdata/keys.json")
    check("key version", golden["key_version"], ref.KEY_VERSION)
    check("names in the key file", sorted(golden["keys"]), sorted(ids))
    check("unique ids", len(ids), len(set(ids)))
    for c in names:
        n, e, i = c["name"], c["expected"], c["id"]
        check(f"{i} schema", [x.message for x in schema.iter_errors(n)], [])
        if "variant_of" in n:
            check(f"{i} variant_of", n["variant_of"] in ids, True)
        check(f"{i} valid", error_of(lambda: ref.validate(n["full_name"])), None)
        check(f"{i} flags", ref.flags(n["full_name"]), e["flags"])
        check(f"{i} sort form", ref.sort_as(n), e["sort_as"])
        check(f"{i} legacy columns", ref.legacy(n), e["legacy"])
        check(f"{i} keys", [list(k) for k in ref.keys(n)], golden["keys"].get(i))
        for q in e["found_by"]:
            check(f"{i} search {q!r}", ref.matches(n, q), True)
        for q in e["not_found_by"]:
            check(f"{i} search {q!r}", ref.matches(n, q), False)
    for c in invalid:
        raw = bytes.fromhex(c["input_hex"]) if "input_hex" in c else None
        text = c.get("input") if "input" in c else (c["input_repeat"][0] * c["input_repeat"][1] if "input_repeat" in c else None)
        check(f"{c['id']} error", error_of(lambda: ref.validate(ref.decode(raw) if raw else text)), c["expected_error"])
    for c in hostile:
        check(f"{c['id']} valid", error_of(lambda: ref.validate(c["input"])), None)
        check(f"{c['id']} flags", ref.flags(c["input"]), c["flags"])


def database(label, con, mark, setup):
    cur = con.cursor()
    for s in setup:
        cur.execute(s)
    rows = [(c["id"], c["name"]["full_name"]) for c in names] + [(c["id"], c["input"]) for c in hostile]
    for r in rows:
        cur.execute(f"INSERT INTO t_name (id, full_name) VALUES ({mark}, {mark})", r)
    for i, text in rows:
        cur.execute(f"SELECT full_name FROM t_name WHERE id = {mark}", (i,))
        check(f"{label} {i} byte for byte", cur.fetchone()[0].encode(), text.encode())
        cur.execute(f"SELECT count(*) FROM t_name WHERE full_name = {mark}", (text,))
        check(f"{label} {i} exact search", cur.fetchone()[0], sum(t == text for _, t in rows))
    cur.execute("SELECT count(*) FROM users")
    check(f"{label} users table intact", cur.fetchone()[0], 1)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--pg")
    a = ap.parse_args()
    rules()
    setup = ["CREATE {} TABLE users (id int)", "INSERT INTO users VALUES (1)",
             "CREATE {} TABLE t_name (id text PRIMARY KEY, full_name text NOT NULL)"]
    database("SQLite", sqlite3.connect(":memory:"), "?", [s.format("") for s in setup])
    if a.pg:
        import psycopg
        with psycopg.connect(a.pg) as con:
            database("PostgreSQL", con, "%s", [s.format("TEMP") for s in setup])
            con.rollback()
    print(f"{len(names)} names, {len(invalid)} invalid inputs, {len(hostile)} hostile texts; {count} checks, {len(fails)} failed")
    print("\n".join(fails))
    sys.exit(bool(fails))


if __name__ == "__main__":
    main()
