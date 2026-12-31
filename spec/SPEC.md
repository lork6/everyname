# everyname: specification

Version: 0.1 (draft) · key rules: `key_version` 2 · 2026-12-31

This document defines how the layer stores, searches, sorts and returns names. The Rust core, the language packages and the database adapters must follow it. If this document and `testdata/` disagree, that is a bug, and the two must be reconciled.

## 1. Basic rules

1. `full_name` is exactly what the person entered. Storing it involves no trimming, replacement, case change or Unicode normalization.
2. `full_name` is the only required field.
3. Every key and sort form is derived data and can be recomputed at any time.
4. The system never splits a name into parts by guessing. Parts exist only if someone provided them.

## 2. Fields

| Field | Meaning |
| --- | --- |
| `full_name` | The name as the person writes it |
| `locale` | The language of the name, as BCP 47: `hu`, `ja`, `zh-Latn` |
| `name_order` | `givenFirst` or `surnameFirst` |
| `name_use` | `official`, `usual`, `nickname`, `old`, `temporary`; default: `usual` |
| `parts` | Optional parts, see below |
| `call_me` | How to address the person |
| `reading` | Reading, for example in hiragana for a Japanese name |
| `sort_as` | Sort form set by hand |
| `variant_of` | Another written form of the same name: the id of the original name |
| `valid_from`, `valid_to` | Validity |
| `origin` | `person`: provided by the person; `migrated`: carried over from old data and not confirmed yet |

The parts follow the Unicode CLDR fields: `title`, `given`, `given2`, `surname`, `surname2`, `generation`, `credentials`. `surname_prefix` (for example `van`, `dos`) is our own addition.

When a name consists of a single name, it goes into `given` and there is no `surname`. Machine-readable description: `person-name.schema.json`.

## 3. Input validation

The rules apply to `parts`, `call_me`, `reading` and `sort_as` as well as `full_name`. Flags are based on `full_name` only.

### 3.1 Rejection

Checked in this order, stopping at the first hit. The error message contains the code, never the name.

| Code | When |
| --- | --- |
| `invalid_encoding` | Not valid UTF-8, or an unpaired surrogate code point |
| `control_character` | A control character (`Cc`), line separator or paragraph separator; this includes line breaks, tabs and NUL |
| `too_long` | Longer than 1000 code points |
| `empty` | Contains no letter or number |

### 3.2 Flags

The name is stored and the application receives a flag. A flag alone is not a reason to reject a name.

| Flag | When |
| --- | --- |
| `bidi_control` | Contains U+202A–202E or U+2066–2069 |
| `formula_like` | The first character is `=`, `+`, `-`, `@` or a full-width form of these |
| `markup_like` | `<` is immediately followed by a Latin letter, `/` or `!` |
| `mixed_script` | Latin, Greek and Cyrillic are mixed within one word |
| `replacement_character` | Contains U+FFFD, meaning the name was damaged earlier |
| `stacked_marks` | More than five marks are stacked on one letter |
| `surrounding_space` | Starts or ends with a space |

Invisible joiners (ZWJ, ZWNJ), apostrophes and text that looks like SQL raise no flag.

## 4. Search keys

### 4.1 Kinds

| `kind` | Content | For Pat O’Brian |
| --- | --- | --- |
| `name_full` | The full name joined together | `patobrian` |
| `name_token` | One per word, including the words of the given parts | `pat`, `obrian` |
| `name_pair` | Two neighbouring words joined together | `patobrian` |
| `…_expanded` | The same with expanded transliteration, if different | none |
| `reading_…` | The same, made from the reading | none |

For a hyphenated word, both the whole word and each piece become keys. `-`, U+2010–2014, `・` and `·` count as hyphens.

### 4.2 The key of one word

1. NFC, then full Unicode case folding.
2. NFKD, case folding, then NFKD again.
3. Drop accents and other marks (`M`) if the base letter is Latin, Greek, Cyrillic, Arabic or Hebrew. In other scripts the mark is part of the name and stays, unless step 4 drops its base character. The script is given by the Unicode `Script` property.
4. Drop everything that is not a letter, a number or a kept mark. U+02B9–02BF and U+0640 are dropped too.
5. Replace letters: `ø→o đ→d ð→d ł→l ħ→h ŧ→t ı→i þ→th æ→ae œ→oe`, `ى→ي ی→ي ک→ك ة→ه`, `髙→高 﨑→崎 𠮷→吉`.
6. Convert katakana to hiragana.
7. NFC.

### 4.3 Expanded transliteration

Before step 2: `ä→ae ö→oe ü→ue å→aa ø→oe`. This is how "mueller" finds Müller. It is made regardless of language, because the searcher does not always know the language of the name.

### 4.4 When a name matches

The search text is turned into keys as described in 4.2. A name matches if, within one group of key kinds (name, expanded name, reading, expanded reading):

