"""Reference implementation of the rules in SPEC.md (for checking only, not for production).

Uses only the Python standard library. The Rust core must give the same results.
"""
import re
import unicodedata as ud

KEY_VERSION = 2
MAX_LENGTH = 1000          # Unicode code points
MAX_STACKED_MARKS = 5      # more than this on one base character raises a flag

# 4.2, step 5: letters that Unicode decomposition leaves whole
LETTER_MAP = {
    "ø": "o", "đ": "d", "ð": "d", "ł": "l", "ħ": "h", "ŧ": "t", "ı": "i",
    "þ": "th", "æ": "ae", "œ": "oe",
    "ى": "ي", "ی": "ي", "ک": "ك", "ة": "ه",
    "髙": "高", "﨑": "崎", "𠮷": "吉",
}
# 4.3: German and Nordic transliteration as separate keys
EXPAND_MAP = {"ä": "ae", "ö": "oe", "ü": "ue", "å": "aa", "ø": "oe"}
MARK_STRIP = ("LATIN", "GREEK", "CYRILLIC", "ARABIC", "HEBREW")
# Python has no Script property, so the script is read from the character name.
# These names do not start with the script (or mislead, for U+0374); correct values per Unicode Scripts.txt:
SCRIPT_EXCEPTIONS = {
    chr(c): script
    for script, ranges in {
        "COMMON": [(0x374, 0x374)],
        "ARABIC": [(0x6F0, 0x6F9), (0x10E60, 0x10E7E)],
        "LATIN": [(0x1D2F, 0x1D2F), (0x1D3B, 0x1D3B), (0x1D4E, 0x1D4E), (0x2132, 0x2132), (0x214E, 0x214E),
                  (0x2180, 0x2182), (0x2185, 0x2188), (0x10780, 0x10780)],
        "GREEK": [(0x1D5D, 0x1D61), (0x1DBF, 0x1DBF), (0x2126, 0x2126)],
        "CYRILLIC": [(0x1D78, 0x1D78), (0xA69C, 0xA69D), (0x1E030, 0x1E06D)],
    }.items()
    for first, last in ranges
    for c in range(first, last + 1)
}
# 4.5: titles that searching and sorting ignore; the second group also has names in it, so it needs the dot
TITLES = ("dr", "prof", "phd", r"ph\.d", "ifj")
DOTTED_TITLES = ("id",)
HYPHENS = set("-\u2010\u2011\u2012\u2013\u2014\u30fb\u00b7")
MODIFIER_PUNCT = {chr(c) for c in range(0x02B9, 0x02C0)} | {"\u0640"}
BIDI_CONTROLS = set("\u202a\u202b\u202c\u202d\u202e\u2066\u2067\u2068\u2069")
GIVEN_FIRST_SORT = {"is", "th"}


class NameError_(ValueError):
    def __init__(self, code):
        super().__init__(code)
        self.code = code


def decode(raw: bytes) -> str:
    try:
        return raw.decode("utf-8")
    except UnicodeDecodeError:
        raise NameError_("invalid_encoding") from None


def validate(text: str) -> None:
    """3.1: rejection. Never changes the text."""
    if any(0xD800 <= ord(c) <= 0xDFFF for c in text):
        raise NameError_("invalid_encoding")
    if any(ud.category(c) in ("Cc", "Zl", "Zp") for c in text):
        raise NameError_("control_character")
    if len(text) > MAX_LENGTH:
        raise NameError_("too_long")
    if not any(ud.category(c)[0] in "LN" for c in text):
        raise NameError_("empty")


def _script_name(c):
    """A text that starts with the name of the script."""
    return SCRIPT_EXCEPTIONS.get(c) or ud.name(c, "")


def _script(c):
    name = _script_name(c)
    return next((s for s in ("LATIN", "GREEK", "CYRILLIC") if name.startswith(s)), None)


def flags(text: str) -> list:
    """3.2: flags, in alphabetical order."""
    out = set()
    if any(c in BIDI_CONTROLS for c in text):
        out.add("bidi_control")
    if "\ufffd" in text:
        out.add("replacement_character")
    if re.search(r"<[A-Za-z/!]", text):
        out.add("markup_like")
    if text[:1] in tuple("=+-@＝＋－＠"):
        out.add("formula_like")
    if text != text.strip():
        out.add("surrounding_space")
    for word in text.split():
        if len({_script(c) for c in word if ud.category(c)[0] == "L"} - {None}) > 1:
            out.add("mixed_script")
    run = 0
    for c in ud.normalize("NFD", text):
        run = run + 1 if ud.category(c) in ("Mn", "Me") else 0
        if run > MAX_STACKED_MARKS:
            out.add("stacked_marks")
    return sorted(out)


def _fold_word(word: str, expand=False) -> str:
    s = ud.normalize("NFC", word).casefold()
    if expand:
        s = "".join(EXPAND_MAP.get(c, c) for c in ud.normalize("NFC", s))
    s = ud.normalize("NFKD", s).casefold()
    s = ud.normalize("NFKD", s)
    out, base_strips = [], True
    for c in s:
        cat = ud.category(c)
        if cat[0] == "M":
            if not base_strips:
                out.append(c)
            continue
        if c in MODIFIER_PUNCT or cat[0] not in "LN":
            base_strips = True
            continue
        base_strips = _script_name(c).startswith(MARK_STRIP)
        c = LETTER_MAP.get(c, c)
        if "\u30a1" <= c <= "\u30f6":          # katakana -> hiragana
            c = chr(ord(c) - 0x60)
        out.append(c)
    return ud.normalize("NFC", "".join(out))


