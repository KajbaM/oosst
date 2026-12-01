# Appendix B and metric vector audit (task 2.3, 2026-11-27)

Each test vector of `oosst-spec/docs/appendix-b-test-vectors.md` and of `oosst-spec/docs/11-metrics-and-analytics.md` §7 has an automated test in `crates/oosst-core`. Each test asserts the expected value of the spec, with the spec tolerance or a smaller one. No vector is missing, and no asserted value differs from the spec.

| Vectors | Tests |
|---|---|
| B.1 scoring (71 rows: AR 20, AP 18, 50 m 11, 25 m precision 11, 25 m rapid fire 11) | `lib.rs` `fr_sco_002_fr_sco_003_nfr_acc_004_match_all_spec_scoring_vectors` reads `oosst-spec/data/scoring-test-vectors.json`. The 71 rows are equal to the appendix rows. |
| B.2 floating-point traps | `lib.rs` `fr_sco_003_nfr_acc_004_b2_floating_point_traps` (added in this audit), and the rows of B.1 |
| B.3 T1–T10 | `geometry/mod.rs` `fr_cal_001_t1…t5`, `fr_cal_002_t6…t8`, `fr_met_001_t9`, `fr_met_001_t10` (the `←` symbol is asserted since this audit) |
| B.4 C1–C3 | `geometry/mod.rs` `fr_cal_011_c1_…`, `fr_cal_010_c2_…`, `fr_cal_006_c3_tap_test_median_and_mad_ignore_outlier` |
| B.5 I1–I4 | `geometry/mod.rs` `fr_shot_008_i1…i4` |
| MV1–MV6, MV9–MV21 | `metrics/tests.rs` (the test names carry the MV id or the FR-MET id; MV15 also through the station API in `history/tests.rs`) |
| MV7 | `analysis.rs` `fr_met_004_group_summary_…`, `group.rs` `fr_met_004_mv7_enclosing_circle_and_elliptical_factor` |
| MV8 | `metrics/stats.rs` `fr_met_006_mv8_reference_vector` |

Notes:
- MV17 mode `aap`: `metrics::centers::shot_centers` returns the group MPI for `aap`, because the AAP comes from the trace. `shot_metrics` uses the own AAP of the trace; `metrics/tests.rs` `fr_met_002_aap_center_mode` checks it.
- B.1 asserts the score in tenths, not the formatted text. The text comes from the tenths (A16).

The review was made by searching the tests for each vector id and expected value, then reading the matched assertions.
