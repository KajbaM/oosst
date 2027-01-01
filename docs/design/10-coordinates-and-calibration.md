# 10 — Coordinates, Transforms and Calibration

This document defines every coordinate system, every transform from a camera detection to a scored aim point, and every calibration procedure. **All components must implement these formulas exactly. Implement them in exactly one place, the core library.**

---

## 1. Physical principle

A camera is rigidly attached to the gun and looks at a paper target. When the gun's aim point moves by Δ on the target, the target's image moves by approximately **−Δ·s** pixels, where *s* is the scale in px per mm. It moves in the opposite direction because the camera turns with the gun. The software measures where the target's black aiming circle appears in the image. From that it computes where the gun points relative to the target centre.

Assumptions (valid for all supported setups):
- The target plane is perpendicular to the line of sight. Angles are small (< 2°), so perspective distortion is negligible.
- The camera is fixed relative to the bore and sights. Any constant misalignment is removed by **zeroing** (§6).
- The lens has low distortion near the image centre. The station does not correct the distortion (`21` §12).

---

## 2. Coordinate systems

| Frame | Symbol | Units | Origin | Axes |
|---|---|---|---|---|
| **Raw image** | (u_r, v_r) | px (sub-pixel float) | Top-left pixel centre = (0,0) | u right, v down, as delivered by the camera |
| **Oriented image** | (u, v) | px | Same, after the mounting orientation transform (§3) | +u = target-right, +v = target-down, as seen *through the camera* |
| **Target (nominal)** | (x, y) | **nominal mm** | Centre of the target's 10 ring | +x = right, +y = up, as seen by the shooter |
| **Session time** | t | µs (int64) | Session start (monotonic clock) | — |

**Nominal mm** means millimetres on the *full-size official target*. A physically scaled target at a reduced distance prints the same pattern smaller (§7), but all software computations stay in nominal mm. That keeps scoring, metrics and stored data independent of the practice distance.

Angles and directions:
- **Shot direction angle** θ is in degrees, measured **clockwise from 12 o'clock** (up = 0°, right = 90°, down = 180°, left = 270°): `θ = atan2(x, y)`, normalised to [0, 360).
- **Clock position** for display = `round(θ / 30)`, where 0 maps to 12. The 8-way arrow (↑ ↗ → ↘ ↓ ↙ ← ↖) = `round(θ / 45) mod 8`.

---

## 3. Mounting orientation transform

The camera may be mounted rotated or mirrored, for example upside down under the barrel. The orientation setting maps raw detections into the oriented frame. It is **applied to detected coordinates, not to pixels.** The preview image is transformed for display on the client, using the same setting.

Settings:
- `orientation.rotate` ∈ {0, 90, 180, 270} (clockwise).
- `orientation.mirror_h` (bool).
- `orientation.mirror_v` (bool).

With W, H the raw frame size and (u_r, v_r) a raw point, the transforms are applied in this order: mirror, then rotate.

```
mirror_h: u' = (W−1) − u_r            mirror_v: v' = (H−1) − v_r
rotate 90 cw:  (u, v) = ((H'−1) − v', u')     frame becomes H'×W'
rotate 180:    (u, v) = ((W'−1) − u', (H'−1) − v')
rotate 270 cw: (u, v) = (v', (W'−1) − u')
```

Here W', H' are the frame dimensions before rotation. The oriented frame size (W_o, H_o) swaps width and height for 90° and 270°.

**Manual orientation (*refined 2026-11-10*):** Settings → Calibration sets `rotate`, `mirror_h`, `mirror_v` and the roll φ (§4.5) for the current equipment profile and the target. Each apply creates a calibration version (§8). The client shows the raw preview image and its debug overlay in the oriented, roll-corrected frame with one CSS transform: mirror, then rotate clockwise by `rotate` + φ. A quarter turn scales the image to fit the frame. The station preview stays raw, so the preview costs no extra work per frame.

**Orientation wizard requirement (FR-CAL-002):** the wizard asks the user to move the muzzle to the right, then up. It checks that the computed aim point moves +x, then +y. If not, it proposes the matching mirror and rotate setting.

*Refined 2026-11-11 (`oosst_core::wizard`):* a move is complete when the raw target centre has moved by at least the smallest move from the start point and then stays still for 300 ms. "Still" means that the samples of the last 300 ms are within 15 % of the move length of the newest sample. The step maps each raw move through the current orientation and roll. The right move must have a positive, dominant x component. The up move must have a positive, dominant y component. If a move fails, the step tries rotate 0, 90, 180 and 270 with and without `mirror_h` (with `mirror_v` false, because `mirror_v` equals `mirror_h` plus 180°) and proposes the first setting that passes both moves. If no setting passes, the step has no proposal and the user repeats the moves.

