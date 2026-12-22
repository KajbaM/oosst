# Tasks: planned-routes

- [x] 1.1 Read a range of the hub buffer: only final samples, one episode for each batch (`fr_net_008_live_range_gives_batches_of_consecutive_samples`, `fr_net_008_live_range_has_only_decided_samples`).
- [x] 1.2 Read a time range from storage, also from a version-1 session (`fr_net_008_stored_samples_of_a_time_range`).
- [x] 1.3 Give the statistics of a session, a series or a phase for the shot kinds of the request (`fr_net_008_statistics_of_a_series_and_of_shot_kinds`).
- [x] 1.4 Refuse wrong queries with 400 `invalid_args` (`nfr_sec_003_wrong_path_and_query_values_get_invalid_args`).
- [x] 1.5 Test the three routes over a real station and a WebSocket client (`tests/data_ranges.rs`).
- [x] 1.6 Update docs/17 and `openspec/GAPS.md`.
