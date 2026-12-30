"""Lefuttatja a tesztkészletet a referencia-megvalósításon és valódi adatbázisokon.

Használat: python3 tools/check.py [--pg "host=... dbname=..."]
A PostgreSQL-ellenőrzéshez a psycopg csomag kell.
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
        fails.append(f"{where}: kapott {got!r}, elvárt {want!r}")


def error_of(fn):
    try:
        fn()
    except ref.NameError_ as e:
        return e.code


def rules():
    schema = jsonschema.Draft202012Validator(load("spec/person-name.schema.json"))
    ids = [c["id"] for c in names]
    golden = load("testdata/keys.json")
    check("kulcsverzió", golden["key_version"], ref.KEY_VERSION)
    check("kulcsfájl nevei", sorted(golden["keys"]), sorted(ids))
    check("egyedi azonosítók", len(ids), len(set(ids)))
    for c in names:
        n, e, i = c["name"], c["expected"], c["id"]
        check(f"{i} séma", [x.message for x in schema.iter_errors(n)], [])
        if "variant_of" in n:
            check(f"{i} variant_of", n["variant_of"] in ids, True)
        check(f"{i} érvényes", error_of(lambda: ref.validate(n["full_name"])), None)
        check(f"{i} jelzések", ref.flags(n["full_name"]), e["flags"])
        check(f"{i} rendezés", ref.sort_as(n), e["sort_as"])
        check(f"{i} régi oszlopok", ref.legacy(n), e["legacy"])
        check(f"{i} kulcsok", [list(k) for k in ref.keys(n)], golden["keys"].get(i))
        for q in e["found_by"]:
            check(f"{i} keresés {q!r}", ref.matches(n, q), True)
        for q in e["not_found_by"]:
            check(f"{i} keresés {q!r}", ref.matches(n, q), False)
    for c in invalid:
        raw = bytes.fromhex(c["input_hex"]) if "input_hex" in c else None
        text = c.get("input") if "input" in c else (c["input_repeat"][0] * c["input_repeat"][1] if "input_repeat" in c else None)
        check(f"{c['id']} hiba", error_of(lambda: ref.validate(ref.decode(raw) if raw else text)), c["expected_error"])
    for c in hostile:
        check(f"{c['id']} érvényes", error_of(lambda: ref.validate(c["input"])), None)
        check(f"{c['id']} jelzések", ref.flags(c["input"]), c["flags"])


def database(label, con, mark, setup):
    cur = con.cursor()
    for s in setup:
        cur.execute(s)
    rows = [(c["id"], c["name"]["full_name"]) for c in names] + [(c["id"], c["input"]) for c in hostile]
    for r in rows:
        cur.execute(f"INSERT INTO t_name (id, full_name) VALUES ({mark}, {mark})", r)
    for i, text in rows:
        cur.execute(f"SELECT full_name FROM t_name WHERE id = {mark}", (i,))
        check(f"{label} {i} bájtra pontos", cur.fetchone()[0].encode(), text.encode())
        cur.execute(f"SELECT count(*) FROM t_name WHERE full_name = {mark}", (text,))
        check(f"{label} {i} pontos keresés", cur.fetchone()[0], sum(t == text for _, t in rows))
    cur.execute("SELECT count(*) FROM users")
    check(f"{label} users tábla ép", cur.fetchone()[0], 1)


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
    print(f"{len(names)} név, {len(invalid)} hibás bemenet, {len(hostile)} támadó szöveg; {count} ellenőrzés, {len(fails)} hiba")
    print("\n".join(fails))
    sys.exit(bool(fails))


if __name__ == "__main__":
    main()
