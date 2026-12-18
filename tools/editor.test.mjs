// Black-box tests use a second protocol implementation and the real CLI.
import assert from "node:assert/strict";
import { test } from "node:test";
import { spawnSync } from "node:child_process";
import {
  cpSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
  existsSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const bin = resolve(process.env.AXIOVEN_BIN ?? "target/debug/axioven");
const file = (root, path = "") => pathToFileURL(join(root, path)).href;
function fixture(t, name) {
  const parent = mkdtempSync(join(tmpdir(), "axioven #🙂 "));
  t.after(() => rmSync(parent, { recursive: true, force: true }));
  const root = join(parent, name);
  cpSync(resolve("examples", name), root, {
    recursive: true,
    filter: (p) => !p.endsWith("/target"),
  });
  return root;
}
const msg = (method, params = {}, id) => ({
  jsonrpc: "2.0",
  method,
  params,
  id,
});
const open = (uri, text) =>
  msg("textDocument/didOpen", {
    textDocument: { uri, version: 1, languageId: "axioven", text },
  });
const close = (uri) => msg("textDocument/didClose", { textDocument: { uri } });
const change = (uri, version, ...contentChanges) =>
  msg("textDocument/didChange", {
    textDocument: { uri, version },
    contentChanges,
  });
function session(root, requests, clean = true) {
  const messages = [
    msg(
      "initialize",
      {
        rootUri: file(root),
        capabilities: {
          textDocument: { publishDiagnostics: { relatedInformation: true } },
        },
      },
      1,
    ),
    msg("initialized"),
    ...requests,
    ...(clean ? [msg("shutdown", {}, 999)] : []),
    msg("exit"),
  ];
  const input = messages
    .map((m) => {
      const s = typeof m === "string" ? m : JSON.stringify(m);
      return "Content-Length: " + Buffer.byteLength(s) + "\r\n\r\n" + s;
    })
    .join("");
  const child = spawnSync(bin, ["lsp"], { input, timeout: 15000 });
  assert.equal(child.status, clean ? 0 : 1, child.stderr.toString());
  assert.equal(child.stderr.length, 0);
  let stream = child.stdout;
  const responses = [];
  while (stream.length) {
    const end = stream.indexOf("\r\n\r\n");
    assert.ok(end > 0);
    const length = Number(
      /^Content-Length: (\d+)$/.exec(stream.subarray(0, end).toString())[1],
    );
    responses.push(JSON.parse(stream.subarray(end + 4, end + 4 + length)));
    stream = stream.subarray(end + 4 + length);
  }
  assert.equal(
    responses.shift().result.capabilities.positionEncoding,
    "utf-16",
  );
  if (clean)
    assert.deepEqual(responses.pop(), {
      id: 999,
      jsonrpc: "2.0",
      result: null,
    });
  return responses;
}

function position(path, byte) {
  const lines = readFileSync(path).subarray(0, byte).toString().split(/\r?\n/);
  return { line: lines.length - 1, character: lines.at(-1).length };
}
for (const [name, path, before, after] of [
  ["bank", "src/account.axv", "amount: Int", "amount: Bool"],
  [
    "transfer",
    "specs/transfer.spec.axv",
    "amount is positive",
    "unknown is positive",
  ],
  [
    "protected",
    "src/main.axv",
    "RequestId(forward(request))",
    "forward(request)",
  ],
]) {
  test(name + " overlay matches check, repairs and closes", (t) => {
    const root = fixture(t, name),
      uri = file(root, path),
      source = join(root, path);
    const original = readFileSync(source, "utf8"),
      broken = original.replace(before, after);
    assert.notEqual(original, broken);
    writeFileSync(source, broken);
    const cli = spawnSync(bin, ["check", "--format", "json"], { cwd: root });
    assert.equal(cli.status, 1);
    const e = JSON.parse(cli.stdout);
    const range = (l) => ({
      start: position(join(root, l.file), l.start),
      end: position(join(root, l.file), l.end),
    });
    const expected = range(e.location);
    const links = e.related.map((l) => ({
      uri: file(root, l.file),
      range: range(l),
    }));
    writeFileSync(source, original);
    const response = session(root, [
      open(uri, broken),
      change(uri, 2, { text: original }),
      change(uri, 3, { text: broken }),
      close(uri),
    ]);
    const published = response
      .filter((m) => m.method === "textDocument/publishDiagnostics")
      .map((m) => m.params);
    const failed = published.filter((m) => m.diagnostics.length);
    assert.equal(failed.length, 2, JSON.stringify(response));
    for (const {
      uri,
      diagnostics: [d],
    } of failed) {
      assert.equal(uri, file(root, e.location.file));
      assert.equal(d.code, e.code);
      assert.equal(d.message, e.message);
      assert.equal(d.data.phase, e.phase);
      assert.deepEqual(d.range, expected);
      assert.deepEqual(
        (d.relatedInformation ?? []).map((l) => l.location),
        links,
      );
    }
    assert.ok(published.some((p) => p.version === 2 && !p.diagnostics.length));
    assert.deepEqual(published.at(-1).diagnostics, []);
    assert.equal(readFileSync(source, "utf8"), original);
    assert.ok(!JSON.stringify(response).includes("fixture-only"));
  });
}

test("unwritten document, UTF-16 ranges, atomic changes and stale versions", (t) => {
  const root = fixture(t, "bank"),
    path = "src/sub/я #.axv",
    uri = file(root, path);
  const line = 'fn extra()->Unit{ "🙂"; @ }',
    col = line.indexOf("@");
  const pos = (character) => ({ line: 1, character });
  const replace = (start, end, text) => ({
    range: { start: pos(start), end: pos(end) },
    text,
  });
  const edit = replace(col, col + 1, "");
  const split = line.indexOf("🙂") + 1;
  const messages = session(root, [
    open(uri, "// intro\r\n" + line),
    change(uri, 2, edit, replace(split, split, "x")),
    msg("textDocument/didSave", { textDocument: { uri } }),
    change(uri, 2, edit),
    change(uri, 1, { text: "@" }),
    msg("workspace/didChangeWatchedFiles", { changes: [] }),
    close(uri),
  ]);
  const reports = messages
    .filter((m) => m.method === "textDocument/publishDiagnostics")
    .map((m) => m.params);
  assert.deepEqual(
    reports.map((p) => [p.version, p.diagnostics.length]),
    [
      [1, 1],
      [1, 1],
      [2, 0],
      [2, 0],
      [undefined, 0],
    ],
  );
  assert.deepEqual(reports[0].diagnostics[0].range, edit.range);
  assert.equal(reports[0].uri, uri);
  assert.ok(!existsSync(join(root, path)));
});
test("cross-file overlay and close restore disk errors", (t) => {
  const root = fixture(t, "bank");
  const spec = "specs/account.spec.axv",
    impl = "src/account.axv";
  const renamed = (path) =>
    readFileSync(join(root, path), "utf8").replaceAll("balance", "total");
  const response = session(root, [
    open(file(root, spec), renamed(spec)),
    open(file(root, impl), renamed(impl)),
    close(file(root, impl)),
    close(file(root, spec)),
  ]);
  const reports = response
    .filter((m) => m.params?.uri === file(root, impl))
    .map((m) => m.params);
  assert.deepEqual(
    reports.map((m) => m.diagnostics[0]?.code),
    ["E2104", undefined, "E2104", undefined],
  );
  assert.equal(
    reports[0].diagnostics[0].relatedInformation[0].location.uri,
    file(root, spec),
  );
});
test("malformed frame body recovers and early exit fails", (t) => {
  const root = fixture(t, "bank");
  const responses = session(
    root,
    ["{", msg("unknown", {}, "abc"), open(file(root, "../outside.axv"), "@")],
    false,
  );
  assert.equal(responses[0].error.code, -32700);
  assert.equal(responses[1].error.code, -32601);
  assert.equal(responses[1].id, "abc");
  assert.equal(responses[2].method, "window/logMessage");
});

test("document formatting returns only a checked edit and keeps disk untouched", (t) => {
  const root = fixture(t, "bank"),
    uri = file(root, "src/main.axv");
  const original = readFileSync(join(root, "src/main.axv"), "utf8");
  const text = 'fn main()->Unit effects[Console.Write]{print("🙂");}';
  const fmt = (id) =>
    msg(
      "textDocument/formatting",
      { textDocument: { uri }, options: { tabSize: 4, insertSpaces: true } },
      id,
    );
  const expected =
    'fn main() -> Unit effects [Console.Write] {\n    print("🙂");\n}\n';
  const answers = session(root, [
    open(uri, text),
    fmt(12),
    change(uri, 2, { text: expected }),
    fmt(13),
    change(uri, 3, { text: "@" }),
    fmt(14),
    close(uri),
    fmt(15),
  ]).filter((r) => r.id);
  assert.deepEqual(answers[0].result, [
    {
      range: {
        start: { line: 0, character: 0 },
        end: { line: 0, character: text.length },
      },
      newText: expected,
    },
  ]);
  assert.deepEqual(answers[1].result, []);
  assert.equal(answers[2].error.code, -32803);
  assert.equal(answers[3].error.code, -32602);
  assert.equal(readFileSync(join(root, "src/main.axv"), "utf8"), original);
});

test("unsaved library changes invalidate the consuming application", (t) => {
  const root = fixture(t, "packages"),
    main = file(root, "src/main.axv");
  const source = "packages/ledger/src/available.axv",
    lib = file(root, source);
  const original = readFileSync(join(root, source), "utf8");
  const messages = session(root, [
    open(main, readFileSync(join(root, "src/main.axv"), "utf8")),
    open(lib, original.replace("balance - reserved", "unknown")),
    change(lib, 2, { text: original }),
    close(lib),
    close(main),
  ]);
  const reports = messages
    .filter((m) => m.params?.uri === lib)
    .map((m) => m.params);
  assert.equal(reports[0].diagnostics[0].code, "E2004");
  assert.deepEqual(reports[1].diagnostics, []);
  assert.equal(messages.filter((m) => m.params?.uri === main).length, 5);
  assert.equal(readFileSync(join(root, source), "utf8"), original);
});

test("document symbols share the public reference and unsaved ranges", (t) => {
  const root = fixture(t, "verified"),
    path = "specs/account.spec.axv",
    uri = file(root, path);
  const text = "// 🙂\n" + readFileSync(join(root, path), "utf8");
  const response = session(root, [
    open(uri, text),
    msg("textDocument/documentSymbol", { textDocument: { uri } }, 32),
  ]);
  const entries = response.find((m) => m.id === 32).result;
  const money = entries.find((s) => s.name === "bank.domain.Money");
  assert.equal(money.detail, "bank.domain.Money based on Decimal");
  assert.deepEqual(money.selectionRange, {
    start: { line: 3, character: 10 },
    end: { line: 3, character: 15 },
  });
  assert.equal(entries.length, 3);
});
