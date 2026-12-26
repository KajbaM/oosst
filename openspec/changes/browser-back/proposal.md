## Why
The Back button of the browser leaves OOSST. Only the Tools and the Settings view have their own address, and no change of the view adds a step to the browser history. A user who opens History and presses Back thus gets the page that was open before OOSST. On a tablet, one swipe from the edge of the screen does this, also during a session. A reload of the History or the Diagnostics view shows the Live view.

## What Changes
- Each change of the view adds a step to the browser history. Back and Forward go through the views (new requirement FR-UI-011).
- The views History and Diagnostics have the addresses `#history` and `#diagnostics`. A reload and a copied link show the same view.
- The selection of a tool or of a settings group adds no step, so one Back leaves the view.

## Impact
Capability: ui-general. Code: `web/src/viewAddress.ts` (new) and `App.tsx`. The links `#tools/<id>`, `#settings/<group>` and `/coach` do not change. In the first view that the user opened, Back leaves OOSST as before. The session continues, because it runs on the station.
