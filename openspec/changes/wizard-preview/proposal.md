## Why

The calibration wizard had its own image element for the live preview. When the wizard ended, the page removed the element but did not stop the request. In a test on 2026-12-25 with a local server, 6 removed previews stayed open in Chromium, Firefox and WebKit. The browser has 6 connections to one address, so the next request of the page got no answer in 5 s. Each open stream also takes one of the 8 preview places of the address (NFR-REL-016).

The wizard also showed an empty picture when the station refused the preview.

## What Changes

- The wizard uses the preview component of the Camera page. It stops the stream when the wizard ends, and it uses the preview limits of the browser (FR-SET-001).
- When the station refuses the preview, the wizard shows the reason and "Try again".

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `calibration`: FR-CAL-007, two scenarios for the preview next to the steps.

## Impact

- Web: `CalibrationWizard.tsx`, `WizardPreview.tsx` (new).
- Not in this change: WebKit keeps the stream open also after the page removes the source of the image.
