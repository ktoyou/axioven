import test from "node:test";
import assert from "node:assert/strict";
import { once } from "node:events";
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";

const profile = process.env.AXIOVEN_PROFILE === "release" ? "release" : "debug";
const cli = resolve("target", profile, "axioven");
const ledger = resolve("target", profile, "examples", "ledger");
const listen = "127.0.0.1:0";

async function serve(bin, args, cwd, run) {
  const child = spawn(bin, args, { cwd, stdio: ["ignore", "ignore", "pipe"] });
  const done = once(child, "exit");
  const lines = createInterface({ input: child.stderr });
  const guard = setTimeout(() => child.kill("SIGKILL"), 20000);
  try {
    const { value } = await lines[Symbol.asyncIterator]().next();
    assert.match(value ?? "", /^Listening on http:\/\/127\.0\.0\.1:\d+$/);
    const origin = value.slice("Listening on ".length);
    await run(async (path, body, headers = {}) => {
      const response = await fetch(origin + path, {
        signal: AbortSignal.timeout(5000),
        ...(body === undefined
          ? {}
          : {
              method: "POST",
              headers: { "content-type": "application/json", ...headers },
              body: JSON.stringify(body),
            }),
      });
      return [response.status, await response.json()];
    }, origin);
  } finally {
    if (child.exitCode === null) child.kill("SIGINT");
    const result = await done;
    clearTimeout(guard);
    lines.close();
    assert.deepEqual(result, [0, null], "server must drain on SIGINT");
  }
}

