## Why

A new pairing with a known `client_id` replaces the client. With the id of the owner of a headless station, the owner became a coach or a viewer, and the station had no owner. In the claim window of 30 minutes after the start, any device in the LAN could then become the owner. This can happen by accident, when the owner opens the QR code on the owner device. It can also be an attack: a viewer can read the client ids in the diagnostics.

## What Changes

- The station refuses a pairing with the `client_id` of an owner client with 409 `is_owner`. The pairing stays open for another device.
- The pairing page says that this device is the owner.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `network`: FR-NET-012 (new).

## Impact

- `oosst-station`: one check in `POST /api/v1/pairing/complete`.
- Web UI: one text.
