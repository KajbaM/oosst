## Why
Some browsers give a page less than usual. Two cases had defects:

- **The browser blocks site data** ("Block all cookies"), or its storage is full. Each change of a view setting returned to the default at once, for example the theme. A tablet paired with success, lost its key at the next page and came back to the pairing page without a reason. On a headless station, such a tablet used the owner claim, and then nobody was the owner.
- **The page has no HTTPS.** This is normal for each device that is not the station, for example the owner of a Raspberry Pi station. "Copy diagnostics" then always showed "Copy failed".

## What Changes
- New requirement FR-UI-014. A view setting that the browser does not store applies until the page loads again. The Diagnostics view shows a warning.
- The pairing page tells the reason and sends no claim and no PIN.
- "Copy diagnostics" works on HTTP.

## Impact
Capability: ui-general. Code: `web/src/browserStorage.ts` and `clipboard.ts` (new), `viewSettings.ts`, `pairing.ts`, `ClaimPage.tsx`, `DiagnosticsView.tsx`. The storage keys do not change.
