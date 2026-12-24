# Proposal: settings-in-order

## Why

Each settings field applies when it loses the focus. The browser sent each change at once, also when the station had not answered the change before it. Two requests at the same time can arrive in the other order.

The station checks each change against its settings of that moment. So it refused a correct second change, for example a new maximum radius below the former minimum. A CI run on Windows showed this error two times (`E2E-07`, `d1.r_max_pct`). A tablet on a slow Wi-Fi network has the same conditions.

## What Changes

- The browser sends one settings change at a time. The next change waits for the answer to the change before it, also when it comes from a different form.
- A refused change does not stop the changes after it.

## Capabilities

### Modified Capabilities

- `settings`: FR-SET-001.

## Impact

- `web/src/api.ts` (`changeSettings`), and the nine forms that change the app settings. No change of the API.