*Start point and smallest move (2026-12-31):* the smallest move is one radius of the black disc, but at most half of the room between a disc in the centre and the edge of the image on its short side, and at least 0.3 radii. The start point comes only from a gun that is still: the samples of 300 ms are within 25 % of the smallest move. Then the start point follows the still samples with a time constant of 2 s. Before, the start point was the first sample, and the smallest move was 30 px for each image size. In a simulation of 40 shooters with a hold of σ = 4 mm (10 m air pistol, 3.2 px/mm, 16 s), the wobble alone gave a wrong move for 27 shooters, and the lift of the gun for all 40. With this rule, the number is 0 in both cases. A disc that almost fills the image leaves little room. Then the wobble can still be a move, and a support for the gun helps.

---

## 4. From detection to aim point

### 4.1 Inputs per frame
The detector provides the following, in the **raw** image frame (§3 then maps them to the oriented frame):
- Circle centre **c** = (u, v).
- Radius **r** in px.
- A confidence and quality flags (see `08-vision-pipeline.md`).

### 4.2 Scale *s* (px per nominal mm)
`s = r / R_ref`

R_ref is the nominal radius of the detected reference feature, which is normally the **black aiming area** of the active target (for example, 29.75 mm for 10 m Air Pistol). It is defined per target in `07-targets-and-scoring.md`.

Scale modes (`calibration.scale_mode`):

| Mode | Behaviour |
|---|---|
| `locked` (**default after calibration**) | Use `s_locked`, measured by the scale step of the calibration wizard: the median of r over ≥ 1 s of steady aiming. Per-frame r is used only as a **plausibility gate**: detections whose r deviates more than `gate.radius_pct` (default 20 %, `08` §6.1) from `R_ref·s_locked` are rejected. |
| `auto` | The caller of the core gives an estimate of `s`, and the core refuses a transform without one. The station gives the scale of the camera calibration (the last "Lock scale"). *Not built:* a running estimate from the radii of the newest detections. |
| `manual` | The user enters *s* directly (diagnostics only). |

A scale is valid for the raw image size of its lock only. A camera mode with another size can show another part of the scene, so the station does not convert the scale. For another size the camera has no scale for the target: the samples have no aim point, the station refuses a camera session, and the wizard measures the scale again (*2026-12-27*, `camera-frame-size`).

**Why locked is the default:** a per-frame scale makes every aim coordinate inherit radius noise. Radius noise is larger than centre noise, and it is biased when the circle is partially outside the frame. Locking removes both effects.

### 4.3 Raw aim in the camera frame
Let **p0** = (u0, v0) be the **reference pixel**. By default this is the oriented image centre, ((W_o−1)/2, (H_o−1)/2). It is not changed by zeroing; zeroing works in mm (§6).

```
a_cam.x = −(u − u0) / s
a_cam.y = +(v − v0) / s
```

Sign check: if the gun turns right, the target appears further left (u decreases), so a_cam.x increases. If the gun turns up, the target appears lower (v increases), so a_cam.y increases. ✔

### 4.5 Roll correction
The camera may be rotated around its optical axis by a small angle φ relative to the gun's vertical axis. This is the **camera roll**, not the shooter's cant.

```
a_rot = R(−φ) · a_cam,   R(α) = [[cos α, −sin α], [sin α, cos α]]
```

φ is in degrees, counter-clockwise positive, and is measured by the roll wizard (§6.4). The default is 0.

### 4.6 Zero offset (calibration offset)
```
a = a_rot + Z
```
**Z** = (Zx, Zy) is in nominal mm. The final aim point **a** = (x, y) is the point scored and displayed.

Convention: Z is *added*. A correction that moves the shots right by 2 mm adds +2 to Zx. (One old prototype subtracted the offset and had inverted left/right buttons; do not repeat that.)

### 4.7 Complete formula (reference)
```
(u, v)   = orient(u_r, v_r)                     // §3
a_cam    = (−(u−u0)/s, (v−v0)/s)                // §4.2–4.3
a        = R(−φ)·a_cam + Z                      // §4.5–4.6
```
Each stored aim sample keeps the raw detection (u_r, v_r, r) **and** the calibration version. This allows the transform to be recomputed later (§8).

---

## 5. Physical scaling and optics (setup aids)

Symbols:
- D_nom: nominal distance of the discipline (for example, 10 m), from the firing line to the target face.
- D: practice distance, from the muzzle to the target face. The camera is near the muzzle, so D is also the camera distance.
- e: eye offset, the horizontal distance from the eye to the muzzle (default 0.7 m, `tools.eye_offset_m`).
- k = (D + e) / (D_nom + e): the target print scale (§7). A physical target printed at k × nominal size, viewed from the eye at D + e, subtends the same angle as the real target at D_nom + e. With e = 0, k = D / D_nom.
- f: lens focal length (mm).
- p: sensor pixel pitch (mm, for example 0.003).
- W_px: image width in px.

Derived (all distances in mm):
```
px per nominal mm:            s_expected = f · k / (D · p)
field of view (nominal mm):   FOV_x = W_px · p · D / (f · k)
black diameter in px:         2 · R_black · s_expected
```

Example: 10 m Air Pistol at D = 5 m, e = 0, k = 0.5, f = 50 mm, p = 3 µm, W = 640.
- s = 50·0.5/(5000·0.003) = 1.67 px/mm.
- FOV_x = 384 nominal mm.
- Black diameter = 99 px.

