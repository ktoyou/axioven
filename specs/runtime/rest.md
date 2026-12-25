# RUNTIME-REST-013 · Local REST services · 1.3 · Draft

Provide opt-in rest check, rest openapi and rest serve commands. Check a bounded root rest.axv against public pure contracts before binding. Keep the 1.x language, web, POST application and RPC profiles intact. Use the existing loopback HTTP limits, JSON outcomes and error redaction. Reject untrusted Host and cross-origin browser requests.

Resolve GET, POST, PUT, PATCH and DELETE by method and complete template. Reject overlapping paths, duplicate input sources and unsupported types. Convert scalar path and query arguments exactly. Decode closed JSON objects or explicitly declared multipart data with bounded binary file inputs. Run ordered header middleware before entering a handler or accessing a collection. Denial prevents effects.

A resource exposes collection GET and POST and member GET, PUT, PATCH and DELETE. Allocate positive stable ids. Store only contract-accepted records with unchanged id. Apply a nonempty shallow patch and check the whole candidate in one transaction. Reject unknown fields and client-supplied ids. Provide ordered bounded pagination, Location on creation, empty deletion responses, 404 for missing records and Allow on 405. Default to private memory. Support an explicit SQLite file.

Acceptance requires real socket tests for CRUD, rollback, persistence, invalid bindings, malformed and conflicting inputs, media and size limits, middleware refusal, binary uploads, method selection and parity of generated OpenAPI 3.1 with the served document. No remote access, user authentication, migrations or filesystem uploads in this profile.