def without_titles(text: str):
    """4.5: the text without titles, or None if there is none or nothing else is left."""
    title = "(?:" + "|".join([rf"(?:{t})\.?" for t in TITLES] + [rf"(?:{t})\." for t in DOTTED_TITLES]) + ")"
    match = lambda pattern, word: re.match(pattern, word, re.IGNORECASE | re.ASCII)
    kept = []
    for word in text.split():
        while word:
            if match(rf"{title},?\Z", word):
                word = ""
            elif (m := match(rf"{title},?(?<=[.,])", word)) and ud.category(word[m.end()])[0] == "L":
                word = word[m.end():]
            elif m := match(rf"(.+),{title},*\Z", word):
                word = m[1]
            else:
                break
        if word:
            kept.append(word)
    if kept == text.split() or not full_key(" ".join(kept)):
        return None
    return " ".join(kept).rstrip(",")


def forms(text: str) -> list:
    """The text itself and, if it has titles, the text without them."""
    return [t for t in (text, without_titles(text)) if t is not None]


def tokens(text: str, expand=False) -> list:
    out = []
    for word in text.split():
        parts = re.split("[" + re.escape("".join(HYPHENS)) + "]", word)
        for piece in ([word] + parts if len(parts) > 1 else [word]):
            k = _fold_word(piece, expand)
            if k and k not in out:
                out.append(k)
    return out


def pairs(text: str, expand=False) -> list:
    """Neighbouring words joined: this is how "obriain" finds "Ó Briain"."""
    w = [k for k in (_fold_word(x, expand) for x in text.split()) if k]
    return [a + b for a, b in zip(w, w[1:])]


def full_key(text: str, expand=False) -> str:
    return "".join(_fold_word(w, expand) for w in text.split())


def keys(name: dict) -> list:
    """The (kind, key) pairs of a name, sorted."""
    out = set()
    sources = [("name", t) for t in forms(name["full_name"])]
    if name.get("reading"):
        sources += [("reading", t) for t in forms(name["reading"])]
    for prefix, text in sources:
        for expand in (False, True):
            suffix = "_expanded" if expand else ""
            full, toks = full_key(text, expand), tokens(text, expand)
            if expand and full == full_key(text):
                continue
            out.add((f"{prefix}_full{suffix}", full))
            out.update((f"{prefix}_token{suffix}", t) for t in toks)
            out.update((f"{prefix}_pair{suffix}", t) for t in pairs(text, expand))
    # The given parts are searchable too: this is how 小明 finds 王小明, written without a space.
    p = name.get("parts") or {}
    for part in ("given", "given2", "surname", "surname2"):
        for text in forms(p.get(part, "")):
            for expand in (False, True):
                toks = tokens(text, expand)
                if not expand or toks != tokens(text):
                    out.update(("name_token" + ("_expanded" if expand else ""), t) for t in toks)
    return sorted(out)


def matches(name: dict, query: str) -> bool:
    """4.4: a match if the joined search starts a key, or every searched word starts a word key."""
    if not full_key(query):
        return False
    q_full = tuple(full_key(q) for q in forms(query))
    q_words = [w for w in (_fold_word(w) for w in forms(query)[-1].split()) if w]
    ks = keys(name)
    groups = {}
    for kind, key in ks:
        src, typ = kind.split("_")[0] + ("_x" if kind.endswith("_expanded") else ""), kind.split("_")[1]
        groups.setdefault(src, {"full": [], "token": [], "pair": []})[typ].append(key)
    return any(
        any(k.startswith(q_full) for k in g["full"] + g["token"] + g["pair"])
        or all(any(k.startswith(w) for k in g["token"]) for w in q_words)
        for g in groups.values()
    )


def sort_as(name: dict) -> str:
    """5.2: the text to sort by (language-specific comparison comes afterwards)."""
    if name.get("sort_as"):
        return name["sort_as"]
    if name.get("reading"):
        return forms(name["reading"])[-1]
    p = name.get("parts") or {}
    full = forms(name["full_name"])[-1]
    if not p.get("surname") or len(full.split()) < 2 or (name.get("locale") or "").split("-")[0] in GIVEN_FIRST_SORT:
        return full
    order = ("surname", "surname2", "given", "given2", "surname_prefix")
    return " ".join(forms(p[k])[-1] for k in order if p.get(k))


def legacy(name: dict) -> dict:
    """6.1: projection onto the old first_name / last_name columns."""
    p = name.get("parts") or {}
    if not p.get("surname") or not p.get("given"):
        return {"first_name": "", "last_name": name["full_name"]}
    j = lambda *ks: " ".join(p[k] for k in ks if p.get(k))
    return {"first_name": j("given", "given2"), "last_name": j("surname_prefix", "surname", "surname2")}
