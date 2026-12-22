# Proposal: disabled-controls

## Why

A disabled button, input or select looked the same as a control in use. For example, Make current and Delete of the current equipment profile looked active, but a click did nothing.

## What Changes

- Each disabled button, input, select and text area shows at half opacity with the `not-allowed` cursor.
- The style starts after 150 ms, so a control that is disabled for the time of a request does not flicker.

## Capabilities

### Modified Capabilities

- `ui-general`: FR-UI-009.

## Impact

- `web/src/controls.css`. The rule of the audio page for the same style is removed.
