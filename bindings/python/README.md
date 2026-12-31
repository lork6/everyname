# everyname for Python

Stores personal names from any culture unchanged and searchable, next to the tables you already have.

Early prototype, not published on PyPI yet. Build it from the repository: `pip install "./bindings/python[postgresql]"` (needs Rust).

## Install the tables

```
everyname install --dsn "dbname=shop" --people customers --people-key id
```

This creates `person_name` and `person_name_key` with a foreign key to `customers`. The existing table is not changed. `--print` only shows the SQL. The key can be `smallint`, `integer`, `bigint`, `uuid`, `text` or `varchar`. The user of the application only needs these rights:

```sql
GRANT SELECT, INSERT, UPDATE, DELETE ON person_name, person_name_key TO shop_app;
```

## Save and search

`Store` returns SQL and parameters. You run them on your own connection, inside your own transactions.

```python
import psycopg
from everyname import InvalidName, PersonName
from everyname.postgresql import Store

store = Store()                                   # the command above prints the right settings
with psycopg.connect("dbname=shop") as conn:
    name = PersonName("Kovács Anna", locale="hu", parts={"surname": "Kovács", "given": "Anna"})
    name_id, = conn.execute(*store.save(42, name)).fetchone()

    for row in conn.execute(*store.search("anna kovacs")):
        found = store.read(row)
        print(found.person_id, found.name.full_name)

    conn.execute(*store.update(name_id, PersonName("Szabó Anna")))
    conn.execute(*store.delete(name_id))
```

- Only the full name is required. It comes back exactly as it was entered.
- A text that cannot be a name (empty, control characters, over 1000 characters) raises `InvalidName`. Its `code` gives the reason; the name is never in the message.
- Each call is one SQL statement, so a name and its keys are always saved together.
- Names marked `old` or no longer valid are left out of the search unless you pass `include_old=True`.
- Common titles (dr., prof., PhD, ifj., id.) are stored but ignored: "Dr. Kovács Anna" also finds Kovács Anna, and both are sorted under K.
- Results are sorted by the `collation` of the store, for example `Store(collation="hu-x-icu")`.
- For asyncpg use `Store(paramstyle="numeric_dollar")`.

## When another program writes the table

A program that writes `person_name` directly keeps working. Until the keys are recomputed, such a name is found only by its exact full form. Run this regularly, for example every minute:

```
everyname reindex --dsn "dbname=shop"
```

It also upgrades the keys after a new version changes the rules, and lists the ids of names that break the rules. It never changes a name.
