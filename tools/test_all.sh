#!/usr/bin/env bash
# Runs every check and prints a summary that can be pasted into a pull request.
#
# Usage: tools/test_all.sh
#   PG="host=... dbname=..."  use this PostgreSQL instead of starting a temporary one
#   CHROME=/path/to/chrome    browser for the demo page check (default: installed Google Chrome)
#
# Needs Rust with clippy and the wasm32-unknown-unknown target, wasm-bindgen-cli, Python 3, Node.js,
# Chrome and PostgreSQL. Fails if any of them is missing; no check is ever skipped.
set -uo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
pg_bin=
as_pg() { if [ "$(id -u)" = 0 ]; then runuser -u postgres -- "$@"; else "$@"; fi; }
cleanup() {
  [ -n "$pg_bin" ] && as_pg "$pg_bin/pg_ctl" -D "$tmp/pg/data" -m immediate stop >/dev/null 2>&1
  rm -rf "$tmp"
}
trap cleanup EXIT
fail() { echo "$1" >&2; exit 1; }

# Preparation
python3 -m venv "$tmp/venv" && "$tmp/venv/bin/pip" install -q --disable-pip-version-check jsonschema==4.26.0 "psycopg[binary]==3.*" asyncpg==0.* "maturin==1.17.*" || fail "Could not install the Python packages."
npm ci --silent --prefix demo/test || fail "Could not install the demo test packages."
if [ -z "${PG:-}" ]; then
  # The server binaries are often not on PATH on Debian and Ubuntu.
  initdb=$(command -v initdb || ls /usr/lib/postgresql/*/bin/initdb 2>/dev/null | sort -V | tail -1)
  [ -n "$initdb" ] || fail "PostgreSQL is not installed. Install it, or set PG to a running server."
  bin=$(dirname "$initdb")
  chmod 711 "$tmp" && mkdir "$tmp/pg"
  [ "$(id -u)" = 0 ] && chown postgres "$tmp/pg"
  (cd "$tmp/pg" && as_pg "$initdb" -D "$tmp/pg/data" -U postgres -A trust -E UTF8 >/dev/null) || fail "Could not create a temporary PostgreSQL."
  pg_bin=$bin
  # Local socket only, no network port.
  (cd "$tmp/pg" && as_pg "$bin/pg_ctl" -D "$tmp/pg/data" -o "-c listen_addresses='' -k $tmp/pg" -l "$tmp/pg/log" -w start >/dev/null) || fail "Could not start the temporary PostgreSQL."
  PG="host=$tmp/pg user=postgres dbname=postgres"
fi

names=() pids=()
check() { # check "<name>" <command...>: runs in the background, output goes to a log
  local n=${#names[@]}
  names+=("$1"); shift
  "$@" >"$tmp/$n.log" 2>&1 &
  pids+=($!)
}
core() { cargo test --locked -p everyname-core -p everyname-postgresql && cargo clippy --locked --workspace --all-targets -- -D warnings; }
site() { bash demo/build.sh && node bindings/javascript/conformance.mjs _site/pkg && node demo/test/site.mjs; }

# Builds the package, installs it and runs its tests and the example on the server.
python_package() {
  local py="$tmp/venv/bin/python"
  PATH="$tmp/venv/bin:$PATH" "$tmp/venv/bin/maturin" build --locked --quiet -m bindings/python/Cargo.toml -i "$py" -o "$tmp/wheels" &&
    "$tmp/venv/bin/pip" install -q --disable-pip-version-check "$tmp"/wheels/*.whl &&
    "$py" bindings/python/tests/test_name.py &&
    EVERYNAME_PG="$PG" "$py" bindings/python/tests/test_postgresql.py &&
    EVERYNAME_PG="$PG" bash examples/test.sh "$py"
}

check "Rust core and adapter: tests and clippy" core
check "Rules, SQLite and PostgreSQL" "$tmp/venv/bin/python" tools/check.py --pg "$PG"
check "Broken rules are caught" "$tmp/venv/bin/python" tools/mutate.py
check "Core and reference agree" python3 tools/compare.py
check "Python package and PostgreSQL adapter" python_package
check "WebAssembly and demo page" site

failed=0 rows=()
for n in "${!names[@]}"; do
  if wait "${pids[$n]}"; then result=passed; else result=FAILED; failed=1; echo "--- ${names[$n]}"; cat "$tmp/$n.log"; fi
  # Only lines that state a result; cargo prints one per test file.
  detail=$(grep -E "^test result: .* [1-9][0-9]* passed|checks, |caught$|^Ran [0-9]+ tests|^Example|names compared|cases, |^Demo page" "$tmp/$n.log" | sed -E 's/^test result: ok\. ([0-9]+ passed; [0-9]+ failed).*/\1/' | paste -sd'|' | sed 's/|/; /g')
  rows+=("| ${names[$n]} | $result | $detail |")
done

echo
echo "Commit $(git rev-parse --short HEAD)$([ -z "$(git status --porcelain)" ] || echo " with uncommitted changes")"
echo
printf '%s\n' "| Check | Result | Details |" "| --- | --- | --- |" "${rows[@]}"
echo
echo "Environment: $(rustc --version | cut -d' ' -f1,2), Python $(python3 -c 'import platform; print(platform.python_version())'), Node $(node --version), PostgreSQL $("$tmp/venv/bin/python" -c 'import psycopg, sys; print(psycopg.connect(sys.argv[1]).execute("show server_version").fetchone()[0])' "$PG")"
exit $failed