**Recommended working range (NFR-ACC-003):** a black circle diameter of at least 60 px in the image, with the full black circle visible while aiming at the 10 ring. The setup assistant shows the current values and warns when the diameter is less than 60 px.

Because focal length and pixel pitch are optional inputs, the camera, lens and FOV can be anything (a user requirement). The software calibrates the scale from the target itself (§4.2). Optics data is used only for the setup assistant and the lens calculator.

---

## 6. Calibration procedures

All procedures are available in the **Calibration wizard** (`13-ui-ux-specification.md` §7.5). Each one can also be run individually. The results are stored in the active **calibration profile** (§9).

**Wizard runtime (FR-CAL-007).** One state machine in the core (`oosst_core::wizard`) runs the steps. It is a pure function of the raw detections, the frame times and the user actions accept, retry and skip.
- The wizard runs inside a camera session in a calibration phase (`12` §3.5). The session actor owns the wizard and gives it each valid camera sample of the session (raw pixels and frame time).
- The wizard starts from the parameters that the camera path applies now: the current version, or the camera calibration without a version (§8). Each step starts from the results that the earlier steps accepted.
- *Added 2026-12-24 (`wizard-without-scale`):* on a new station, the camera has no scale for the target. The wizard then starts from the current version, else from the app settings. The samples go to the wizard with their raw pixels and have no aim point, because the steps up to the scale lock need only raw pixels. The user cannot skip the scale lock. Its accept creates the camera calibration, and from the next frame the session has aim points. A wizard that stops before the scale lock discards its session.
- When the user accepts a result that changes the parameters, the station stores a version with reason `wizard`. The version applies from now: the camera path uses it from the next frame, and the session records the version-change event at the time of that frame. Earlier samples keep their version.
- The version has the current parameters with only the value of the accepted step changed. Thus a change that a client stores while the wizard runs stays. The zeroing step adds its result to the zero of the wizard start, so the station refuses a zero change before this step ends.
- In simulator mode, the station stores wizard versions only in a library that is not the user's default library (for example, the temporary library of tests and E2E runs). With the default library, the wizard shows the result and states that it is not stored.
- The device check and the teach step use values that the station measures: the delivered frame rate, the flicker and the exposure controls of the camera, and the taught fingerprints. The core decides (`13` §7.5).
- **Trigger as the accept action (FR-CAL-017).** *Added 2026-12-27 (`trigger-accept`).* A click moves the gun, so in the steps orientation, image quality, scale lock and roll a shot sound also accepts the step (`Wizard::trigger`).
  - The sound must pass the audio gates of a shot (`09` §5.1: level, rise, refractory time, relative level, fingerprint). The gates of the aim point and the recoil do not apply, because before the scale lock there is no aim point.
  - The target must be in view for 0.5 s before the sound, without a gap of more than 250 ms.
  - The scale lock measures a snapshot: the newest detections before the sound, until it has 100 detections in 1 s or more, from the last 4 s. The snapshot replaces an earlier result of the step.
  - Only a good result is accepted: an orientation proposal, a stable scale in the size range, a correct vertical sweep, or an image quality without a failed check. An exposure time that the camera does not tell is not a failed check. Else the wizard tells the reason, and the user can still click Accept.
  - For 1.5 s after an accepted trigger, the wizard ignores each sound, so the noise of the action does not accept the next step. The noise is also no tap of a tap test that comes next, and no calibration shot after the last step.
  - Such a sound is not a shot of the session. The tap test and the zeroing step use the sounds as before.
- The REST endpoints are in `17` §4.3. The station sends the wizard state as the `calibration.wizard` message on the `state` channel.

### 6.1 Orientation (FR-CAL-002)
See §3. The result is `orientation.*`.

### 6.2 Image quality assistant (FR-CAL-003)
The live preview shows:
- **Sharpness index:** the mean edge width of the detected circle, measured as the 10–90 % rise distance in px along radial profiles. The target is < 4 % of the disc radius, but not less than 2 px. *Refined 2026-12-29 (`focus-limit`):* before, it was 2 px for each radius. One lens at one focus gives a wider edge in px on a camera with more pixels, so a camera with a high resolution did not pass, although its image was better. The limits are equal up to a disc diameter of 100 px.
- **Contrast:** (median background − median black) / 255. The target is > 0.35.
- **Motion-blur estimate:** `blur_mm ≈ aim_speed_mm_s × exposure_s`. The assistant recommends an exposure time such that blur stays below 0.1 nominal mm at 50 mm/s, which means exposure ≤ 2 ms.
- **Unknown exposure:** some cameras do not report their exposure time. The blur check then shows "No value" and not "Fail", and the advice is to use much light (*2026-12-25, change `blur-no-value`*).
- **Actual capture fps:** a warning if it is below the requested fps. This happens, for example, when auto-exposure priority lowers the frame rate.

