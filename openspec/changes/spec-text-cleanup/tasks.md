# Tasks

## 1. Review the SHALL sentences

- [x] 1.1 Compare each new SHALL sentence of `analysis-parity`, `coach-view` and `live-view` (FR-PAR-009, FR-PAR-019, FR-COACH-001, 002, 004 to 008, FR-LIVE-005) with its scenarios and its `Ref` section. Verify: each obligation of the sentence has a scenario or a `Ref` statement, and each scenario is covered by the sentence.
- [x] 1.2 Do the same check for `modes` (FR-MOD-002 to 009). Verify as in 1.1.
- [x] 1.3 Do the same check for `network` and `settings` (FR-NET-001, 003, 004, 006, FR-SET-007, FR-SET-008). Verify as in 1.1.
- [x] 1.4 Do the same check for `replay`, `sessions`, `shot-detection`, `ui-general` and `nfr-usability` (FR-REP-001, 002, FR-SES-008, 011, FR-SHOT-005, 010 to 012, FR-UI-007, NFR-USA-001). Verify as in 1.1.
- [x] 1.5 Write each difference between a scenario and its `Ref` section that the review finds into the task notes below, for the project owner. Do not change a scenario in this change. Verify: the notes list each difference, or state "none".

## 2. Review the titles

- [x] 2.1 Read the 66 RENAMED entries. Verify: each new title has the id, a noun phrase of about 8 words or fewer, the terms of the UI and the code, and no "…".
- [x] 2.2 Check that no other file uses an old header. Verify: a search of each `FROM:` header in `docs/` (without `docs/archive/`), `openspec/changes/` (without `archive/`), `xtask/`, `web/src/` and `crates/` finds nothing (2026-12-03: nothing).

## 3. Status notes

- [x] 3.1 Update the line "Scenarios that name a gap" in `openspec/GAPS.md`, section "Gaps found by the scenario batches". It names NFR-I18N-004, NFR-INST-001, NFR-PORT-001, NFR-MAIN-004 and NFR-PORT-002 as requirements with a scenario that the build does not meet yet, with the reason that each removed note gave. Verify: each reason of the 5 removed notes is in the line.

## 4. Verification

- [x] 4.1 Run `openspec validate --all --strict`. Verify: no error.
- [x] 4.2 Run the archive on a scratch copy of `openspec/` (`cp -r openspec <scratch>; cd <scratch>; openspec archive spec-text-cleanup -y`) and read `git diff` of `openspec/specs` there. Verify: only the 34 SHALL lines, the 66 headers, the 5 status notes and double blank lines change.
- [x] 4.3 Run `cargo xtask ci` (placeholders, archive-id coverage, traceability) and `cargo xtask names`. Verify: both pass.

## Task notes

- 2026-12-03, task 1.5: no difference between a scenario and its `Ref` section. The check compared the values of the scenarios with docs/09 §5 and §5.1, docs/12 §3.3, docs/13 §5.1, §5.2 and §11, and docs/16 §4.3.
- The review made 4 sentences more exact: FR-MOD-003 (duel window), FR-MOD-005 (copy of a built-in preset), FR-SES-008 (the limits of docs/16 §4.3) and FR-SET-007 (copy, export and import).

## Workflow follow-up

- Archive with `/opsx:archive`. Then check `git diff openspec/specs` as in 4.2.
- The project owner decides on the generic scenario titles (design.md, D4) and on the items of "Out of scope" in proposal.md.
