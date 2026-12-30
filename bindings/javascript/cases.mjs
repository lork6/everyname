// A közös tesztkészlet a WebAssembly-változathoz. A parancssori ellenőrzés és a próbaoldal is ezt futtatja.

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

function checkName(core, { name, expected }, keys) {
  const json = JSON.stringify(name);
  const got = JSON.parse(core.analyze(json));
  if (!got.ok) return [`elutasítva: ${got.error}`];
  const problems = [];
  if (got.full_name !== name.full_name) problems.push("megváltozott a név");
  if (!same(got.flags, expected.flags)) problems.push("eltérő jelzések");
  if (got.sort_as !== expected.sort_as) problems.push("eltérő rendezési alak");
  if (got.legacy.first_name !== expected.legacy.first_name || got.legacy.last_name !== expected.legacy.last_name) problems.push("eltérő régi oszlopok");
  if (!same(got.keys, keys)) problems.push("eltérő keresőkulcsok");
  for (const q of expected.found_by) if (!core.matches(json, q)) problems.push(`nem találja: ${q}`);
  for (const q of expected.not_found_by) if (core.matches(json, q)) problems.push(`tévesen találja: ${q}`);
  return problems;
}

function checkInvalid(core, c) {
  const input = c.input ?? c.input_repeat[0].repeat(c.input_repeat[1]);
  const got = JSON.parse(core.analyze(JSON.stringify({ full_name: input })));
  return got.error === c.expected_error ? [] : [`elvárt hiba: ${c.expected_error}, kapott: ${got.error ?? "elfogadva"}`];
}

function checkHostile(core, c) {
  const got = JSON.parse(core.analyze(JSON.stringify({ full_name: c.input })));
  const problems = [];
  if (got.full_name !== c.input) problems.push("megváltozott a szöveg");
  if (!same(got.flags, c.flags)) problems.push("eltérő jelzések");
  return problems;
}

/** Minden esethez egy `{group, id, problems}`; üres `problems` jelenti, hogy az eset rendben van. */
export function runCases(core, { names, keys, invalid, hostile }) {
  return [
    ...names.cases.map((c) => ({ group: "names", id: c.id, problems: checkName(core, c, keys.keys[c.id]) })),
    // JavaScript-szövegben nem fordulhat elő hibás UTF-8, ezért az ilyen esetek itt kimaradnak.
    ...invalid.cases.filter((c) => !c.input_hex).map((c) => ({ group: "invalid", id: c.id, problems: checkInvalid(core, c) })),
    ...hostile.cases.map((c) => ({ group: "hostile", id: c.id, problems: checkHostile(core, c) })),
  ];
}