*Implementation (2026-11-24):* the camera vision worker measures the circle that the tracker holds (`oosst-core::vision::quality`). The edge width is the mean 10–90 % rise of 32 radial profiles (±6 px around the radius, 0.25 px steps, bilinear samples). The pixel area and the bilinear samples add a floor: a perfect edge reads about 1.3 px, and a Gaussian blur σ reads about √((2.563 σ)² + 1.28²) px, so the smallest target of 2 px means σ ≲ 0.6 px. The contrast uses the black inside 0.8 r and the background from 1.2 r to 1.5 r. The blur uses the driver exposure time at 50 mm/s. The wizard step shows the four checks with advice; it only advises, so Accept passes it without a parameter change.

*Changed 2026-12-24 (change `focus-indicator`):*
- **Focus value:** `focus_pct = 100 × 1.28 px / edge width`, at most 100 %. A perfect edge gives 100 %, and a target of 2 px gives 64 %. `focus_target_pct` is the focus value at the target. The value rises while the user turns the lens to the focus.
- **Soft edges:** a profile of ±6 px holds an edge of about 4.5 px or less. For a wider edge, the profile gets two times as long until the edge fits, or until it is 0.9 r long. Before, each edge of a blur σ of 3 px or more read 6.5 px to 7.8 px, so the value did not show the direction to the focus. A ring line can lie inside the short profile, for example 4.9 px from the edge of an air rifle disc with r = 30 px. So the search for the 10 % and 90 % points starts at the edge, and a line in the end samples does not change the dark or bright level. The lines change the focus value by less than 20 %.
- **Times:** the camera measures the edge width each 100 ms and the contrast each 500 ms, at each frame rate (`QualityMeter`). The contrast of a large disc uses about 40 samples per radius, so its cost does not grow with the resolution.
- **Lost target:** 0.5 s after the last circle, the values are `null`. Before, the last values stayed.
- **No spike filter:** the camera also measures when `gate.spike_filter` is off. Before, it gave no values then.

### 6.3 Scale lock (FR-CAL-004)
1. The user aims steadily at the target, with the circle fully inside the frame.
2. The system collects ≥ 100 valid detections in ≥ 1 s.
3. It sets `s_locked = median(r) / R_ref`. It reports the spread (IQR of r). If IQR/median > 2 %, it warns about unstable detection and suggests improving lighting or focus.

*Implementation status (2026-11-11):* the wizard step (`oosst_core::wizard`, `geometry::scale_lock`) uses the first window that has at least 100 valid detections and spans at least 1 s. The quartiles use linear interpolation between the closest ranks. R_ref is half the black diameter of the target. The warning does not block the result: the user can accept it or do the step again. After a spread above 2 % the step continues (2026-12-31): each second it measures the newest window, and a window with a smaller spread replaces the result, until the spread is 2 % or less. So a gun that comes up during the first second needs no second try. Accept stores `scale` with `mode: locked`, `s_locked` and `r_ref_mm`. While the step runs, the tracker measures the radius and does not hold it at the expected radius of the camera calibration (`08` §4.2), so the step measures r.

*Lock scale (2026-12-24, change `scale-lock-needs-disc`):* the button "Lock scale" on the Camera page measures one frame. It refuses a disc with a confidence below `gate.min_confidence`, and the stored scale does not change. A wrong scale would make the tracker reject the correct disc (§4.2).

### 6.4 Roll (FR-CAL-005)
1. The user slowly sweeps the muzzle horizontally left and right across the target for 3–5 s. The shooter keeps the gun level.
2. The system computes the principal axis of the a_cam samples (PCA): `φ = atan2(e_y, e_x)` of the major eigenvector, folded into (−45°, 45°].
3. The system sets `φ`. Then it asks for a vertical sweep and verifies that its principal axis is within 90° ± 5°.

*Implementation status (2026-12-27, change `roll-from-hand`):* the wizard step (`oosst_core::wizard::roll`) looks at the samples of the last 4 s. They are a sweep when all these conditions are true for 1 s:
- They cover at least 3 s.
- The standard deviation along the principal axis is at least 0.5 radii of the black disc and at least 3 times the standard deviation across it.
- The motion passes the centre at least two times, so it goes there and back.

The user does not have to hold the gun still. Before, a sweep ended only when the target centre stayed within 4.5 px for 0.5 s. In 45 507 samples of a free-hand session on a real station, the smallest spread in 0.5 s was 9.4 px, so the step never ended. After the horizontal sweep, the step does not use the samples of the next 3 s, because the user reads the next instruction. The a_cam samples use the accepted orientation and lens, with no roll and no zero. The vertical sweep is checked after the roll correction (`21` Q-CAL-1). A wrong vertical sweep must stay wrong for 1.5 s. Then accept is refused, but the step continues to measure, and a later correct vertical sweep replaces the wrong one. Accept stores `roll_deg`.

### 6.5 A/V offset (FR-CAL-006)
Defined in `09-shot-detection-and-av-sync.md` §6 (tap test). All targets of an equipment profile and a camera have the same offset (`09` §6.3).

### 6.6 Zeroing
Zeroing sets **Z**. Four methods are available:

