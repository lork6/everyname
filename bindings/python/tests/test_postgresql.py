"""Tests the PostgreSQL adapter on a real server.

EVERYNAME_PG is the connection string of a test server; the user must be allowed to create roles.
Everything is created in a new schema that is removed at the end.
"""
import asyncio
import contextlib
import datetime
import io
import os
import random
import threading
import unittest
import uuid

import asyncpg
import psycopg
from psycopg import conninfo, errors
from test_name import build, load

from everyname import InvalidName, PersonName
from everyname.__main__ import main as cli
from everyname.postgresql import Store, reindex

DSN = os.environ["EVERYNAME_PG"]


class Database(unittest.TestCase):
    """An existing `users` table with the name tables next to it, once per test."""

    def setUp(self):
        self.schema = "everyname test " + uuid.uuid4().hex[:12]
        self.conn = self.connect()
        self.conn.execute(f'CREATE SCHEMA "{self.schema}"')
        self.addCleanup(self.conn.close)
        self.addCleanup(self.conn.execute, f'DROP SCHEMA "{self.schema}" CASCADE')
        self.conn.execute(f'SET search_path = "{self.schema}"')
        self.conn.execute("CREATE TABLE users (id bigint PRIMARY KEY, email text)")
        self.conn.execute("INSERT INTO users SELECT i, i || '@example.com' FROM generate_series(1, 1000) i")
        self.store = Store(schema=self.schema)
        self.conn.execute(self.store.install_sql("users", people_schema=self.schema))

    def connect(self):
        return psycopg.connect(DSN, autocommit=True)

    def save(self, name, person=1, **kw):
        name = PersonName(name) if isinstance(name, str) else name
        return self.conn.execute(*self.store.save(person, name, **kw)).fetchone()[0]

    def rows(self, query, **kw):
        return [self.store.read(r) for r in self.conn.execute(*self.store.search(query, **kw))]

    def search(self, query, **kw):
        return [r.name.full_name for r in self.rows(query, **kw)]

    def get(self, name_id):
        row = self.conn.execute(*self.store.get(name_id)).fetchone()
        return row and self.store.read(row)

    def keys(self, name_id):
        return self.conn.execute(
            "SELECT kind, key || rest FROM person_name_key WHERE name_id = %s ORDER BY pos", (name_id,)).fetchall()


class SharedTestData(Database):
    def test_everything_is_stored_unchanged(self):
        for case in load("names")["cases"]:
            with self.subTest(case["id"]):
                name = build(case["name"])
                name_id = self.save(name)
                got = self.get(name_id)
                self.assertEqual(got.name, name)
                self.assertEqual(got.name.full_name.encode(), case["name"]["full_name"].encode())
                self.assertEqual(self.keys(name_id), name.keys)
        for case in load("hostile")["cases"]:
            with self.subTest(case["id"]):
                self.assertEqual(self.get(self.save(case["input"])).name.full_name, case["input"])
                self.assertIn(case["input"], self.search(case["input"], limit=1000))
        self.assertEqual(self.conn.execute("SELECT count(*) FROM users").fetchone()[0], 1000)

    def test_search_agrees_with_the_core(self):
        """For every query the database finds exactly the names for which the core says that they match."""
        cases = load("names")["cases"]
        names = {self.save(n): n for n in [
            *(build(c["name"]) for c in cases), *(PersonName(c["input"]) for c in load("hostile")["cases"])]}
        queries = {q for c in cases for q in c["expected"]["found_by"] + c["expected"]["not_found_by"]}
        queries |= {c["input"] for c in load("hostile")["cases"]}
        queries |= {"", " ", "%", "_", "a%", "\\", "'", "a a", "a\nb", "a\0b", "\U0010ffff", "anna anna kov"}
        queries |= {f"{t} {q}" for t in ("Dr.", "ifj.", "id") for q in ("anna", "Kovács Anna", "kovacs i")}
        rng = random.Random(1)
        texts = [n.full_name for n in names.values()] + [n.reading for n in names.values() if n.reading]
        for _ in range(1500):
            words = [w[:rng.randint(1, len(w))] for w in rng.choice(texts).split()]
            if rng.random() < .1:
                words += rng.choice(texts).split()[:1]
            queries.add(" ".join(rng.sample(words, rng.randint(1, len(words)))))
        hits = 0
        for query in sorted(q for q in queries if len(q) <= 1000):
            got = sorted(r.id for r in self.rows(query, limit=1000))
            self.assertEqual(got, [i for i, n in names.items() if n.matches(query)], ascii(query))
            hits += bool(got)
        self.assertGreater(hits, 500)

    def test_sql_never_contains_user_text(self):
        for store in (self.store, Store(paramstyle="numeric_dollar")):
            for method in (lambda n: store.save(1, n), lambda n: store.update(1, n), lambda n: store.search(n.full_name)):
                texts = {method(PersonName(c["input"]))[0] for c in load("hostile")["cases"] if len(c["input"].split()) > 1}
                # Searches differ only by whether there are more words and whether a word is very long.
                self.assertLessEqual(len(texts), 6)
                self.assertFalse([c["id"] for c in load("hostile")["cases"] for t in texts if c["input"] in t])


