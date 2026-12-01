# Tasks

## 1. Scope
- [ ] 1.1 Performance tuning; full 2 h soak; settings coverage test (E2E-07); the complete golden dataset set; accessibility pass.
- [ ] 1.2 Packaging: Windows zip + MSI, Linux AppImage + deb. Linked changes: `windows-support`, `distribution-packaging`.
- [ ] 1.3 User documentation (in-app help and a quick start). Release checklist. Linked changes: `user-documentation`, `ci-release-process`.
- [x] 1.4 Public-release readiness (added 2026-11-20 by the project owner): no commercial product names (`neutral-terminology`), one home per kind of project knowledge and the public layout (`spec-consolidation`).
  - Result (2026-12-01): `neutral-terminology` (2026-11-20) and `spec-consolidation` (2026-12-01) are archived; `cargo xtask names` runs in `cargo xtask ci`.

- Progress (2026-11-21): the soak test exists (`tests/soak.rs`, nightly 2 h). Packaging (Linux), user documentation with offline help, and the release process are in their changes; Windows is not started. `web/e2e/accessibility.spec.ts` checks that every visible control of the six views has an accessible name (with a self-check of the detector); the text contrast of both themes is checked (WCAG 4.5:1 for the body, muted, soft, paper and accent text tokens; the light accents were darkened); a keyboard review is still open. E2E-07 part (2) is generated for the generic settings forms (`web/e2e/settingsEffect.spec.ts`).

## 2. Work order (2026-11-20)
- Finish the open M8 slice `m8-history-progress`.
- `neutral-terminology` next, so new work does not add more names.
- `spec-consolidation` phase 1 (rules) next; phase 2 runs inside later changes; phases 3 and 4 before the release candidate.
- The remaining M8 slices: `m8-session-compare` (FR-HIST-005), exports, `.oosst` archive, PDF report, settings and display, target editor; the owner decides on the deferred items (FR-DET-004, FR-SHOT-014, FR-PAR-020, FR-CAL-008). *2026-12-01:* FR-PAR-013 is removed (`remove-velocity-lead`); the open priority C requirements, with FR-NET-007 of this change, are in `could-requirements-backlog`.
- M9: `windows-support`, `ci-release-process`, `distribution-packaging`, `user-documentation`, hardening (1.1), then the release candidate.
