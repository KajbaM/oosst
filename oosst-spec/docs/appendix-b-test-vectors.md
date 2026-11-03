# Appendix B — Test Vectors

The implementation must reproduce these vectors **exactly**. Scoring vectors were generated from the normative algorithm in `07-targets-and-scoring.md` §4, using integer micrometre arithmetic. The machine-readable copy is `data/scoring-test-vectors.json`. Unit tests must load that file directly.

## B.1 Scoring vectors

The shot is placed at distance d from the centre (any direction). The projectile is the target default.

| Target | d (mm) | Proj. (mm) | Integer | Tenths | Decimal | Inner ten |
|---|---|---|---|---|---|---|
| `issf_10m_air_rifle` | 0 | 4.5 | 10 | 109 | 10.9 | X |
| `issf_10m_air_rifle` | 0.2 | 4.5 | 10 | 109 | 10.9 | X |
| `issf_10m_air_rifle` | 0.25 | 4.5 | 10 | 109 | 10.9 | X |
| `issf_10m_air_rifle` | 0.26 | 4.5 | 10 | 108 | 10.8 | X |
| `issf_10m_air_rifle` | 1.0 | 4.5 | 10 | 106 | 10.6 | X |
| `issf_10m_air_rifle` | 1.99 | 4.5 | 10 | 102 | 10.2 | X |
| `issf_10m_air_rifle` | 2.0 | 4.5 | 10 | 102 | 10.2 | X |
| `issf_10m_air_rifle` | 2.01 | 4.5 | 10 | 101 | 10.1 |  |
| `issf_10m_air_rifle` | 2.5 | 4.5 | 10 | 100 | 10.0 |  |
| `issf_10m_air_rifle` | 2.501 | 4.5 | 9 | 99 | 9.9 |  |
| `issf_10m_air_rifle` | 2.6 | 4.5 | 9 | 99 | 9.9 |  |
| `issf_10m_air_rifle` | 5.0 | 4.5 | 9 | 90 | 9.0 |  |
| `issf_10m_air_rifle` | 8.0 | 4.5 | 7 | 78 | 7.8 |  |
| `issf_10m_air_rifle` | 12.5 | 4.5 | 6 | 60 | 6.0 |  |
| `issf_10m_air_rifle` | 19.75 | 4.5 | 3 | 31 | 3.1 |  |
| `issf_10m_air_rifle` | 21.0 | 4.5 | 2 | 26 | 2.6 |  |
| `issf_10m_air_rifle` | 24.999 | 4.5 | 1 | 10 | 1.0 |  |
| `issf_10m_air_rifle` | 25.0 | 4.5 | 1 | 10 | 1.0 |  |
| `issf_10m_air_rifle` | 25.001 | 4.5 | 0 | 0 | 0.0 |  |
| `issf_10m_air_rifle` | 30 | 4.5 | 0 | 0 | 0.0 |  |
| `issf_10m_air_pistol` | 0 | 4.5 | 10 | 109 | 10.9 | X |
| `issf_10m_air_pistol` | 0.8 | 4.5 | 10 | 109 | 10.9 | X |
| `issf_10m_air_pistol` | 0.81 | 4.5 | 10 | 108 | 10.8 | X |
| `issf_10m_air_pistol` | 2.5 | 4.5 | 10 | 106 | 10.6 | X |
| `issf_10m_air_pistol` | 4.75 | 4.5 | 10 | 104 | 10.4 | X |
| `issf_10m_air_pistol` | 4.751 | 4.5 | 10 | 104 | 10.4 |  |
| `issf_10m_air_pistol` | 5.0 | 4.5 | 10 | 103 | 10.3 |  |
| `issf_10m_air_pistol` | 8.0 | 4.5 | 10 | 100 | 10.0 |  |
| `issf_10m_air_pistol` | 8.001 | 4.5 | 9 | 99 | 9.9 |  |
| `issf_10m_air_pistol` | 16.0 | 4.5 | 9 | 90 | 9.0 |  |
| `issf_10m_air_pistol` | 24.0 | 4.5 | 8 | 80 | 8.0 |  |
| `issf_10m_air_pistol` | 32.0 | 4.5 | 7 | 70 | 7.0 |  |
| `issf_10m_air_pistol` | 50.0 | 4.5 | 4 | 47 | 4.7 |  |
| `issf_10m_air_pistol` | 63.2 | 4.5 | 3 | 31 | 3.1 |  |
| `issf_10m_air_pistol` | 79.999 | 4.5 | 1 | 10 | 1.0 |  |
| `issf_10m_air_pistol` | 80.0 | 4.5 | 1 | 10 | 1.0 |  |
| `issf_10m_air_pistol` | 80.001 | 4.5 | 0 | 0 | 0.0 |  |
| `issf_10m_air_pistol` | 100 | 4.5 | 0 | 0 | 0.0 |  |
| `issf_50m_rifle` | 0 | 5.6 | 10 | 109 | 10.9 | X |
| `issf_50m_rifle` | 0.8 | 5.6 | 10 | 109 | 10.9 | X |
| `issf_50m_rifle` | 5.3 | 5.6 | 10 | 103 | 10.3 | X |
| `issf_50m_rifle` | 5.301 | 5.6 | 10 | 103 | 10.3 |  |
| `issf_50m_rifle` | 8.0 | 5.6 | 10 | 100 | 10.0 |  |
| `issf_50m_rifle` | 8.001 | 5.6 | 9 | 99 | 9.9 |  |
| `issf_50m_rifle` | 16.0 | 5.6 | 9 | 90 | 9.0 |  |
| `issf_50m_rifle` | 40.0 | 5.6 | 6 | 60 | 6.0 |  |
| `issf_50m_rifle` | 79.999 | 5.6 | 1 | 10 | 1.0 |  |
| `issf_50m_rifle` | 80.0 | 5.6 | 1 | 10 | 1.0 |  |
| `issf_50m_rifle` | 80.001 | 5.6 | 0 | 0 | 0.0 |  |
| `issf_25m_precision_pistol` | 0 | 5.6 | 10 | 109 | 10.9 | X |
| `issf_25m_precision_pistol` | 5.3 | 5.6 | 10 | 109 | 10.9 | X |
| `issf_25m_precision_pistol` | 5.301 | 5.6 | 10 | 108 | 10.8 | X |
| `issf_25m_precision_pistol` | 15.3 | 5.6 | 10 | 105 | 10.5 | X |
| `issf_25m_precision_pistol` | 15.301 | 5.6 | 10 | 104 | 10.4 |  |
| `issf_25m_precision_pistol` | 27.8 | 5.6 | 10 | 100 | 10.0 |  |
| `issf_25m_precision_pistol` | 27.801 | 5.6 | 9 | 99 | 9.9 |  |
| `issf_25m_precision_pistol` | 52.8 | 5.6 | 9 | 90 | 9.0 |  |
| `issf_25m_precision_pistol` | 100.0 | 5.6 | 7 | 71 | 7.1 |  |
| `issf_25m_precision_pistol` | 252.8 | 5.6 | 1 | 10 | 1.0 |  |
| `issf_25m_precision_pistol` | 252.801 | 5.6 | 0 | 0 | 0.0 |  |
| `issf_25m_rapid_fire_pistol` | 0 | 5.6 | 10 | 109 | 10.9 | X |
| `issf_25m_rapid_fire_pistol` | 16.8 | 5.6 | 10 | 109 | 10.9 | X |
| `issf_25m_rapid_fire_pistol` | 16.801 | 5.6 | 10 | 108 | 10.8 | X |
| `issf_25m_rapid_fire_pistol` | 27.8 | 5.6 | 10 | 106 | 10.6 | X |
| `issf_25m_rapid_fire_pistol` | 27.801 | 5.6 | 10 | 106 | 10.6 |  |
| `issf_25m_rapid_fire_pistol` | 52.8 | 5.6 | 10 | 100 | 10.0 |  |
| `issf_25m_rapid_fire_pistol` | 52.801 | 5.6 | 9 | 99 | 9.9 |  |
| `issf_25m_rapid_fire_pistol` | 64.8 | 5.6 | 9 | 97 | 9.7 |  |
| `issf_25m_rapid_fire_pistol` | 92.8 | 5.6 | 9 | 90 | 9.0 |  |
| `issf_25m_rapid_fire_pistol` | 252.8 | 5.6 | 5 | 50 | 5.0 |  |
| `issf_25m_rapid_fire_pistol` | 252.801 | 5.6 | 0 | 0 | 0.0 |  |

