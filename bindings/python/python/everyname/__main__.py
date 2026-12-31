"""Installs and maintains the name tables in PostgreSQL."""
import argparse
import sys

from .postgresql import Store, reindex

KEY_TYPES = {"character varying": "text"}

KEY_COLUMN = """
SELECT format_type(a.atttypid, NULL),
       EXISTS (SELECT FROM pg_index i WHERE i.indrelid = c.oid AND i.indisunique AND i.indimmediate AND i.indisvalid
               AND i.indnkeyatts = 1 AND i.indkey[0] = a.attnum AND i.indpred IS NULL)
FROM pg_class c
JOIN pg_namespace n ON n.oid = c.relnamespace
JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum > 0 AND NOT a.attisdropped
WHERE n.nspname = %s AND c.relname = %s AND a.attname = %s AND c.relkind IN ('r', 'p')
"""


def split(table):
    schema, _, name = table.rpartition(".")
    return schema or "public", name


def install(conn, a):
    schema, people = split(a.people)
    found = conn.execute(KEY_COLUMN, (schema, people, a.people_key)).fetchone()
    if not found:
        sys.exit(f"There is no column {a.people_key} in the table {schema}.{people}.")
    sql_type, unique = found
    if not unique:
        sys.exit(f"{schema}.{people}.{a.people_key} must be a primary key or have a unique constraint.")
    key_type = KEY_TYPES.get(sql_type, sql_type)
    own_schema, table = split(a.table)
    try:
        store = Store(table, schema=own_schema, key_type=key_type)
    except ValueError as e:
        sys.exit(f"{schema}.{people}.{a.people_key} has the type {sql_type}. {e}")
    sql = store.install_sql(people, a.people_key, people_schema=schema)
    if a.print:
        print(sql, end="")
        return
    with conn.transaction():
        conn.execute(sql)
    print(f'Installed. Use: Store("{table}", schema="{own_schema}", key_type="{key_type}")')


def run_reindex(conn, a):
    schema, table = split(a.table)
    result = reindex(conn, Store(table, schema=schema))
    print(f"{result.updated} names updated, {len(result.failed)} failed")
    for name_id, reason in result.failed:
        print(f"  name {name_id}: {reason}")
    return bool(result.failed)


def main(argv=None):
    ap = argparse.ArgumentParser(prog="everyname", description=__doc__)
    sub = ap.add_subparsers(required=True)
    common = argparse.ArgumentParser(add_help=False)
    common.add_argument("--dsn", default="", help="connection string; by default the PG* environment variables, "
                        "which is also the place for a password")
    common.add_argument("--table", default="person_name", help="the name table, optionally as schema.table")
    p = sub.add_parser("install", parents=[common], help="create the name tables next to an existing table")
    p.add_argument("--people", required=True, help="the existing table of people, optionally as schema.table")
    p.add_argument("--people-key", default="id", help="its key column (default: id)")
    p.add_argument("--print", action="store_true", help="only print the SQL, for review or a migration tool")
    p.set_defaults(run=install)
    p = sub.add_parser("reindex", parents=[common], help="recompute missing and outdated search keys")
    p.set_defaults(run=run_reindex)
    a = ap.parse_args(argv)
    try:
        import psycopg
    except ImportError:
        sys.exit('This command needs psycopg: pip install "everyname[postgresql]"')
    try:
        with psycopg.connect(a.dsn, autocommit=True) as conn:
            return a.run(conn, a)
    except psycopg.Error as e:
        # Only the main message: the details of a database error can contain names.
        sys.exit(f"PostgreSQL: {e.diag.message_primary or e}")


if __name__ == "__main__":
    sys.exit(main())
