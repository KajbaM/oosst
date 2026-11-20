# Tasks

## 1. Specification move and docs

- [x] 1.1 Remove FR-PAR-006 and FR-PAR-014 from the umbrella `specs/analysis-parity/spec.md`. Verify: `openspec validate --all --strict` passes.
- [x] 1.2 Update docs/09 §6.1 (the after-the-fact delay), docs/13 §6.3 (the model select, the shot delay control) and docs/17 (the shot-delay route). Verify: the docs agree with the specs.

## 2. Shot delay job

- [x] 2.1 Write the tests first: `fr_par_014_delay_change_moves_audio_shots_and_rescores`, `fr_par_014_skips_shots_without_onset_or_samples` and `fr_par_014_refuses_active_session_and_range`. Verify: the tests fail before 2.2.
- [x] 2.2 Add the job, the route, the access row and the snapshot field (design decisions 1 and 2). Verify: the tests of 2.1 and the access table test pass.

## 3. Web

- [x] 3.1 Add the model select and series to `ScopeGraphs.tsx` and the shot delay control to `HistoryView` (design decisions 3 and 4), with i18n strings and the access control entry. Verify: `npm --prefix web test` passes.
- [x] 3.2 Write the Playwright test: `FR-PAR-006 FR-PAR-014 model overlay and shot delay`. Verify: it passes.

## 4. Integration

- [x] 4.1 Run `cargo xtask ci`, rebuild the WASM package, and run `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass, and record the change size.
  - Result (2026-11-20): `cargo xtask ci` passes. `npm --prefix web test` passes (249 tests). `npm --prefix web run e2e` passes (140 passed). `openspec validate --all --strict` passes. Size: about 650 changed lines.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