| Method | Procedure | Formula |
|---|---|---|
| **Group (MPI) zero** (FR-CAL-010) | The user fires N calibration shots (default 5, range 3–20), aiming at the centre. These shots are flagged `calibration` and excluded from results. | `Z_new = Z_old + (P_aim − MPI)`, where MPI is the mean of the N shot positions and P_aim is the intended point (default (0,0)). |
| **Last-shot correction** (FR-CAL-011) | The user clicks or taps the target where the last shot really landed (live fire: the actual hole) or should have landed. | `Z_new = Z_old + (p_click − p_last)` |
| **Manual nudge** (FR-CAL-012) | Arrow buttons or keys in steps of `calibration.nudge_step_mm` (default 0.5; options 0.1, 0.25, 0.5, 1, 2), plus direct numeric entry of Zx and Zy. | `Z += step·dir`. Up = (0,+step), Right = (+step,0). |
| **Live-fire hole detection** (FR-CAL-013, *optional, off by default*) | After a live shot, the system compares steady frames before and after the shot within the target area and detects the new hole. The hole position in nominal mm is computed from the detected circle at the same moment. The difference (hole − recorded shot) is accumulated. | `Z_new = Z_old + λ·median(Δ over last K shots)`, with λ = 0.5 and K = 3. Applied only if the hole detection confidence is high (§6.6a). Every update is shown to the user. |

**Z_old is the zero of the shots** (*2026-12-31*, `oosst_core::correction::zero_lag`). A zero change moves only the shots in its scope (§6.7). A shot from before a change "from now" keeps its position, which comes from an older zero. The lag of a shot is the sum of the zero changes of the session that did not move the shot: `Z_shot = Z_now − lag`. A last-shot correction and a group zero start from the zero of the shots, so no change counts twice:

- **Last-shot correction:** `Z_new = Z_now − lag + (p_click − p_last)`. The shots in the scope move by `p_click − p_last`.
- **Group zero "from now":** each shot counts at `p + lag`, the place where the current zero shows it. A second group zero of the same shots thus gives no change.
- **Group zero of the series or the session:** the zero of the last selected shot is Z_old, so the moved group has its MPI at P_aim.

When the lag is not zero and shots move, the station stores a second change "from now" with −lag. The samples from now on then have Z_new.

**Proposal after a quick zero** (FR-CAL-018, *2027-01-01*). When a calibration phase without the wizard ends, the snapshot has `zero_proposal`: the shot ids of the group, ΔZ of the group zero "from now", and the mark of a large change. The group has the last 3 to 20 calibration shots of the phase. The station does not apply it. The Live view sends `calib.mpi_zero` with these shot ids when the user accepts.

Zeroing changes always create a new **calibration version** (§8).

Each new zero must be in the range of `calibration.zero_mm` (±500 mm). The core refuses a last-shot correction, a group zero or a manual change outside this range (*2026-12-25*, `core-edge-values`). In a camera session, the check uses Z of the camera calibration. A correction in History tests each version in its scope.

### 6.6a Hole detector (FR-CAL-013)
The camera moves with the gun, so the target moves in the image. The detector (`oosst_core::vision::hole`) puts the pixels of each steady frame into a grid that is fixed to the target:

1. **Grid.** The grid is in nominal mm with 7 cells in the projectile diameter. The centre is the detected disc centre of the frame. The scale, the orientation and the roll come from the calibration. The zero does not apply, because a hole is a point of the target.
2. **Averages.** The frames before the shot give one average and the frames after the shot give another. Each average needs at least 5 frames.
3. **Fit.** The light, the disc centre and the cant of the gun can change at the shot. A robust least-squares fit finds the gain, the offset, the shift, the rotation and the scale between the two averages. It has 10 rounds. Each round moves the grid of the first average and gives a smaller weight to cells that do not agree.
4. **Change.** A cell is changed when the difference after the fit is more than max(4σ, 12 grey levels) plus 0.35 cells times the gradient. The sign is not used: a hole is dark on the paper and can be light or dark in the black.
5. **Hole.** The disc of the projectile diameter with the most changed cells is the hole. The exact position is the disc that covers the most cells with at least half of the contrast, in steps of a quarter cell. A new hole that is partly in an old hole changes only a crescent, but the outer arc of the crescent still gives this disc. The position goes back to the frames before the shot with the fit.
6. **Confidence** (0 to 1). It is the product of:
   - the changed part of the disc,
   - 1 − the changed part of a ring about the disc (a shadow is larger than a hole),
   - 1 − the ratio of the largest change at another place,
   - the square of the roundness (a hole that is partly in an old hole changes only a crescent).

   A confidence of at least 0.6 is high. On synthetic frames, a new hole has 0.7 to 1.0 with a position error below 0.35 mm, and two holes or a shadow have less than 0.05. A hole on an old hole has a position error below 0.5 mm, or a low confidence when more than about 2/3 of it is in the old hole.

A dark hole in the black with a dark background behind the target has no contrast. The detector then finds no change.

