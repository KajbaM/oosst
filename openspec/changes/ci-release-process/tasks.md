# Tasks

## 1. Version and changelog

- [x] 1.1 Write the tests first: `xtask version` sets every version, and `xtask release-check` refuses a tag that differs from the version or a missing changelog section. Implement them; move the crate versions to `[workspace.package]`; add `CHANGELOG.md`. Verify: xtask tests pass.

## 2. Workflows

- [x] 2.1 Refactor `ci.yml` with the composite setup action; add the names and link checks as required steps. Verify: CI passes on a pull request.
- [x] 2.2 Add `nightly.yml` (soak, golden set, coverage, cross-check). Verify: a manual `workflow_dispatch` run passes.
  - Owner decision (2026-12-11): the Nightly soak runs at 100 fps (`OOSST_SOAK_FPS=100`), because the 4 vCPU runner cannot render the simulated camera at 250 fps. The 250 fps soak on the idle development host is the release reference (`RELEASING.md`). The delta specs of NFR-REL-002, NFR-PERF-001 and NFR-PERF-004 say this. The NFR-REL-002 delta starts from the delta of `shot-work-flat`, so archive this change after `shot-work-flat`.
  - Manual run 48775195190 (2026-12-11, branch `nightly-soak-fps`, the code of the merged stack): the 2 h soak at 100 fps passed: `rss 82320 → 117652 kB` (34.5 MiB, limit 50 MiB), p95 4.21 → 4.23 ms (largest 4.90 ms), 0 pipeline drops, 0 late camera frames of 725752. The run failed on `cargo xtask bench` only (runner CPU AMD EPYC 9V45, factor 0.454): `track_detection` p50 254.5 µs > 227.1 µs, `luma_mjpeg` p50 364.1 µs > 363.4 µs. 2.2 stays open until the bench passes.
  - Manual runs 50980900897 and 50980934244 (2026-12-22, branch `thread-start-priority`): all jobs passed, with the bench on Linux and the 2 h soaks on Linux and Windows.
- [x] 2.3 Add `release.yml`. Verify: a tag `v0.9.0-rc.1` on a test branch creates a draft release with the Linux artifacts (then delete the draft and the tag).
- [x] 2.4 Retry a failed Rust test once in CI, as the Playwright tests do (project owner, 2026-12-07; docs/19 §2.6). Write the tests first (`ci_test_retry_*` in `xtask/src/test_retry.rs`). Verify: `CI=true cargo xtask ci` with a test that fails once passes and names it as flaky.
- [x] 2.5 Set the concurrency of the workflows (project owner, 2026-12-21). `ci.yml`: a new push to a pull request cancels the older run of that pull request; a push to `main` waits for the running run of `main`, so that each merge gets a result. `nightly.yml`: one run at a time; a manual run waits for the scheduled run. `release.yml` keeps its setting: a tag run is never cancelled. Test `nfr_main_004_workflows_cancel_only_stale_pull_request_runs`. Verify: `cargo test -p xtask`.
- [x] 2.6 A push to a branch cancels the Nightly runs of the older commits of that branch (project owner, 2026-12-22). `nightly-cancel.yml` runs on each push to a branch other than `main` and joins the concurrency group of `nightly.yml` with `cancel-in-progress: true`. A push that changes only documents or OpenSpec files cancels nothing. Test `nfr_main_004_a_push_to_a_branch_cancels_its_stale_nightly_runs`. Verify: `cargo test -p xtask`, and a push during a manual Nightly run of a branch cancels that run.
  - Result (2026-12-22, test branch): Nightly run 51017955277 continued after a push of documents only. The next push with a code file cancelled it (run 51018106388 of `nightly-cancel.yml`).

## 3. Repository rules

- [x] 3.1 Add the pull request and issue templates, `CODEOWNERS` and `dependabot.yml`; document the branch protection settings in `RELEASING.md` (the owner applies them in GitHub). Verify: review.
- [x] 3.2 Write `RELEASING.md` with the hardware matrix and point docs/19 §8 to it. Verify: review.

