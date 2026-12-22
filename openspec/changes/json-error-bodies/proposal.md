# Proposal: json-error-bodies

## Why

FR-NET-008 asks for the body `{"error":{"code","message","details"}}` in each error answer. Only the answers for wrong input had it. An older handler gave a plain text for 404, 409, 500 and 503, and the router gave no body for 405. A `GET` of an API path that does not exist gave the page of the UI with the status 200.

## What Changes

- Each error answer has the JSON error body. A handler that gives only a text gets the code of its status.
- A path under `/api/` that the station does not have gets 404 `not_found`.
- The UI shows the message of the body for each request that it sends with `fetch`. The read of the current calibration sends the client token.

## Capabilities

### Modified Capabilities

- `network`: FR-NET-008.

## Impact

- Code: `main.rs` (`refusals_as_json`, `error_code`, `static_asset`), and six files of the UI. The texts and the statuses do not change.
- Documents: docs/17 §4.