**Zero rule** (`oosst_core::geometry::HoleZero`). Each hole gives the zero that puts its shot on the hole: `Z_shot + hole − shot`. The rule keeps this zero and not Δ, so a zero change between two shots does not count twice. A step below 0.1 mm on both axes makes no version.

**In the station** (`hole_watch.rs`). One task looks at the newest camera frame each 25 ms while a camera session runs and the setting is on. It shares the frame with the camera pipeline, and the pipeline never waits for it (A4).

- It takes only frames in which the tracker found the disc and in which the target moves slower than 150 mm/s.
- The average before the shot has the steady frames of about the last 1.2 s, in parts of 8 frames. A shot removes each part that does not end at least 20 ms before the shot, because the message of a shot comes after the shot. Parts older than 5 s do not count, because the user can put up another target face. For the same reason, a part does not continue after 1 s without a steady frame.
- The average after the shot has the first 10 steady frames from 500 ms after the shot. These frames are also the first part before the next shot.
- The detector stops at the end of the session. The zero does not change after the end.
- `Z_shot` is the zero in the recorded position. The station calculates the position with the zero at the decision, 60 ms or more after the shot. So the shot keeps this zero for the detector.
- The result belongs to the session of the shot. When this session is not the current session, the result changes no zero and the next session does not show it.
- The holes start again in a new session, and when the user or a calibration changes the zero.
- The new zero applies from now on and makes a calibration version with the reason `hole`.

The session keeps the number of results for each status (A10):

| Status | Meaning |
|---|---|
| `used` | The hole is in the median of the zero rule. |
| `low_confidence` | The confidence is below 0.6. |
| `too_far` | The hole is farther from the shot than the ring-8 radius (FR-PAR-012). |
| `no_change` | The two averages do not differ. |
| `few_frames` | One average has fewer than 5 frames, or the target did not come back in 10 s. |
| `next_shot` | The next shot came before the average after the shot was complete. |
| `zero_failed` | The station did not store the new zero. |
| `not_watched` | The camera had no calibration, the session ended, or the camera, the target, the calibration or the setting changed before the average after the shot was complete. |

**Large-correction warning (FR-PAR-012):** if a single correction (last-shot, MPI or manual) moves the zero by more than the target's ring-8 scoring radius S_8, the UI warns that the camera mount may have shifted. It recommends re-running the calibration wizard rather than applying a large electronic correction.

### 6.7 Retroactive application (FR-CAL-014)
When Z changes, the user chooses the scope:

| Scope | Effect |
|---|---|
| **from now** (default) | Only future samples use the new Z. |
| **current series** | All shots and traces of the current series are recomputed with the new Z. |
| **whole session** | Everything in the session is recomputed with the new Z. |

Recomputation uses the stored raw detections (§8). Scores and metrics are re-derived, and the audit log records the change.

The shots of a scope follow the shot time, and not the record number (*2026-12-23*, `correction-by-time`). A promoted shot has the highest record number, but it is at its own time in the shot list. Thus the first shot of a scope and each shot after it in time move. The number orders the shots of one time.

**Last-shot correction scopes.** For a last-shot correction (§6.6) "from now" would leave the corrected shot itself where it was, so the correction prompt offers instead (`oosst_core::correction::CorrectionScope`):

| Scope | Effect |
|---|---|
| **from the corrected shot** (`from_shot`, default) | The corrected shot and its trace move; earlier shots keep their positions; every later sample uses the new Z. |
| **current series** (`series`) | Every shot and trace of the corrected shot's series moves, and later samples use the new Z. |
| **whole session** (`session`, "reposition") | Every shot and trace of the session moves. |

A series is the series of the session actor (`12` §4): the run, the shot kind and `series_index`. For a last-shot correction, the current series is the series of the corrected shot. For a zero change, it is the series that the next shot gets. Deleted, excluded and unscored shots do not set the scope. *Changed 2026-12-23 (`correction-moves-all`):* such a shot, and the kept aim of a rejected sound (`09` §5.3), move with the trace at their time. Thus they have the correct place when the user restores, includes or promotes them. The core planner gets the series of each shot, so the station and the UI preview find the same first shot. A shot without `series_index` (an old session) uses series of 10 shots in shot order, as the statistics do. The planner also uses these series for a zero change when the engine does not accept a shot at that time, for example during a pause.

Because Z is the last term of the transform (§4.6, `a = R·a_cam + Z`), a zero change Δ moves every aim point computed with it by exactly Δ. A zero-only correction is therefore applied retroactively by translating the stored shots and trace samples in scope (samples at or after the episode start of the first repositioned shot) and re-scoring the shots; this equals recomputation from raw detections. Corrections that change scale, roll or orientation still need the raw recomputation above. The session stores each applied correction (shot, scope, Δ, first moved shot, cut-off time, time applied) as its audit entry. Camera sessions update the camera calibration zero for the target, so later sessions use it; simulator sessions keep Z in the session.