class SaveAndSearch(Database):
    def test_update_and_delete(self):
        name_id = self.save("Kovács Anna")
        self.assertEqual(self.conn.execute(*self.store.update(name_id, PersonName("Szabó Anna"))).fetchall(), [(name_id,)])
        self.assertEqual((self.search("kovacs"), self.search("szabo")), ([], ["Szabó Anna"]))
        self.assertEqual(self.conn.execute(*self.store.update(name_id + 99, PersonName("X"))).fetchall(), [])
        self.assertEqual(self.conn.execute(*self.store.delete(name_id)).fetchall(), [(name_id,)])
        self.assertEqual(self.keys(name_id), [])
        self.assertIsNone(self.get(name_id))

    def test_deleting_the_person_deletes_names_and_keys(self):
        name_id = self.save("Kovács Anna", person=7)
        self.conn.execute("DELETE FROM users WHERE id = 7")
        self.assertEqual((self.get(name_id), self.keys(name_id)), (None, []))

    def test_several_names_of_one_person(self):
        first = self.save("王小明", person=3)
        second = self.save(PersonName("Wang Xiaoming", locale="zh-Latn"), person=3, variant_of=first)
        rows = [self.store.read(r) for r in self.conn.execute(*self.store.names_of(3))]
        self.assertEqual([(r.id, r.person_id, r.variant_of) for r in rows], [(first, 3, None), (second, 3, first)])

    def test_former_names_are_left_out(self):
        day = datetime.timedelta(days=1)
        today = self.conn.execute("SELECT CURRENT_DATE").fetchone()[0]
        self.save(PersonName("Anna Old", name_use="old"))
        self.save(PersonName("Anna Expired", valid_to=today - day))
        self.save(PersonName("Anna Today", valid_to=today))
        self.assertEqual(self.search("anna"), ["Anna Today"])
        self.assertEqual(self.search("anna", include_old=True), ["Anna Expired", "Anna Old", "Anna Today"])

    def test_titles_do_not_decide_the_order(self):
        ordered = ["Ács Anna dr.", "ifj. Bakos Anna", "Fazekas Anna", "Dr. Kovács Anna", "Prof. Dr. Varga Anna PhD"]
        for n in reversed(ordered):
            self.save(n)
        self.assertEqual(self.search("anna"), ordered)
        self.assertEqual(self.search("Dr. Fazekas Anna"), ["Fazekas Anna"])

    def test_order_and_limit(self):
        for n in ("Zoltán", "Ödön", "Oszkár", "Őze", "Ozora", "Csaba", "Cvetko"):
            self.save(PersonName(n + " X"))
        hu = Store(schema=self.schema, collation="hu-x-icu")
        found = [hu.read(r).name.full_name[:-2] for r in self.conn.execute(*hu.search("x"))]
        self.assertEqual(found, ["Cvetko", "Csaba", "Oszkár", "Ozora", "Ödön", "Őze", "Zoltán"])
        self.assertEqual(len(self.search("x", limit=3)), 3)

    def test_very_long_names(self):
        """Keys longer than a B-tree entry can be, and words that differ only after the indexed part."""
        rng = random.Random(1)
        cjk = "".join(chr(rng.randrange(0x4E00, 0x9FFF)) for _ in range(1000))
        for text in (cjk, "\ufdfa" * 1000, " ".join(chr(rng.randrange(0x4E00, 0x9FFF)) for _ in range(500))):
            self.assertEqual(self.get(self.save(text)).name.full_name, text)
            self.assertEqual(self.search(text), [text])
        self.assertEqual(self.search(cjk[:300]), [cjk])
        self.assertEqual(self.search(cjk[:300] + "x"), [])
        a, b = "a" * 300 + "x", "a" * 300 + "y"
        self.save(f"{a} {b} c")
        self.assertEqual(len(self.search(f"c {b} {a}")), 1)
        self.assertEqual(len(self.search(f"c {b}y")), 0)
        with self.assertRaises(InvalidName):
            self.store.search("a" * 1001)

    def test_failed_save_leaves_nothing(self):
        with self.assertRaises(errors.ForeignKeyViolation):
            self.save("Kovács Anna", person=5000)
        self.assertEqual(self.conn.execute("SELECT count(*) FROM person_name_key").fetchone()[0], 0)

    def test_part_of_the_transaction_of_the_application(self):
        with contextlib.suppress(ZeroDivisionError), self.conn.transaction():
            self.save("Kovács Anna")
            1 / 0
        self.assertEqual(self.search("kovacs"), [])

    def test_searches_use_the_index(self):
        rng = random.Random(1)
        syllables = [a + b for a in "bcdfghjklmnprstvz" for b in "aeiou"]
        word = lambda: "".join(rng.choices(syllables, k=3))
        with self.conn.cursor() as cur, self.conn.transaction():
            work = [self.store.save(rng.randint(1, 1000), PersonName(f"{word()} {word()}")) for _ in range(5000)]
            cur.executemany(work[0][0], [p for _, p in work])
        self.conn.execute("ANALYZE person_name, person_name_key")
        for mode in ("force_custom_plan", "force_generic_plan"):
            self.conn.execute(f"SET plan_cache_mode = {mode}")
            for query in ("bacadu", "bacadu fagiha", "Dr. bacadu", "Dr. bacadu fagiha"):
                sql, params = Store(schema=self.schema, paramstyle="numeric_dollar").search(query)
                values = ", ".join(psycopg.sql.Literal(p).as_string(self.conn) for p in params)
                self.conn.execute(f"PREPARE q AS {sql}")
                plan = "\n".join(r[0] for r in self.conn.execute(f"EXPLAIN EXECUTE q ({values})"))
                self.conn.execute("DEALLOCATE q")
                self.assertIn("person_name_key_search", plan)
                self.assertNotIn("Seq Scan on person_name_key", plan)


