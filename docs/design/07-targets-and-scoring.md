# 07 — Targets and Scoring

This document is the **single authoritative source** for target geometry and scoring. Earlier prototypes used wrong ring tables and non-ISSF decimal formulas (`02-legacy-analysis-and-lessons.md` §3.1). The implementation must match the data and the test vectors here exactly.

Source of all ISSF data: **ISSF Rule Book, Edition 2025 (Third Print 10/2026), effective 19 October 2026.** It is linked from issf-sports.org/rules. Rule numbers are given per target. Machine-readable definitions are in `data/targets/*.json`, and the test vectors are in `data/scoring-test-vectors.json` and Appendix B.

---

## 1. Disciplines in scope

| Discipline | Target id | Nominal distance | Target-centre height | Projectile (gauging) | Qualification scoring |
|---|---|---|---|---|---|
| 10 m Air Pistol | `issf_10m_air_pistol` | 10 m | 1.40 m | 4.5 mm | Integer (finals decimal) |
| 10 m Air Rifle | `issf_10m_air_rifle` | 10 m | 1.40 m | 4.5 mm | **Decimal** |
| 25 m Pistol / Sport Pistol, precision stage; 25 m Centre-Fire precision; 25 m Standard Pistol | `issf_25m_precision_pistol` | 25 m | 1.40 m | 5.6 mm (.22). Centre fire: actual calibre, 7.62–9.65 mm | Integer |
| 25 m Pistol / Centre-Fire rapid (duel) stage | `issf_25m_rapid_fire_pistol`. Rule 6.3.4.4: "for the 25m Rapid-Fire Pistol event and the Rapid-Fire stages of the 25m Centre Fire and 25m Pistol events". | 25 m | 1.40 m | 5.6 mm (CF: actual calibre) | Integer |
| 25 m Rapid Fire Pistol | `issf_25m_rapid_fire_pistol` | 25 m | 1.40 m | 5.6 mm | Integer (finals: hit/miss at ≥ 9.7) |
| 50 m Pistol | `issf_25m_precision_pistol` (same face) | 50 m | 0.75 m | 5.6 mm | Integer |
| 50 m Rifle (bonus, not in the v1 focus) | `issf_50m_rifle` | 50 m | 0.75 m | 5.6 mm | Decimal (prone), integer (3P) |

In the UI, decimal and integer are **display and total modes**. **Both values are always computed and stored for every shot.** The discipline preset only chooses the default for totals.

## 2. Official target dimensions

Diameters are in mm. "Black" is the black aiming area, which is the **detection reference** for the camera.

### 2.1 10 m Air Rifle (rule 6.3.4.3)
| Ring | 10 | 9 | 8 | 7 | 6 | 5 | 4 | 3 | 2 | 1 |
|---|---|---|---|---|---|---|---|---|---|---|
| Ø | 0.5 (dot) | 5.5 | 10.5 | 15.5 | 20.5 | 25.5 | 30.5 | 35.5 | 40.5 | 45.5 |

- Tolerance ±0.1. Ring lines 0.1–0.2 mm.
- **Black** Ø 30.5 covers rings 4–9. The 10 is a **white dot**.
- **Inner ten:** awarded when the 10-dot is *completely shot out*.
- Card ≥ 80×80 (170×170 recommended).
- Projectile 4.5 mm.

### 2.2 10 m Air Pistol (rule 6.3.4.6)
| Ring | 10 | 9 | 8 | 7 | 6 | 5 | 4 | 3 | 2 | 1 |
|---|---|---|---|---|---|---|---|---|---|---|
| Ø | 11.5 | 27.5 | 43.5 | 59.5 | 75.5 | 91.5 | 107.5 | 123.5 | 139.5 | 155.5 |

- **Inner ten** ring Ø 5.0.
- **Black** Ø 59.5 covers rings 7–10.
- Ring lines 0.1–0.2 mm. Card 170×170. Projectile 4.5 mm.

