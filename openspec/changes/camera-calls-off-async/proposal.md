# Proposal: camera-calls-off-async

## Why

The station called the camera driver directly in the handlers of the API requests. The async runtime has 4 workers. A camera can need some seconds for an answer: a USB camera of the project needed up to 5 s for each control. While 4 or more of these requests waited, the station did not answer any other request, and the live streams of all clients stopped. A test with a simulated camera of 1.5 s shows it: another request waited 1.35 s. This breaks the architecture rule A4.

## What Changes

- The camera list, the selection, the modes, the controls, the target check, the scale lock and the manual camera shot run on blocking threads.
- A selection, a control change and a scale lock run in their own task, as a mode change does. The station stores them also when the client leaves early.
- The simulated camera can answer slowly (`camera.answer_ms`).

## Capabilities

### Modified Capabilities

- `nfr-reliability`: NFR-REL-008 (new).

## Impact

- `crates/oosst-station/src/main.rs`, `src/session_api.rs`, `src/sim/mod.rs`, `src/camera/devices.rs`, `src/camera/platform.rs`.
- `crates/oosst-core/src/simulator/scenario.rs`: one optional field. The other scenarios do not change.
- Docs: `docs/design/14` §8.1, `docs/design/19` §4.4.
