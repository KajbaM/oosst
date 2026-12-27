## Why

The owner starts a pairing in Settings → Network, and the page shows a PIN and a QR code. The button **Close** only hid them. The PIN stayed valid for `network.pairing_ttl_s` (default 300 s), so a person who saw it could still pair a device.

After 5 wrong PINs the station ends the pairing. The page then still showed the PIN that does not work.

## What Changes

- New route `DELETE /api/v1/pairing` (owner): it ends the open pairing.
- The button is **Cancel pairing**, and it ends the pairing at the station. When the request fails, the PIN stays on the page with the error.
- The page removes the PIN when the station ends the pairing after too many wrong PINs.
- A pairing stays open when the owner opens another page, as before.

## Capabilities

### Modified Capabilities
- `network`: end of an open pairing (FR-NET-014).

## Impact

- Station: `pairing.rs`, `pairing_api.rs`, `router.rs`, `access.rs`. Web: `NetworkSettings.tsx`.
- API: one new route. No change of a stored format.
