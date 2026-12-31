"""Measures searches in PostgreSQL on many generated names.

Usage: python3 tools/bench_postgresql.py --pg "host=... dbname=..." [--names 1000000] [--workers 4]
Needs the everyname package with psycopg. Works in a new schema and removes it at the end.
"""
import argparse, itertools, multiprocessing, statistics, time, uuid
import psycopg
from everyname.postgresql import Store, reindex

SURNAMES = "Kovács Szabó Nagy Tóth Varga Horváth Kiss Molnár Németh Farkas Müller Schmidt García Nguyễn O’Brian Smith Иванов 王 佐藤 Ødegård".split()
GIVEN = "Anna Éva László Zoltán Katalin István Mária Péter Jürgen Søren José María Linh Pat John Мария 小明 花子 Björk Ágnes".split()
SYLLABLES = [a + b for a in "bcdfghjklmnprstvz" for b in "aeiou"]


def work(dsn, schema):
    with psycopg.connect(dsn, autocommit=True) as conn:
        reindex(conn, Store(schema=schema), batch=1000)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--pg", required=True)
    ap.add_argument("--names", type=int, default=1_000_000)
    ap.add_argument("--workers", type=int, default=4)
    a = ap.parse_args()
    schema = "everyname_bench_" + uuid.uuid4().hex[:8]
    store = Store(schema=schema)
    with psycopg.connect(a.pg, autocommit=True) as conn:
        conn.execute(f"CREATE SCHEMA {schema}")
        try:
            conn.execute(f"SET search_path = {schema}")
            conn.execute("CREATE TABLE users (id bigint PRIMARY KEY)")
            conn.execute("INSERT INTO users SELECT generate_series(1, %s)", (a.names,))
            conn.execute(store.install_sql("users", people_schema=schema))
            # One in five has a common surname, the others a made-up one, so rare and common words both occur.
            conn.execute("SELECT setseed(0.5)")
            conn.execute("""
                INSERT INTO person_name (person_id, full_name)
                SELECT i, CASE WHEN random() < .2 THEN (%(s)s::text[])[1 + floor(random() * 20)::int]
                          ELSE initcap((%(y)s::text[])[1 + floor(random() * 85)::int] || (%(y)s::text[])[1 + floor(random() * 85)::int]
                               || (%(y)s::text[])[1 + floor(random() * 85)::int]) END
                       || ' ' || (%(g)s::text[])[1 + floor(random() * 20)::int]
                FROM generate_series(1, %(n)s) i""", {"s": SURNAMES, "y": SYLLABLES, "g": GIVEN, "n": a.names})
            conn.execute("ANALYZE")
            start = time.perf_counter()
            with multiprocessing.Pool(a.workers) as pool:
                pool.starmap(work, itertools.repeat((a.pg, schema), a.workers))
            took = time.perf_counter() - start
            print(f"{a.names} names, keys computed and stored in {took:.0f} s with {a.workers} workers")
            conn.execute("VACUUM ANALYZE")
            rare, = conn.execute("SELECT full_name FROM person_name WHERE full_name !~ ALL (%s) LIMIT 1", (["^" + n for n in SURNAMES],)).fetchone()
            for query in (rare.split()[0], rare, "Ødegård Søren", "佐藤 花子", "kovacs anna", "kovacs", "ann", "k a", "a"):
                sql, params = store.search(query)
                times = []
                for _ in range(5):
                    start = time.perf_counter()
                    rows = conn.execute(sql, params).fetchall()
                    times.append((time.perf_counter() - start) * 1000)
                plan = "\n".join(r[0] for r in conn.execute("EXPLAIN " + sql, params))
                full, = conn.execute("SELECT count(*) FROM (" + store.search(query, limit=4_000_000_000)[0] + ") x",
                                     store.search(query, limit=4_000_000_000)[1]).fetchone()
                index = "index" if "Seq Scan on person_name_key" not in plan else "FULL SCAN"
                print(f"{query:15} {full:8} found, first {len(rows):2} in {statistics.median(times):8.1f} ms, {index}")
        finally:
            conn.execute(f"DROP SCHEMA {schema} CASCADE")


if __name__ == "__main__":
    main()
