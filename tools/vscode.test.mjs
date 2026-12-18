import { test } from "node:test";
import { readFileSync, existsSync } from "node:fs";
import { resolve } from "node:path";
import { createRequire } from "node:module";
import assert from "node:assert/strict";

const root = resolve("editors/vscode");
const read = (name) => JSON.parse(readFileSync(resolve(root, name), "utf8"));
const manifest = read("package.json");
const contributions = manifest.contributes;
test("compiler and installable editor agree on the release version", () => {
  const workspace = readFileSync("Cargo.toml", "utf8").match(
    /^version = "([^"]+)"$/m,
  )[1];
  assert.equal(manifest.version, workspace);
  const lock = read("package-lock.json");
  assert.equal(lock.version, workspace);
  assert.equal(lock.packages[""].version, workspace);
});
test("local editor activation and debugger registration", () => {
  assert.equal(manifest.capabilities.untrustedWorkspaces.supported, false);
  assert.equal(manifest.capabilities.virtualWorkspaces.supported, false);
  assert.equal(
    contributions.configuration.properties["axioven.executablePath"].scope,
    "machine",
  );
  assert.ok(existsSync(resolve(root, manifest.main)));
  const require = createRequire(resolve(root, manifest.main));
  assert.ok(require.resolve("vscode-languageclient/node"));
  const language = contributions.languages[0];
  assert.ok(
    language.extensions.includes(".axv") &&
      language.extensions.includes(".spec.axv"),
  );
  assert.equal(contributions.debuggers[0].type, language.id);
  assert.equal(contributions.breakpoints[0].language, language.id);
  assert.equal(read(language.configuration).comments.lineComment, "//");
});
test("TextMate expressions recognize both declaration styles and literal syntax", () => {
  const grammar = read(contributions.grammars[0].path);
  const expressions = grammar.patterns.map(
    (p) => new RegExp(p.match ?? p.begin),
  );
  const recognizes = (sample) => expressions.some((re) => re.test(sample));
  for (const sample of [
    "concept Available",
    "fn withdraw",
    "// note",
    '"hello"',
    "requires",
    "effects",
    "Decimal",
    "non-negative",
    "0.20",
    "->",
  ])
    assert.ok(recognizes(sample), sample);
  assert.equal(grammar.scopeName, "source.axioven");
  assert.ok(
    grammar.patterns.some(
      (p) =>
        p.name === "keyword.other.contract.axioven" &&
        new RegExp(p.match).test("non-negative"),
    ),
  );
  const declaration = expressions[2];
  assert.deepEqual(declaration.exec("pub entity Account").slice(1), [
    "entity",
    "Account",
  ]);
  assert.deepEqual(declaration.exec("spec fn withdraw").slice(1), [
    "fn",
    "withdraw",
  ]);
});
