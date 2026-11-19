# Tasks

Each numbered group is one pull request of at most about 800 changed lines. Groups are independent.

## 1. Zoom (FR-LIVE-001, FR-PAR-003)

- [x] 1.1 Add rubber-band zoom and animated zoom transitions. Verify: vitest for `zoom.ts` and a Playwright drag test.

## 2. Trace display (FR-LIVE-002, FR-PAR-002)

- [x] 2.1 Use the core trace smoothing through WASM when the setting is on. Verify: vitest compares with the core output.
- [x] 2.2 Add the on-target glow. Verify: Playwright pixel probe.
- [x] 2.3 Add the custom colour-interval editor and the CVD palette. Verify: E2E-17 passes with a custom preset.

## 3. Audio and statistics (FR-SHOT-013, FR-SES-004, FR-MET-004)

- [x] 3.1 Add the 5 s scrolling envelope plot with noise floor, threshold, peak-hold and candidate markers. Verify: vitest and Playwright test.
- [x] 3.2 Add metric averages and per-series group statistics to the end-of-session summary. Verify: Playwright test against the simulator.
- [x] 3.3 Show the trace group values in session statistics. Verify: vitest.

## 4. Simulator, shortcuts and replay (FR-SIM-003, FR-UI-003, FR-REP-001)

- [ ] 4.1 Add simulator fault and noise controls in dev mode. Verify: Playwright test posts each event and sees the banner.
- [x] 4.2 Bind F11 to full screen and list it in the help overlay. Verify: vitest for `shortcuts.ts`.
- [ ] 4.3 Lock Replay to the running session, add the Browse switch and the scope filters. Verify: Playwright test.

## 5. English catalogue (FR-UI-005)

- [ ] 5.1 Add a check that fails on a user-visible string literal outside the catalogue, and a test for missing keys. Verify: the check fails on the current code.
- [ ] 5.2 Move the strings of every component to the `en` catalogue. Verify: the check from 5.1 passes.

## 6. Settings coverage (FR-SET-001)

- [ ] 6.1 Add the coverage test: each schema key has a UI control or a listed exemption. Verify: the test fails for an unwired key.
- [ ] 6.2 Wire or exempt each key that the test reports. Verify: the test passes.

## 7. Verification

- [ ] 7.1 Add a `docs/21` entry for the FR-SCO-010 display and scope modes. Verify: doc review.
- [ ] 7.2 Run `npm --prefix web test`, `npm --prefix web run e2e` and `cargo xtask ci`. Verify: all pass.
- [ ] 7.3 Run `openspec validate --all --strict`. Verify: it passes.
