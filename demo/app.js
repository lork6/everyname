import init, { analyze, matches } from "./pkg/everyname.js";
import { runCases } from "./cases.mjs";

const $ = (id) => document.getElementById(id);
// Every name reaches the page through textContent, so it can never run as HTML.
const el = (tag, text, cls) => {
  const e = document.createElement(tag);
  if (text !== undefined) e.textContent = text;
  if (cls) e.className = cls;
  return e;
};

const FIELD = { surname: "Vezetéknév", given: "Utónév", given2: "Középső név", surname2: "Második vezetéknév", patronymic: "Apai név", one: "Neved" };
const FORMATS = {
  surname_given: { label: "Vezetéknév, utónév (például magyar, japán)", fields: ["surname", "given"], locale: "hu" },
  given_surname: { label: "Utónév, vezetéknév (például német, brit)", fields: ["given", "surname"], locale: "en" },
  given_middle_surname: { label: "Utónév, középső név, vezetéknév (például amerikai)", fields: ["given", "given2", "surname"], locale: "en-US" },
  given_two_surnames: { label: "Utónév, két vezetéknév (például spanyol)", fields: ["given", "surname", "surname2"], locale: "es" },
  given_patronymic: { label: "Utónév, apai név (például izlandi)", fields: ["given", "patronymic"], locale: "is" },
  single: { label: "Egyetlen nevem van", fields: ["one"], locale: "" },
  full_only: { label: "Más: csak a teljes név", fields: [], locale: "" },
};
const EXAMPLES = ["Pat O’Brian", "徳仁", "Kovács Anna", "Jürgen Müller", "Björk Guðmundsdóttir", "Nguyễn Thị Minh Khai", "علی‌رضا کریمی", "Robert'); DROP TABLE users;--", "<script>alert(1)</script>", "P\u0430vel"];
const ERRORS = {
  empty: "Írj be legalább egy betűt vagy számot.",
  control_character: "A névben láthatatlan vezérlőkarakter vagy sortörés van. Töröld, és írd be újra.",
  too_long: "A név hosszabb 1000 karakternél.",
  invalid_encoding: "A szöveg kódolása hibás.",
};
const FLAGS = {
  bidi_control: "Írásirányt módosító láthatatlan karakter van benne.",
  formula_like: "Táblázatkezelőben képletnek tűnhet, exportáláskor semlegesíteni kell.",
  markup_like: "HTML-kódra hasonlít. Szövegként tárolva ártalmatlan.",
  mixed_script: "Egy szón belül különböző írásrendszerek betűi keverednek.",
  replacement_character: "Sérült karakter (�) van benne, a név korábban megsérülhetett.",
  stacked_marks: "Szokatlanul sok egymásra halmozott ékezet van egy betűn.",
  surrounding_space: "Szóköz van az elején vagy a végén.",
};

const GROUPS = { names: "Tesztnevek", invalid: "Visszautasítandó bemenetek", hostile: "Támadó szövegek" };

const load = async (file) => (await fetch(`testdata/${file}.json`)).json();

let people = [];
let edited = false; // whether the person edited the full name on the multi-field form

const mode = () => document.querySelector("[name=mode]:checked").value;
const partInputs = () => [...document.querySelectorAll("#parts input")];

function current() {
  const name = { full_name: $("full").value };
  if (mode() === "single") return name;
  const { fields, locale } = FORMATS[$("format").value];
  const parts = {};
  for (const i of partInputs()) if (i.value) parts[{ one: "given", patronymic: "surname" }[i.dataset.field] ?? i.dataset.field] = i.value;
  return { ...name, parts, ...(locale && { locale }), ...(fields.length > 1 && { name_order: fields[0] === "surname" ? "surnameFirst" : "givenFirst" }) };
}

function compose() {
  if (edited) return;
  const values = partInputs().map((i) => i.value).filter(Boolean);
  const noSpace = values.length > 1 && values.every((v) => /^[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}ー]+$/u.test(v));
  $("full").value = values.join(noSpace ? "" : " ");
}

function showResult() {
  const box = $("result");
  const name = current();
  if (!name.full_name) return box.replaceChildren(el("p", "Írj be egy nevet, vagy válassz egy példát.", "hint"));
  const r = JSON.parse(analyze(JSON.stringify(name)));
  if (!r.ok) return box.replaceChildren(el("p", ERRORS[r.error] ?? r.error, "error"));
  const dl = el("dl");
  const row = (label, ...nodes) => { const dd = el("dd"); dd.append(...nodes); dl.append(el("dt", label), dd); };
  const stored = el("bdi", r.full_name, "name");
  row("Eltárolt név", stored, el("p", r.full_name === name.full_name ? "Pontosan az, amit beírtál." : "Hiba: eltér attól, amit beírtál!", r.full_name === name.full_name ? "hint" : "error"));
  row("Jelzések", ...(r.flags.length ? r.flags.map((f) => el("p", FLAGS[f] ?? f, "warn")) : ["Nincs"]));
  row("Rendezési alak", el("bdi", r.sort_as));
  row("Régi oszlopokba", el("code", `first_name: ${r.legacy.first_name || "(üres)"}`), " ", el("code", `last_name: ${r.legacy.last_name}`));
  row("Így is megtalálható", ...[...new Set(r.keys.map((k) => k[1]))].flatMap((k) => [el("code", k), " "]));
  box.replaceChildren(dl);
}

