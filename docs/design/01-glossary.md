# 01 — Glossary

The terms are grouped by domain. For the classic trace metrics, the authoritative definitions are in `11-metrics-and-analytics.md`.

## Shooting and competition

| Term | Definition |
|---|---|
| **ISSF** | International Shooting Sport Federation. Its Rule Book defines targets, scoring and event formats. |
| **Discipline / event** | For example 10 m Air Pistol. It determines the target, distance, projectile and match format (`07` §1, `12` §5). |
| **Dry fire** | Firing an unloaded gun. The "shot" is the hammer or sear click. |
| **Live fire** | Firing a real projectile: an air gun pellet, or a .22 (5.6 mm) rimfire or centre-fire cartridge. |
| **Aim point** | The point on the target the gun is aiming at, at a given instant. OOSST measures it in nominal mm. |
| **Trace (aiming trace)** | The path of the aim point over time, drawn on the target. |
| **Hold / wobble / arc of movement** | The small, continuous movement of the aim point while aiming. |
| **Release** | The moment the trigger releases the shot. Its quality relates to movement just before and after it. |
| **Follow-through** | The period after the shot during which the shooter keeps the aim. It is visible in the post-shot trace. |
| **Flinch / trigger jerk** | A sudden, unwanted movement around the release. |
| **Sighter (sighting shot)** | A practice shot before or between match phases. It does not count in the match total. |
| **Match shot** | A shot that counts toward the score. |
| **Series** | A group of shots for display and totals: 10 for 10 m and 50 m events, 5 for 25 m events. |
| **Stage / phase** | A part of a session with its own rules: preparation, sighting, match, final stage, timed series, duel. |
| **Preparation & sighting time** | The ISSF period before the match in which sighters are unlimited (15 min combined for 10 m and 50 m pistol). |
| **Final** | The ISSF final format for the top 8. For 10 m: 2 × 5 shots in 250 s, then single shots in 50 s with eliminations. |
| **Duel (25 m rapid stage)** | A cycle of the target hidden for 7 s and visible for 3 s. One shot per visible window. |
| **Rapid fire (25 m RFP)** | Series of 5 shots in 8, 6 or 4 s, at 5 targets (OOSST simplifies to one target). |
| **Integer score** | The ring value 0–10. |
| **Decimal score** | Score to one decimal place, 0.0 or 1.0–10.9, truncated (`07` §4.2). |
| **Inner ten (X)** | A tie-break distinction inside the 10 ring. The rule depends on the discipline (`07` §4.4). |
| **Gauging (outward / inward)** | The rule for shots touching a ring line. Outward: a touching hole scores the higher ring (ISSF). Inward: the opposite (some national targets). |
| **Projectile / calibre** | Diameter of the pellet or bullet (4.5 mm air, 5.6 mm .22). It enters scoring through gauging. |
| **Ring width w** | The radius step between adjacent rings (AR 2.5 mm, AP 8 mm, 25 m precision 25 mm, RF 40 mm). |
| **Scoring radius S_n** | The largest centre distance that still scores ring n: S_n = R_n + projectile radius (outward gauging). |
| **10.0 zone** | The region in which a shot would score at least 10 (d ≤ S_10). |
| **Black aiming area** | The black disc of the target (for example AP Ø 59.5 mm). OOSST's camera detects it. |
| **EST** | Electronic Scoring Target (electronic scoring systems). Out of scope for integration, plan to integrate in the future. |
| **MPI / group centre** | Mean point of impact: the mean (x, y) of a set of shots. |
| **Extreme spread (ES)** | The largest centre-to-centre distance between any two shots of a group. |
| **Mean radius (MR)** | The mean distance of shots from the MPI. |
| **R50 (CEP50)** | The radius around the MPI containing 50 % of the shots. |
| **Enclosing circle** | The minimum circle containing all shot centres (Welzl's algorithm). It is drawn enlarged by the projectile radius. |

## Classic trace metrics
See `11-metrics-and-analytics.md` §2 for the formulas.

| Term | Short meaning |
|---|---|
| **T** | Aiming time: from entering the aiming zone (default: the target card) to the shot |
| **10.0** | % of the control time the aim point spent in the 10.0 zone (where a shot would score ≥ 10.0) |
| **10a0** | % of the control time spent within a 10.0-size circle centred on the shooter's average shot point (the "absolute ten"; yellow cross) |
| **10.5 / 10a5** | As above, for the zone scoring ≥ 10.5 |
| **S1 / S2** | Mean aim-point speed in the last 1.0 s / last 0.25 s before the shot (mm/s) |
| **DA** | Shot distance metric. Default: target centre → shot. Configurable to average aiming point → shot, or MPI → shot (trainer documentation differs; `11` §2.3). |
| **AAP** | Average aiming point: mean aim position over the control interval |
| **L** | Trace length (mm) within the control interval (L250 = trace length in the S2 window, 250 ms by default) |
| **Control time / control interval** | The window before the shot (default 1.0 s) used for 10.0, 10a0, L and AAP. S1 always uses the last 1.0 s. |
| **Coordination curve** | Mean distance-from-centre R(t) across shots, aligned at the shot. A steep rise in the last 0.2 s means poor release timing. |
| **Shift curve** | The score the shot would have had if released Δ ms earlier or later |
| **Auto-replay** | Automatic replay of a shot's trace right after the shot (classic trainer behaviour) |
| **Preview mode** | Tracking without registering shots |

## Physical setup and optics

| Term | Definition |
|---|---|
| **Nominal mm** | Millimetres on the full-size official target. All OOSST coordinates use this unit. |
| **Nominal distance (D_nom)** | The official distance of the discipline (10, 25 or 50 m). |
| **Practice distance (D)** | The actual distance at home or on the range. |
| **Print scale k** | k = D / D_nom. The printed target is the official one scaled by k. |
| **Scale s** | Pixels per nominal mm in the image, measured from the black aiming area. |
| **Global shutter** | A sensor that exposes all pixels simultaneously, with no motion skew. Recommended. |
| **Rolling shutter** | A sensor that exposes rows sequentially, so fast motion distorts the image. |
| **UVC** | USB Video Class. Driverless webcam standard. |
| **V4L2** | Video4Linux2, the Linux camera API. |
| **Media Foundation / KS** | The Windows camera capture API and its kernel-streaming property sets for controls. |
| **MJPEG / YUYV / GREY / NV12 / Y16** | Camera pixel formats (`08` §2). |
| **Exposure auto priority** | A UVC control that lets the camera lower its fps to lengthen exposure. It must be **off**. |

## Calibration and timing

| Term | Definition |
|---|---|
| **Orientation** | 90° rotations and mirroring that map camera pixels to target directions. |
| **Roll (φ)** | The small rotation of the camera around its optical axis relative to the gun's vertical. |
| **Zeroing / zero offset Z** | The mm offset that makes the recorded aim point coincide with the true point of impact or the sight picture. |
| **Calibration profile / version** | Stored calibration for an equipment and range setup. Each change creates a new immutable version. |
| **Session clock** | Monotonic µs time base starting at session start. All timestamps use it. |
| **Mid-exposure timestamp** | A frame's time is the middle of its exposure interval. |
| **A/V offset** | The constant correction aligning audio onset times with video frame times. |
| **Tap test** | Calibration of the A/V offset by tapping the gun: sound and image shake happen at the same instant. |
| **Onset** | The sample where a shot sound begins. |
| **Refractory period** | Minimum time after an accepted shot before another can be accepted. |
| **Gate (G1–G7)** | Successive acceptance checks for sound candidates (`09` §5). |
| **Fingerprint** | A learned acoustic signature of the user's own shots. |
| **Neighbour shot** | A shot sound from another lane. It must be rejected. |
| **Handling noise** | Sounds from reloading or handling while not aiming. Rejected through the aiming-context gate. |

## System

| Term | Definition |
|---|---|
| **Station** | The native OOSST application. It owns devices, processing and storage, and serves the UI. |
| **Client** | Any browser connected to the station: shooter display, coach, viewer. |
| **Lane** | One firing point with its own station. The station has a lane name and a lane number (FR-PAR-019). |
| **Hub** | OOSST in the mode `--hub`, without a camera. It shows the lanes of a range and controls them (`14` §7, ADR-023). |
| **Owner / coach / viewer** | Client roles with different rights (`17` §2). |
| **Pairing** | Authorising a LAN device with a PIN or QR code. |
| **Core (`oosst-core`)** | The pure domain library, compiled to native code and to WASM. |
| **Session actor** | The single component that mutates session state. |
| **Episode** | One continuous aiming period, with or without a shot (`08` §7). |
| **Aim sample** | One processed frame's result: time, position, raw detection, quality flags. |
| **Spike** | A single-frame wrong detection. Suppressed by the gating rules. |
| **Gap** | A time span without valid samples. Drawn as a break, never as a line. |
| **Stream / stream kind / chunk** | Time-series data in storage: a stream has a kind (for example `aim.v1`) and is stored in chunks. |
| **Sequence number (seq)** | A per-channel counter on live messages, used for loss detection and replay. |
| **Analyzer** | A pluggable metric computation over shot context (`18` §5). |
| **Golden dataset** | Recorded raw data plus approved expected outputs, used for regression tests. |
| **Simulator** | Built-in synthetic camera and microphone devices driven by scenario files. |