Boundary semantics checked by these vectors:
- **Touching counts.** d equal to S_n scores ring n (for example AR 2.5 → 10; AP 80.0 → 1).
- **Truncation, never rounding.** AR 0.26 → 10.8; AP 0.81 → 10.8.
- **Cap at 10.9** (d = 0 → 10.9).
- **Inner ten:** AR uses the "shot-out" rule (d ≤ 2.0 → X, equivalent to ≥ 10.2). AP uses the "touch" rule with the 5.0 mm inner ring (d ≤ 4.75 → X). A 10.4 is therefore not always an X (4.751 → 10.4, not X).
- **Misses** score 0 and 0.0. The rapid-fire target has no rings 1–4: beyond 252.8 mm is a miss.

## B.2 Floating-point trap (must be covered by a test)
In IEEE-754 double, `(10 + (2.5 − 19.75)/2.5) × 10` evaluates to 30.999999999999996. An implementation that computes the decimal score with floating-point `floor` therefore returns **3.0** for AR d = 19.75 mm, where the correct value is **3.1**. Other failing points include AR d = 21.0 (2.6) and AP d = 63.2 (3.1). Integer micrometre arithmetic (`07` §4.2) is mandatory, and the vectors above include these cases.

## B.3 Coordinate transform vectors (`10-coordinates-and-calibration.md` §4)