function showList() {
  const q = $("query").value;
  const found = q.trim() ? people.filter((p) => matches(p.json, q)) : people;
  const order = new Intl.Collator("hu");
  $("count").textContent = q.trim() ? `${found.length} találat ${people.length} névből` : `${people.length} név a listában`;
  $("list").replaceChildren(...found.toSorted((a, b) => order.compare(a.sort, b.sort)).map((p) => {
    const li = el("li");
    li.append(el("bdi", p.full));
    if (p.note) li.append(el("small", p.note));
    return li;
  }));
}

async function runTests() {
  const [names, keys, invalid, hostile] = await Promise.all(["names", "keys", "invalid", "hostile"].map(load));
  const results = runCases({ analyze, matches }, { names, keys, invalid, hostile });
  const failed = results.filter((r) => r.problems.length);
  const summary = el("p", failed.length ? `${results.length} esetből ${failed.length} hibás.` : `Mind a ${results.length} eset rendben.`, failed.length ? "error" : "ok");
  const list = el("ul");
  for (const [group, label] of Object.entries(GROUPS)) {
    const all = results.filter((r) => r.group === group);
    list.append(el("li", `${label}: ${all.length - all.filter((r) => r.problems.length).length} / ${all.length} rendben`));
  }
  for (const r of failed) list.append(el("li", `${r.id}: ${r.problems.join("; ")}`, "error"));
  $("tests").replaceChildren(summary, list);
}

function add(name, note) {
  const json = JSON.stringify(name);
  const r = JSON.parse(analyze(json));
  if (r.ok) people.push({ json, full: r.full_name, sort: r.sort_as, note });
  return r.ok;
}

function showFields() {
  $("parts").replaceChildren(...FORMATS[$("format").value].fields.flatMap((f) => {
    const input = el("input");
    Object.assign(input, { id: `part-${f}`, dir: "auto", spellcheck: false });
    input.dataset.field = f;
    const label = el("label", FIELD[f]);
    label.htmlFor = input.id;
    return [label, input];
  }));
}

function reset(full = "") {
  const multi = mode() === "multi";
  $("multi").hidden = !multi;
  const composed = multi && FORMATS[$("format").value].fields.length > 0;
  $("full-label").textContent = composed ? "Így fogjuk írni" : "Teljes név";
  $("full-hint").textContent = composed ? "Ha nem így szoktad, itt átírhatod." : "Írd úgy, ahogy te szoktad.";
  showFields();
  $("full").value = full;
  edited = false;
  showResult();
}

try {
  await init();
  for (const [k, f] of Object.entries(FORMATS)) $("format").append(new Option(f.label, k));
  const notes = await (await fetch("notes.hu.json")).json();
  for (const c of (await load("names")).cases) add(c.name, notes[c.id]);
  for (const x of EXAMPLES) {
    const b = el("button");
    b.type = "button";
    b.append(el("bdi", x));
    b.addEventListener("click", () => { document.querySelector("[value=single]").checked = true; reset(x); });
    $("examples").append(b);
  }
  document.querySelectorAll("[name=mode]").forEach((r) => r.addEventListener("change", () => reset()));
  $("format").addEventListener("change", () => reset());
  $("parts").addEventListener("input", () => { compose(); showResult(); });
  $("full").addEventListener("input", () => { edited = $("full").value !== ""; showResult(); });
  $("query").addEventListener("input", showList);
  $("run-tests").addEventListener("click", () => runTests().catch((e) => { $("tests").replaceChildren(el("p", "A tesztek nem tudtak betölteni.", "error")); console.error(e); }));
  $("form").addEventListener("submit", (e) => {
    e.preventDefault();
    if (add(current(), "Te adtad hozzá")) { $("query").value = $("full").value; showList(); $("query").focus(); }
    else { showResult(); $("full").focus(); }
  });
  reset();
  showList();
  $("status").hidden = true;
  $("app").hidden = false;
} catch (e) {
  $("status").textContent = "Az oldal nem tudott betölteni. Frissítsd, vagy próbáld újabb böngészővel.";
  $("status").className = "error";
  console.error(e);
}
