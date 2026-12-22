# Proposal: method-live-result

## Why

FR-DET-014 asks for a live result of each detector: centre, radius, confidence and time. The page showed only the time and the counters. A user who tunes the detection could not see which detector is wrong, for example when D1 and D2 give a different centre.

## What Changes

- The fused detector keeps the newest result of each method and its age in detector calls.
- The camera performance endpoint reports it as `detection.methods.<id>.last`.
- The Detection cost table shows the centre, the radius and the confidence of each method.
- A new browser test for the rejection rates by reason.

## Capabilities

### Modified Capabilities

- `detection`: FR-DET-014.

## Impact

- `crates/oosst-core/src/vision/fusion.rs`, `crates/oosst-station/src/camera.rs`, `web/src/DetectionSettings.tsx`.
- The new field is an addition to the endpoint. The detection result does not change.
