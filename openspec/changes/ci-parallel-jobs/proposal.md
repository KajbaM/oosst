## Why

A pull request waits 43 to 75 minutes for its checks (13 runs of 2026-12-24, median 53 min on Ubuntu and 56 min on Windows). The project owner asked for faster work (2026-12-24). The step times show three causes:

- One job for each system runs all gates one after the other. `cargo xtask ci` takes 25 min on Ubuntu and 32 min on Windows, and then the Playwright suite takes 15 to 17 min.
- 28 of 54 jobs found no build cache. Each pull request saved its own cache of about 1 GB for each system, and only that pull request can read it. The repository has 10 GB, so these caches pushed out the caches of `main`. A job without a cache compiles 9 to 13 min more.
- The replay and recording tests take 5 min, because they run one at a time. Their results follow the data and not the clock, so they can run at the same time.

## What Changes

- The gates run in the jobs `checks`, `rust-tests`, `build` and `e2e` at the same time. `build` builds the UI and the station one time for the e2e jobs of its system.
- The required checks `test (ubuntu-22.04)` and `test (windows-latest)` keep their names. Each one fails when a gate fails, is cancelled or does not run on one of the systems.
- On Windows, the tests write their temporary files to the disk of the workspace (`D:`), not to the system disk. The unit tests of the station take 86 to 127 s on Windows and 29 s on Ubuntu, and one History write took 65 ms in a failed latency test. The effect is not measured yet: only a run in CI shows it.
- `cargo xtask ci checks` and `cargo xtask ci tests` run the two parts of `cargo xtask ci`. The command without a part does not change.
- `OOSST_E2E_PART=shared|alone` runs one of the two parts of the Playwright suite. `OOSST_E2E_STATION` gives the path of a built station.
- Each Playwright worker has its own station. Before, a session or a setting of one test changed a test that ran at the same time. For example, the end summary of a session covered the page of `modelCompare.spec.ts` (run 51657328124).
- Only `main` saves build caches.
- The replay and recording tests run at the same time and share one recording.

Median times of 13 runs before, and the estimate after with a build cache. The estimate is the sum of the measured step times; no run of the new workflow exists yet.

| System | Before: one job | After: longest path (estimate) |
|---|---|---|
| Ubuntu | 53 min | 13 min (`rust-tests`) |
| Windows | 56 min | 17 min (`rust-tests`), 16 min (`build` and `e2e`) |
| Linux arm64 (not a required check) | 24 min | 13 min (`tests`) |
| All runner time of one pull request | 133 min | 121 min |

A pull request that finds no cache needs about 8 min more on Windows. The replay and recording tests took 298 s in CI before. On the development host they took 266 s before and 87 s after, on 4 processors with other load.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-maintainability`: NFR-MAIN-004, the jobs of the workflow and the rule for a gate that did not run.

## Impact

- `.github/workflows/ci.yml`, `.github/workflows/nightly.yml`, `.github/actions/setup`, `tools/ci/install-browsers.sh`, `xtask`, `web/playwright.config.ts`, `crates/oosst-station/tests`. No change of the product.
- No gate, test, limit or browser is removed. No setting of the repository changes.
