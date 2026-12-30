// The shared test data for the WebAssembly build. Used by both the command-line check and the demo page.

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

function checkName(core, { name, expected }, keys) {
  const json = JSON.stringify(name);
  const got = JSON.parse(core.analyze(json));
  if (!got.ok) return [`rejected: ${got.error}`];
  const problems = [];
  if (got.full_name !== name.full_name) problems.push("the name changed");
  if (!same(got.flags, expected.flags)) problems.push("different flags");
  if (got.sort_as !== expected.sort_as) problems.push("different sort form");
  if (got.legacy.first_name !== expected.legacy.first_name || got.legacy.last_name !== expected.legacy.last_name) problems.push("different legacy columns");
  if (!same(got.keys, keys)) problems.push("different search keys");
  for (const q of expected.found_by) if (!core.matches(json, q)) problems.push(`does not find: ${q}`);
  for (const q of expected.not_found_by) if (core.matches(json, q)) problems.push(`wrongly finds: ${q}`);
  return problems;
}

function checkInvalid(core, c) {
  const input = c.input ?? c.input_repeat[0].repeat(c.input_repeat[1]);
  const got = JSON.parse(core.analyze(JSON.stringify({ full_name: input })));
  return got.error === c.expected_error ? [] : [`expected error: ${c.expected_error}, got: ${got.error ?? "accepted"}`];
}

function checkHostile(core, c) {
  const got = JSON.parse(core.analyze(JSON.stringify({ full_name: c.input })));
  const problems = [];
  if (got.full_name !== c.input) problems.push("the text changed");
  if (!same(got.flags, c.flags)) problems.push("different flags");
  return problems;
}

/** One `{group, id, problems}` per case; empty `problems` means the case passed. */
export function runCases(core, { names, keys, invalid, hostile }) {
  return [
    ...names.cases.map((c) => ({ group: "names", id: c.id, problems: checkName(core, c, keys.keys[c.id]) })),
    // JavaScript strings cannot hold invalid UTF-8, so those cases are skipped here.
    ...invalid.cases.filter((c) => !c.input_hex).map((c) => ({ group: "invalid", id: c.id, problems: checkInvalid(core, c) })),
    ...hostile.cases.map((c) => ({ group: "hostile", id: c.id, problems: checkHostile(core, c) })),
  ];
}
