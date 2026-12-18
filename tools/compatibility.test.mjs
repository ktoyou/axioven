// Public behavior captured from bc27e08, independent of the current compiler implementation.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
  mkdirSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { resolve, join } from "node:path";
import { test } from "node:test";

const baseline = JSON.parse(
  readFileSync("conformance/v1/baseline.json", "utf8"),
);
const binary = resolve(process.env.AXIOVEN_BIN ?? "target/debug/axioven");
const version = readFileSync("Cargo.toml", "utf8").match(
  /^version = "([^"]+)"$/m,
)[1];

function invoke(cwd, args, code = 0) {
  const r = spawnSync(binary, args, {
    cwd,
    encoding: "utf8",
    timeout: 20000,
    maxBuffer: 16 * 1024 * 1024,
  });
  assert.ifError(r.error);
  assert.equal(
    r.status,
    code,
    JSON.stringify([args, r.stdout.slice(0, 200), r.stderr.slice(0, 200)]),
  );
  return r;
}
function cli(cwd, args, code = 0) {
  const r = invoke(cwd, args, code);
  assert.equal(r.stderr, "");
  return r.stdout;
}
function json(cwd, args, code = 0) {
  const data = JSON.parse(cli(cwd, [...args, "--format", "json"], code));
  assert.equal(data.schemaVersion, 1);
  return data;
}
function fixture(t) {
  const dir = mkdtempSync(join(tmpdir(), "axioven v1 ✔ "));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  mkdirSync(join(dir, "src"));
  writeFileSync(join(dir, "axioven.toml"), "");
  return dir;
}

test("v1 machine-readable version matches the workspace outside a project", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "axioven-version-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  assert.equal(cli(dir, ["--version"]), "axioven " + version + "\n");
  const v = json(dir, ["--version"]);
  assert.equal(v.name, "axioven");
  assert.equal(v.version, version);
  assert.equal(v.languageVersion, baseline.languageVersion);
  assert.equal(v.reportVersion, 1);
  assert.equal(v.compatibleSince, baseline.version);
  assert.equal(json(dir, ["--version", "unexpected"], 1).code, "E0001");
});

for (const [name, expected] of Object.entries(baseline.projects)) {
  test("0.9 compatibility for " + name, () => {
    const cwd = resolve("examples", name);
    const checked = json(cwd, ["check"]);
    assert.equal(checked.status, "StaticChecked");
    assert.deepEqual(checked.diagnostics, []);
    assert.equal(cli(cwd, ["run"]), expected.output);
    assert.deepEqual(
      json(cwd, ["package", "list"]).packages.map((p) => p.name),
      expected.packages,
    );
    assert.deepEqual(
      json(cwd, ["doc"]).declarations.map((d) => [d.kind, d.name, d.signature]),
      expected.declarations,
    );
    const verify = json(cwd, ["verify", "--strict"], 1);
    assert.equal(verify.formalVerification, "Unknown");
    assert.equal(verify.solverAvailable, false);
    assert.equal(verify.strictFailed, true);
    assert.equal(verify.missingProofs, expected.missingProofs);
    assert.equal(verify.examplesDeclared, expected.tests.length);
    assert.deepEqual(
      verify.requirements.map((r) => r.requirementId),
      expected.requirements,
    );
    for (const row of verify.requirements) {
      assert.equal(typeof row.symbol, "string");
      assert.equal(typeof row.kind, "string");
      assert.equal(typeof row.specification.file, "string");
      assert.ok(Array.isArray(row.evidence));
      assert.ok(Array.isArray(row.assumptions));
      assert.ok(Array.isArray(row.limitations));
    }
    const graph = json(cwd, ["agent", "graph"]);
    assert.deepEqual(graph.requirements, verify.requirements);
    assert.match(graph.digest, /^sha256:[0-9a-f]{64}$/);
    const suite = json(cwd, ["test"], expected.tests.length ? 0 : 1);
    assert.equal(suite.failed, 0);
    assert.equal(suite.total, expected.tests.length);
    assert.deepEqual(
      suite.cases.map((c) => c.operation + "::" + c.case),
      expected.tests,
    );
    assert.ok(suite.cases.every((c) => c.status === "Tested"));
  });
}