class OtherPrograms(Database):
    """Programs that know nothing about the layer write the tables directly."""

    def insert(self, name):
        return self.conn.execute("INSERT INTO person_name (person_id, full_name) VALUES (1, %s) RETURNING id", (name,)).fetchone()[0]

    def test_insert(self):
        name_id = self.insert("Kovács Anna")
        self.assertEqual((self.search("Kovács Anna"), self.search("kovacs")), (["Kovács Anna"], []))
        self.assertEqual(reindex(self.conn, self.store).updated, 1)
        self.assertEqual((self.search("kovacs"), self.search("Kovács Anna")), (["Kovács Anna"],) * 2)
        self.assertEqual(self.keys(name_id), PersonName("Kovács Anna").keys)
        self.assertEqual(reindex(self.conn, self.store).updated, 0)

    def test_update(self):
        name_id = self.save("Kovács Anna")
        self.conn.execute("UPDATE person_name SET needs_review = true, call_me = 'Anna'")
        self.assertEqual(self.search("kovacs"), ["Kovács Anna"])
        self.conn.execute("UPDATE person_name SET full_name = 'Szabó Anna'")
        self.assertEqual((self.search("kovacs"), self.search("szabo"), self.search("Szabó Anna")), ([], [], ["Szabó Anna"]))
        reindex(self.conn, self.store)
        self.assertEqual((self.search("kovacs"), self.search("szabo")), ([], ["Szabó Anna"]))
        self.assertEqual(self.keys(name_id), PersonName("Szabó Anna").keys)
        for change in ("parts = '{\"given\": \"Éva\"}'", "reading = 'x'", "sort_as = 'x'", "locale = 'is'"):
            with self.subTest(change):
                self.conn.execute(f"UPDATE person_name SET {change}")
                self.assertEqual(reindex(self.conn, self.store).updated, 1)

    def test_a_copied_row_is_not_trusted(self):
        self.save("Kovács Anna")
        self.conn.execute("INSERT INTO person_name (person_id, full_name, key_version) SELECT 2, full_name, key_version FROM person_name")
        self.assertEqual(reindex(self.conn, self.store).updated, 1)
        self.assertEqual(len(self.search("kovacs")), 2)

    def test_old_key_version(self):
        self.save("Kovács Anna")
        self.conn.execute("ALTER TABLE person_name DISABLE TRIGGER USER")
        self.conn.execute("UPDATE person_name SET key_version = 0")
        self.conn.execute("ALTER TABLE person_name ENABLE TRIGGER USER")
        self.assertEqual(self.search("kovacs"), ["Kovács Anna"])  # old keys keep working until replaced
        self.assertEqual(reindex(self.conn, self.store).updated, 1)

    def test_names_that_break_the_rules(self):
        bad = {self.insert("Kovács\nAnna"): "control_character", self.insert("?"): "empty"}
        name_id = self.save("Régi Név")
        self.conn.execute("UPDATE person_name SET full_name = '' WHERE id = %s", (name_id,))
        bad[name_id] = "empty"
        good = [self.insert(f"Good {i}") for i in range(5)]
        result = reindex(self.conn, self.store, batch=2)
        self.assertEqual((result.updated, dict(result.failed)), (len(good), bad))
        self.assertEqual(self.keys(name_id), [])
        odd = self.insert("Anna")
        self.conn.execute("UPDATE person_name SET parts = '[1]', locale = 'hu_HU' WHERE id = %s", (odd,))
        self.assertIn(odd, dict(reindex(self.conn, self.store).failed))


