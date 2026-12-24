# Tasks: disk-full-recovery

- [x] 1.1 Wait 1 s before the next automatic try after a failed write. Verify: `nfr_rel_011_a_full_disk_gets_one_try_per_second` passes.
- [x] 1.2 Add `history.problem` and use it for the banner, the footer and the diagnostics page. Verify: `nfr_rel_011_a_good_write_after_a_failed_one_is_a_warning` and the `FR-UI-004 NFR-REL-011` browser test pass.
- [x] 1.3 Run the real station on a full disk. Verify: about 1 failed write per second (before: 200), no banner after the recovery, and `PRAGMA integrity_check` is `ok`.
