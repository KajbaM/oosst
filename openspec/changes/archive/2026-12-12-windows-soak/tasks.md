## 1. Memory measurement and Nightly job

- [x] 1.1 Write the tests first: the memory of the own process is not 0 kB (`nfr_rel_002_soak_memory_of_own_process_is_not_zero`), the `VmRSS` line (`nfr_rel_002_soak_memory_reads_vm_rss_line`) and a missing process (`nfr_rel_002_soak_memory_of_missing_process_fails`). Then add `tests/common/memory.rs` (Linux `VmRSS`; Windows working set and private bytes) and use it in the soak. Verify: `cargo test --release -p oosst-station --test soak` on Linux, Windows clippy (`x86_64-pc-windows-gnu`).
- [x] 1.2 Add the job `soak-windows` to `nightly.yml`: `windows-latest`, `OOSST_SOAK_SECONDS=7200`, `OOSST_SOAK_FPS=100`, the soak test only. Verify: the workflow file parses; a Nightly run (after the merge) runs the job.

## 2. Windows measurement

- [x] 2.1 Run a shortened soak in the Windows 11 VM in release mode: `OOSST_SOAK_SECONDS=2400`, `OOSST_SOAK_WARMUP_SECONDS=600`, `OOSST_SOAK_FPS=100`. Record the memory at the start and the end, the growth after the warm-up, the p95 (for information only, VM timing) and the drops. Verify: the numbers are in openspec/GAPS.md ("Soak").
  - Result (2026-12-11, commit `f444e84`): working set 86432 → 92628 kB (6.1 MiB after the warm-up), private bytes 72216 → 78500 kB (6.1 MiB). The memory check passes. The test failed on the drop check (1943 pipeline drops, 31523 late camera frames of 247273), because the host was not idle and the VM did not get CPU time. VM timing is not valid for the drop and latency checks.
  - The memory tests of 1.1 pass in the VM (`cargo test --release -p oosst-station --test soak`).

## 3. Documents

- [x] 3.1 Update docs/19 §2.7, openspec/GAPS.md ("Soak"), `RELEASING.md` (a Windows soak row) and `CHANGELOG.md`. Verify: `cargo xtask ci`, `openspec validate --all --strict`.
- [x] 3.2 Check the first Nightly run of `soak-windows` after the merge. Verify: all checks pass, or the numbers go to openspec/GAPS.md with options for the owner.
  - Result (2026-12-12, Nightly run 48999346830, commit `23643a0`, `windows-latest`, 7200 s at 100 fps, 466 shots): the memory check passes (working set 53832 → 69860 kB after the warm-up, 15.6 MiB; private bytes 66008 → 88212 kB), and the p95 drift check passes (8.15 → 8.63 ms, 1.06 ×). The test failed on the drop check: 431 pipeline drops and 988 late camera frames of 726005, in bursts near the end (6692 s to 7023 s). The numbers and the options for the owner are in openspec/GAPS.md ("Soak").
