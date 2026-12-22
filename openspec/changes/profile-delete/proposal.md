# Proposal: profile-delete

## Why

A user can create a shooter or an equipment profile by mistake, but cannot remove it. A shooter can only be archived. An equipment profile stays in each list. The routes `DELETE /api/v1/shooters/{id}` and `DELETE /api/v1/equipment/{id}` are planned routes of docs/17 §4.10 (FR-NET-008).

## What Changes

- The station deletes a shooter or an equipment profile that nothing uses.
- The station refuses the delete of a profile in use with 409 and gives the number of rows that use it.
- Settings → Library has a Delete button with a confirmation in each row.

## Capabilities

### Modified Capabilities

- `profiles`: FR-PRO-001 and FR-PRO-002.

## Impact

- `crates/oosst-station`: `history/profile_delete.rs`, `shooters_api.rs`, `equipment_api.rs`, `access.rs`, the router.
- `web/src`: `ShooterProfiles.tsx`, `EquipmentProfiles.tsx`, `DeleteConfirm.tsx`, `api.ts`.
- No change of the library schema.
