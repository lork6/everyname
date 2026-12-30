# everyname

Nyílt forráskódú réteg, amely bármilyen kultúra nevét változtatás nélkül tárolja, és meglévő adatbázisok mellé építhető.

*An open-source layer that stores personal names from any culture unchanged and fits next to existing databases. Early prototype; the documentation is in Hungarian for now.*

**[Próbáld ki a böngésződben](https://lork6.github.io/everyname/)**: írj be egy nevet, és nézd meg, hogyan tárolja, rendezi és keresi a rendszer. A beírt név nem hagyja el a böngésződet.

## Állapot

Korai próbaváltozat. A közös mag működik, de adatbázis-illesztő és kész nyelvi csomag még nincs, ezért éles rendszerbe még ne építsd be. A tesztnevek elvárt eredményeit anyanyelvi beszélők még nem nézték át.

## Felépítés

| Hely | Tartalom |
| --- | --- |
| `spec/` | A pontos szabályok és a névrekord gépi leírása |
| `testdata/` | Tesztnevek, rögzített keresőkulcsok, visszautasítandó és támadó bemenetek |
| `core/` | Közös mag (Rust). Névszabály csak itt lehet |
| `bindings/javascript/` | A mag WebAssembly-változata |
| `demo/` | A kipróbálható oldal |
| `tools/` | Ellenőrző megvalósítás Pythonban és a hozzá tartozó próbák |

## Tesztek

GitHubon minden módosításnál lefutnak. A próbaoldal csak akkor frissül, ha mind hibátlan.

```
cargo test -p everyname-core                   # a mag
pip install jsonschema "psycopg[binary]"
python3 tools/check.py                         # szabályok és SQLite
python3 tools/check.py --pg "dbname=teszt"     # PostgreSQL is, ideiglenes táblákkal
python3 tools/mutate.py                        # elrontott szabályok lebuktatása
python3 tools/compare.py                       # a mag és a referencia összevetése
```

A próbaoldal helyben:

```
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked
demo/build.sh && python3 -m http.server -d _site
npm ci --prefix demo/test && node demo/test/site.mjs    # telepített Chrome kell hozzá
```

## Új tesztnév

Ha egy nevet rosszul kezel a rendszer, először tesztnév lesz belőle a `tools/make_names.py` fájlban (támadó szövegnél: `tools/make_attacks.py`), és csak utána készül a javítás. A kulcsokat a `tools/make_keys.py` rögzíti, és megtagadja a felülírást, ha a `key_version` nem nőtt.

Licenc: Apache-2.0.
