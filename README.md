# everyname

An open-source layer that stores personal names from any culture unchanged and fits next to existing databases.

**[Try it in your browser](https://lork6.github.io/everyname/)** (in Hungarian for now): enter a name and see how it is stored, sorted and searched. The name never leaves your browser.

## Status

Early prototype. The shared core works, but there is no database adapter or finished language package yet, so do not use it in production. No native speaker has reviewed the expected results of the test names yet.

## Layout

| Path | Content |
| --- | --- |
| `spec/` | The exact rules and the machine-readable name record |
| `testdata/` | Test names, pinned search keys, inputs to reject and hostile inputs |
| `core/` | Shared core (Rust). Name rules live only here |
| `bindings/javascript/` | WebAssembly build of the core |
| `demo/` | The demo page |
| `tools/` | Reference implementation in Python and the checks built on it |

## Tests

They run on GitHub for every change. The demo page is updated only if all of them pass.

```
cargo test -p everyname-core                   # the core
pip install jsonschema "psycopg[binary]"
python3 tools/check.py                         # rules and SQLite
python3 tools/check.py --pg "dbname=test"      # PostgreSQL too, with temporary tables
python3 tools/mutate.py                        # checks that broken rules are caught
python3 tools/compare.py                       # compares the core with the reference
```

The demo page locally:

```
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked
demo/build.sh && python3 -m http.server -d _site
npm ci --prefix demo/test && node demo/test/site.mjs    # needs Chrome installed
```

## Adding a test name

If the system handles a name badly, it first becomes a test name in `tools/make_names.py` (hostile text: `tools/make_attacks.py`), and only then is the fix written. `tools/make_keys.py` pins the keys and refuses to overwrite them unless `key_version` was increased. The Hungarian notes shown on the demo page are in `demo/notes.hu.json`.

License: Apache-2.0.
