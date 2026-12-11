## Why

Code scanning (CodeQL, rule `rust/unsafe-deserialization`) reports 13 places where the station deserializes a request body with serde. Each place reads a typed struct or a `Value` that the core validator checks next, and serde_json has a nesting limit. The remaining risk is the size of the body. The station had no explicit size limit: it used the default limit of axum (2 MiB), which a dependency update can change without a test failure. A 413 answer also had a plain-text body, not the error body of docs/17.

The CodeQL query accepts only type barriers and modelled barriers, so a size check does not remove the alerts. This change makes the real defence explicit and tested. The owner then dismisses the alerts with this change as the reason.

## What Changes

- The router sets `DefaultBodyLimit::max(API_BODY_LIMIT)` (2 MiB) for all routes. The session file import keeps its own limit of 1 GiB.
- A 413 answer has the error body of docs/17 with the code `too_large`.
- NFR-SEC-003 gets the scenario "A body above the limit is refused".

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-security`: NFR-SEC-003 gets one scenario. The requirement text gets one sentence about the body limit.

## Impact

- `crates/oosst-station/src/main.rs`: `API_BODY_LIMIT`, `too_large_as_json`, two router layers.
- `crates/oosst-station/src/presets_api_tests.rs`: the test `nfr_sec_003_a_body_above_the_limit_is_refused_without_a_change`.
- `crates/oosst-station/Cargo.toml`: `tower` (util) as a dev-dependency, for a request without a socket.
- docs/17 §4: the body limit and the code `too_large`.
