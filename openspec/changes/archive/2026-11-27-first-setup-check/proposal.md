# Proposal

## Why

NFR-USA-001 (a first-time user completes the hardware setup and the calibration with the wizards in 20 minutes or less, without external documentation) kept the migration placeholder scenario. Only a person can check it, so it belongs in the release checklist.

## What Changes

- `RELEASING.md` has the manual check "First setup (NFR-USA-001)": a new user connects the devices and completes the calibration wizard with the in-app texts only; 20 minutes or less passes, and the steps with a stop of more than 1 minute are noted.
- NFR-USA-001 gets a concrete scenario that names the check. The placeholder limit goes from 8 to 7.
- Existing tests get the ids of the requirements they verify (FR-DET-014, FR-LIVE-008, NFR-ACC-007, NFR-LAT-006, NFR-REL-006, NFR-USA-004), and a new e2e test covers FR-LIVE-008.

## Capabilities

### Modified Capabilities

- `nfr-usability`: NFR-USA-001.

## Impact

`RELEASING.md`, `xtask/src/placeholders.rs`; test names only in the other files; new `web/e2e/onTarget.spec.ts`.
