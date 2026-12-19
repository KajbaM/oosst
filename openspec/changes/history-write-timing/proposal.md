# Proposal

## Why

The Windows Nightly soak (`soak-windows`, `crates/oosst-station/tests/soak.rs`, NFR-REL-002) shows stalls of 400 ms to 1956 ms in the stage "vision to actor". The stage "in actor" stays at 2 µs. The cause is not known (`openspec/GAPS.md`, section "Soak").

A read-only review found the most probable cause (hypothesis 1), but no measurement shows it:

- The session actor waits for each History commit: `commit_history` and `periodic_write` in `session_actor/mod.rs`, and the commit of each shot.
- The History writer thread rewrites the whole `snapshot_json` in a full write. The library uses WAL mode with `synchronous=FULL` (NFR-REL-001). On Windows, `FlushFileBuffers` and the virus scanner can make a commit slow.
- The input loop (`run_inputs` in `main.rs`) also waits for the actor (`InputView` each 20 ms, the `AudioShot` reply). So the camera samples do not move while a commit is slow.
- `HistoryStats` counts the commits, but records no duration. So the diagnostics do not show a slow commit.

## What Changes

This change measures only. It changes no behaviour, no soak check and no soak limit.

- The History writer thread records the duration of each writer op with `std::time::Instant`. `HistoryStats` keeps, with atomics only: the last duration, the largest duration of the last 5 s, the largest duration since start, the op kind of each largest value, and the byte length of the last `snapshot_json` of a full save.
- The session actor records the time that it waits for each commit (full or light write): the last wait, the largest wait of the last 5 s and the largest wait since start. Only the actor records it (A5).
- A read never resets a value, so all clients read the same values (A6). Two buckets rotate by the time index `elapsed / 5 s`.
- `GET /api/v1/diagnostics` shows `history.write_us`, `history.snapshot_json_bytes` and `session.history_wait_us`.
- Each soak line (`latency_line`) shows the largest write, the largest actor wait (last 5 s and since start) and the `snapshot_json` bytes.
- `tests/common/mod.rs` writes the station stdout and stderr to the file that `OOSST_TEST_STATION_LOG` names. The Nightly jobs `long` and `soak-windows` set it and upload the file after a failure.
- Requirement ids: NFR-REL-002 (tests and diagnostics; the requirement text does not change).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. No requirement lists the diagnostics fields. docs/17 §4.1 lists them, and this change updates that list. So `.openspec.yaml` has `skip_specs: true`.

## Impact

- `crates/oosst-station/src/write_timing.rs` (new), `history/mod.rs`, `session_actor/mod.rs`, `diagnostics.rs`, `main.rs` (module).
- Tests: `write_timing.rs` (unit), `session_actor/tests_flush.rs`, `tests/soak.rs` (`latency_line`), `tests/common/mod.rs`.
- `.github/workflows/nightly.yml`.
- Docs: docs/17 §4.1, docs/19 §2.7, `openspec/GAPS.md` ("Soak"), `CHANGELOG.md`.
