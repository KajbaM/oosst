# Tasks: camera-calls-off-async

- [x] 1.1 Add `camera.answer_ms` to the simulated camera. Verify: the scenario tests of `oosst-core` pass.
- [x] 1.2 Move the driver calls to blocking threads. Verify: `crates/oosst-station/tests/slow_camera.rs` passes, and it fails with the old handlers.
- [x] 1.3 Describe it in `docs/design/14` and `docs/design/19`. Verify: `cargo xtask links` passes.
