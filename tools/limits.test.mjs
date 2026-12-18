// Resource boundary tests use private projects and real subprocesses.
import assert from "node:assert/strict";
import { test } from "node:test";
import { spawnSync } from "node:child_process";
import {
  appendFileSync,
  chmodSync,
  cpSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { resolve, join } from "node:path";

const bin = resolve(process.env.AXIOVEN_BIN ?? "target/debug/axioven");
const mib = 1024 * 1024;
function fixture(t) {
  const parent = mkdtempSync(join(tmpdir(), "axioven limits "));
  t.after(() => rmSync(parent, { recursive: true, force: true }));
  const root = join(parent, "bank");
  cpSync("examples/bank", root, {
    recursive: true,
    filter: (p) => !p.endsWith("/target"),
  });
  return root;
}
function cli(cwd, args, code = 1, env = process.env) {
  const out = spawnSync(bin, [...args, "--format", "json"], {
    cwd,
    encoding: "utf8",
    env,
    timeout: 30000,
  });
  assert.ifError(out.error);
  assert.equal(out.status, code, out.stderr || out.stdout.slice(0, 200));
  assert.equal(out.stderr, "");
  return JSON.parse(out.stdout);
}
test("a bounded source is accepted, a growing source is refused before checking or writing", (t) => {
  const cwd = fixture(t);
  const file = join(cwd, "src/padding.axv");
  writeFileSync(file, Buffer.alloc(16 * mib, 32));
  assert.equal(cli(cwd, ["check"], 0).status, "StaticChecked");
  appendFileSync(file, " ");
  const error = cli(cwd, ["agent", "graph"]);
  assert.equal(error.code, "E0001");
  assert.match(error.message, /16777216/);
  assert.equal(error.symbols, undefined);
  assert.equal(cli(cwd, ["fmt"]).code, "E0001");
  assert.equal(statSync(file).size, 16 * mib + 1);
});
test("manifest limits and linked manifests are enforced by read and edit paths", (t) => {
  const cwd = fixture(t);
  const marker = join(cwd, "axioven.toml");
  writeFileSync(marker, "#".padEnd(mib, " "));
  assert.equal(cli(cwd, ["package", "list"], 0).packages[0].name, "root");
  appendFileSync(marker, "\n");
  assert.equal(cli(cwd, ["check"]).code, "E6201");
  assert.equal(cli(cwd, ["package", "remove", "old"]).code, "E6201");
  assert.equal(statSync(marker).size, mib + 1);
  const outside = join(cwd, "..", "outside.toml");
  writeFileSync(outside, '[package]\nname = "outside"\n');
  rmSync(marker);
  symlinkSync(outside, marker);
  assert.equal(cli(cwd, ["package", "list"]).code, "E6201");
  assert.equal(cli(cwd, ["agent", "diagnostics"]).diagnostics[0].code, "E6201");
  assert.equal(readFileSync(outside, "utf8"), '[package]\nname = "outside"\n');
});
test("excess tokens have a located failure and nested syntax stays bounded", (t) => {
  const cwd = fixture(t);
  const file = join(cwd, "src/main.axv");
  writeFileSync(file, ";".repeat(262144));
  assert.equal(cli(cwd, ["check"]).code, "E1101");
  appendFileSync(file, ";");
  const error = cli(cwd, ["check"]);
  assert.equal(error.code, "E1004");
  assert.equal(error.location.start, 262144);
  assert.equal(error.phase, "lexer");
  for (const body of [
    "(".repeat(120) + "1" + ")".repeat(120),
    "true" + ".x".repeat(140),
  ]) {
    writeFileSync(file, "fn main() -> Unit { let x = " + body + "; }");
    assert.equal(cli(cwd, ["check"]).code, "E1101");
  }
});
test("Git reads reject an oversized committed blob even with a small working file", (t) => {
  const cwd = fixture(t);
  const git = (...args) => {
    const r = spawnSync("git", args, { cwd, encoding: "utf8", timeout: 30000 });
    assert.equal(r.status, 0, r.stderr);
    return r.stdout;
  };
  git("init", "-q");
  const file = join(cwd, "src/padding.axv");
  writeFileSync(file, Buffer.alloc(16 * mib + 1, 32));
  git("add", "axioven.toml", "src", "specs");
  git(
    "-c",
    "user.name=Axioven",
    "-c",
    "user.email=test@example.invalid",
    "-c",
    "commit.gpgsign=false",
    "commit",
    "-qm",
    "fixture",
  );
  writeFileSync(file, "");
  const index = git("ls-files", "--stage");
  const failure = cli(cwd, ["spec", "diff"]);
  assert.equal(failure.revision, "base");
  assert.equal(failure.code, "E6402");
  assert.equal(git("ls-files", "--stage"), index);
  assert.equal(statSync(file).size, 0);
  assert.equal(cli(cwd, ["check"], 0).status, "StaticChecked");
});
test("format preflight preserves staged neighbors and rejects readonly input", (t) => {
  const cwd = fixture(t);
  const first = join(cwd, "src/account.axv");
  const second = join(cwd, "src/main.axv");
  const originals = [first, second].map((file) => {
    const changed = "\n\n" + readFileSync(file, "utf8");
    writeFileSync(file, changed);
    return changed;
  });
  chmodSync(second, 0o444);
  assert.equal(cli(cwd, ["fmt"]).code, "E0001");
  assert.deepEqual(
    [first, second].map((p) => readFileSync(p, "utf8")),
    originals,
  );
  assert.deepEqual(readdirSync(join(cwd, "src")).sort(), [
    "account.axv",
    "main.axv",
  ]);
});
test("an absent solver fails strict mode without changing the program result", (t) => {
  const cwd = fixture(t);
  const report = cli(cwd, ["verify", "--solver", "z3", "--strict"], 1, {
    ...process.env,
    PATH: cwd,
  });
  assert.equal(report.formalVerification, "Unknown");
  assert.equal(report.strictFailed, true);
  assert.equal(report.solverAvailable, false);
  assert.equal(report.missingProofs, 4);
  assert.equal(cli(cwd, ["check"], 0).status, "StaticChecked");
});
