# Proposal: wizard-and-dialog-details

## Why

Four small defects confuse the user. (1) The calibration wizard keeps an error after a short network loss. (2) "Accept" is active for a result that the station refuses. (3) The notes, tags and conditions of the last session go into the next session. (4) Each loud sound without a session gives the message "Shot trigger rejected: No running session".

## What Changes

- The error of the wizard poll ends with the next correct answer.
- "Accept" is active only when the station accepts the result: an orientation with a proposal, a correct vertical check of the roll, a tap test inside the limit.
- The New session dialog starts with empty notes, tags and conditions.
- A sound without a session gives no message. The sound log still shows it. While a session waits for Start, the message stays.

## Capabilities

### Modified Capabilities

- `calibration`: FR-CAL-007.
- `sessions`: FR-SES-008.
- `ui-general`: FR-UI-004.

## Impact

- `web/src/CalibrationWizard.tsx`, `web/src/wizardAccept.ts` (new), `web/src/App.tsx`.
- The station does not change.
