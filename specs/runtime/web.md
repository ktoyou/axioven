# RUNTIME-WEB-012 · Browser routes and authentication · 1.2 · Draft

## Purpose and terms

The owner requested declarative cookie, redirect, authentication, authorization, CORS and CSRF support. A route binds an HTTP method and literal path to a checked operation or a host action. A principal is a verified local user and role. A session is an expiring association between that principal and a random browser credential. The following file format and policy defaults are proposed for owner review under [1.x compatibility](../1.0/compatibility.md).

## Semantics

* Opt in with `axioven web check` or `axioven web serve IP:PORT [--users FILE]`. Resolve the project and root `web.axv` before listening. Reuse the bounded [HTTP host](http.md) and [pure operation boundary](application.md). Existing commands and RPC stay unchanged. Reject duplicate routes, ambiguous actions, untrusted identity bindings, unsupported shapes, effects and missing handlers.
* Support GET, POST, PUT, PATCH and DELETE. Expose typed data from query or body and explicitly selected ordinary cookies and application headers. Permit success status selection, application headers, setting and expiring ordinary cookies, and same-origin literal redirects. Reject network paths such as `//host`, dot segments, injected headers and access to the session credential. Apply effects only after success.
* Verify local passwords using a salted password KDF. Return 401 for invalid credentials and 403 for blocked or policy-denied users. Never pass passwords, password verifiers or session credentials into contracts, diagnostics or traces. Issue a new unpredictable Secure, HttpOnly, SameSite=Lax, host-only session cookie on successful login. Rotate a presented session. Check expiry, identity and role before dispatch. Revoke on logout and expire the cookie. Reject client attempts to supply a trusted identity.
* Require an exact approved Origin on unsafe requests, including login. Require a session-bound CSRF token for authenticated mutations. Default to same-origin access. Only explicit origins get credentialed CORS and method/header-checked preflight. Unknown origins, duplicate security fields and missing CSRF tokens must fail closed.

## Example and acceptance

See [web.axv](../../examples/web/web.axv). A valid POST /login sets a cookie and returns 303 to /dashboard. Following the redirect as the same user succeeds. A guest receives a login redirect or 401. Wrong passwords, denied policy, missing CSRF, expired credentials and replay after logout produce no protected result. Existing JSON hosts must keep passing their tests. Exercise real CLI sockets, browser form and JSON input, cookie rotation and revocation, rejection before binding, CORS, invalid redirects, isolation and expiry. See [integration checks](../../tools/web.test.mjs) and [session tests](../../crates/axioven-http/src/web/session.rs).

## Limits

Local HTTP/1.1 only. One process owns bounded volatile sessions and loads a private credential snapshot at startup. No remote deployment, external identity provider or JWT requirement. Verification of pure operations does not prove browser behavior, storage or cryptography.
