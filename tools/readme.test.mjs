import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { test } from "node:test";

const read = (file) => readFileSync(file, "utf8");
const guides = ["README.md", "README.ru.md"];
const example = "examples/rejections";
const cli = resolve(process.env.AXIOVEN_BIN ?? "target/debug/axioven");
const version = read("Cargo.toml").match(/^version = "([^"]+)"/m)[1];

test("Both READMEs link to each other, the release and the same working examples", () => {
  const samples = guides.map((file, i) => {
    const text = read(file);
    assert(text.includes('href="' + guides[1 - i] + '"'));
    assert(text.includes("/releases/tag/v" + version + '"'));
    for (const asset of ["macos-arm64.tar.gz", "linux-x86_64.tar.gz"]) {
      assert(text.includes("/releases/download/v" + version + "/axioven-" + version + "-" + asset));
    }
    const blocks = [...text.matchAll(/^```(\w+)\n([\s\S]*?)^```$/gm)];
    const excerpt = blocks.find(([, lang]) => lang === "text")[2];
    assert(read(example + "/specs/transfer.spec.axv").includes(excerpt));
    for (const [, lang, body] of blocks) {
      if (lang === "sh") assert.equal(spawnSync("sh", ["-n"], { input: body }).status, 0, body);
    }
    return blocks.map(([, lang, body]) => [lang, body]);
  });
  assert.deepEqual(samples[0], samples[1]);
});

test("README and walkthrough links resolve from the document that owns them", () => {
  for (const file of [...guides, "docs/reference/walkthroughs.md"]) {
    const text = read(file).replace(/^```[^\n]*\n[\s\S]*?^```$/gm, "");
    for (const [, target] of text.matchAll(/(?:\]\(|(?:href|src)=")([^)"]+)[)"]/g)) {
      if (target.startsWith("https://")) continue;
      const [path, anchor] = target.split("#");
      const dest = path ? resolve(dirname(file), path) : file;
      assert(existsSync(dest), file + " → " + target);
      if (anchor) {
        const ids = [...read(dest).matchAll(/^#+ (.+)$/gm)].map(([, heading]) =>
          heading.toLowerCase().replace(/[^\p{L}\d _-]/gu, "").replaceAll(" ", "-"),
        );
        assert(ids.includes(anchor), file + " → " + target);
      }
    }
  }
});

test("The README transfer accepts the limit and rejects one cent more", () => {
  // Extract only the JSON. Never execute commands from a Markdown document.
  const input = JSON.parse(read(guides[0]).match(/axioven invoke Transfer <<'JSON'\n([\s\S]+?)\nJSON/)[1]);
  function invoke(payload) {
    const result = spawnSync(cli, ["invoke", "Transfer"], {
      cwd: example, input: JSON.stringify(payload), encoding: "utf8",
    });
    assert.ifError(result.error);
    assert.equal(result.status, 0, result.stderr);
    return JSON.parse(result.stdout);
  }
  assert.equal(input.amount, "0.50");
  assert.deepEqual(invoke(input), {
    status: "Accepted",
    result: { sender: { id: 1, balance: "99.50" }, receiver: { id: 2, balance: "10.00" } },
  });
  assert.deepEqual(invoke({ ...input, amount: "0.51" }), {
    status: "Rejected", reason: "TransferError.CreditLimitExceeded",
  });
});
