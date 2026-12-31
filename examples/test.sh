#!/usr/bin/env bash
# Checks the address book in a new database. Usage: EVERYNAME_PG="..." examples/test.sh <python>
set -euo pipefail
cd "$(dirname "$0")"
py=$1
db="everyname_example_$$"
sql() { "$py" -c 'import os, psycopg, sys; psycopg.connect(os.environ["EVERYNAME_PG"], autocommit=True).execute(sys.argv[1])' "$1"; }
sql "CREATE DATABASE $db ENCODING 'UTF8' TEMPLATE template0"
trap 'sql "DROP DATABASE $db"' EXIT
book() { "$py" address_book.py --dsn "$EVERYNAME_PG dbname=$db" "$@"; }
book setup
book add "Kovács Anna" anna@example.com
book add "Pat O'Brian" pat@example.com
book add "徳仁" n@example.com
[ "$(book find 'anna kovacs')" = "Kovács Anna	anna@example.com" ]
[ "$(book find obrian)" = "Pat O'Brian	pat@example.com" ]
[ "$(book find 徳)" = "徳仁	n@example.com" ]
[ -z "$(book find nobody)" ]
if book add "" x@example.com 2>/dev/null; then echo "An empty name was accepted." >&2; exit 1; fi
echo "Example: OK"
