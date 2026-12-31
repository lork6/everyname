"""Mutation check: breaks the reference one rule at a time and checks that the test data notices."""
import importlib, io, contextlib
import reference as ref, check as chk

def run():
    chk.fails.clear()
    try:
        chk.rules()
    except Exception as e:
        chk.fails.append(repr(e))
    # it must fail even without the pinned keys, so those are not counted
    return [f for f in chk.fails if " keys:" not in f]

assert not run(), "The unmodified rules already fail"
muts = []
for table in ("LETTER_MAP", "EXPAND_MAP"):
    for k in list(getattr(ref, table)):
        muts.append((f"{table} {k}", table, {a: b for a, b in getattr(ref, table).items() if a != k}))
for s in ref.MARK_STRIP:
    muts.append((f"mark removal {s}", "MARK_STRIP", tuple(x for x in ref.MARK_STRIP if x != s)))
muts += [("hyphens", "HYPHENS", {"\x00"}), ("modifier punctuation", "MODIFIER_PUNCT", set()),
         ("bidi controls", "BIDI_CONTROLS", set()), ("length limit", "MAX_LENGTH", 1001), ("lower length limit", "MAX_LENGTH", 999),
         ("stacked marks", "MAX_STACKED_MARKS", 6), ("stricter stacked marks", "MAX_STACKED_MARKS", 1),
         ("Thai and Icelandic sorting", "GIVEN_FIRST_SORT", set()), ("pairs", "pairs", lambda *a: []),
         ("removal of every mark", "MARK_STRIP", ("",))]
for t in ref.TITLES:
    muts.append((f"title {t}", "TITLES", tuple(x for x in ref.TITLES if x != t)))
muts += [("title id", "DOTTED_TITLES", ()), ("id without a dot", "TITLES", (*ref.TITLES, "id")),
         ("every title is a name", "without_titles", lambda text: None)]
alive = []
for label, attr, value in muts:
    old = getattr(ref, attr); setattr(ref, attr, value)
    if not run():
        alive.append(label)
    setattr(ref, attr, old)
print(f"{len(muts)} broken rules, {len(muts) - len(alive)} caught")
print("Not caught:", ", ".join(alive) or "none")
raise SystemExit(bool(alive))
