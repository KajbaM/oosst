# Tasks

## 1. Scope
- [ ] 1.1 Performance tuning; full 2 h soak; settings coverage test (E2E-07); the complete golden dataset set; accessibility pass.
- [ ] 1.2 Packaging: Windows zip + MSI, Linux AppImage + deb. Linked changes: `windows-support`, `distribution-packaging`.
- [ ] 1.3 User documentation (in-app help and a quick start). Release checklist. Linked changes: `user-documentation`, `ci-release-process`.
- [x] 1.4 Public-release readiness (added 2026-11-20 by the project owner): no commercial product names (`neutral-terminology`), one home per kind of project knowledge and the public layout (`spec-consolidation`).
  - Result (2026-12-01): `neutral-terminology` (2026-11-20) and `spec-consolidation` (2026-12-01) are archived; `cargo xtask names` runs in `cargo xtask ci`.
- [ ] 1.5 Local test loop with few manual steps (added 2026-12-02 by the project owner). One documented command on the Linux host runs all native gates (`cargo xtask ci`, `cargo xtask web`, the e2e suite) and the same gates in the Windows 10 and Windows 11 VMs (`tools/vm/`). For each VM, the command starts the VM without a window, serves the repository, runs the gates through `vm.sh <os> ssh`, collects a summary per gate and stops the VM. An agent can run the command without help. Start after `windows-support` task 1.2. Verify: on a host with set-up VMs, one run of the command gives a pass or fail summary per gate and per platform, and an agent runs it without manual steps.
  - Inputs (2026-12-02): `vm.sh` has `ssh` and `setup-serve`, and `guest-setup.ps1` installs the OpenSSH server (commit 620c0f2). Manual today: the start of the VMs and the servers, `git pull` in the guest, the Windows 11 shared clipboard, and the reading of the results. Known hindrances: the e2e flakes in openspec/GAPS.md (one failure stops the dependent Playwright projects), the e2e suite needs `npm --prefix web run build` first, and a new LLVM needs `cargo clean -p om-fork-ep-miniaudio-sys`.
  - Progress (2026-12-03): `tools/windows-vm/` is now `tools/vm/`. It has an Ubuntu 22.04 VM (`vm.sh ubuntu create`: the official cloud image, checked against `SHA256SUMS` and its signature, a cloud-init NoCloud seed that `qemu-img` makes, user `test` with key login) and `guest-setup.sh` (the CI packages, Node 22, Rust, the cargo tools, the Playwright Chromium, the clone, `web/dist`). `tools/vm/test-all.sh` runs the gates on the host and in the VMs, with logs in `target/vm-gates/<run>/` and a summary per gate and per platform. `vm.sh` has `status`, `stop` (ACPI power button through QMP) and `wait-ssh`. Open: the first run on the host (it waits for the end of a soak run), the key login in the Windows VMs.

- Progress (2026-11-21): the soak test exists (`tests/soak.rs`, nightly 2 h). Packaging (Linux), user documentation with offline help, and the release process are in their changes; Windows is not started. `web/e2e/accessibility.spec.ts` checks that every visible control of the six views has an accessible name (with a self-check of the detector); the text contrast of both themes is checked (WCAG 4.5:1 for the body, muted, soft, paper and accent text tokens; the light accents were darkened); a keyboard review is still open. E2E-07 part (2) is generated for the generic settings forms (`web/e2e/settingsEffect.spec.ts`).

## 2. Work order (2026-11-20)

*Status 2026-12-03:* the M8 slices, `neutral-terminology` and `spec-consolidation` are archived. The open items are the M9 changes of the last line.

- Finish the open M8 slice `m8-history-progress`.
- `neutral-terminology` next, so new work does not add more names.
- `spec-consolidation` phase 1 (rules) next; phase 2 runs inside later changes; phases 3 and 4 before the release candidate.
- The remaining M8 slices: `m8-session-compare` (FR-HIST-005), exports, `.oosst` archive, PDF report, settings and display, target editor; the owner decides on the deferred items (FR-DET-004, FR-SHOT-014, FR-PAR-020, FR-CAL-008). *2026-12-01:* FR-PAR-013 is removed (`remove-velocity-lead`); the open priority C requirements, with FR-NET-007 of this change, are in `could-requirements-backlog`.
- M9: `windows-support`, `ci-release-process`, `distribution-packaging`, `user-documentation`, hardening (1.1), then the release candidate.