- the joined search text is the beginning of a key, or
- every searched word is the beginning of a word key, in any order.

Typo-tolerant search and ranking are part of the next version.

### 4.5 Titles

Searching and sorting ignore these titles, in any position and in any letter case: `dr`, `prof`, `phd` (also `ph.d`), `ifj`, `id`. A dot may follow. `full_name`, the parts and the old columns always keep them.

- `id` is a title only when a dot follows, because Id is also a real name.
- A title is a whole word, so Drágffy has none. It may also be attached to the name: at its beginning with a dot or comma before a letter (`Dr.Kovács`), or at its end after a comma (`Kovács,PhD`).
- If nothing else remains, the text is a name and nothing is ignored.
- **Keys:** if a text has titles, the keys of 4.1 are made both from the whole text and from the text without titles. The names can therefore still be found by title.
- **Search:** the joined search text is tried both with and without titles. The searched words are those without titles. "Dr. Kovács Anna" therefore also finds Kovács Anna.

## 5. Display and sorting

### 5.1 Display

The full form is always `full_name`, unchanged. Short and addressing forms will follow the CLDR rules, in step 3 of the implementation.

### 5.2 Sort form

The first rule that applies is used. Titles (4.5) are left out everywhere except from `sort_as`:

1. `sort_as`, if present.
2. `reading`, if present.
3. `full_name`, if there is no `surname`, if the name is a single word, or if the language is Icelandic or Thai.
4. Otherwise: `surname surname2 given given2 surname_prefix`, separated by spaces.

The alphabet of the display language then decides the order.

## 6. Working with old programs

### 6.1 Old columns

| Case | `first_name` | `last_name` |
| --- | --- | --- |
| `given` and `surname` are both present | `given given2` | `surname_prefix surname surname2` |
| Either is missing | empty text | the whole `full_name` |

These are derived columns. The name is not assembled from them.

### 6.2 Direct writes

If a program writes around the layer, the `key_version` of the record becomes empty. The maintenance command recomputes these. Changing an old column does not modify `full_name`; it marks the record for review.

Until the keys are recomputed, the old keys of a rewritten name are not used, and the name is found only if the search text equals `full_name`.

### 6.3 Former names

A name marked `old`, or whose `valid_to` has passed, can be sensitive. Searches leave it out unless the application asks for it.

## 7. Input form

The company chooses between two forms. Both save into the same data model, so it is possible to switch later without losing data.

### 7.1 Single-field form, the recommended default

1. **Full name** (required): "Write it the way you usually do."
2. **Format of the name** (optional): the same list as in 7.2. It only sets `name_order` (and the language for Icelandic names); the full name is not split. If the person chooses `single`, the full name also becomes `given`.
3. **What should we call you?** (optional)
4. **Parts of the name:** shown only where really needed, for example on a plane ticket.

### 7.2 Multi-field form, the familiar layout

The user chooses the **format of their name**. The country or language only presets it, and it can be changed at any time, because it does not always reveal the naming custom. Nobody has to state their origin.

| Name format | Fields in order | Preset for, for example |
| --- | --- | --- |
| `surname_given` | Surname, given name | Hungarian, Japanese, Chinese, Korean, Vietnamese |
| `given_surname` | Given name, surname | German, British |
| `given_middle_surname` | Given name, middle name, surname | American |
| `given_two_surnames` | Given name, first and second surname | Spanish |
| `given_patronymic` | Given name, patronymic | Icelandic |
| `single` | A single name | Available for every country |
| `full_only` | Full name only | When "Other" is chosen |

Rules:

- The surname is not required in any format. At least one field must be filled in.
- The full name assembled from the parts is shown before saving: "We will write it as: Kovács Anna". The person can edit it, and the approved form becomes `full_name`.
- In Chinese, Japanese and Korean scripts the parts are joined without a space.
- The layer does not store the country. The format is preserved in `name_order` and `parts`.
- For an Icelandic name the patronymic goes into `surname`, and sorting is by given name (5.2).
- An existing two-field form can be connected without changes. The application then provides the order, and if the person did not see the full form, the name is marked `migrated`.

## 8. Open questions

- **Native review:** no native speaker has reviewed the expected results in any language yet.
- **More titles:** the list in 4.5 is short on purpose. Titles of several words (`Dr. med.`, `Ph. D.`) and with a hyphen (`Dr.-Ing.`), and titles of other languages, are not covered yet. An addition needs a new `key_version`.
- **Vietnamese sorting:** custom may call for sorting by given name; it is currently by surname.
- **Cyrillic `й`:** becomes `и` in the key. This gives broader matches; we need to decide whether that is a problem.
- **Simplified and traditional Chinese:** not linked yet.
- **More Japanese character variants:** there are three now; a source for the full list must be chosen.
- **Automatic romanization:** 王 → Wang is currently searchable only if the Latin form is given too.
