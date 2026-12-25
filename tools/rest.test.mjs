// RUNTIME-REST-013. Exercise a built command and real loopback sockets.
import assert from "node:assert/strict";
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { test } from "node:test";

const windows = process.platform === "win32";
const cli = resolve(process.env.AXIOVEN_BIN ?? join("target", process.env.AXIOVEN_PROFILE ?? "debug", windows ? "axioven.exe" : "axioven"));
const example = "examples/rest";
const json = { "Content-Type": "application/json" };
const task = { title: "Задача", done: false };
const command = (cwd, ...args) => execFileSync(cli, ["rest", ...args], { cwd, encoding: "utf8" });

function project(t) {
  const cwd = mkdtempSync(join(tmpdir(), "axioven-rest-"));
  t.after(() => rmSync(cwd, { force: true, recursive: true }));
  cpSync(example, cwd, { recursive: true });
  return cwd;
}

async function serve(cwd, run, ...options) {
  const child = spawn(cli, ["rest", "serve", "127.0.0.1:0", ...options], { cwd, stdio: ["ignore", "ignore", "pipe"] });
  const done = once(child, "exit");
  const guard = setTimeout(() => child.kill("SIGKILL"), 30000);
  const stderr = createInterface({ input: child.stderr });
  try {
    const { value } = await stderr[Symbol.asyncIterator]().next();
    assert.match(value, /^Listening on http:\/\/127\.0\.0\.1:\d+$/);
    const origin = value.slice("Listening on ".length);
    await run(async (path, method = "GET", data, headers = {}) => {
      const body = data instanceof FormData || typeof data === "string" ? data : JSON.stringify(data);
      return fetch(origin + path, { method, body, signal: AbortSignal.timeout(6000),
        headers: { ...(typeof body === "string" ? json : {}), ...headers } });
    });
  } finally {
    if (child.exitCode === null) child.kill("SIGINT");
    const result = await done;
    clearTimeout(guard);
    stderr.close();
    // Node terminates Windows processes directly when sending SIGINT.
    assert.deepEqual(result, windows ? [null, "SIGINT"] : [0, null]);
  }
}

async function result(response, status = 200) {
  assert.equal(response.status, status);
  const body = await response.json();
  assert.equal(body.status, "Accepted");
  return body.result;
}

test("resolve templates and signatures before opening a listener", t => {
  const cwd = project(t);
  assert.match(command(cwd, "check"), /REST routes checked/);
  for (const invalid of [
    '', 'route GET "/x" handles main', 'route GET "/x" handles Estimate',
    'route GET "/openapi.json" handles Permit\n    query client',
    'route GET "/x/{bad}" handles Permit', 'route GET "/x/{client}/{client}" handles Permit',
    'route GET "/x/{client}" handles Permit\n    query client',
    'route POST "/x" handles Estimate\n    file rate',
    'route POST "/x" handles Upload\n    file content\n    query content',
    'route GET "/x/{client}" handles Permit\nroute GET "/x/y" handles Estimate\n    query hours\n    query rate',
    'resource "/tasks" handles Estimate', 'resource "/tasks" handles SaveTask\nroute GET "/tasks" handles Permit\n    query client',
    'middleware Permit header "Authorization" as client\nresource "/tasks" handles SaveTask',
  ]) {
    writeFileSync(join(cwd, "rest.axv"), invalid);
    const r = spawnSync(cli, ["rest", "serve", "127.0.0.1:0"], { cwd, encoding: "utf8", timeout: 3000 });
    assert.ifError(r.error);
    assert.equal(r.status, 1, invalid);
    assert.match(r.stderr, /error\[E0001\].*rest.axv/);
    assert.doesNotMatch(r.stderr, /Listening/);
    assert.equal(r.stdout, "");
  }
});

test("CRUD, atomic patches, generated IDs, pagination and reopening SQLite", async t => {
  const cwd = project(t);
  const db = join(cwd, "tasks.sqlite");
  await serve(cwd, async call => {
    assert.deepEqual(await result(await call("/tasks")), []);
    for (const bad of [{ ...task, id: 33 }, { ...task, title: "" }, { ...task, done: 1 }, { ...task, extra: true }]) {
      assert.equal((await call("/tasks", "POST", bad)).status, 422);
    }
    const created = await call("/tasks", "POST", task);
    assert.equal(created.headers.get("location"), "/tasks/1");
    assert.deepEqual(await result(created, 201), { ...task, id: 1 });
    assert.equal((await call("/tasks/2", "PUT", task)).status, 404);
    assert.equal((await call("/tasks/1", "PUT", { done: true })).status, 422);
    for (const bad of [{}, { id: 2 }, { title: "", done: true }, { done: "true" }]) {
      assert.equal((await call("/tasks/1", "PATCH", bad)).status, 422);
    }
    assert.deepEqual(await result(await call("/tasks/1")), { ...task, id: 1 });
    assert.deepEqual(await result(await call("/tasks/1", "PUT", { title: "New", done: true })), { id: 1, title: "New", done: true });
    const patches = await Promise.all([call("/tasks/1", "PATCH", { title: "Last" }), call("/tasks/1", "PATCH", { done: false })]);
    assert.deepEqual(patches.map(r => r.status), [200, 200]);
    assert.deepEqual(await result(await call("/tasks/1")), { id: 1, title: "Last", done: false });
    await result(await call("/tasks", "POST", task), 201);
    assert.deepEqual(await result(await call("/tasks?limit=1&after=1")), [{ ...task, id: 2 }]);
    for (const query of ["limit=0", "limit=101", "after=-1", "other=x"]) {
      assert.equal((await call("/tasks?" + query)).status, 422);
    }
  }, "--database", db);
  await serve(cwd, async call => {
    assert.equal((await result(await call("/tasks"))).length, 2);
    const deleted = await call("/tasks/2", "DELETE");
    assert.equal(deleted.status, 204);
    assert.equal(await deleted.text(), "");
    assert.equal((await call("/tasks/2")).status, 404);
    assert.equal((await call("/tasks/2", "DELETE")).status, 404);
    assert.equal((await result(await call("/tasks", "POST", task), 201)).id, 3);
  }, "--database", db);
});

