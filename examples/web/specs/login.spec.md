# Sign in to the dashboard

## Purpose

Let a registered user open their own dashboard.

## Behavior

After sign-in the browser opens the dashboard. Signing out ends the current session.

## Logic

The host verifies the password. Login checks whether the account is blocked.
Only a successful decision can create a seven-day session. The dashboard reads
the user name from the session. Only an administrator can visit /admin.

## Acceptance criteria

- Invalid credentials return 401. A blocked account returns 403.
- Neither failure creates a session.
- A successful login returns 303 and a Secure, HttpOnly, SameSite=Lax cookie.
- A signed-out visitor to /dashboard returns to /login.
