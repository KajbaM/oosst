# Proposal: wizard-other-changes

## Why

The wizard keeps the calibration parameters of its start. An accepted step stored all of them. A zero change, a new scale or another version that a client stored while the wizard ran was then reversed without a message (AGENTS.md A10).

## What Changes

- An accepted step changes only its own value in the current parameters.
- The station refuses a zero change with 409 while the zeroing step is active or comes later in the wizard. This step adds its result to the zero of the wizard start, so the zero must not change before the step ends.

## Capabilities

### Modified Capabilities

- `calibration`: FR-CAL-007.

## Impact

- `oosst-core`: `WizardStep::copy_result`, `Wizard::zeroing_open`.
- `oosst-station`: `wizard_api.rs`, `session_actor/wizard.rs`, `session_actor/shots.rs`.
- Docs: `docs/design/10` §6.
- No format change. The answer 409 `conflict` exists.