class Concurrency(Database):
    def test_two_updates_of_the_same_name(self):
        """The second waits for the first; the keys always belong to the name that remains."""
        name_id = self.save("Start")
        with self.connect() as other, other.transaction():
            other.execute(*self.store.update(name_id, PersonName("Hosszú Név Sok Szóval")))
            t = threading.Thread(target=self.conn.execute, args=self.store.update(name_id, PersonName("Rövid")))
            t.start()
            self.wait_for_lock(other)
            self.assertTrue(t.is_alive())
        t.join(10)
        self.assertEqual(self.get(name_id).name.full_name, "Rövid")
        self.assertEqual(self.keys(name_id), PersonName("Rövid").keys)

    def wait_for_lock(self, conn):
        for _ in range(1000):
            if conn.execute("SELECT count(*) FROM pg_locks WHERE NOT granted AND pid = %s", (self.conn.info.backend_pid,)).fetchone()[0]:
                return
            threading.Event().wait(.01)
        self.fail("the second update did not wait")

    def test_reindex_while_names_change(self):
        ids = [self.save(f"Start {i}") for i in range(20)]
        stop, problems = threading.Event(), []

        def work(seed, layer):
            rng = random.Random(seed)
            try:
                with self.connect() as conn:
                    while not stop.is_set():
                        i, text = rng.choice(ids), " ".join(rng.choices(["Anna", "Éva", "Őze", "徳仁", "X-Y"], k=rng.randint(1, 5)))
                        if layer:
                            conn.execute(*self.store.update(i, PersonName(text)))
                        else:
                            conn.execute(f'UPDATE "{self.schema}".person_name SET full_name = %s WHERE id = %s', (text, i))
            except Exception as e:
                problems.append(e)

        threads = [threading.Thread(target=work, args=(s, s % 2)) for s in range(4)]
        for t in threads:
            t.start()
        for _ in range(100):
            reindex(self.conn, self.store, batch=7)
        stop.set()
        for t in threads:
            t.join()
        self.assertEqual(problems, [])
        reindex(self.conn, self.store)
        for i in ids:
            self.assertEqual(self.keys(i), self.get(i).name.keys)


