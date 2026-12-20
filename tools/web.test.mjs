// RUNTIME-WEB-012. Real CLI, real loopback, disposable credentials.
import assert from "node:assert/strict";
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { once } from "node:events";
import { appendFileSync, cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { test } from "node:test";

const cli = resolve(process.env.AXIOVEN_BIN ?? join("target", process.env.AXIOVEN_PROFILE ?? "debug", "axioven"));
const password = randomBytes(24).toString("base64url");
const address = "127.0.0.1:0";
const example = "examples/web";
const cors = "http://localhost:5173";

function project(t) {
  const cwd = mkdtempSync(join(tmpdir(), "axioven-web-"));
  t.after(() => rmSync(cwd, { force: true, recursive: true }));
  cpSync(example, cwd, { recursive: true, filter: path => !path.endsWith("/target") });
  return cwd;
}

function record(name, role, ...options) {
  const text = execFileSync(cli, ["web", "user", name, role, ...options], { input: password + "\n", encoding: "utf8" });
  assert(!text.includes(password));
  return text;
}

function rejected(cwd, args, input) {
  const result = spawnSync(cli, ["web", ...args], { cwd, input, encoding: "utf8", timeout: 5000 });
  assert.ifError(result.error);
  assert.equal(result.status, 1);
  assert.equal(result.stdout, "");
  assert.match(result.stderr, /error\[E0001\]/);
  assert(!result.stderr.includes(password));
  assert.doesNotMatch(result.stderr, /Listening/);
}

async function serve(cwd, args, run) {
  const child = spawn(cli, ["web", "serve", address, ...args], { cwd, stdio: ["ignore", "ignore", "pipe"] });
  const done = once(child, "exit");
  const guard = setTimeout(() => child.kill("SIGKILL"), 45000);
  const stderr = createInterface({ input: child.stderr });
  try {
    const { value } = await stderr[Symbol.asyncIterator]().next();
    assert.match(value, /^Listening on http:\/\/127\.0\.0\.1:\d+$/);
    const origin = value.slice("Listening on ".length);
    await run((path, method = "GET", headers = {}, body) => fetch(origin + path, {
      method, redirect: "manual", signal: AbortSignal.timeout(8000), headers, body,
    }), origin);
  } finally {
    if (child.exitCode === null) child.kill("SIGINT");
    const result = await done;
    clearTimeout(guard);
    stderr.close();
    assert.deepEqual(result, [0, null]);
  }
}

test("validate routes, trusted bindings and account records before listening", t => {
  const cwd = project(t);
  const file = join(cwd, "web.axv");
  assert.match(execFileSync(cli, ["web", "check"], { cwd, encoding: "utf8" }), /routes checked/);
  rejected(cwd, ["user", "amy", "member"], "too short");
  rejected(cwd, ["serve", address]);
  const first = record("amy", "member");
  assert.notEqual(first, record("amy", "member"));
  writeFileSync(join(cwd, "users"), first + first, { mode: 0o600 });
  rejected(cwd, ["serve", address, "--users", "users"]);
  writeFileSync(join(cwd, "users"), password);
  rejected(cwd, ["serve", address, "--users", "users"]);
  for (const bad of [
    'route GET "/x"\n    handles main',
    'route GET "/x"\n    handles Dashboard',
    'route GET "/x"\n    requires authenticated user\n    handles Dashboard\n    read cookie "role" as user',
    'route GET "/x"\n    handles Theme\n    read cookie "__Host-axioven" as choice',
    'route GET "/x"\n    handles Theme\n    read header "Cookie" as choice',
    'route POST "/x"\n    set cookie "__Host-axioven" to "bad"\n    respond 204',
    'route GET "/x"\n    respond 200\n    set header "Location" to "/x"',
    'route GET "/x"\n    respond 200\nroute GET "/x"\n    respond 204',
    'route POST "/x"\n    handles Login\n    create session for 0 seconds',
    'route POST "/x"\n    handles Login\n    create session for 1 days\n    redirect to "/echo" status 307',
    'route POST "/x"\n    revoke current session',
    'route GET "/x"\n    requires authenticated user\n    authorize Dashboard\n    respond 204',
    'allow origin "*"\nroute GET "/x"\n    respond 200',
    'route GET "/csrf"\n    respond 200',
    ...["//evil.test", "/../admin", "/%2fother", "/\\other", "https://evil.test"].map(p =>
      'route GET "/x"\n    redirect to "' + p + '" status 302'),
  ]) {
    writeFileSync(file, bad);
    rejected(cwd, ["check"]);
  }
  rejected(cwd, ["serve", address]);
});

test("form login, JSON login, identity, CSRF, cookie effects, rotation and logout", async t => {
  const cwd = project(t);
  writeFileSync(join(cwd, "users"), record("amy", "member") + record("bob", "admin") +
    record("disabled", "member", "--blocked"), { mode: 0o600 });
  writeFileSync(join(cwd, "specs/admin.spec.axv"), '\nspec fn IsAdmin(role: String) -> Bool {\n    ensures result == (role == "admin");\n    effects [];\n}\n');
  appendFileSync(join(cwd, "src/main.axv"), '\nimplement IsAdmin(role: String) -> Bool {\n    return role == "admin";\n}\n');
  appendFileSync(join(cwd, "web.axv"), '\nroute PATCH "/policy"\n    requires authenticated user\n    authorize IsAdmin\n    handles Dashboard\n');
  await serve(cwd, ["--users", "users"], async (send, origin) => {
    const json = { origin, "content-type": "application/json" };
    const credentials = (username, pw = password) => JSON.stringify({ username, password: pw });
    const guest = await send("/dashboard");
    assert.equal((await send("/dashboard", "GET", { origin: "null" })).status, 403);
    assert.equal(guest.status, 303);
    assert.equal(guest.headers.get("location"), "/login");
    assert.equal((await send("/admin")).status, 401);
    assert.equal((await send("/csrf")).status, 401);
    assert.match(await (await send("/login")).text(), /type="password"/);
    for (const [headers, body, status] of [
      [{}, credentials("amy"), 403],
      [{ ...json, origin: "https://untrusted.invalid" }, credentials("amy"), 403],
      [json, credentials("unknown"), 401],
      [json, credentials("amy", "wrong"), 401],
      [json, credentials("disabled"), 403],
      [json, '{"username":"a","username":"b","password":"ignored"}', 400],
      [{ origin, "content-type": "application/x-www-form-urlencoded" }, "username=a&username=b", 400],
    ]) {
      const bad = await send("/login", "POST", headers, body);
      assert.equal(bad.status, status);
      assert.equal(bad.headers.get("set-cookie"), null);
      assert.equal(bad.headers.get("location"), null);
      assert(!(await bad.text()).includes(password));
    }
    const form = await send("/login", "POST", { origin }, new URLSearchParams({ username: "amy", password }));
    assert.equal(form.status, 303);
    assert.equal(form.headers.get("location"), "/dashboard");
    const line = form.headers.get("set-cookie");
    assert.match(line, /^__Host-axioven=[a-f0-9]{64}; Path=\/; Secure; HttpOnly; SameSite=Lax; Max-Age=604800$/);
    const cookie = line.split(";")[0];
    const dashboard = await send("/dashboard", "GET", { cookie });
    assert.equal(dashboard.headers.get("cache-control"), "no-store");
    assert.equal((await dashboard.json()).result, "amy");
    assert.equal((await send("/admin", "GET", { cookie })).status, 403);
    assert.equal((await send("/dashboard", "GET", { cookie: cookie + "; " + cookie })).status, 400);
    const { csrf } = await (await send("/csrf", "GET", { cookie })).json();
    const secure = { ...json, cookie, "x-csrf-token": csrf };
    assert.equal((await send("/logout", "POST", { ...json, cookie }, "{}")).status, 403);
    assert.equal((await send("/policy", "PATCH", secure, "{}")).status, 403);
    const cross = await send("/logout", "POST", { ...secure, origin: "https://denied.invalid" }, "{}");
    assert.equal(cross.status, 403);
    assert.equal(cross.headers.get("access-control-allow-origin"), null);
    assert.equal((await send("/logout", "POST", secure, JSON.stringify({ csrf }))).status, 403);
    const theme = await send("/preferences", "POST", secure, '{"choice":"dark"}');
    assert.equal(theme.status, 204);
    assert.match(theme.headers.get("set-cookie"), /^theme=dark; Path=\/; Secure; HttpOnly; SameSite=Lax$/);
    const current = await send("/preferences", "GET", { cookie: cookie + "; theme=dark" });
    assert.equal((await current.json()).result, "dark");
    const rejectedTheme = await send("/preferences", "POST", secure, '{"choice":"red"}');
    assert.equal(rejectedTheme.status, 422);
    assert.equal(rejectedTheme.headers.get("set-cookie"), null);
    assert.match((await send("/preferences", "DELETE", secure)).headers.get("set-cookie"), /theme=;.*Max-Age=0/);
    const rotated = await send("/login", "POST", { ...json, cookie }, credentials("bob"));
    assert.equal(rotated.status, 303);
    const next = rotated.headers.get("set-cookie").split(";")[0];
    assert.notEqual(next, cookie);
    assert.equal((await send("/csrf", "GET", { cookie })).status, 401);
    assert.equal((await send("/logout", "POST", { ...secure, cookie: next })).status, 403);
    assert.equal((await (await send("/admin", "GET", { cookie: next })).json()).result, "bob");
    const html = await (await send("/sign-out", "GET", { cookie: next })).text();
    const token = html.match(/name="csrf" value="([a-f0-9]{64})"/)[1];
    const admin = { ...json, cookie: next, "x-csrf-token": token };
    for (const body of ['{"user":"amy"}', '{"role":"member"}', '{"blocked":false}']) {
      assert.equal((await send("/policy", "PATCH", admin, body)).status, 422);
    }
    assert.equal((await (await send("/policy", "PATCH", admin, "{}")).json()).result, "bob");
    const out = await send("/logout", "POST", { origin, cookie: next }, new URLSearchParams({ csrf: token }));
    assert.equal(out.status, 303);
    assert.equal(out.headers.get("location"), "/login");
    assert.match(out.headers.get("set-cookie"), /Max-Age=0/);
    assert.equal((await send("/admin", "GET", { cookie: next })).status, 401);
  });
});

test("exact CORS, preflight, methods, headers, query, redirects and no implicit operations", async t => {
  const cwd = project(t);
  writeFileSync(join(cwd, "web.axv"), [
    'allow origin "' + cors + '"',
    'route GET "/q"', '    read query "theme" as choice', '    handles Theme',
    'route PUT "/theme"', '    read header "X-Theme" as choice', '    handles Theme',
    '    set header "X-Mode" to "saved"', '    respond 201',
    'route GET "/gone"', '    respond 410',
    'route POST "/remember"', '    set cookie "seen" to "yes"', '    respond 204',
    ...[301, 302, 303, 307, 308].flatMap(n => ['route GET "/r' + n + '"', '    redirect to "/q" status ' + n]),
  ].join("\n"));
  await serve(cwd, [], async (send, origin) => {
    assert.equal((await send("/Theme")).status, 404);
    assert.equal((await send("/gone")).status, 410);
    assert.match((await send("/remember", "POST", { origin })).headers.get("set-cookie"), /^seen=yes;/);
    assert.equal((await send("/theme", "PUT", { origin, "x-theme": "dark", "content-type": "application/json" }, '{"choice":"light"}')).status, 422);
    assert.equal((await send("/theme", "PUT", { origin }, "x".repeat(65537))).status, 413);
    assert.equal((await send("/q?theme=light&theme=dark")).status, 400);
    assert.equal((await send("/q?theme=dark", "GET", { origin: cors + ".invalid" })).status, 403);
    const actual = await send("/q?theme=dark", "GET", { origin: cors });
    assert.equal((await actual.json()).result, "dark");
    assert.equal(actual.headers.get("access-control-allow-origin"), cors);
    assert.equal(actual.headers.get("access-control-allow-credentials"), "true");
    const pre = { origin: cors, "access-control-request-method": "PUT", "access-control-request-headers": "X-Theme" };
    assert.equal((await send("/theme", "OPTIONS", pre)).status, 204);
    assert.equal((await send("/theme", "OPTIONS", { ...pre, "access-control-request-method": "DELETE" })).status, 403);
    assert.equal((await send("/theme", "OPTIONS", { ...pre, "access-control-request-headers": "Authorization" })).status, 403);
    const wrong = await send("/theme");
    assert.equal(wrong.status, 405);
    assert.equal(wrong.headers.get("allow"), "PUT");
    const changed = await send("/theme", "PUT", { origin, "x-theme": "light" });
    assert.equal(changed.status, 201);
    assert.equal(changed.headers.get("x-mode"), "saved");
    assert.equal(changed.headers.get("access-control-expose-headers"), "x-mode");
    assert.equal((await changed.json()).result, "light");
    for (const n of [301, 302, 303, 307, 308]) {
      const r = await send("/r" + n);
      assert.equal(r.status, n);
      assert.equal(r.headers.get("location"), "/q");
    }
  });
});
