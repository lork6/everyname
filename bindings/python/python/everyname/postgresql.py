"""Names in PostgreSQL, next to the tables an application already has.

`Store` only writes SQL. Run it on your own connection, so your transactions and permissions apply:

    store = Store()
    cur.execute(*store.save(42, PersonName("Kovács Anna")))
    cur.execute(*store.search("kovacs"))
    found = [store.read(row) for row in cur]
"""
import json
from dataclasses import dataclass, field
from typing import Any

from ._errors import InvalidName
from ._everyname import COLUMNS, BaseStore, PersonName

__all__ = ["ReindexResult", "Store", "StoredName", "reindex"]


@dataclass(frozen=True)
class StoredName:
    id: int
    person_id: Any
    name: PersonName
    variant_of: int | None
    needs_review: bool


def _name(row) -> PersonName:
    f = dict(zip(COLUMNS, row, strict=True))
    parts = json.loads(f["parts"]) if isinstance(f["parts"], str) else f["parts"]
    if parts is not None and not isinstance(parts, dict):
        raise ValueError("parts must be an object")
    fields = ("locale", "name_order", "name_use", "call_me", "reading", "sort_as", "valid_from", "valid_to", "origin")
    return PersonName(f["full_name"], parts=parts, **{k: f[k] for k in fields})


class Store(BaseStore):
    """The methods that access the database return `(sql, params)`.

    table, schema   where the names are; the other objects get the same prefix
    key_type        type of the key of the existing table: smallint, integer, bigint, uuid or text
    collation       order of search results, for example "hu-x-icu"; by default no specific language
    paramstyle      "format" for psycopg, "numeric_dollar" for asyncpg

    These settings become part of the SQL. They must never come from users.
    """

    def read(self, row) -> StoredName:
        """Turns a row returned by `get`, `names_of` or `search` into a name. The row must be a sequence."""
        f = dict(zip(COLUMNS, row, strict=True))
        return StoredName(f["id"], f["person_id"], _name(row), f["variant_of"], f["needs_review"])


@dataclass
class ReindexResult:
    updated: int = 0
    failed: list[tuple[int, str]] = field(default_factory=list)
    """(name id, reason) of names written by other programs that break the rules. They stay unchanged."""


def reindex(conn, store: Store, *, batch: int = 500) -> ReindexResult:
    """Recomputes missing and outdated keys. Safe to run while the application is working.

    Needs a psycopg 3 connection that is not in a transaction; commits after every batch.
    """
    result, last = ReindexResult(), 0
    while True:
        with conn.transaction(), conn.cursor() as cur:
            # A plain cursor of the connection may be set up to return dictionaries.
            cur.row_factory = _tuple_row
            rows = cur.execute(*store._stale(last, batch)).fetchall()
            if not rows:
                return result
            work = []
            for row in rows:
                try:
                    work.append(store._rekey(row[0], _name(row)))
                except InvalidName as e:
                    result.failed.append((row[0], e.code))
                    cur.execute(*store._clear_keys(row[0]))
                except (TypeError, ValueError) as e:
                    result.failed.append((row[0], str(e)))
                    cur.execute(*store._clear_keys(row[0]))
            if work:
                # The SQL is the same for every name, so the driver can send them together.
                cur.executemany(work[0][0], [params for _, params in work])
            result.updated += len(work)
            last = rows[-1][0]


def _tuple_row(cursor):
    from psycopg.rows import tuple_row

    return tuple_row(cursor)