test("0.9 empty marker, exact arithmetic, short circuit and old project layout", (t) => {
  const cwd = fixture(t);
  writeFileSync(
    join(cwd, "src/main.axv"),
    [
      "fn main() -> Unit effects [Console.Write] {",
      "    print(-7 / 2);",
      "    print(-7 % 2);",
      "    print(0.10 + 0.20);",
      "    print(false && 1 / 0 == 0);",
      '    print("Ёж");',
      "}",
    ].join("\n") + "\n",
  );
  assert.equal(cli(cwd, ["run"]), "-3\n-1\n0.30\nfalse\nЁж\n");
  assert.equal(json(cwd, ["verify", "--strict"]).missingProofs, 0);
  assert.equal(json(cwd, ["package", "list"]).packages[0].name, "root");
  const source = readFileSync(join(cwd, "src/main.axv"), "utf8");
  const manifest = '[package]\nname = "old"\n[notes]\noriginal = true\n';
  writeFileSync(join(cwd, "axioven.toml"), manifest);
  assert.equal(json(cwd, ["check"]).status, "StaticChecked");
  assert.equal(readFileSync(join(cwd, "src/main.axv"), "utf8"), source);
  assert.equal(readFileSync(join(cwd, "axioven.toml"), "utf8"), manifest);
  assert.equal(json(cwd, ["missing-command"], 1).code, "E0001");
});

test("0.9 failures retain code, phase and UTF-8 byte and scalar locations", (t) => {
  const cwd = fixture(t);
  const prefix = "// пример\n";
  for (const [src, code, phase, start, end] of [
    ["fn main() -> Unit { @ }", "E1001", "lexer", 20, 21],
    ["fn main() -> Unit { let x = 1 }", "E1101", "parser", 30, 31],
    ["fn answer() -> Int { return true; }", "E2003", "types", 28, 32],
    ["fn main() -> Unit { let x = missing(); }", "E2005", "resolution", 28, 37],
    ["fn main() -> Unit { print(1); }", "E3001", "effect-analysis", 20, 28],
    [
      'fn main() -> Unit effects [Console.Write] { print(protect("hidden")); }',
      "E3101",
      "information-flow",
      44,
      68,
    ],
  ]) {
    writeFileSync(join(cwd, "src/main.axv"), prefix + src);
    const result = json(cwd, ["check"], 1);
    assert.equal(result.code, code);
    assert.equal(result.phase, phase);
    assert.equal(result.severity, "error");
    assert.equal(typeof result.message, "string");
    assert.ok(Array.isArray(result.related));
    assert.doesNotMatch(JSON.stringify(result), /hidden/);
    const offset = Buffer.byteLength(prefix);
    const { file, line, column, start: a, end: b } = result.location;
    assert.deepEqual(
      [file, line, column, a, b],
      ["src/main.axv", 2, start + 1, offset + start, offset + end],
    );
  }
  const sameLine = 'fn main() -> Unit { let s = "🌍"; @ }';
  writeFileSync(join(cwd, "src/main.axv"), sameLine);
  const problem = json(cwd, ["check"], 1);
  const before = sameLine.split("@")[0];
  assert.equal(problem.location.column, Array.from(before).length + 1);
  assert.equal(problem.location.start, Buffer.byteLength(before));
});

test("0.9 numerical traps preserve prior output and stop execution", (t) => {
  const cwd = fixture(t);
  for (const [expr, code] of [
    ["9223372036854775807 + 1", "R4001"],
    ["1 / 0", "R4002"],
    ["0.000001 / 3.00", "R4006"],
  ]) {
    writeFileSync(
      join(cwd, "src/main.axv"),
      "fn main() -> Unit effects [Console.Write] { print(1); let x = " +
        expr +
        "; print(2); }",
    );
    assert.equal(json(cwd, ["check"]).status, "StaticChecked");
    for (const args of [["run"], ["run", "--engine", "ir"]]) {
      const r = invoke(cwd, args, 1);
      assert.equal(r.stdout, "1\n");
      assert.ok(r.stderr.includes("error[" + code + "]"), r.stderr);
    }
  }
});
