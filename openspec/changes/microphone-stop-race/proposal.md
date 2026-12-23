# Proposal: microphone-stop-race

## Why

An independent review of `microphone-with-session` found four races of the microphone:

1. A session wants the microphone at the same time as the user stops the capture. The station could then open the microphone after the stop.
2. The supervisor decided to open the input, and then the user stopped the capture. The open did not look at the stop, so the microphone stayed open.
3. A start command failed during a session. The station then tried to open the microphone each second also after the end of the session.
4. The user started another input while the supervisor opened the old input again. The supervisor could then replace the new input with the old one, and the start command reported no error.

## What Changes

- A stop or a start of the user wins over each open that was decided before it.
- A failed start command does not change why the microphone is open.

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-009.

## Impact

- Station: `audio.rs`. No change of the API, the settings or the stored data.