test("CLI checks every route before binding the socket", () => {
  for (const args of [
    [listen],
    [listen, "withdraw", "main"],
    ["0.0.0.0:0", "withdraw"],
    [listen, "withdraw", "withdraw"],
  ]) {
    const out = spawnSync(cli, ["serve", ...args], {
      cwd: "examples/bank",
      encoding: "utf8",
      timeout: 5000,
    });
    assert.equal(out.status, 1);
    assert.doesNotMatch(out.stderr, /Listening/);
    assert.match(out.stderr, /error\[/);
  }
});

test("served OpenAPI equals the CLI document and dispatches only selected operations", async () => {
  const cwd = "examples/verified";
  const names = ["bank.api.Transfer", "bank.api.Withdraw"];
  const expected = JSON.parse(
    execFileSync(cli, ["openapi", ...names], { cwd }),
  );
  await serve(cli, ["serve", listen, ...names], cwd, async (request) => {
    assert.deepEqual(await request("/openapi.json"), [200, expected]);
    const sender = { id: 1, balance: "10.50", reserve: "0.50" };
    const receiver = { id: 2, balance: "20", reserve: "0.00" };
    const amount = "10.00";
    const updated = { ...sender, balance: "0.50" };
    assert.deepEqual(
      await request("/bank.api.Withdraw", { account: sender, amount }),
      [200, { status: "Accepted", result: updated }],
    );
    assert.deepEqual(
      await request("/bank.api.Transfer", {
        sender,
        receiver,
        amount,
        receiverLimit: "30",
      }),
      [
        200,
        {
          status: "Accepted",
          result: {
            sender: updated,
            receiver: { ...receiver, balance: "30.00" },
          },
        },
      ],
    );
    assert.deepEqual(await request("/main", {}), [404, { status: "NotFound" }]);
    assert.deepEqual(
      await request("/bank.api.Withdraw", { account: sender, amount: "10.01" }),
      [422, { status: "InvalidInput" }],
    );
  });
});

test("two simultaneous HTTP transfers share one ledger and survive restart", async () => {
  const dir = mkdtempSync(join(tmpdir(), "axioven-http-"));
  const file = join(dir, "test.sqlite");
  const send = (request, amount) =>
    request("/transfers", { sender: 1, receiver: 2, amount });
  try {
    assert.equal(
      JSON.parse(execFileSync(ledger, ["init", file])).status,
      "Accepted",
    );
    await serve(ledger, ["serve", file, listen], dir, async (request) => {
      const [code, doc] = await request("/openapi.json");
      assert.equal(code, 200);
      const schema =
        doc.paths["/transfers"].post.requestBody.content["application/json"]
          .schema;
      assert.deepEqual(schema.required, ["amount", "receiver", "sender"]);
      assert.equal(schema.properties.receiver.type, "integer");
      const results = await Promise.all([
        send(request, "80.01"),
        send(request, "80.01"),
      ]);
      results.sort(([a], [b]) => a - b);
      assert.deepEqual(results[0], [
        200,
        {
          status: "Accepted",
          result: {
            sender: { id: 1, balance: "19.99" },
            receiver: { id: 2, balance: "90.01" },
          },
        },
      ]);
      assert.deepEqual(results[1], [
        409,
        { status: "Rejected", reason: "TransferError.InsufficientFunds" },
      ]);
      assert.deepEqual(
        await request("/transfers", {
          sender: 1,
          receiver: 2,
          amount: "1",
          limit: "999",
        }),
        [422, { status: "InvalidInput" }],
      );
    });
    await serve(ledger, ["serve", file, listen], dir, async (request) => {
      assert.equal((await send(request, "20"))[0], 409);
      const [code, reply] = await send(request, "19.99");
      assert.equal(code, 200);
      assert.equal(reply.result.sender.balance, "0.00");
      assert.equal(reply.result.receiver.balance, "110.00");
    });
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("HTTP traceparent links the host and enqueue without recording the request", async () => {
  const dir = mkdtempSync(join(tmpdir(), "axioven-trace-"));
  const file = join(dir, "test.sqlite");
  try {
    execFileSync(ledger, ["init", file]);
    await serve(ledger, ["serve", file, listen], dir, async (_, origin) => {
      const trace = "4bf92f3577b34da6a3ce929d0e0e4736";
      const post = (parent) =>
        fetch(origin + "/transfers", {
          method: "POST",
          headers: { "content-type": "application/json", traceparent: parent },
          body: '{"sender":1,"receiver":2,"amount":"4.04"}',
        });
      const res = await post("00-" + trace + "-00f067aa0ba902b7-01");
      assert.equal(res.status, 200);
      const child = res.headers.get("traceparent").split("-");
      assert.equal(child[1], trace);
      const spans = JSON.parse(execFileSync(ledger, ["trace", file, trace]));
      assert.equal(spans.length, 2);
      assert.equal(spans.find((s) => s.name === "Transfer").spanId, child[2]);
      assert.equal(
        spans.find((s) => s.name === "outbox.enqueue").parentId,
        child[2],
      );
      assert.doesNotMatch(JSON.stringify(spans), /amount|balance|4\.04/);
      const fresh = await post("invalid");
      assert.match(
        fresh.headers.get("traceparent"),
        /^00-[0-9a-f]{32}-[0-9a-f]{16}-01$/,
      );
    });
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("discarded HTTP receipt replays across restart and conflicts do not debit", async () => {
  const dir = mkdtempSync(join(tmpdir(), "axioven-replay-"));
  const file = join(dir, "test.sqlite");
  const body = { sender: 1, receiver: 2, amount: "80.01" };
  const key = { "Idempotency-Key": "send-1" };
  try {
    execFileSync(ledger, ["init", file]);
    await serve(
      ledger,
      ["serve", file, listen],
      dir,
      async (request, origin) => {
        const [, doc] = await request("/openapi.json");
        assert.equal(
          doc.paths["/transfers"].post.parameters[0].name,
          "Idempotency-Key",
        );
        for (const invalid of ["", "x y", "x".repeat(129), "one,two"]) {
          assert.equal(
            (
              await request("/transfers", body, { "Idempotency-Key": invalid })
            )[0],
            400,
          );
        }
        const result = await fetch(origin + "/transfers", {
          method: "POST",
          headers: { "Content-Type": "application/json", ...key },
          body: JSON.stringify(body),
        });
        assert.equal(result.status, 200);
        await result.body.cancel();
      },
    );
    await serve(ledger, ["serve", file, listen], dir, async (request) => {
      const [code, replay] = await request("/transfers", body, key);
      assert.equal(code, 200);
      assert.equal(replay.result.sender.balance, "19.99");
      assert.deepEqual(
        await request("/transfers", { ...body, amount: "0.01" }, key),
        [409, { status: "KeyConflict" }],
      );
      assert.equal(
        (await request("/transfers", { ...body, amount: "19.99" }))[1].result
          .sender.balance,
        "0.00",
      );
    });
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