### 2.3 25 m Precision Pistol / 50 m Pistol (rule 6.3.4.5)
| Ring | 10 | 9 | 8 | 7 | 6 | 5 | 4 | 3 | 2 | 1 |
|---|---|---|---|---|---|---|---|---|---|---|
| Ø | 50 | 100 | 150 | 200 | 250 | 300 | 350 | 400 | 450 | 500 |

- **Inner ten** Ø 25.
- **Black** Ø 200 covers rings 7–10.
- Ring lines 0.2–0.5 mm. Card width 550, height 520–550.

### 2.4 25 m Rapid Fire Pistol (rule 6.3.4.4)
| Ring | 10 | 9 | 8 | 7 | 6 | 5 |
|---|---|---|---|---|---|---|
| Ø | 100 | 180 | 260 | 340 | 420 | 500 |

- **Rings 1–4 do not exist.**
- **Inner ten** Ø 50.
- **Black** Ø 500 is the whole scoring area.
- White horizontal aiming lines (125×5 mm) left and right of the centre.
- Ring lines 0.5–1.0 mm.

### 2.5 50 m Rifle (rule 6.3.4.2)
| Ring | 10 | 9 | 8 | 7 | 6 | 5 | 4 | 3 | 2 | 1 |
|---|---|---|---|---|---|---|---|---|---|---|
| Ø | 10.4 | 26.4 | 42.4 | 58.4 | 74.4 | 90.4 | 106.4 | 122.4 | 138.4 | 154.4 |

- **Inner ten** Ø 5.
- **Black** Ø 112.4 covers rings 4–10 and part of ring 3.
- Ring lines 0.2–0.3 mm.

### 2.6 Target-centre heights (rule 6.4.6.1)

| Range | Height | Tolerance |
|---|---|---|
| 10 m | 1.40 m | ±0.05 |
| 25 m | 1.40 m | +0.10 / −0.20 |
| 50 m | 0.75 m | ±0.50 |

## 3. Target definition format (`oosst.target.v1`)

```json
{
  "schema": "oosst.target.v1",
  "id": "issf_10m_air_pistol",
  "name": "10 m Air Pistol (ISSF)",
  "source": "ISSF Rule Book … rule 6.3.4.6",
  "card": {"width_mm": 170, "height_mm": 170, "min_visible_mm": 170},
  "rings": [{"score": 10, "diameter_mm": 11.5}, {"score": 9, "diameter_mm": 27.5}, "…", {"score": 1, "diameter_mm": 155.5}],
  "ring_line_width_mm": 0.15,
  "black": {"diameter_mm": 59.5, "covers": "rings 7-10"},
  "white_center_dot": false,
  "inner_ten": {"rule": "touch", "reference_diameter_mm": 5.0},
  "default_projectile_diameter_mm": 4.5,
  "gauging": "outward",
  "decimal": {"model": "linear", "max_tenths": 109},
  "detection_reference": {"feature": "black_disk", "diameter_mm": 59.5},
  "labels": {"numbers": true}
}
```

Validation rules, enforced by the core and the custom-target editor:
- Ring scores are strictly decreasing integers from 10 to 1, and diameters are strictly increasing.
- Each size is more than 0 mm and 10 000 mm or less (*2026-12-25*, `session-file-values`): the scoring calculates with integer micrometres (§4), and this limit keeps each product in the range of an `i64`.
- `detection_reference.feature` is `black_disk`.
- `inner_ten.rule` ∈ {`none`, `touch`, `shot_out`, `decimal_threshold`}. `decimal_threshold` needs `threshold_tenths` from 10 to 109.
- `gauging` ∈ {`outward`, `inward`}. Inward gauging is used by some non-ISSF national targets.
- `decimal.max_tenths` is from 10 to 109. Each decimal model needs two rings or more.
- For `decimal.model` = `linear` or `equal_tenths_of_10band`, the ring radius step must be uniform within ±0.05 mm. Otherwise the model must be `per_band`.

Custom targets (user-defined, for example national or club targets) use the same format and are fully supported.

## 4. Scoring algorithm (normative)

