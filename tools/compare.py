"""Compares the Rust core with the Python reference on every Unicode character and on random names.

Usage: python3 tools/compare.py [--random 20000] [--seed 1]
Only tries characters known to the Unicode version of the running Python.
"""
import argparse, json, multiprocessing, pathlib, random, subprocess, sys, unicodedata as ud
import reference as ref

ROOT = pathlib.Path(__file__).resolve().parent.parent
CASES = json.loads((ROOT / "testdata/names.json").read_text(encoding="utf-8"))["cases"]


def error_of(text):
    try:
        ref.validate(text)
    except ref.NameError_ as e:
        return e.code


def expected(case):
    n = case["name"]
    out = {"error": error_of(n["full_name"]), "flags": ref.flags(n["full_name"])}
    texts = [n["full_name"], *n.get("parts", {}).values(), *([n["reading"]] if "reading" in n else [])]
    if not any(error_of(t) for t in texts):
        out |= {"keys": [list(k) for k in ref.keys(n)], "matches": ref.matches(n, case["query"]),
                "sort_as": ref.sort_as(n), "legacy": ref.legacy(n)}
    return out


def every_character():
    for cp in range(0x110000):
        c = chr(cp)
        # only Python treats U+001C–001F as whitespace; they are not allowed in names anyway
        if ud.category(c) in ("Cn", "Cs") or 0x1C <= cp <= 0x1F:
            continue
        yield {"name": {"full_name": f"a{c}\u0301 {c}\u0301b"}, "query": c}


def random_names(count, rng):
    letters = [c for case in CASES for c in case["name"]["full_name"] + case["name"].get("reading", "")]
    special = list(" -'’・·\u0301\u0308\u200d\u200c\u202e\u0640<=ßŒÅåøØÞþŞıİ\ufb01Ⅷ٣ガ")
    titles = ["Dr.", "dr", "PROF.", "PhD", "ph.d.", "ifj.", "id", "Id.", "Dr.,", ",", "."]
    word = lambda k: "".join(rng.choice(letters if rng.random() < .8 else special) for _ in range(rng.randint(1, k)))
    for _ in range(count):
        n = {"full_name": word(14)}
        titled = rng.random() < .4  # titles with or without a space, in any position
        if titled:
            n["full_name"] = "".join(rng.choice([*titles, " ", " ", word(4)]) for _ in range(rng.randint(1, 8)))
        if rng.random() < .3:
            n["reading"] = word(8)
        if rng.random() < .5:
            n["parts"] = {p: word(6) for p in ("given", "given2", "surname", "surname2", "surname_prefix") if rng.random() < .5}
            if titled and "surname" in n["parts"]:
                n["parts"]["surname"] = rng.choice(titles) + rng.choice(["", " "]) + n["parts"]["surname"]
        if rng.random() < .3:
            n["locale"] = rng.choice(["hu", "is", "th", "is-IS"])
        start = rng.randrange(len(n["full_name"]))
        query = n["full_name"][start:start + rng.randint(1, 6)] if rng.random() < .7 else word(4)
        if rng.random() < .2:
            query = rng.choice(titles) + rng.choice(["", " "]) + query
        yield {"name": n, "query": query}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--random", type=int, default=20000)
    ap.add_argument("--seed", type=int, default=1)
    a = ap.parse_args()
    cases = [*every_character(), *random_names(a.random, random.Random(a.seed))]
    run = subprocess.run(["cargo", "run", "--quiet", "--release", "--locked", "-p", "everyname-core", "--example", "compare"],
                         cwd=ROOT, input="".join(json.dumps(c) + "\n" for c in cases), capture_output=True, encoding="utf-8")
    if run.returncode:
        raise SystemExit(run.stderr)
    results = [json.loads(line) for line in run.stdout.split("\n") if line]
    if len(results) != len(cases):
        raise SystemExit(f"{len(cases)} inputs but {len(results)} answers")
    with multiprocessing.Pool() as pool:
        wanted = pool.map(expected, cases, chunksize=2000)
    diffs = 0
    for case, got, want in zip(cases, results, wanted):
        if got != want:
            diffs += 1
            if diffs <= 40:
                print(ascii(case), *(f"\n  {k}: Rust {got.get(k)!r}, Python {want[k]!r}" for k in want if got.get(k) != want[k]))
    print(f"Unicode {ud.unidata_version}, {len(cases)} names compared, {diffs} differences")
    sys.exit(bool(diffs))


if __name__ == "__main__":
    main()
