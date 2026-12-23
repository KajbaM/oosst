# Proposal: readiness-device-error

## Why

When Windows blocks the microphone, the station knows the reason and the audio status has the text. The readiness checklist showed only "The microphone does not deliver sound yet." The user did not see that a privacy setting is the cause (NFR-USA-005). A test in the Windows 11 VM with the real privacy switch found this.

## What Changes

- The camera item and the microphone item of `GET /api/v1/readiness` have the field `error`: the reason why a connected device gives no data.
- A microphone with an error is `fail`, not `warn`. So the Live view shows the banner line.
- The checklist and the banner line show the reason. A device that is not connected keeps the text "Connect it again".

## Capabilities

### Modified Capabilities

- `profiles`: FR-PRO-003.

## Impact

- Station: `readiness_api.rs`. Web: `readiness.ts`, `i18n.ts`.
- The API gets one new field. No field goes away.
