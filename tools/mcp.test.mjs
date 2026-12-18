// Process-level checks use real CLI snapshots and independent JSON-RPC messages.
import assert from "node:assert/strict";
import { test } from "node:test";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import {
  cpSync,
  existsSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";

const bin = resolve(
  process.env.AXIOVEN_BIN ??
    join("target", process.env.AXIOVEN_PROFILE ?? "debug", "axioven"),
);
const example = (name) => resolve("examples", name);
function project(t, name) {
  const parent = mkdtempSync(join(tmpdir(), "axv mcp "));
  t.after(() => rmSync(parent, { recursive: true, force: true }));
  const root = join(parent, name);
  cpSync(example(name), root, {
    recursive: true,
    filter: (p) => !p.endsWith("/target"),
  });
  return root;
}
const version = "2026-07-28";
const meta = {
  "io.modelcontextprotocol/protocolVersion": version,
  "io.modelcontextprotocol/clientCapabilities": {},
};
const request = (id, method, params = {}) => ({
  jsonrpc: "2.0",
  id,
  method,
  params,
});
const modern = (id, method, params = {}) =>
  request(id, method, { _meta: meta, ...params });
const call = (id, name, args = {}) =>
  modern(id, "tools/call", { name: "axioven_" + name, arguments: args });
const frame = (value) =>
  typeof value === "string" ? value : JSON.stringify(value);
function execute(cwd, args, input = "", status = 0) {
  const result = spawnSync(bin, args, {
    cwd,
    input,
    encoding: "utf8",
    timeout: 20000,
    maxBuffer: 32 * 1024 * 1024,
  });
  assert.ifError(result.error);
  assert.equal(
    result.status,
    status,
    result.stderr || result.stdout.slice(0, 200),
  );
  assert.equal(result.stderr, "");
  return result.stdout;
}
function exchange(cwd, messages) {
  const lines = execute(cwd, ["mcp"], messages.map(frame).join("\n") + "\n");
  assert.ok(lines.endsWith("\n"));
  return lines
    .trimEnd()
    .split("\n")
    .map((line) => {
      const reply = JSON.parse(line);
      assert.equal(reply.jsonrpc, "2.0");
      assert.equal("result" in reply, !("error" in reply));
      return reply;
    });
}
function report(reply, failed = false) {
  assert.equal(reply.error, undefined);
  assert.equal(reply.result.isError, failed);
  assert.equal(reply.result.content.length, 1);
  assert.equal(reply.result.content[0].type, "text");
  assert.deepEqual(
    JSON.parse(reply.result.content[0].text),
    reply.result.structuredContent,
  );
  return reply.result.structuredContent;
}

test("stateless discovery, required metadata and closed schemas", () => {
  const results = exchange(example("bank"), [
    modern("discover", "server/discover"),
    modern(2, "tools/list"),
    modern(3, "tools/list", {
      _meta: {
        ...meta,
        "io.modelcontextprotocol/protocolVersion": "2099-12-01",
      },
    }),
    modern(4, "tools/list", {
      _meta: { "io.modelcontextprotocol/protocolVersion": version },
    }),
    modern(5, "tools/list", {
      _meta: {
        ...meta,
        "io.modelcontextprotocol/clientInfo": { name: "test", version: "1" },
      },
    }),
    request(6, "tools/list"),
    modern(7, "tools/list", { cursor: "invented" }),
    request(undefined, "notifications/cancelled"),
    call("ok", "context"),
  ]);
  assert.deepEqual(
    results.map((r) => r.id),
    ["discover", 2, 3, 4, 5, 6, 7, "ok"],
  );
  const discovery = results[0].result;
  assert.equal(discovery.resultType, "complete");
  assert.deepEqual(discovery.capabilities, { tools: {} });
  assert.ok(discovery.supportedVersions.includes(version));
  assert.equal(
    discovery._meta["io.modelcontextprotocol/serverInfo"].name,
    "axioven",
  );
  const list = results[1].result;
  assert.equal(list.resultType, "complete");
  assert.equal(new Set(list.tools.map((t) => t.name)).size, 9);
  for (const tool of list.tools) {
    assert.equal(tool.annotations.readOnlyHint, true);
    assert.equal(tool.annotations.openWorldHint, false);
    assert.equal(tool.inputSchema.additionalProperties, false);
    assert.equal(tool.inputSchema.type, "object");
    assert.ok(tool.description);
  }
  assert.equal(results[2].error.code, -32022);
  assert.equal(results[2].error.data.requested, "2099-12-01");
  assert.deepEqual(
    results[2].error.data.supported,
    discovery.supportedVersions,
  );
  for (const i of [3, 5, 6]) assert.equal(results[i].error.code, -32602);
  assert.deepEqual(results[4].result, list);
  assert.equal(results[7].result.resultType, "complete");
  assert.equal(report(results[7]).status, "StaticChecked");
});

test("legacy initialize requires readiness and negotiates client versions", () => {
  for (const v of [
    "2025-11-25",
    "2025-06-18",
    "2025-03-26",
    "2024-11-05",
    "unknown",
  ]) {
    const handshake = {
      protocolVersion: v,
      capabilities: {},
      clientInfo: { name: "legacy", version: "1" },
    };
    const replies = exchange(example("bank"), [
      request(undefined, "notifications/initialized"),
      request(1, "initialize", handshake),
      request(2, "tools/list"),
      request(3, "ping"),
      request(undefined, "notifications/initialized"),
      request("L", "tools/list"),
      request(5, "tools/call", {
        name: "axioven_context",
        arguments: { symbol: "withdraw" },
      }),
      request(6, "initialize", handshake),
    ]);
    assert.deepEqual(
      replies.map((r) => r.id),
      [1, 2, 3, "L", 5, 6],
    );
    assert.equal(
      replies[0].result.protocolVersion,
      v === "unknown" ? "2025-11-25" : v,
    );
    assert.equal(replies[1].error.code, -32602);
    assert.deepEqual(replies[2].result, {});
    assert.equal(replies[3].result.tools.length, 9);
    assert.equal(report(replies[4]).symbol.id, "withdraw");
    assert.equal(replies[5].error.code, -32602);
  }
});

test("tool reports match offline CLI results including strict failure", () => {
  const dir = example("verified");
  const symbol = "bank.api.Transfer";
  const checks = [
    ["graph", {}, ["agent", "graph"]],
    ["context", {}, ["agent", "context"]],
    ...["context", "constraints", "impact"].map((name) => [
      name,
      { symbol },
      ["agent", name, "--symbol", symbol],
    ]),
    ["diagnostics", {}, ["agent", "diagnostics"]],
    ["audit", {}, ["audit"]],
    ["verify", {}, ["verify", "--format", "json"]],
    ["verify", { strict: true }, ["verify", "--strict", "--format", "json"], 1],
  ];
  const replies = exchange(
    dir,
    checks.map(([name, args], id) => call(id, name, args)),
  );
  assert.equal(replies.length, checks.length);
  for (const [id, [, , args, status = 0]] of checks.entries()) {
    assert.equal(replies[id].id, id);
    assert.deepEqual(
      report(replies[id], status === 1),
      JSON.parse(execute(dir, args, "", status)),
    );
  }
});

test("proposals stay in memory and isolation holds after rejected candidates", (t) => {
  const dir = project(t, "bank");
  const path = "specs/account.spec.axv";
  const original = readFileSync(join(dir, path), "utf8");
  const baseDigest = JSON.parse(execute(dir, ["agent", "context"])).digest;
  const candidate = {
    baseDigest,
    changes: [{ path, text: original.replace("amount > 0", "amount >= 0") }],
  };
  const proposed = { ...candidate, reason: "Review the zero case" };
  const replies = exchange(dir, [
    call(1, "spec_diff", candidate),
    call(2, "spec_propose", proposed),
    call(3, "spec_diff", { ...candidate, baseDigest: "stale" }),
    call(4, "spec_diff", { changes: [{ path, text: "spec fn broken(" }] }),
    call(5, "spec_propose", { changes: [{ path, text: original }] }),
    call(6, "context", { symbol: "withdraw" }),
  ]);
  for (const [i, [args, data]] of [
    [["spec", "diff", "--stdin"], candidate],
    [["spec", "propose", "--stdin"], proposed],
  ].entries()) {
    assert.deepEqual(
      report(replies[i]),
      JSON.parse(execute(dir, args, JSON.stringify(data))),
    );
  }
  assert.equal(report(replies[1]).applied, false);
  assert.equal(report(replies[2], true).code, "E6402");
  assert.equal(report(replies[3], true).revision, "candidate");
  assert.equal(report(replies[4], true).code, "E6403");
  assert.equal(report(replies[5]).digest, baseDigest);
  assert.equal(readFileSync(join(dir, path), "utf8"), original);
});

test("invalid frames, unknown methods and argument failures do not poison the stream", () => {
  const replies = exchange(example("bank"), [
    "{",
    "[]",
    request(null, "ping"),
    request(1.2, "ping"),
    '{"jsonrpc":"2.0","id":3,"method":"ping","params":{"x":1,"x":2}}',
    "a".repeat(1024 * 1024 + 20),
    modern(4, "fake"),
    modern(5, "tools/call", { name: "axioven_run" }),
    call(6, "context", []),
    call(7, "impact"),
    call(8, "constraints", { symbol: "nonexistent" }),
    call(9, "verify", { strict: 1 }),
    modern(10, "ping"),
  ]);
  assert.deepEqual(
    replies.slice(0, 9).map((r) => r.error.code),
    [-32700, -32600, -32600, -32600, -32600, -32600, -32601, -32602, -32602],
  );
  assert.equal(report(replies[9], true).code, "E6404");
  assert.equal(report(replies[10], true).code, "E6401");
  assert.equal(report(replies[11], true).recovery.category, "arguments");
  assert.equal(replies[12].id, 10);
  assert.equal(replies[12].result.resultType, "complete");
});

test("no path selection, Git, solver, tests or linked files", (t) => {
  const root = project(t, "bank");
  const invalid = [
    call(1, "graph", { root: ".." }),
    call(2, "spec_diff", { against: "../other" }),
    call(3, "spec_diff", {
      changes: [{ path: "src/../../external.axv", text: "" }],
    }),
    call(4, "audit", { tests: true }),
    call(5, "verify", { solver: "z3" }),
    call(6, "spec_propose", { apply: true }),
    call(7, "context", { symbol: "withdraw", path: "src/other.axv" }),
  ];
  for (const reply of exchange(root, invalid))
    assert.match(report(reply, true).code, /^E640[24]$/);
  const external = join(root, "..", "external.axv");
  writeFileSync(external, "fn outsideSentinel() -> Int { return 1; }");
  symlinkSync(external, join(root, "src/link.axv"));
  const broken = exchange(root, [call(1, "graph"), call(2, "diagnostics")]);
  assert.equal(report(broken[0], true).code, "E0001");
  assert.equal(report(broken[1], true).status, "Invalid");
  assert.doesNotMatch(JSON.stringify(broken), /outsideSentinel/);
  const pkg = project(t, "packages");
  writeFileSync(
    join(pkg, "axioven.toml"),
    '[package]\nname = "wallet"\n[dependencies]\nledger = "../outside"\n',
  );
  assert.equal(
    report(exchange(pkg, [call(1, "graph")])[0], true).code,
    "E6201",
  );
});

test("protected bodies and fixture inputs are absent on the wire", () => {
  const dir = example("protected");
  const path = "src/main.axv";
  const text = readFileSync(join(dir, path), "utf8").replace(
    "fixture-only",
    "new-secret-value",
  );
  const replies = exchange(dir, [
    ...["context", "graph", "diagnostics", "audit", "verify"].map((name, i) =>
      call(i, name),
    ),
    call(10, "spec_diff", { changes: [{ path, text }] }),
  ]);
  for (const result of replies) report(result);
  assert.doesNotMatch(JSON.stringify(replies), /fixture-only|new-secret-value/);
});

test(
  "one server reads fresh files after failures and exits quietly on EOF",
  { timeout: 15000 },
  async (t) => {
    const cwd = project(t, "bank");
    const child = spawn(bin, ["mcp"], { cwd, stdio: ["pipe", "pipe", "pipe"] });
    t.after(() => {
      if (child.exitCode === null) child.kill();
    });
    const closed = once(child, "close");
    let errors = "";
    child.stderr.setEncoding("utf8").on("data", (s) => (errors += s));
    const lines = createInterface({ input: child.stdout })[
      Symbol.asyncIterator
    ]();
    async function send(id, failed = false) {
      child.stdin.write(frame(call(id, "context")) + "\n");
      const result = await lines.next();
      assert.equal(result.done, false);
      const reply = JSON.parse(result.value);
      assert.equal(reply.id, id);
      return report(reply, failed);
    }
    const file = join(cwd, "src/account.axv");
    const contents = readFileSync(file, "utf8");
    const initial = await send(1);
    writeFileSync(file, "implement withdraw(");
    assert.ok((await send(2, true)).recovery);
    writeFileSync(file, contents + "\n");
    assert.notEqual((await send(3)).digest, initial.digest);
    child.stdin.end();
    assert.deepEqual(await closed, [0, null]);
    assert.equal((await lines.next()).done, true);
    assert.equal(errors, "");
  },
);

// Independently traverse the published CLI edges. No knowledge of compiler internals is needed.
function checkImpact(graph, symbol, impact) {
  const distances = new Map([[symbol, 0]]);
  for (const [target, length] of distances) {
    for (const { from, to } of graph.edges) {
      if (to === target && !distances.has(from))
        distances.set(from, length + 1);
    }
  }
  assert.equal(impact.symbol, symbol);
  assert.deepEqual(
    impact.dependents.map((d) => d.id).sort(),
    [...distances.keys()].filter((id) => id !== symbol).sort(),
  );
  for (const { id, path, direct } of impact.dependents) {
    assert.equal(path[0], id);
    assert.equal(path.at(-1), symbol);
    assert.equal(path.length - 1, distances.get(id));
    assert.equal(direct, path.length === 2);
    for (let i = 1; i < path.length; i++) {
      assert.ok(
        graph.edges.some(
          ({ from, to }) => from === path[i - 1] && to === path[i],
        ),
      );
    }
  }
  const tests = graph.tests.filter((t) =>
    t.uses.some((id) => distances.has(id)),
  );
  assert.deepEqual(impact.tests, tests);
}

test("every example symbol resolves and impact follows shortest paths in the CLI graph", () => {
  const roots = readdirSync("examples")
    .map(example)
    .filter((root) => existsSync(join(root, "axioven.toml")));
  assert.ok(roots.length);
  for (const root of roots) {
    const graph = JSON.parse(execute(root, ["agent", "graph"]));
    const requests = graph.symbols.flatMap(({ id }) =>
      ["context", "constraints", "impact"].map((tool) =>
        call(tool + "-" + id, tool, { symbol: id }),
      ),
    );
    const replies = exchange(root, requests);
    assert.equal(replies.length, requests.length);
    for (const [index, symbol] of graph.symbols.entries()) {
      const [context, constraints, impact] = replies
        .slice(3 * index, 3 * index + 3)
        .map((reply, j) => {
          assert.equal(reply.id, requests[3 * index + j].id);
          const data = report(reply);
          assert.equal(data.digest, graph.digest);
          return data;
        });
      assert.deepEqual(context.symbol, symbol);
      assert.deepEqual(constraints.symbol, symbol);
      assert.deepEqual(context.requirements, constraints.requirements);
      assert.deepEqual(context.tests, constraints.tests);
      checkImpact(graph, symbol.id, impact);
    }
  }
});
