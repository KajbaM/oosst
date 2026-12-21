# Tasks

## 1. Tests first

- [x] 1.1 Write the unit tests of the windowed maximum: `nfr_rel_002_window_max_keeps_the_largest_value_and_its_kind` and `nfr_rel_002_window_max_rotates_and_a_read_does_not_reset` (`write_timing.rs`).
- [x] 1.2 Write `nfr_rel_002_diagnostics_show_commit_wait_and_write_time` (`session_actor/tests_flush.rs`): after full writes and a periodic write, the actor diagnostics have `history_wait_us`, and the History diagnostics have `write_us` and `snapshot_json_bytes`.

## 2. Station

- [x] 2.1 `write_timing.rs`: `WindowMax` with the last value, the largest value of the last 5 s and the largest value since start, each with its kind. Atomics only; a read does not reset a value (A6).
- [x] 2.2 History writer thread: time each `writer.handle` and `writer.close`, and record the duration and the op kind in `HistoryStats`. Record the byte length of `snapshot_json` in a full save. Show `write_us` and `snapshot_json_bytes` in `history` of `GET /api/v1/diagnostics`.
- [x] 2.3 Session actor: time the wait for each commit in `commit_history` and `periodic_write` (full or light). Show `history_wait_us` in `session` of `GET /api/v1/diagnostics` (A5).

## 3. Soak

- [x] 3.1 `latency_line` of `tests/soak.rs` shows the largest write, the largest actor wait (last 5 s and since start) and the `snapshot_json` bytes. No soak check or limit changes.
- [x] 3.2 `tests/common/mod.rs`: with `OOSST_TEST_STATION_LOG`, append the station stdout and stderr to that file.
- [x] 3.3 `nightly.yml`: set `OOSST_TEST_STATION_LOG` in the jobs `long` and `soak-windows`, and upload the file after a failure.

## 4. Documentation

- [x] 4.1 docs/17 §4.1 (the diagnostics fields), docs/19 §2.7 (the soak line), `openspec/GAPS.md` ("Soak", Windows) and `CHANGELOG.md`.

## 5. Verification

- [x] 5.1 `openspec validate --all --strict`, `npm --prefix web run build`, `cargo xtask ci` and a short soak (`OOSST_SOAK_SECONDS=120`).
- [x] 5.2 Read the next Windows Nightly soak and record the values in GAPS.
  - Done (2026-12-21): Nightly run 50675733201, `openspec/GAPS.md` section "Soak", Windows.
