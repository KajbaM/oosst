# Proposal: targets-in-use

## Why

The user can delete a custom target after the session that used it. Each later write of that session then failed, and the station refused every new session with "Unknown target while saving history" until a restart. A preset could also name a target that the library does not have, or that the user deleted during the session. The station then wrote only a line to its log, and scored the shots of that phase on the face of the phase before.

## What Changes

- A write of a stored session does not need its target in the library. The row has its copy.
- The station loads the targets of all phases before it creates a session. It refuses the session with an error that names a missing target. The current session does not change.
- The target library refuses a change or a delete of each target that a phase of the open session uses, not only of the current target.

## Capabilities

### Modified Capabilities

- `scoring`: FR-SCO-008.
- `modes`: FR-MOD-008.

## Impact

- `oosst-station`: `history/mod.rs`, `session_actor/lifecycle.rs`, `session_actor/view.rs`, `targets_api.rs`.
- `docs/design/12` §3.4 and `docs/design/17` §4.3.
