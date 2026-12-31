"""A small address book: stores names in PostgreSQL and finds them again.

    pip install "./bindings/python[postgresql]"
    createdb address_book
    python3 examples/address_book.py --dsn "dbname=address_book" setup
    python3 examples/address_book.py --dsn "dbname=address_book" add "Kovács Anna" anna@example.com
    python3 examples/address_book.py --dsn "dbname=address_book" find kovacs

`contacts` stands for the table an application already has. everyname adds its own tables next to it.
"""
import argparse
import sys

import psycopg

from everyname import InvalidName, PersonName
from everyname.postgresql import Store

store = Store(table="contact_name")


def setup(conn, a):
    conn.execute("CREATE TABLE contacts (id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY, email text NOT NULL)")
    conn.execute(store.install_sql(people="contacts"))
    print("Ready.")


def add(conn, a):
    try:
        name = PersonName(a.name)
    except InvalidName as e:
        sys.exit(f"This cannot be stored as a name: {e.code}")
    # Both are saved in the same transaction, so there is never a contact without a name.
    contact_id, = conn.execute("INSERT INTO contacts (email) VALUES (%s) RETURNING id", (a.email,)).fetchone()
    conn.execute(*store.save(contact_id, name))
    print("Saved.")


def find(conn, a):
    for row in conn.execute(*store.search(a.text)).fetchall():
        found = store.read(row)
        email, = conn.execute("SELECT email FROM contacts WHERE id = %s", (found.person_id,)).fetchone()
        print(f"{found.name}\t{email}")


def main():
    ap = argparse.ArgumentParser(description="A small address book.")
    ap.add_argument("--dsn", default="")
    sub = ap.add_subparsers(required=True)
    sub.add_parser("setup").set_defaults(run=setup)
    p = sub.add_parser("add")
    p.add_argument("name")
    p.add_argument("email")
    p.set_defaults(run=add)
    p = sub.add_parser("find")
    p.add_argument("text")
    p.set_defaults(run=find)
    a = ap.parse_args()
    with psycopg.connect(a.dsn) as conn:
        a.run(conn, a)


if __name__ == "__main__":
    main()
