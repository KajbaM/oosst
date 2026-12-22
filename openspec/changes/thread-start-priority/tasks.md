## 1. Raise at the start

- [x] 1.1 Add `thread_priority::raise_started` with the Windows test `nfr_perf_011_windows_new_thread_is_raised_by_its_starter`.
- [x] 1.2 Call it for the simulated camera, capture, vision and audio threads; run the vision thread in a `crossbeam_utils` scope.
- [x] 1.3 Update `docs/design/14-system-architecture.md` §3.
- [x] 1.4 Start the clock of the simulated camera at the first read, and make the first read wait for the vision thread (design D4, D5).

## 2. Verification

- [x] 2.1 Run the diagnostic load step on the Windows runner: 0 drops, and no late camera frames at a camera open.
- [x] 2.2 Run `cargo xtask ci`, the Windows clippy and `openspec validate --all --strict`.
- [ ] 2.3 Run three Nightly runs and record the results in `openspec/GAPS.md`.
