# Proposal

## Why

NFR-PORT-002 asks that viewing (live, replay) works in the current Firefox and Safari. CI runs the Playwright suite on Chromium (Ubuntu) and on Edge (Windows) only. `openspec/GAPS.md` lists the open part: "the live and replay tests on Firefox and WebKit". Without these runs, an engine difference in the live view, the trace renderer, the WebSocket stream or the History replay is not found before a release.

## What Changes

- Tag `@viewing` in the title of the end-to-end tests that cover viewing: the Live view with a real simulator session, the trace renderer, the WebSocket stream (E2E-02, E2E-03), the replay transport (E2E-12), the Replay view and the History replay and overlays.
- `OOSST_E2E_BROWSERS` in `web/playwright.config.ts`. With `firefox`, `webkit` or both (comma-separated), the run has one project per engine (`firefox-viewing`, `webkit-viewing`). Each project runs only the `@viewing` tests, with the `Desktop Firefox` or the `Desktop Safari` device. Without the variable, the run has the Chromium projects as before, so `npm --prefix web run e2e` does not change.
- The Ubuntu CI job installs Firefox and WebKit with their system packages and runs the `@viewing` tests on both engines after the Chromium suite.
- Fix the product (`web/src`) where an engine shows a real incompatibility. Do not change a test limit. The first WebKit run found one: the score trend chart of the History statistics was built again on each render, so in each frame of a History replay. In WebKit each new chart moved the page scroll position by about 20 px, and a click on Next shot during a replay hit the toolbar instead of the button. The chart now builds again only when its points change.
- Requirement ids: NFR-PORT-002 (scenario "Edge, Firefox and Safari" made concrete).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-portability`: NFR-PORT-002. The scenario "Edge, Firefox and Safari" names the `@viewing` tests, the projects and the CI jobs that run them.

## Out of scope

- Safari on iPadOS. Playwright WebKit on Linux is the WebKit engine, not Safari on an iPad. The change adds a manual iPad check to the release checklist (docs/19 §8).
- The full suite on Firefox and WebKit. NFR-PORT-002 asks full support for Chrome and Edge only.
- Firefox and WebKit on the Windows CI job. The Windows job already runs the full suite on Edge, and its time is near the limit.

## Impact

- `web/src/SessionStats.tsx` (trend chart).
- `web/playwright.config.ts`, titles in `web/e2e/live.spec.ts`, `ui.spec.ts`, `replay.spec.ts`, `history.spec.ts`, `traceOverlay.spec.ts`; a new test in `history.spec.ts`.
- `.github/workflows/ci.yml`: browser install and one more e2e step on Ubuntu, about 6 more minutes.
- `docs/design/19-testing-and-quality.md` §2.6, `openspec/GAPS.md`, `CHANGELOG.md`.
