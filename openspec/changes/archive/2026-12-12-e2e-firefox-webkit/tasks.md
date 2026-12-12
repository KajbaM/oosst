# Tasks

## 1. Viewing tests on Firefox and WebKit

- [x] 1.1 Tag the viewing tests `@viewing` in their titles: Live view with a simulator session, trace lifecycle, E2E-01, E2E-02, E2E-03 (`live.spec.ts`), E2E-12 (`ui.spec.ts`), the Replay view (`replay.spec.ts`), the History shot navigation (`history.spec.ts`) and overlays (`traceOverlay.spec.ts`). Verify: `OOSST_E2E_BROWSERS=firefox npx playwright test --list` lists the tagged tests only.
- [x] 1.2 Add `OOSST_E2E_BROWSERS` to `web/playwright.config.ts`: one `<engine>-viewing` project per engine, one after the other, with `grep: /@viewing/`. Verify: without the variable, `npx playwright test --list` lists the Chromium projects as before (182 tests, 183 with the test of 1.4).
- [x] 1.3 Run `OOSST_E2E_BROWSERS=firefox,webkit npx playwright test` and fix each real engine difference in `web/src`. Verify: all tests pass 3 times in a row on each engine; a known engine limit that is not a product bug gets an entry in `openspec/GAPS.md` with evidence.
- [x] 1.4 Test first: `FR-REP-002 NFR-PORT-002 a History replay does not build the score trend chart again @viewing` (`history.spec.ts`). Then build the trend chart of `SessionStats.tsx` again only when its points change. Verify: the test failed before the fix (30 new charts in 1 s on Firefox) and passes after it; the History navigation test passes on WebKit.

## 2. CI and documentation

- [x] 2.1 Ubuntu CI job: install `chromium firefox webkit` with `--with-deps`, and run the `@viewing` tests with `OOSST_E2E_BROWSERS=firefox,webkit` after the Chromium suite. Verify: the step uses the built UI and station of the earlier steps, and the job time stays below its 120 minute limit.
- [x] 2.2 Update docs/19 §2.6 and §8 (manual iPad check), `openspec/GAPS.md` (NFR-PORT-002) and `CHANGELOG.md`. Verify: `cargo xtask links` and `openspec validate --all --strict` pass.
- [x] 2.3 Run `cargo xtask web` and the Chromium e2e projects of the changed spec files. Verify: all pass.
- [x] 2.4 Push and check the first CI run. Verify: the Ubuntu job passes, and its viewing step takes about 6 minutes.

## Task notes

Task 1.3 (2026-12-11): the first runs found two WebKit failures. The History navigation test failed in 3 of 4 runs: a click on Next shot during a replay hit the `target-tools-bottom` toolbar. `document.elementFromPoint` gave the button, but the page scroll position changed from 2015 px to 1993 px when the trend chart was built again; the chart was built again about 30 times per second (task 1.4). E2E-12 failed once, in the first run with 5 workers on a loaded host (`data-trace-phase` stayed `idle`); it passed 10 of 10 runs with 5 workers alone and in the 3 full runs.

Task 1.3, 3 full runs (2026-12-11, `OOSST_E2E_BROWSERS=firefox,webkit`, 11 tests per engine): run 1 had 20 of 22 passed, run 2 and run 3 22 of 22. In run 1, E2E-02 and E2E-03 failed on WebKit only, with too few simulator aim samples (187 instead of more than 250; 1 instead of more than 60). The host load average was near 74 from other builds then. Both tests then passed 5 of 5 times each on WebKit alone (load 15 to 28). Each run took 4.8 to 5.5 minutes.

Task 2.3 (2026-12-11): `cargo xtask web` passed (321 vitest tests). The `shared-station` Chromium project of `live.spec.ts`, `ui.spec.ts`, `replay.spec.ts`, `history.spec.ts` and `traceOverlay.spec.ts` passed: 67 of 67.

Task 2.4 (2026-12-12): the first `main` CI run with the change (run 48880973393, commit `23643a0`) passed. In the Ubuntu job the Chromium suite had 207 passed in 11.7 min, and the Firefox and WebKit viewing step had 22 passed in 4.7 min.
