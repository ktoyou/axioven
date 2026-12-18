// An interactive DAP peer. Each assertion waits for a real response or event.
import assert from "node:assert/strict";
import { test } from "node:test";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import {
  cpSync,
  writeFileSync,
  readFileSync,
  mkdtempSync,
  rmSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const bin = resolve(process.env.AXIOVEN_BIN ?? "target/debug/axioven");
function client(t, name) {
  const parent = mkdtempSync(join(tmpdir(), "axv debug "));
  const root = join(parent, name);
  cpSync(resolve("examples", name), root, {
    recursive: true,
    filter: (f) => !f.endsWith("/target"),
  });
  const child = spawn(bin, ["debug"], { timeout: 15000 });
  const closed = once(child, "close");
  t.after(() => {
    if (child.exitCode == null) child.kill();
    rmSync(parent, { recursive: true, force: true });
  });
  let stderr = "";
  child.stderr.setEncoding("utf8").on("data", (v) => (stderr += v));
  const iterator = child.stdout[Symbol.asyncIterator]();
  let buffer = Buffer.alloc(0),
    seq = 0,
    received = 0;
  const history = [];
  function send(command, args = {}) {
    const body = JSON.stringify({
      type: "request",
      seq: ++seq,
      command,
      arguments: args,
    });
    child.stdin.write(
      "Content-Length: " + Buffer.byteLength(body) + "\r\n\r\n" + body,
    );
    return seq;
  }
  async function read() {
    async function fill() {
      const next = await iterator.next();
      assert.equal(next.done, false, "Early EOF " + stderr);
      buffer = Buffer.concat([buffer, next.value]);
    }
    while (!buffer.includes("\r\n\r\n")) await fill();
    const end = buffer.indexOf("\r\n\r\n"),
      n = Number(buffer.subarray(0, end).toString().split(":")[1]);
    assert.ok(Number.isInteger(n) && n > 0);
    while (buffer.length < end + 4 + n) await fill();
    const message = JSON.parse(buffer.subarray(end + 4, end + 4 + n));
    buffer = buffer.subarray(end + 4 + n);
    assert.equal(message.seq, ++received);
    history.push(message);
    return message;
  }
  async function response(id, success = true) {
    const msg = await read();
    assert.equal(msg.request_seq, id, JSON.stringify(msg));
    assert.equal(msg.success, success, JSON.stringify(msg));
    return msg;
  }
  const request = async (cmd, args = {}, success = true) =>
    (await response(send(cmd, args), success)).body;
  async function event(name) {
    const msg = await read();
    assert.equal(msg.event, name, JSON.stringify(msg));
    return msg.body;
  }
  async function start(stopOnEntry = false, options = {}) {
    await request("initialize", { adapterID: "axioven", ...options });
    const launch = send("launch", { project: root, stopOnEntry });
    await event("initialized");
    return async () => {
      await request("configurationDone");
      await response(launch);
    };
  }
  async function finish(code) {
    let output = "",
      error = "";
    for (;;) {
      const m = await read();
      if (m.event === "output") {
        if (m.body.category === "stdout") output += m.body.output;
        else error += m.body.output;
      } else {
        assert.equal(m.event, "exited");
        assert.equal(m.body.exitCode, code);
        break;
      }
    }
    await event("terminated");
    assert.equal((await closed)[0], 0);
    assert.equal(stderr, "");
    return { output, error };
  }
  return {
    root,
    send,
    read,
    request,
    response,
    event,
    start,
    finish,
    history,
    closed,
    points: (file, lines) =>
      request("setBreakpoints", {
        source: { path: join(root, file) },
        breakpoints: lines.map((line) => ({ line })),
      }),
    stack: async () =>
      (await request("stackTrace", { threadId: 1 })).stackFrames,
    vars: async (id = 1) =>
      Object.fromEntries(
        (await request("variables", { variablesReference: id })).variables.map(
          (v) => [v.name, v.value],
        ),
      ),
    resume: async (command, reason) => {
      await request(command, { threadId: 1 });
      assert.equal((await event("stopped")).reason, reason);
    },
  };
}

test("live bank stack, contract breakpoints, source stepping and result inspection", async (t) => {
  const c = client(t, "bank"),
    ready = await c.start(true);
  const points = await c.points("specs/account.spec.axv", [4, 5]);
  assert.deepEqual(
    points.breakpoints.map((b) => b.verified),
    [false, true],
  );
  await c.points("src/account.axv", [2]);
  await ready();
  assert.equal((await c.event("stopped")).reason, "entry");
  assert.equal((await c.request("threads")).threads.length, 1);
  assert.equal((await c.stack())[0].line, 4);
  await c.resume("stepIn", "step");
  let frames = await c.stack();
  assert.deepEqual(
    frames.map((f) => [f.name, f.line]),
    [
      ["withdraw", 2],
      ["main", 4],
    ],
  );
  assert.equal(frames[0].source.path, join(c.root, "specs/account.spec.axv"));
  assert.equal(
    (await c.request("scopes", { frameId: frames[0].id })).scopes[0]
      .variablesReference,
    1,
  );
  assert.deepEqual(await c.vars(), { balance: "100", amount: "20" });
  await c.request("evaluate", { expression: "withdraw(1,1)" }, false);
  await c.resume("next", "step");
  assert.equal((await c.stack())[0].line, 3);
  await c.resume("continue", "breakpoint");
  assert.equal(
    (await c.stack())[0].source.path,
    join(c.root, "src/account.axv"),
  );
  await c.resume("continue", "breakpoint");
  assert.equal((await c.vars()).result, "80");
  assert.equal((await c.stack())[0].line, 5);
  await c.resume("stepOut", "step");
  assert.deepEqual(await c.vars(), { balance: "80" });
  assert.equal((await c.stack())[0].line, 6);
  assert.ok(!c.history.some((m) => m.event === "output"));
  await c.request("continue", { threadId: 1 });
  assert.deepEqual(await c.finish(0), { output: "80\n", error: "" });
});

test("cleared breakpoints, faults and standard output match run", async (t) => {
  const c = client(t, "bank");
  const body = join(c.root, "src/account.axv");
  writeFileSync(body, readFileSync(body, "utf8").replace(" - ", " + "));
  const main = join(c.root, "src/main.axv");
  writeFileSync(
    main,
    readFileSync(main, "utf8").replace(
      "let balance",
      'print("λ"); let balance',
    ),
  );
  const run = spawnSync(bin, ["run"], { cwd: c.root, encoding: "utf8" });
  assert.equal(run.status, 1);
  assert.match(run.stderr, /R4102/);
  const ready = await c.start(false);
  await c.points("src/main.axv", [4]);
  await c.points("src/main.axv", []);
  await ready();
  assert.deepEqual(await c.finish(1), {
    output: run.stdout,
    error: run.stderr,
  });
});

test("private payloads stay hidden and disconnect cancels pending effects", async (t) => {
  const c = client(t, "protected"),
    ready = await c.start(false, {
      linesStartAt1: false,
      columnsStartAt1: false,
    });
  await c.points("src/main.axv", [11]);
  await ready();
  assert.equal((await c.event("stopped")).reason, "breakpoint");
  const top = (await c.stack())[0];
  assert.equal(top.line, 11);
  assert.equal(top.column, 4);
  assert.equal((await c.vars()).request, "<bank.request.Request>");
  await c.request("disconnect");
  await c.event("terminated");
  assert.equal((await c.closed)[0], 0);
  assert.ok(!JSON.stringify(c.history).includes("fixture-only"));
  assert.ok(!c.history.some((m) => m.event === "output"));
});

test("invalid saved source fails at launch", async (t) => {
  const c = client(t, "bank");
  writeFileSync(join(c.root, "src/main.axv"), "@");
  await c.request("initialize");
  const failure = await c.response(
    c.send("launch", { project: c.root }),
    false,
  );
  assert.match(failure.message, /src\/main.axv:1:1: error\[E1001\]/);
  assert.equal((await c.closed)[0], 0);
});