**Correction of a stored session (FR-CAL-011).** In History, the user can correct any shot of an ended or recovered session with the same click, nudge and scope prompt. The corrected shot takes the place of the last shot in the plan, so later shots always move: `from_shot` moves the corrected shot and all later shots, and `series` moves its series and all later shots. The station translates the stored shots and samples (also the version-1 `aim_sample` rows), and re-derives the scores, totals and metrics with the recompute job. The audit log records the correction and the rescore. The live calibration does not change, because the mount can have moved since the session. A running or paused session is corrected only in Live, because the session actor owns it (A5). When the session actor still holds the ended session, the actor runs the job and then loads the stored session again, so its next save keeps the correction.

**Recalibration of a stored session (FR-CAL-014).** A change of the scale, the roll or the orientation is not a translation. In History, the user applies such a change, or an earlier calibration version, to an ended or recovered session with scope `from_shot`, `series` or `session` (`17` §4.4 `POST …/recalibrate`). The core plans the scope as for a last-shot correction. The station records the versions (§8), recomputes each sample in scope from its raw detection with the version in force at its time, and gives each shot in scope the position of the recomputed samples at the shot time, with the interpolation of `09` §7. A shot without a sample near its time keeps its position. Then the recompute job re-derives scores, totals and metrics, and the audit log records the change. In a session with a target swap (`12` §3.4), an earlier version applies only to the face of its calibration profile. A session without raw detections (version-1 traces, simulator input, samples recorded before raw detections were stored) allows only the zero correction.

---

## 7. Reduced-distance practice

- The practice distance D is measured from the muzzle to the target face. The eye offset e is the horizontal distance from the eye to the muzzle. On the real range, the eye is at D_nom + e from the target.
- The sight picture and the wobble amplitude depend on the distance from the eye, because the pivot of the hold is near the eye. Thus the printed target scale is:
```
k = (D + e) / (D_nom + e)
```
  With e = 0 this is k = D / D_nom. If the user measures D from the muzzle and ignores e = 0.7 m, an air pistol target at 3 m looks 13 % smaller than on the range.
- The **Target print tool** (`13-ui-ux-specification.md` §9) generates the scaled target (PDF/SVG) and a 100 mm verification ruler, so the user can check the printer scale.
- **Mounting height** of the target centre for the same angular elevation as on the real range:
```
h = h_eye + (H_target_real − h_eye) · k
θ = atan((H_target_real − h_eye) / (D_nom + e))
```
  Where:
  - h_eye: the shooter's eye height in the shooting position.
  - H_target_real: the official centre height of the target on the real range (`center_height_m` of the discipline).
  - h: the height to mount the scaled target centre at the practice distance.
  - θ: the elevation angle of the line of sight, the same at both distances. A positive θ is up.
- Worked example: 10 m Air Pistol (H = 1.40 m), D = 5.0 m, e = 0.7 m, h_eye = 1.60 m. Then k = 5.7 / 10.7 = 0.5327, h = 1.60 − 0.20 · 0.5327 = 1.493 m and θ = −1.07°. The black diameter is 59.5 · k = 31.7 mm.
- The lens values of §5 use the camera distance D, not D + e.
- The Reduced distance tool also shows the longest practice distance at which the scaled card, the rulers and the footer fit on one A4 or A3 sheet. The page has a margin of 6 mm on each side and a band of 30 mm at the bottom for the rulers and the footer. The page can turn 90°; the card does not turn.
- **Distance for an existing card** (FR-TOOL-007): the measured black diameter gives the scale, and the scale gives the distance. A card with k > 1 or D ≤ 0 has no practice distance.
```
k = measured black / black_diameter
D = k · (D_nom + e) − e
```
- **Sight adjustment** (FR-TOOL-008): one click of a sight is an angle. The manual of the gun gives its movement `c` at the distance D_c, so one click moves the impact on the official target by `c_nom = c · D_nom / D_c`. The clicks for one axis are `round(−MPI / c_nom)`; a positive number moves the impact to the right or up. More than 1000 clicks are an input error.
- The projectile used for scoring is **not** scaled. Scoring works in nominal mm, so the nominal calibre applies automatically.

---

## 8. Calibration versions and recomputation