class Setup(Database):
    def test_limited_role(self):
        role = "everyname_" + uuid.uuid4().hex[:12]
        with self.conn.transaction(force_rollback=True):
            self.conn.execute(f"CREATE ROLE {role}")
            self.conn.execute(f'GRANT USAGE ON SCHEMA "{self.schema}" TO {role}')
            self.conn.execute(f"GRANT SELECT, INSERT, UPDATE, DELETE ON person_name, person_name_key TO {role}")
            self.conn.execute(f"SET LOCAL ROLE {role}")
            name_id = self.save("Kovács Anna")
            self.conn.execute(*self.store.update(name_id, PersonName("Szabó Anna")))
            self.assertEqual(self.search("szabo"), ["Szabó Anna"])
            self.conn.execute(*self.store.delete(name_id))

    def test_key_types(self):
        for sql_type, value in (("smallint", 1), ("integer", 1), ("uuid", uuid.uuid4()), ("text", "a'b"), ("varchar(20)", "x")):
            with self.subTest(sql_type):
                self.conn.execute(f'CREATE TABLE "People%s" ("the key" {sql_type} PRIMARY KEY)')
                self.conn.execute('INSERT INTO "People%%s" VALUES (%s)', (value,))
                out = self.cli("install", "--people", f"{self.schema}.People%s", "--people-key", "the key", "--table", f"{self.schema}.odd%s")
                store = eval(out.split("Use: ")[1])
                self.conn.execute(*store.save(value, PersonName("Kovács Anna")))
                row = store.read(self.conn.execute(*store.search("anna kov")).fetchone())
                self.assertEqual(row.person_id, value)
                self.assertEqual(len(self.conn.execute(*store.names_of(value)).fetchall()), 1)
                self.conn.execute('DROP TABLE "odd%s_key", "odd%s", "People%s"')
                self.conn.execute('DROP FUNCTION "odd%s_track", "odd%s_set_keys"')

    def cli(self, *args):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            cli([args[0], "--dsn", DSN, *args[1:]])
        return out.getvalue()

    def test_command_line(self):
        self.conn.execute("INSERT INTO person_name (person_id, full_name) VALUES (1, 'Kovács Anna'), (1, '')")
        out = self.cli("reindex", "--table", f"{self.schema}.person_name")
        self.assertIn("1 names updated, 1 failed", out)
        self.assertNotIn("Kovács", out)
        self.conn.execute("CREATE TABLE odd (n numeric PRIMARY KEY, plain bigint)")
        for people, key in (("missing", "id"), ("users", "missing"), ("users", "email"), ("odd", "n"), ("odd", "plain")):
            with self.subTest((people, key)), self.assertRaises(SystemExit) as e:
                self.cli("install", "--people", f"{self.schema}.{people}", "--people-key", key, "--table", f"{self.schema}.x")
            self.assertIsInstance(e.exception.code, str)
        printed = self.cli("install", "--print", "--people", f"{self.schema}.users", "--table", f"{self.schema}.x")
        self.assertIn("CREATE TABLE", printed)
        self.assertIsNone(self.conn.execute("SELECT to_regclass('x')").fetchone()[0])

    def test_asyncpg(self):
        store = Store(schema=self.schema, paramstyle="numeric_dollar")
        name = PersonName("Pat O’Brian", parts={"given": "Pat", "surname": "O’Brian"}, valid_from=datetime.date(2020, 1, 2))

        async def run():
            d = conninfo.conninfo_to_dict(DSN)
            conn = await asyncpg.connect(host=d.get("host"), port=d.get("port"), user=d.get("user"),
                                         password=d.get("password"), database=d.get("dbname"))
            sql, params = store.save(1, name)
            await conn.fetchval(sql, *params)
            sql, params = store.search("obrian pat")
            rows = await conn.fetch(sql, *params)
            await conn.close()
            return [store.read(tuple(r)).name for r in rows]

        self.assertEqual(asyncio.run(run()), [name])


if __name__ == "__main__":
    unittest.main()
