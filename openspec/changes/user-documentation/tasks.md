# Tasks

## 1. Structure and rules

- [ ] 1.1 Create `docs/user/` with the tree of the proposal, `STYLE.md`, the four templates and stub pages (title, goal, TODO list). Verify: the link check passes on the stubs.
- [ ] 1.2 Rewrite `README.md` for users and add `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` and `SECURITY.md`. Move developer content under "For developers". Verify: review.

## 2. First pages

- [ ] 2.1 Write `quick-start.md`, `install/linux.md`, `setup/calibration.md` and `troubleshooting.md` with simulator screenshots. Verify: a person who has not used OOSST follows the quick start on a clean Linux machine (manual check, recorded in this change).
- [ ] 2.2 Merge the owner's `faq.md` draft into `docs/user/faq.md` with neutral wording (no commercial product names, NFR-MAIN-007), and write `glossary.md` and `safety.md`. Verify: review and `cargo xtask names`.

## 3. Offline help

- [ ] 3.1 Write the tests first: an xtask test that renders a page with a relative link and an image, and a station test that `/help/index.html` is served. Add `xtask docs`, the embed and the Help links (NFR-USA-008). Verify: the tests pass and a Playwright test opens Help from the Calibration view.

## 4. Gates

- [ ] 4.1 Add the Markdown link check to CI and a "docs updated" item to the pull request template. Verify: CI passes.

## Workflow follow-up

- The remaining pages are written with the features they describe, before the 1.0 release.
- Archive this change with `/opsx:archive` after review.