Inputs:
- Aim point (x, y) in nominal mm (`10-coordinates-and-calibration.md`).
- Target definition T.
- Projectile diameter P. **Precedence:** session override (New session dialog) > equipment-profile override > discipline (`data/disciplines.json`) > `T.default_projectile_diameter_mm`. For example, set 9.65 mm for .38 centre fire. The effective value is stored per session (`session.projectile_mm`). *Added 2026-12-23 (`effective-projectile`):* the corrections, the metrics, the zone colours, the shot markers, the exports and the report use the same P as the score. The core function `Target::with_projectile` gives the target with this P.

**All comparisons use integer micrometres** to avoid floating-point boundary errors. A naive float implementation gets these wrong. Example: AR d = 19.75 mm gives `(10 + (2.5 − 19.75)/2.5) × 10` = 30.999999999999996 in IEEE double, so the naive floor yields **3.0** instead of the correct **3.1**.

```
r_p   = P/2
d_um  = round(1000 · sqrt(x² + y²))                    // distance of shot centre, µm
R_n   = round(1000 · diameter_n / 2)                   // ring radius, µm
S_n   = R_n + round(1000·r_p)    (outward gauging)     // "touching the line counts"
      = R_n − round(1000·r_p)    (inward gauging)
```

With inward gauging, S_n is negative when the ring is smaller than the projectile. No shot scores such a ring. *Added 2026-12-22 (FR-SCO-002, `inward-gauging-small-ring`).*

### 4.1 Integer score
`score_int = max{ n : d_um ≤ S_n }`, or **0 (miss)** if d_um > S_min (outside the outermost ring).

### 4.2 Decimal score (`decimal.model = linear`, ISSF)
ISSF divides each ring band into ten equal decimal zones. The maximum value is 10.9, and values are truncated, never rounded.

```
n_top  = highest ring score of the target (10 for all ISSF targets)
w_um   = R_(n_top−1) − R_(n_top)                        // uniform ring radius step
Stop_um = S_(n_top)
if score_int == 0:  tenths = 0                          // displayed "0.0"
else:               tenths = floor( (10·n_top·w_um + 10·(Stop_um − d_um)) / w_um )   // integer floor division
                    tenths = clamp(tenths, 10·score_int, 10·score_int + 9)
                    tenths = min(tenths, max_tenths)    // 109 → 10.9
score_dec = tenths / 10   (store `tenths` as an integer; format with one decimal)
```
For n_top = 10 the numerator is `100·w_um + 10·(S10_um − d_um)`.

Mathematically this is `score_dec = floor₀.₁(10 + (S10 − d)/w)`, capped at 10.9. For ISSF 10 m AR, 10 m AP and 50 m Rifle, S10 = w, which gives the well-known `floor₀.₁(11 − d/w)`. The construction guarantees `floor(score_dec) == score_int` for every scoring shot.

*Added 2027-01-01 (`decimal-in-its-ring`):* the limit to the ring of the integer score applies to each decimal model. It does not change a score of an ISSF target. It is necessary for custom targets: a highest ring below 10, skipped ring scores, and ring steps that use the ±0.05 mm tolerance (§3).

> **Open question Q-SCO-1.** On the 25 m targets, S10 ≠ w: the 10-ring radius plus the projectile radius differs from the ring step. The linear model then gives 10.9 for d ≤ 5.3 mm (precision) and d ≤ 16.8 mm (rapid fire). The ISSF "Rules for Paper Target Scoring" annex and EST vendor documentation were not available to confirm how electronic targets subdivide the 10 ring there. The model is kept configurable (`decimal.model`: `linear` | `equal_tenths_of_10band`). **`equal_tenths_of_10band`** divides the top ring's zone [0, S10] into ten equal parts: for the top ring, `tenths = 10·n_top + min(9, floor(10·(Stop_um − d_um) / Stop_um))`; all other rings use `linear`. Pistol qualification is scored in integers, so this only affects decimal displays and the 25 m finals hit/miss mode.

### 4.3 Decimal score (`per_band`, custom targets with non-uniform rings)
Rings are numbered by score. Ring n's zone is (S_(n+1), S_n], and the top ring's zone is [0, S_top].
- For ring n < n_top: `tenths = 10·n + floor(10·(S_n − d)/b_n)` with band width `b_n = S_n − S_(n+1)`, using integer µm arithmetic.
- For the top ring: the same, with the borrowed width `b_top = S_(n_top−1) − S_(n_top)`.
- Cap at `max_tenths`.