- Every change to `orientation`, `s_locked`, `φ`, `Z`, `lens.*` or `p0` creates a new immutable **calibration version** record with a timestamp and reason.
- Every aim sample is attributable to one calibration version, through version-change events in the session stream.
- The station applies the current version of the current equipment profile and the target to live samples and shots. The camera path does not read the library. The station loads the versions on equipment change and at startup, and swaps them in as one immutable value (A4).
- The input loop knows the version of each sample. Before the first sample of a new version, it tells the session actor, which records the version-change event at the time of that frame. The first event of a camera session is at t = 0.
- The correction of a stored session (§6.7) adds, for each version in force in the scope, a version with Z + Δ and reason `last_shot`. Its parent is the version that it copies. Each new version gets an event at the time of the copied event, or at the cut-off time when that is later. The current version of the profile does not change.
- A recalibration of a stored session (§6.7) adds, for each version in force in the scope, a version with the change applied and reason `manual`, with the same event times as a correction. A restore records events of the earlier version at the same times and adds no version.
- A retroactive zero correction in Live also adds a `last_shot` copy with Z + Δ of each version in force in its scope, for events before the time of the correction. Thus a recompute from raw detections gives the moved samples again.
- A manual change of the orientation or the roll creates a version with reason `manual` (`17` §4.3). *Refined 2026-12-27 (`roll-from-hand`):* during a session the change applies from now, as an accepted wizard result. Before, the station refused it while a session was running or paused, and the wizard leaves its session running.
- The user can make the values of an earlier version current again. The station stores them as a new version with reason `manual`, so the history stays complete. The station refuses this while a session is running or paused, because the scale and the zero can change too (`17` §4.3).
- An accepted wizard result can change the orientation or the roll during a session, because it applies from now (§6). No sample is recomputed.
- The first version event of a camera session is at t = 0, when no camera sample came before it. A first version after samples without a version (simulator mode with the wizard) has its event at the time of its first frame.
- The preview debug channel sends the calibrated centre crosshair of the current version: the raw pixel that gives the aim point (0, 0), that is the inverse transform of (0, 0) (`08` §8.2).
- Without a version (simulator mode, no library), the station uses the scale and zero of the camera calibration in the station settings file, with the default orientation, roll and reference pixel.
- The current version is the source of truth for the scale and Z. A nudge, a numeric zero entry, a last-shot correction and a scale lock start from the current version and change only their own values. Thus a later change keeps a wizard MPI zero or scale lock. The station writes Z and the locked scale of each new version to the camera calibration in the settings file, so the import at startup (`16` §4.7a) adds no version with older values. In simulator mode, after the wizard stored a version of the target, a later change also stores a version.
- The scale, the roll, the reference pixel and the A/V offset belong to one camera, so each version names its camera (`camera_id`, since 2026-12-23). A version applies to its camera only. The station refuses to make a version of another camera current again (*2026-12-27*):
  - After the selection of another camera, the newest version of that camera for the profile and the target becomes the current one, as a new version with reason `import`. Without such a version, the camera calibration in the settings file gives the scale and the zero, and the settings give the other values. Without both, the target has no version.
  - After a change of the equipment profile, the station does the same. It also writes the values of the versions to the settings file, so the import at the next start does not put the values of the former profile into the new one. The scale of a camera calibration in the settings file stays, but its zero belongs to the former profile. When the new profile has no version of the camera and the target, the station sets this zero to 0.
  - A version of an older station has no `camera_id`. The station stores its values once more with the selected camera, at the start or at the change of the equipment profile. At the change, the scale comes from the camera calibration in the settings file.
- Raw detections (u_r, v_r, r) are stored with each camera sample in `aim.v1`. The stream stores the raw frame size and the auto-scale estimate of the camera path (`16` §4.7a). Therefore:
  - a later correction can be applied retroactively (§6.7);
  - analysis tools can compare raw and calibrated values;
  - golden tests can rerun the transform deterministically.

---

## 9. Calibration profiles

A **calibration profile** belongs to an *equipment profile* (gun + camera + mount) and a *range setup* (discipline/target and distance). It stores:

| Field | Description |
|---|---|
| `orientation` | rotate, mirror_h, mirror_v |
| `scale` | mode, s_locked, R_ref used, measured_at, raw image size of the lock (`frame_px`) |
| `roll_deg` | φ |
| `zero_mm` | Z |
| `av_offset_us` | A/V offset (see `09-shot-detection-and-av-sync.md`) |
| `lens` | optional: focal_mm, pixel_pitch_mm |
| `reference_px` | p0 (default image centre). No calibration procedure sets another value |
| `history[]` | previous versions with timestamps and reasons |

When a session starts, the profile matching the selected equipment and range setup is loaded. If the target type changes, R_ref changes. A locked scale is then invalid, and the wizard prompts the user to re-lock the scale.

---

## 10. Acceptance tests (excerpt)

| ID | Test | Expected |
|---|---|---|
| AT-CAL-01 | Synthetic: target displaced +10 px in u, s = 2 px/mm, φ = 0, Z = 0 | a = (−5.0, 0.0) mm |
| AT-CAL-02 | Same with mirror_h = true | a = (+5.0, 0.0) mm |
| AT-CAL-03 | Target displaced +10 px in v (down), s = 2 | a = (0, +5.0) mm |
| AT-CAL-04 | φ = 10°, a_cam = (10, 0) | a_rot = (9.848, −1.736) |
| AT-CAL-05 | Last-shot correction: last shot at (3, −1), click at (0, 0), Z_old = (0.5, 0.5) | Z_new = (−2.5, 1.5) |
| AT-CAL-06 | MPI zero with shots (1,1), (3,1), (2,4) | Z_new = Z_old + (−2, −2): exact in the core; within 0.1 mm through the station with the simulated camera, because the shot positions come from the detected frames |
| AT-CAL-07 | Retroactive "current series" | All series shots recomputed; earlier series unchanged; audit entry created |
| AT-CAL-08 | Roll wizard on a synthetic sweep at 7° | φ = 7° ± 0.5° |
