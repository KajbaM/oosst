# Proposal: sound-settings

## Why

The Sound page kept a change of the microphone, the threshold, the refractory time or the A/V offset only in the browser while the capture was stopped. Only "Start capture" sent it. A camera session opens the microphone itself, so it opened the former microphone with the former values. A user could also not type a negative A/V offset, because the field took each partial text as a value.

## What Changes

- Without a running capture, the page stores each change at once with `PATCH /api/v1/settings/app`.
- The fields always show the values of the station, also when another client changes them.
- After a stop, `GET /api/v1/audio` reports the stored microphone, not the input of the capture that ended.
- The number fields keep a draft text during the typing and apply it at blur or Enter.

## Capabilities

### Modified Capabilities

- `shot-detection`: FR-SHOT-013.

## Impact

- `web`: `AudioSettings.tsx`, new component `DraftNumber.tsx`.
- `oosst-station`: `audio.rs` (`config.device_id` of the status).
