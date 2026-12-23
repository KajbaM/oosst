# Proposal: equipment-race

## Why

The station read the row of an equipment profile before it locked the settings layers. A settings change between the read and the lock was in the library, but the station then used the older row. The settings in use and the stored profile were different until the next change.

## What Changes

- A change of a profile holds the lock of the settings layers for the write and the activation.
- A selection of a profile, also by a new session, reads the row under this lock.

## Capabilities

### Modified Capabilities

- `profiles`: FR-PRO-002.

## Impact

- `oosst-station`: `equipment_api.rs`, `session_api.rs`. No change of the API.
