## Why
A UI review by the project owner on 2026-12-16 found two problems in the Live view:

1. The readiness card (FR-PRO-003) uses the top half of the Live view when no session runs. The top bar already shows "READY", but this indicator shows only the session state: it shows "READY" also when the calibration needs a check. An item that is not ready shows "Open settings" in the card, and the station banner of the same condition shows a second "Open settings" (`web/src/App.tsx`, the banner actions).
2. The Composite side tab of the Live view (`web/src/CompositeView.tsx`) repeats the group overlay of the main target. FR-COACH-003 needs the composite in the Coach view, not in the Live view.

The project owner decided on 2026-12-16:
- The readiness indicator in the top bar opens the checklist as a popover.
- The Live view shows one short banner line only when a check fails, with one action button.
- The Live view has no Composite tab. The Coach panel grid keeps the composite.

## What Changes
- The top-bar readiness indicator shows the worst readiness status when no session runs: "Ready", "Check" or "Not ready". A click opens the checklist as a popover. While a session runs, the indicator shows the input source as today.
- Remove the readiness card from the Live view.
- When an item is `fail` and no session runs, the Live view shows one banner line: the next step of the first failed item and one "Open settings" button. A `warn` item shows no banner line.
- When a station banner (FR-UI-004) and a failed item open the same settings group, the Live view shows one line with one button.
- Remove the Composite side tab of the Live view. The side panel keeps Shots, Statistics and Graphs. The Coach panel grid keeps the composite, and the G key keeps the group overlay of the live target.
- Update docs/design 13 §3 and §5, and docs/21 §8 (A-RDY-5).

Out of scope: the readiness rules of the station (`oosst-core::readiness`) and the banners of FR-UI-004. The composite stays in the Coach view only, with no new work in History (decided 2026-12-16, docs/21 Q-UX-4).

## Impact
Requirements: FR-PRO-003 (modified), FR-COACH-003 (modified). Code: `web/src/App.tsx` (top bar, banner list, side tabs), `web/src/ReadinessChecklist.tsx`, a new popover component, `web/src/CompositeView.tsx` (stays for the Coach panel), `web/e2e/readiness.spec.ts`, `web/e2e/ui.spec.ts`. No change to the station, the protocol or the stored data.
