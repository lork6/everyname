# Névtároló réteg: leírás

Változat: 0.1 (tervezet) · kulcsszabály: `key_version` 1 · 2026-12-30

Ez a leírás rögzíti, hogyan tárol, keres, rendez és ad vissza neveket a réteg. A Rust magnak, a nyelvi csomagoknak és az adatbázis-illesztőknek ezt kell követniük. Ha a leírás és a `testdata/` eltér, az hiba, és mindkettőt egyeztetni kell.

## 1. Alapszabályok

1. A `full_name` pontosan az, amit az illető megadott. Tároláskor nincs vágás, csere, kis-nagybetű-váltás vagy Unicode-egységesítés.
2. A `full_name` az egyetlen kötelező mező.
3. Minden kulcs és rendezési alak levezetett adat, bármikor újraszámolható.
4. A rendszer nem bontja részekre a nevet találgatással. Részek csak akkor vannak, ha valaki megadta őket.

## 2. Mezők

| Mező | Jelentés |
| --- | --- |
| `full_name` | A név, ahogy az illető írja |
| `locale` | A név nyelve, BCP 47 szerint: `hu`, `ja`, `zh-Latn` |
| `name_order` | `givenFirst` vagy `surnameFirst` |
| `name_use` | `official`, `usual`, `nickname`, `old`, `temporary`; alapérték: `usual` |
| `parts` | Önkéntes részek, lásd lent |
| `call_me` | Hogyan szólítsuk |
| `reading` | Olvasat, például japán névnél hiraganával |
| `sort_as` | Kézzel megadott rendezési alak |
| `variant_of` | Ugyanannak a névnek másik írásmódja: az eredeti név azonosítója |
| `valid_from`, `valid_to` | Érvényesség |
| `origin` | `person`: az illető adta meg; `migrated`: régi adatból átemelt, még nem erősítette meg |

A részek a Unicode CLDR mezőit követik: `title`, `given`, `given2`, `surname`, `surname2`, `generation`, `credentials`. Saját kiegészítés a `surname_prefix` (például `van`, `dos`).

Egyetlen névből álló névnél a név a `given` részbe kerül, és nincs `surname`. A gépi leírás: `person-name.schema.json`.

## 3. Bemenet ellenőrzése

A szabályok a `full_name` mellett a `parts`, `call_me`, `reading` és `sort_as` mezőre is érvényesek. Jelzés csak a `full_name` alapján készül.

### 3.1 Visszautasítás

Ebben a sorrendben, az első találatnál megáll. A hibaüzenet a kódot adja meg, a nevet nem.

| Kód | Mikor |
| --- | --- |
| `invalid_encoding` | Nem érvényes UTF-8, vagy önálló helyettesítő (surrogate) kódpont |
| `control_character` | Vezérlőkarakter (`Cc`), sor- vagy bekezdéselválasztó; ide tartozik a sortörés, a tabulátor és a NUL |
| `too_long` | 1000 kódpontnál hosszabb |
| `empty` | Nincs benne betű vagy szám |

### 3.2 Jelzés

A név eltárolódik, az alkalmazás jelzést kap. Jelzés önmagában nem ok az elutasításra.

| Jelzés | Mikor |
| --- | --- |
| `bidi_control` | U+202A–202E vagy U+2066–2069 van benne |
| `formula_like` | `=`, `+`, `-`, `@` vagy ezek teljes szélességű párja az első karakter |
| `markup_like` | `<` után közvetlenül latin betű, `/` vagy `!` áll |
| `mixed_script` | Egy szón belül keveredik a latin, a görög és a cirill írás |
| `replacement_character` | U+FFFD van benne, vagyis a név korábban megsérült |
| `stacked_marks` | Egy betűn ötnél több egymásra halmozott jel van |
| `surrounding_space` | Szóköz van az elején vagy a végén |

A láthatatlan kötőkarakter (ZWJ, ZWNJ), az aposztróf és az SQL-re hasonlító szöveg nem kap jelzést.

## 4. Keresőkulcsok

### 4.1 Fajták

| `kind` | Tartalom | Pat O’Brian esetén |
| --- | --- | --- |
| `name_full` | A teljes név egybeírva | `patobrian` |
| `name_token` | Szavanként, a megadott részek szavaival együtt | `pat`, `obrian` |
| `name_pair` | Két szomszédos szó egybeírva | `patobrian` |
| `…_expanded` | Ugyanez kiterjesztett átírással, ha eltér | nincs |
| `reading_…` | Ugyanezek az olvasatból | nincs |

Kötőjeles szónál kulcs lesz az egész szó és minden darabja is. Kötőjelnek számít a `-`, a U+2010–2014, a `・` és a `·`.

### 4.2 Egy szó kulcsa

1. NFC, majd teljes Unicode kisbetűsítés (case folding).
2. NFKD, kisbetűsítés, majd ismét NFKD.
3. Az ékezet és más jel (`M`) elhagyása, ha az alapbetű latin, görög, cirill, arab vagy héber. Más írásoknál a jel a név része, ezért marad, kivéve ha az alapjelét a 4. pont elhagyja. Az írást a Unicode `Script` tulajdonsága adja meg.
4. Minden elhagyása, ami nem betű, szám vagy megtartott jel. A U+02B9–02BF és a U+0640 is kimarad.
5. Betűcsere: `ø→o đ→d ð→d ł→l ħ→h ŧ→t ı→i þ→th æ→ae œ→oe`, `ى→ي ی→ي ک→ك ة→ه`, `髙→高 﨑→崎 𠮷→吉`.
6. Katakana átírása hiraganára.
7. NFC.

