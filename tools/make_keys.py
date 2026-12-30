"""A testdata/keys.json rögzíti a pontos keresőkulcsokat. Csak új key_version mellett írható felül."""
import json, pathlib
import reference as ref

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "testdata/keys.json"
cases = json.loads((ROOT / "testdata/names.json").read_text(encoding="utf-8"))["cases"]
new = {c["id"]: [list(k) for k in ref.keys(c["name"])] for c in cases}
if OUT.exists():
    old = json.loads(OUT.read_text(encoding="utf-8"))
    changed = [i for i in old["keys"] if i in new and new[i] != old["keys"][i]]
    if changed and old["key_version"] == ref.KEY_VERSION:
        raise SystemExit(f"Megváltozott kulcsok, de a key_version nem nőtt: {', '.join(changed)}")
OUT.write_text(json.dumps({"key_version": ref.KEY_VERSION, "keys": new}, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
print(len(new), "név kulcsai rögzítve")
