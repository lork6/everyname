# everyname

An open-source layer that stores personal names from any culture unchanged and fits next to existing databases.

The `demo/` page (in Hungarian for now) lets you enter a name and see how it is stored, sorted and searched. The name never leaves your browser. [How to run it](#demo-page).

## Status

Early prototype. The shared core works, and names can be saved and searched in PostgreSQL from Python. Nothing is published as a package yet and the table layout can still change, so do not use it in production. No native speaker has reviewed the expected results of the test names yet.

## Layout

| Path | Content |
| --- | --- |
| `spec/` | The exact rules and the machine-readable name record |
| `testdata/` | Test names, pinned search keys, inputs to reject and hostile inputs |
| `core/` | Shared core (Rust). Name rules live only here |
| `adapters/postgresql/` | Tables and queries for PostgreSQL (Rust, only writes SQL) |
| `bindings/python/` | Python package: names, PostgreSQL, the `everyname` command. [How to use it](bindings/python/README.md) |
| `bindings/javascript/` | WebAssembly build of the core |
| `demo/` | The demo page |
| `examples/` | A small address book in Python and PostgreSQL |
| `tools/` | Reference implementation in Python and the checks built on it |

## Tests

One command runs everything, including PostgreSQL and the demo page in a real browser:

```
tools/test_all.sh
```

Run it before every pull request and paste the summary it prints into the description. The header of the script lists what it needs. GitHub Actions is set up in `.github/workflows/ci.yml` but is only started by hand for now.

The checks one by one:

```
cargo test -p everyname-core -p everyname-postgresql
pip install jsonschema "psycopg[binary]"
python3 tools/check.py                         # rules and SQLite
python3 tools/check.py --pg "dbname=test"      # PostgreSQL too, with temporary tables
python3 tools/mutate.py                        # checks that broken rules are caught
python3 tools/compare.py                       # compares the core with the reference
pip install "./bindings/python[postgresql]" asyncpg
python3 bindings/python/tests/test_name.py
EVERYNAME_PG="dbname=test" python3 bindings/python/tests/test_postgresql.py    # in a new schema
python3 tools/bench_postgresql.py --pg "dbname=test"    # search times on a million names
```

## Demo page

```
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked
demo/build.sh && python3 -m http.server -d _site    # then open http://localhost:8000
npm ci --prefix demo/test && node demo/test/site.mjs    # checks the page, needs Chrome installed
```

## Adding a test name

If the system handles a name badly, it first becomes a test name in `tools/make_names.py` (hostile text: `tools/make_attacks.py`), and only then is the fix written. `tools/make_keys.py` pins the keys and refuses to overwrite them unless `key_version` was increased. The Hungarian notes shown on the demo page are in `demo/notes.hu.json`.

License: Apache-2.0.
