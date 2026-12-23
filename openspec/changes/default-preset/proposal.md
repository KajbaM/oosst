# Proposal: default-preset

## Why

The setting "Default session preset" had no effect in the web page: the New session dialog always started with free training. A session over the REST API without a preset used the setting, but failed with 409 when it was a custom preset.

## What Changes

- The New session dialog starts with the preset of `session.default_preset`. A choice of the user stays until the page loads again. Without the preset in the list, the dialog uses free training.
- `POST /api/v1/session` without `preset` also accepts a custom preset as the default. An unknown default preset gives 400.

## Capabilities

### Modified Capabilities

- `sessions`: FR-SES-001.

## Impact

- `web`: `App.tsx`, `newSessionPreset.ts`.
- `oosst-station`: `session_api.rs` (`create_session`).
- `docs/design/17` §4.4.