### 4.3 Kiterjesztett átírás

A 2. lépés előtt: `ä→ae ö→oe ü→ue å→aa ø→oe`. Így a „mueller” megtalálja a Müller nevet. Nyelvtől függetlenül készül, mert a kereső nem mindig ismeri a név nyelvét.

### 4.4 Mikor találat

A keresett szövegből is kulcs készül a 4.2 szerint. A név találat, ha egy kulcsfajta-csoporton belül (név, kiterjesztett név, olvasat, kiterjesztett olvasat):

- az egybeírt keresés egy kulcs eleje, vagy
- minden keresett szó egy szókulcs eleje, tetszőleges sorrendben.

Az elgépelést tűrő keresés és a rangsorolás a következő változat része.

## 5. Megjelenítés és rendezés

### 5.1 Megjelenítés

A teljes alak mindig a `full_name`, változtatás nélkül. A rövid és megszólító alak a CLDR szabályai szerint készül, a megvalósítás 3. lépésében.

### 5.2 Rendezési alak

Az első teljesülő szabály érvényes:

1. `sort_as`, ha van.
2. `reading`, ha van.
3. `full_name`, ha nincs `surname`, ha a név egyetlen szóból áll, vagy ha a nyelv izlandi vagy thai.
4. Különben: `surname surname2 given given2 surname_prefix`, szóközzel.

Ezután a megjelenítés nyelvének ábécéje dönti el a sorrendet.

## 6. Együttműködés régi programokkal

### 6.1 Régi oszlopok

| Eset | `first_name` | `last_name` |
| --- | --- | --- |
| Van `given` és `surname` | `given given2` | `surname_prefix surname surname2` |
| Bármelyik hiányzik | üres szöveg | a teljes `full_name` |

Ezek levezetett oszlopok. A név nem ezekből áll össze.

### 6.2 Közvetlen írás

Ha egy program a réteget megkerülve ír, a rekord `key_version` értéke üres lesz. A karbantartó parancs ezeket újraszámolja. Régi oszlop átírása nem módosítja a `full_name` mezőt, hanem ellenőrzésre jelöli a rekordot.

## 7. Beviteli űrlap

A cég két űrlap közül választ. Mindkettő ugyanabba az adatmodellbe ment, ezért később adatvesztés nélkül lehet váltani.

### 7.1 Egymezős űrlap, ez az ajánlott alap

1. **Teljes név** (kötelező): „Írd úgy, ahogy te szoktad.”
2. **Hogyan szólítsunk?** (nem kötelező)
3. **A név részei:** csak ott jelenik meg, ahol tényleg kell, például repülőjegynél.

### 7.2 Többmezős űrlap, a megszokott forma

A felhasználó a **név formáját** választja ki. Az ország vagy a nyelv csak előre beállítja, és bármikor átírható, mert nem mindig árulja el a névszokást. A származását senkinek nem kell megadnia.

| Névforma | Mezők sorrendben | Előre beállítva például |
| --- | --- | --- |
| `surname_given` | Vezetéknév, utónév | Magyar, japán, kínai, koreai, vietnámi |
| `given_surname` | Utónév, vezetéknév | Német, brit |
| `given_middle_surname` | Utónév, középső név, vezetéknév | Amerikai |
| `given_two_surnames` | Utónév, első és második vezetéknév | Spanyol |
| `given_patronymic` | Utónév, apai név | Izlandi |
| `single` | Egyetlen név | Bármely országnál választható |
| `full_only` | Csak a teljes név | „Más” választásakor |

Szabályok:

- A vezetéknév egyik formánál sem kötelező. Legalább egy kitöltött mező kell.
- A részekből összeállított teljes név mentés előtt megjelenik: „Így fogjuk írni: Kovács Anna”. Az illető átírhatja, és a jóváhagyott alak lesz a `full_name`.
- Kínai, japán és koreai írásnál a részek szóköz nélkül állnak össze.
- Az országot a réteg nem tárolja. A forma a `name_order` és a `parts` mezőben marad meg.
- Izlandi névnél az apai név a `surname` mezőbe kerül, a rendezés utónév szerint megy (5.2).
- Meglévő kétmezős űrlap változtatás nélkül is ráköthető. Ilyenkor a sorrendet az alkalmazás adja meg, és ha az illető nem látta a teljes alakot, a név `migrated` jelölést kap.

## 8. Nyitott kérdések

- **Anyanyelvi átnézés:** az elvárt eredményeket még egyik nyelven sem nézte át anyanyelvi beszélő.
- **Vietnámi rendezés:** a szokás utónév szerint rendezhet; most vezetéknév szerint történik.
- **Cirill `й`:** a kulcsban `и` lesz belőle. Ez tágabb találatot ad, el kell dönteni, hogy zavaró-e.
- **Kínai egyszerűsített és hagyományos írás:** még nincs összekapcsolva.
- **Több japán írásjegy-változat:** most három van, a teljes lista forrását ki kell választani.
- **Automatikus latin átírás:** a 王 → Wang most csak akkor kereshető, ha a latin alak is meg van adva.