| Case | Inputs | Expected |
|---|---|---|
| T1 | u − u0 = +10 px, v − v0 = 0, s = 2 px/mm, φ = 0, Z = 0, no mirror | a = (−5.000, 0.000) |
| T2 | T1 with `mirror_h` (raw u mirrored before the offset) | a = (+5.000, 0.000) |
| T3 | u − u0 = 0, v − v0 = +10 px, s = 2 | a = (0.000, +5.000) |
| T4 | a_cam = (10, 0), φ = 10° | a_rot = (9.848, −1.736) |
| T5 | a_rot = (1, 1), Z = (0.5, −0.25) | a = (1.5, 0.75) |
| T6 | rotate 90 cw, raw (u_r, v_r) = (100, 50), raw frame 640×480 | oriented (u, v) = (429, 100), frame 480×640 |
| T7 | rotate 180, raw (100, 50), 640×480 | (539, 429) |
| T8 | rotate 270 cw, raw (100, 50), 640×480 | (50, 539) |
| T9 | Direction of (x, y) = (1, 1) | 45°; arrow ↗ |
| T10 | Direction of (x, y) = (−1, 0) | 270°; arrow ← |

## B.4 Calibration vectors
| Case | Inputs | Expected |
|---|---|---|
| C1 | Last-shot correction: last (3, −1), click (0, 0), Z_old (0.5, 0.5) | Z_new = (−2.5, 1.5) |
| C2 | MPI zero: shots (1, 1), (3, 1), (2, 4), target point (0, 0) | ΔZ = (−2, −2) |
| C3 | Tap test Δ_i = {11.2, 12.0, 12.4, 11.8, 12.1, 30.0} ms | av_offset = median = 12.05 ms. MAD of all six = 0.3 ms. Accepted. The outlier 30.0 does not shift the median. |

## B.5 Shot interpolation vectors (`09` §7)
| Case | Samples (t_ms: x, y) | t_shot | Expected |
|---|---|---|---|
| I1 | 100: (0, 0); 110: (1, 0) | 105 | (0.5, 0.0) |
| I2 | 100: (0, 0); 110: (1, 2) | 107.5 | (0.75, 1.5) |
| I3 | 100: (0, 0); gap; 200: (5, 5), with gap_break 40 ms, interp_max 25 ms | 120 | Nearest valid sample within 25 ms → (0, 0), flag `pos_approx` |
| I4 | as I3 | 150 | No sample within 25 ms → `unscored` |

## B.6 Metric vectors
Defined in `11-metrics-and-analytics.md` §7 (synthetic traces with analytically known metric values).
