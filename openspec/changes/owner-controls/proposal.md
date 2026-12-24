## Why

A review of the documents on 2026-12-24 found two controls that do not agree with the station:

- A coach sees "Teach live shot" and "Teach dry shot". The station refuses the request, because the teach routes are `owner` routes.
- The Settings of the hub page do not obey the simple mode. They hide `network.qr_host`, but the page has no mode switch, so a user cannot reach it. They show `network.mdns`, which the simple mode must hide.

## What Changes

- "Teach your shots" shows the state of each fingerprint to each role. Only an owner has the buttons. Another role reads "Only an owner device can teach a shot."
- The Settings of the hub page have the switch "Advanced mode" and the note "Advanced settings changed".
- One style rule hides each part with the `hidden` attribute on all pages. Before, five rules did this for some pages only, and the hub page showed the mDNS setting in the simple mode.

## Capabilities

### Modified Capabilities
- `shot-detection`: FR-SHOT-005 has a scenario for the role `coach`.
- `ui-general`: FR-UI-008 has a scenario for the hub page.

## Impact

Web client only (`ShotTeaching.tsx`, `access.ts`, `HubView.tsx`, `styles.css`). The station does not change.
