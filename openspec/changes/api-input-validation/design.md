# Design: api-input-validation

## Context

serde reads a struct from a JSON array: each element is one field, and a missing element gets its default value. `deny_unknown_fields` does not prevent this. So `[]` was a valid body for each type that has only default values.

## Decisions

1. **One check for all routes.** A layer of the router reads the body and refuses it when its first character is not `{`. A check in each handler would be missing in the next new handler. The layer runs after the permission check, so a client without a role cannot make the station read a body.
2. **An empty body passes.** Some routes have an optional body. The handler decides.
3. **The session file import is the only exception.** Its body is a file of up to 1 GiB, not JSON.
4. **The answer layer converts plain text.** The older handlers answer 400 with plain text. The layer that already converted 413 and 422 now also converts 400 and 415. The settings error `{"errors": […]}` is JSON and does not change.
5. **The test reads the router source.** axum has no list of its routes. The test fails when it finds fewer than 50 routes, so a change of the source layout cannot make it empty.

## Risks

- The layer copies a body of up to 2 MiB. The handlers read the complete body before, so the memory use does not change.
- Plain text answers with 404, 409 and 5xx stay. They are not refused inputs (NFR-SEC-003). A later change can convert them.
