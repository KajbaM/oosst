## 1. Count

- [x] 1.1 Add `pipeline_drops_before` and the field `pipeline_drops_since_station_start` to the camera counters, with the test `nfr_rel_002_pipeline_drops_since_station_start_survive_a_restart`.
- [x] 1.2 Make the soak test check `pipeline_drops_since_station_start`.
- [x] 1.3 Add the field to `docs/design/17-api-and-protocol.md` §3.8.

## 2. Verification

- [x] 2.1 Run `cargo xtask ci`, the Windows clippy and `openspec validate --all --strict`.
- [ ] 2.2 Run one Nightly and record the drop count of the load step and of the 2 h soak in `openspec/GAPS.md`.
