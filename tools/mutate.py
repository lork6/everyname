"""Mutációs próba: szabályonként elrontja a referenciát, és megnézi, hogy a tesztkészlet észreveszi-e."""
import importlib, io, contextlib
import reference as ref, check as chk

def run():
    chk.fails.clear()
    try:
        chk.rules()
    except Exception as e:
        chk.fails.append(repr(e))
    # a rögzített kulcsok nélkül is el kell buknia, ezért azokat nem számoljuk
    return [f for f in chk.fails if " kulcsok:" not in f]

assert not run(), "Az alapállapot is hibás"
muts = []
for table in ("LETTER_MAP", "EXPAND_MAP"):
    for k in list(getattr(ref, table)):
        muts.append((f"{table} {k}", table, {a: b for a, b in getattr(ref, table).items() if a != k}))
for s in ref.MARK_STRIP:
    muts.append((f"ékezetelhagyás {s}", "MARK_STRIP", tuple(x for x in ref.MARK_STRIP if x != s)))
muts += [("kötőjelek", "HYPHENS", {"\x00"}), ("módosító írásjelek", "MODIFIER_PUNCT", set()),
         ("irányjelzők", "BIDI_CONTROLS", set()), ("hosszkorlát", "MAX_LENGTH", 1001), ("hosszkorlát lefelé", "MAX_LENGTH", 999),
         ("halmozott jelek", "MAX_STACKED_MARKS", 6), ("halmozott jelek szigorúbb", "MAX_STACKED_MARKS", 1),
         ("thai és izlandi rendezés", "GIVEN_FIRST_SORT", set()), ("párok", "pairs", lambda *a: []),
         ("minden ékezet elhagyása", "MARK_STRIP", ("",))]
alive = []
for label, attr, value in muts:
    old = getattr(ref, attr); setattr(ref, attr, value)
    if not run():
        alive.append(label)
    setattr(ref, attr, old)
print(f"{len(muts)} elrontott szabályból {len(muts) - len(alive)} lebukott")
print("Észrevétlen maradt:", ", ".join(alive) or "semmi")
raise SystemExit(bool(alive))