test("typed paths and query, wrong method, media, origin and size limits", () => serve(example, async call => {
  assert.equal(await result(await call("/estimate/%32?rate=30")), 60);
  assert.equal((await call("/estimate/3?rate=3074457345618258603")).status, 422);
  const maxCost = await call("/estimate/1?rate=9223372036854775807");
  assert.equal(maxCost.status, 200);
  assert.match(await maxCost.text(), /"result":9223372036854775807/);
  for (const suffix of ["0?rate=1", "1?rate=0", "2", "2?rate=2&hours=3", "no?rate=3", "2?rate=9223372036854775808"]) {
    assert.equal((await call("/estimate/" + suffix)).status, 422, suffix);
  }
  for (const suffix of ["2?rate=2&%72ate=3", "%2F?rate=1", "2?rate=%FF", "2?rate=%"]) {
    assert.equal((await call("/estimate/" + suffix)).status, 400, suffix);
  }
  const wrong = await call("/tasks/4", "POST", task);
  assert.equal(wrong.status, 405);
  assert.equal(wrong.headers.get("allow"), "GET, PUT, PATCH, DELETE");
  assert.equal((await call("/unknown")).status, 404);
  assert.equal((await call("/tasks", "POST", '{"title":"x","title":"y","done":true}')).status, 400);
  assert.equal((await call("/tasks", "POST", task, { "Content-Type": "text/plain" })).status, 415);
  assert.equal((await call("/tasks", "POST", task, { Origin: "https://example.org" })).status, 403);
  assert.equal((await call("/tasks", "POST", "x".repeat(65537))).status, 413);
  assert.deepEqual(await result(await call("/tasks")), []);
}));

test("custom routes combine disjoint path, query and JSON inputs", async t => {
  const cwd = project(t);
  writeFileSync(join(cwd, "rest.axv"), [
    'route PATCH "/tasks/{id}" handles SaveTask',
    '    query done',
    '    respond 202',
    'route DELETE "/clients/{client}" handles Permit',
    '    respond 204',
  ].join("\n"));
  await serve(cwd, async call => {
    const url = "/tasks/7?done=false";
    assert.deepEqual(await result(await call(url, "PATCH", { title: "Test" }), 202),
      { title: "Test", id: 7, done: false });
    for (const extra of [{ id: 8 }, { done: true }]) {
      assert.equal((await call(url, "PATCH", { title: "Test", ...extra })).status, 422);
    }
    assert.equal((await call("/tasks/7?done=0", "PATCH", { title: "Test" })).status, 422);
    assert.equal((await call("/clients/demo", "DELETE")).status, 204);
  });
});

test("multipart transmits exact binary bytes and refuses malformed data", () => serve(example, async call => {
  const data = new FormData();
  const bytes = Buffer.from([0, 0xff, 13, 10, 4, 0, 128]);
  data.set("label", "Отчёт");
  data.set("content", new Blob([bytes]), "file.bin");
  assert.equal(await result(await call("/uploads", "POST", data)), bytes.toString("base64"));
  data.append("label", "duplicate");
  assert.equal((await call("/uploads", "POST", data)).status, 400);
  data.set("label", "one");
  data.set("content", "plain");
  assert.equal((await call("/uploads", "POST", data)).status, 422);
  data.set("content", new Blob([Buffer.alloc(65536)]), "too-large.bin");
  assert.equal((await call("/uploads", "POST", data)).status, 413);
  assert.equal((await call("/uploads", "POST", task)).status, 415);
  assert.equal((await call("/uploads", "POST", "broken", { "Content-Type": "multipart/form-data; boundary=a" })).status, 400);
}));

test("middleware runs before persistence and OpenAPI describes actual bindings", async t => {
  const cwd = project(t);
  const file = join(cwd, "rest.axv");
  writeFileSync(file, 'middleware Permit header "X-Client" as client\n' + readFileSync(file, "utf8"));
  const doc = JSON.parse(command(cwd, "openapi"));
  assert.equal(doc.openapi, "3.1.0");
  assert.equal(doc.paths["/tasks"].post.responses[201].headers.Location.required, true);
  assert.equal(doc.paths["/tasks/{id}"].delete.responses[204].content, undefined);
  const patch = doc.paths["/tasks/{id}"].patch.requestBody.content["application/json"].schema;
  assert.equal(patch.minProperties, 1);
  assert.equal(patch.required, undefined);
  assert.equal(patch.properties.id, undefined);
  assert.equal(doc.paths["/uploads"].post.requestBody.content["multipart/form-data"].schema.properties.content.format, "binary");
  assert.deepEqual(doc.paths["/estimate/{hours}"].get.parameters.map(p => p.in), ["header", "path", "query"]);
  await serve(cwd, async call => {
    assert.deepEqual(await (await call("/openapi.json")).json(), doc);
    const headers = { "X-Client": "demo" };
    assert.equal((await call("/tasks", "POST", task)).status, 403);
    assert.equal((await call("/tasks", "POST", task, { "X-Client": "wrong" })).status, 403);
    assert.deepEqual(await result(await call("/tasks", "GET", undefined, headers)), []);
    assert.equal((await call("/tasks", "POST", task, headers)).status, 201);
    assert.equal((await call("/tasks/1", "DELETE")).status, 403);
    assert.equal((await call("/tasks/1", "GET", undefined, headers)).status, 200);
  });
});
