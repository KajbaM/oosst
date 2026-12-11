# Proposal

## Why

M9 task 1.1 of `m9-hardening-release` asks for an accessibility pass. The accessible names and the text contrast are checked (`web/e2e/accessibility.spec.ts`, `web/src/themeTokens.test.ts`). The keyboard review was still open. A keyboard-only run with Playwright on 2026-12-11 found these problems:

- No skip link. The main content starts after 11 controls of the top bar.
- The tab lists of the top bar (view tabs), of the Live session panels, of the scope graphs, of the preset editor and of the target editor did not react to the arrow keys, Home and End. Only the Settings groups did.
- The dialogs did not take the focus. The focus stayed on the control behind the backdrop, so Tab went to the page behind the dialog, and Escape did not close the History delete confirmation. When a dialog closed, the focus went to the page body.
- The scroll areas that the browser puts in the Tab order (History tables, training calendar) and the picker button of a date field showed the default browser ring, not the signal amber ring. The fields of the New session dialog had no ring (`outline: none`).

## What Changes

- A skip link "Skip to main content" is the first control of the page. It is hidden until it has the focus. It moves the focus to the start of the view content and does not change the address.
- Each tab list selects the next and the previous tab with the arrow keys, and the first and the last tab with Home and End. Each tab stays in the Tab order, because NFR-USA-003 requires that Tab reaches each view tab.
- One hook (`useDialogFocus`, `web/src/keyboard.ts`) gives each dialog the same focus behaviour:
  - Modal dialogs: New session, Keyboard shortcuts, End of session summary, Target change, shot correction confirmation, History delete confirmation. The dialog takes the focus, Tab and Shift+Tab stay in it, and Escape closes it. When it closes, the focus goes back to the control that opened it, or to the start of the main content when that control is gone.
  - The Target change dialog has no Escape. It is a required decision: the session waits for the shooter to confirm the new target or to skip.
  - Confirmations in the page (PDF report sections, session import conflict, settings file import, backup restore, delete all sessions): they take the focus and Escape cancels them, but they do not keep the focus.
- The focus ring rule applies to each element with `:focus-visible`, and a date field shows the ring when its picker button has the focus.
- Requirement ids: NFR-USA-003 (scenarios added). FR-UI-003 does not change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-usability`: NFR-USA-003 gets scenarios for the skip link, the focus ring in both themes, the tab list keys and the dialog focus.

## Out of scope

- Screen reader roles of the dialogs that are forms (New session, History delete, shot correction): they keep `role="form"`; existing tests find them by it.
- A button that becomes disabled while its request runs (for example "Start wizard") loses the focus in Chromium. The next Tab continues after it. This change does not alter the 21 components with `disabled={busy}` (open question in `docs/design/21`).
- The steps of the calibration wizard after the start need a simulated camera session. They are native buttons in the page with the global focus ring; a keyboard test of each step is not part of this change.

## Impact

- `web/src/keyboard.ts` (new), `web/src/App.tsx`, `web/src/styles.css`, `web/src/i18n.ts`, the dialog and tab list components.
- Tests: `web/e2e/keyboard.spec.ts`, `web/src/keyboard.test.ts`, `web/src/themeTokens.test.ts`.
- `docs/design/13` §5.1 (keyboard notes) and §12.