- Progress (2026-11-21): `ci.yml` uses the composite action `.github/actions/setup` (Node 22), adds the `openspec` and `changelog` jobs, and the names, links and placeholder gates run inside `cargo xtask ci`; `nightly.yml` and `release.yml` exist. Tasks 2.1 to 2.3 need a run on GitHub (not done from this machine). CODEOWNERS needs the owner's account.
- Correction (2026-12-03): `xtask version` did not move the "Unreleased" entries of `CHANGELOG.md` to the new section, which the NFR-MAIN-009 scenario requires. It does now (`nfr_main_009_version_moves_unreleased_to_a_new_section`, `nfr_main_009_version_sets_versions_and_changelog`). An offline dry run of `release.yml` in a scratch worktree (`cargo xtask version 0.9.0-rc.1`, `release-check`, the notes extraction, `licenses`, `package linux`, `sbom`) is the check before the test tag of 2.3.
- Check of 2.3 (2026-12-03, owner approval): the tag `v0.9.0-rc.1` on a test branch ran `release.yml` (run 47097063081). The check, build and publish jobs passed, and the draft release "OOSST 0.9.0-rc.1" (prerelease) had the tarball, the deb, the AppImage, `SHA256SUMS`, the SBOM and the changelog section as notes. One defect: GitHub changes `~` in an asset name to `.`, so `SHA256SUMS` named `oosst_0.9.0~rc.1_amd64.deb` and the release had `oosst_0.9.0.rc.1_amd64.deb`. The deb file name now has the release version (`deb_file_name`, test `nfr_main_008_release_asset_names_have_no_tilde`); the control file keeps `0.9.0~rc.1`. The draft, the tag and the test branch are deleted.
- Check of 2.1 (2026-12-03): pull request 25 ran CI (run 47096785390). The `openspec` and `changelog` jobs passed. `cargo xtask ci` failed on Ubuntu (`fr_data_009`) and on Windows (`fr_cap_011`), the same flake as on `main` on 2026-12-02 (openspec/GAPS.md, "Flaky tests"). 2.1 stays open until the replay flake is fixed.
- Check of 2.1 (2026-12-04): CI passed on pull request 27 (run 47211252151): `test (ubuntu-22.04)`, `test (windows-latest)`, `openspec` and `changelog`. One Playwright test passed only on the retry (FR-MOD-005, fixed in pull request 28). Pull requests 28 and 29 passed too. The replay flake of `fr_data_009` is fixed by `replay-determinism` (tasks 2.1 to 2.5).
- Progress (2026-12-03): `ci.yml` and `nightly.yml` run on GitHub. In run 46664887050 (2026-12-01) `cargo xtask ci` and `cargo xtask web` pass on Ubuntu and Windows; the Ubuntu e2e runs of that day each had one timing failure (openspec/GAPS.md, "Flaky tests"). The nightly 2 h soak failed on 2026-11-28 and 2026-12-01 (openspec/GAPS.md, "Soak"). Open: 2.1 on a pull request, 2.2 with a passing soak, 2.3 with a test tag.

## 4. Windows required

- [x] 4.1 After `windows-support`: make the Windows CI job required and add Edge to the Playwright projects on Windows (NFR-MAIN-004, NFR-PORT-002). Verify: CI passes on Windows.
  - Progress (2026-12-08): `ci.yml` has no `continue-on-error` now, and the Windows job runs the e2e suite with `OOSST_E2E_CHANNEL=msedge` (`web/playwright.config.ts` passes the channel to Playwright). `nfr_main_004_*` checks both. Open: the owner adds `test (windows-latest)` to the required checks of the ruleset "main"; then CI must pass on Windows.
  - Result (2026-12-10): `test (windows-latest)` is a required check of the ruleset "main" (project owner). CI passed on Windows in pull requests 79 and 80 (runs 48492557938, 48492563315).

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
