# Proposal: coach-signal-choice

## Why

Only the Live view applied the signal choice of the client (play, visual only, mute). When a page opened at the Coach view, the choice was still "play". A coach tablet with the choice "mute", or with the default "visual only" of the coach role, spoke each voice cue of the session.

## What Changes

- The App applies the signal choice for all views. The Live view shows the control.

## Capabilities

### Modified Capabilities

- `modes`: FR-MOD-004.

## Impact

- `web`: `App.tsx`, `SignalOutput.tsx`.
