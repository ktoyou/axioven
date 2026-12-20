# Web routes, cookies and login

Axioven 1.2 includes a local browser host. Start in the extracted [release archive](installation.md) with Python 3 and a browser. Use a disposable password of at least 12 UTF-8 bytes.

```sh
cd examples/web
../../bin/axioven web check
../../bin/axioven test
users=$(mktemp)
python3 -c 'import getpass; print(getpass.getpass("Local password: "))' |
  ../../bin/axioven web user alice member > "$users"
../../bin/axioven web serve 127.0.0.1:8080 --users "$users"
```

Open [the dashboard](http://localhost:8080/dashboard) in a browser with localhost Secure cookie support. Use the same hostname throughout the session. A guest lands on the login form. Enter `alice` and your local password. The dashboard should return an accepted JSON result containing `alice`. [The admin route](http://localhost:8080/admin) returns 403 for this member. Open [the sign-out form](http://localhost:8080/sign-out), submit it and revisit the dashboard. Stop the process with Ctrl-C and remove the temporary file with `rm -- "$users"`.

From a source checkout, first run `cargo build --locked -p axioven-cli` at the repository root and use `../../target/debug/axioven` in place of `../../bin/axioven` inside examples/web.

## What runs where

[The human requirements](../../examples/web/specs/login.spec.md) describe the experience. The [Login contract](../../examples/web/specs/login.spec.axv) and [implementation](../../examples/web/src/main.axv) decide if a verified account may enter. [web.axv](../../examples/web/web.axv) at the project root describes HTTP effects.

```text
route POST "/login"
    handles Login
    create session for 7 days
    redirect to "/dashboard" status 303

route GET "/dashboard"
    requires authenticated user
    otherwise redirect to "/login"
    handles Dashboard
```

The login endpoint accepts exactly `username` and `password` as JSON strings or URL-encoded form fields. The host checks the password, then calls the Boolean policy with only declared identity fields. Wrong credentials return 401. A blocked account, false policy or policy rejection returns 403. Neither failure creates or rotates a session. A successful response sets `__Host-axioven` with Path=/, Secure, HttpOnly, SameSite=Lax and Max-Age. A new login rotates the presented session. Logout revokes it and sets Max-Age=0.

A normal form submission follows the [303 redirect](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Status/303) with GET. A JavaScript fetch follows it within the request. Use the router or submit a form for top-level navigation.

The route file is read by `web check` and `web serve`. The latter checks all bindings before listening. The regular checker, formatter, translation, MCP, OpenAPI and verifier operate on sources under specs and src. Use `web check` in CI alongside them. Z3 proves the Boolean Login guarantee. The example's string operations and HTTP effects rely on runtime checks and tests.

## Route reference

Start each route in column one. Indent its clauses. Use one clause per line and double quotes for ASCII literals without spaces. Blank lines and lines beginning with `#` are ignored. Routes accept GET, POST, PUT, PATCH and DELETE. Paths are literal, absolute and local. Use letters, digits, dot, underscore and hyphen in each segment. Empty segments and dot segments are invalid. The root path is allowed. The host reserves /csrf and /openapi.json.

| Clause | Effect |
| --- | --- |
| `handles Theme` | Bind a checked public, pure operation. Return its standard JSON reply by default. |
| `requires authenticated user` | Require a live session. Without one return 401. |
| `requires role "admin"` | Require a live session and an exact role. A different role returns 403. |
| `authorize CanRead` | Additionally require a Boolean identity policy on an authenticated route. |
| `otherwise redirect to "/login"` | Send a guest to a fixed local path with 303. An authenticated denial still returns 403. |
| `create session for 7 days` | Treat a POST as login. A Boolean handler is mandatory. Use seconds, minutes, hours or days from one second to 31 days. |
| `revoke current session` | End the session on authenticated POST. No handler is needed. |
| `login form "/login"` or `logout form "/logout"` | Render a GET form targeting the matching POST. The logout form requires authentication and includes a CSRF token. |
| `read cookie "theme" as choice` | Supply one ordinary cookie to a String parameter. The host reserves double-underscore names. |
| `read query "theme" as choice` | Bind a query field to a String parameter. Extra query fields fail. |
| `read header "X-Theme" as choice` | Bind a single application header to a String parameter. |
| `set header "X-Mode" to "saved"` | Add a literal application response header and expose it to approved origins. |
| `set cookie "theme" to result` | Store the successful String result as a secure, HttpOnly, SameSite=Lax browser-session cookie. A quoted literal also works. |
| `delete cookie "theme"` | Expire the named cookie at the root path. |
| `respond 204` | Select a 2xx response. A standalone route can also return a 4xx or 5xx status. |
| `redirect to "/dashboard" status 303` | Select 301, 302, 303, 307 or 308. Login and logout only allow 303. |

Application headers use the X- prefix. Forwarding, CSRF, frame, content-type protection and real-IP headers are reserved. Cookie values permit up to 2048 ASCII letters, digits or characters from `._-~`. Cookie changes require a non-GET route. Failed contracts do not apply response effects.

The host injects declared `user: String`, `role: String` and `blocked: Bool` from the account. These names are reserved. Login and authorization policies can request only these fields. Ordinary handlers can combine trusted fields with explicitly bound request inputs and the remaining [JSON body fields](application.md#call-a-contract). Form fields are strings. GET has no body. Duplicate keys, conflicting sources and attempts to supply a principal fail.

## Browser requests

While signed in, run this code on the dashboard origin to change a preference.

```js
const { csrf } = await (await fetch("/csrf")).json()
const saved = await fetch("/preferences", {
  method: "POST",
  headers: { "Content-Type": "application/json", "X-CSRF-Token": csrf },
  body: JSON.stringify({ choice: "dark" })
})
console.log(saved.status) // 204
console.log(await (await fetch("/preferences")).json()) // result is dark
```

Unsafe requests require the exact Origin, including login. Authenticated mutations additionally require a session-bound token in either X-CSRF-Token or the csrf body field. Refresh the token after signing in again. Duplicate token sources are refused. GET /csrf requires a valid session. The browser manages the [HttpOnly cookie](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Set-Cookie).

For a separate trusted local UI, put `allow origin "http://localhost:5173"` before all routes and use `credentials: "include"` in fetch. Origins are exact, without a trailing slash. HTTPS origins and local HTTP origins are accepted. The host handles OPTIONS for registered methods and approved request headers. Every allowed origin gains credentialed access, including the ability to read CSRF tokens. SameSite and other browser cookie rules still apply. Use the same site for the UI and API.

## Credentials and deployment limits

* `web user NAME ROLE [--blocked]` reads a single password from piped stdin and emits one private JSON line. Use 12–1024 bytes. Append a separate line per unique name. Keep the file outside the repository with owner-only permissions. Each record uses a random 16-byte salt and [PBKDF2-HMAC-SHA256 with 600,000 iterations](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html#pbkdf2). The active account snapshot changes on restart.
* The server holds up to 4096 unexpired sessions, keyed by digests of random 32-byte credentials. A full table returns 503 for a new session. Restarting signs everyone out. An already authorized request can finish after revocation.
* Use a trusted machine and disposable data. Cookies share a hostname across ports. Do not run unrelated untrusted services on the same host. The listener only accepts numeric loopback addresses. There is no built-in TLS, persistent session store, login rate limiter, JWT or external identity provider. Never publish this listener through a public proxy.
* Both web.axv and the user file have a 1 MiB limit. Use at most 256 routes and 4096 bytes per line in web.axv. Request bodies share the 64 KiB application limit. See [RUNTIME-WEB-012](../../specs/runtime/web.md) and [the integration tests](../../tools/web.test.mjs).