### 4.4 Inner ten (X)
Evaluated only when `score_int == 10`:

| Rule | Condition | Used by |
|---|---|---|
| `touch` | d_um ≤ round(1000·D_inner/2) + round(1000·r_p) | 10 m AP (Ø 5.0 → d ≤ 4.75 mm); 25/50 m pistol (Ø 25 → d ≤ 15.3); 25 m RF (Ø 50 → d ≤ 27.8); 50 m rifle (Ø 5 → d ≤ 5.3, *inferred*) |
| `shot_out` | d_um ≤ round(1000·r_p) − round(1000·D_dot/2) | 10 m AR (dot Ø 0.5 → d ≤ 2.0 mm, equivalent to decimal ≥ 10.2) |
| `decimal_threshold` | tenths ≥ threshold | Custom targets and special modes |

### 4.5 Totals
- `total_int = Σ counted_int`.
- `total_tenths = Σ counted_tenths` (integer). It is displayed as `total_tenths/10` with 1 decimal.
- Totals sum the **counted** values (`counted_int`, `counted_tenths`, `16` §4.3). These equal the score for `status = valid` shots, are 0 for out-of-window shots under the `zero` policy, and are 0 for every other status.
- Only kind `match` (or `practice` in free training) counts towards the result. Sighters and calibration shots are summed separately.

### 4.6 Hit/miss evaluation (finals mode, 25 m)
`hit = tenths ≥ hit_threshold_tenths`. The thresholds are 102 for 25 m Pistol finals and 97 for 25 m Rapid Fire finals (ISSF rules 6.17.5). `data/disciplines.json` has them as `final_hit_threshold_tenths`. OOSST has no hit/miss mode yet (FR-SCO-007, change `could-requirements-backlog`).

## 5. Geometry helpers

| Helper | Definition |
|---|---|
| Ring radius for drawing | R_n = diameter_n / 2 |
| "10.0 zone" (would-score-10 region) | d ≤ S_10 (in mm: 2.5 AR, 8.0 AP, 27.8 25 m precision, 52.8 RF, 8.0 50 m rifle) |
| Ring width w | Used by the colour modes and speed normalisation (`13-ui-ux-specification.md` §10.2) |
| Direction | `direction_deg = atan2(x, y)` normalised to [0, 360) (`10-coordinates-and-calibration.md` §2) |

## 6. Reduced-distance targets
The **printed** target is the official target scaled by k = D/D_nom (`10-coordinates-and-calibration.md` §7). Scoring always uses the **nominal** dimensions and the **nominal** projectile, because all aim coordinates are in nominal mm.

## 7. Test vectors
Test vectors are generated from §4, using integer micrometres. The full list is in Appendix B and `data/scoring-test-vectors.json`. Examples:

| Target | d (mm) | Integer | Decimal | X |
|---|---|---|---|---|
| 10 m AR | 0 | 10 | 10.9 | X |
| 10 m AR | 0.26 | 10 | 10.8 | X |
| 10 m AR | 1.0 | 10 | 10.6 | X |
| 10 m AR | 2.0 | 10 | 10.2 | X |
| 10 m AR | 2.01 | 10 | 10.1 | |
| 10 m AR | 2.5 | 10 | 10.0 | |
| 10 m AR | 2.501 | 9 | 9.9 | |
| 10 m AR | 8.0 | 7 | 7.8 | |
| 10 m AR | 25.001 | 0 | 0.0 | |
| 10 m AP | 0.81 | 10 | 10.8 | X |
| 10 m AP | 4.75 | 10 | 10.4 | X |
| 10 m AP | 4.751 | 10 | 10.4 | |
| 10 m AP | 8.001 | 9 | 9.9 | |
| 10 m AP | 50.0 | 4 | 4.7 | |
| 25 m RF | 64.8 | 9 | 9.7 | |
| 25 m precision | 100.0 | 7 | 7.1 | |
