# 06 — Hardware and Physical Setup

This document describes the physical system, the hardware requirements, how to choose a lens, and how to set up the target and camera. It applies to all supported fire modes: dry fire, live air gun and live .22 rimfire.

---

## 1. System overview

```
   paper target (scaled to practice distance)                     laptop / PC
   ┌───────────┐                                                 ┌────────────────┐
   │   ●  ◎    │  ◀──── line of sight ────  [gun]═[camera+lens]──USB──▶ OOSST station │──Wi-Fi/LAN──▶ coach tablet
   └───────────┘                                   (built-in mic)  │  + browser UI  │
        ▲ even lighting (optional IR flood)                        └────────────────┘
```

- A **USB UVC camera** with a narrow-angle lens is rigidly attached to the gun. It looks at the target along, or parallel to, the line of sight.
- The camera's **built-in microphone** (or a separate USB microphone) hears the shot.
- The **station** (OOSST engine) runs on a Windows or Linux laptop or PC, or on a Raspberry Pi (HW-PC-07). It processes video and audio and serves the web UI.
- Any browser shows the UI: on the same laptop (shooter display) and/or on other devices on the LAN (coach).

## 2. Camera requirements

| ID | Requirement | Level |
|---|---|---|
| HW-CAM-01 | USB Video Class (UVC) compliant; works without vendor drivers on Windows 10/11 and Linux | Must |
| HW-CAM-02 | Frame rate ≥ 60 fps at the working resolution. ≥ 100 fps recommended; up to 250 fps supported. | Must / Should |
| HW-CAM-03 | **Global shutter.** Rolling-shutter cameras work, with reduced accuracy. The station does not detect a rolling shutter and applies no correction. | Should (strongly recommended) |
| HW-CAM-04 | Manual exposure control, with exposure ≤ 2 ms achievable at the target's lighting level | Must |
| HW-CAM-05 | Able to disable auto-exposure and "exposure auto priority" (otherwise the camera lowers fps in dim light) | Must |
| HW-CAM-06 | Manual gain control | Should |
| HW-CAM-07 | Monochrome sensor (better sensitivity, no demosaicing). Colour sensors are supported; only luma is used. | Should |
| HW-CAM-08 | Interchangeable lens (M12 or CS mount) with lockable focus | Should |
| HW-CAM-09 | Output format MJPEG, YUYV, GREY/Y8, NV12 or Y16 (all supported, `08-vision-pipeline.md` §2) | Must (one of) |
| HW-CAM-10 | Built-in microphone, or a separate USB microphone | Must (one of) |
| HW-CAM-11 | Low mass (≤ 60 g with lens for pistols) and a robust housing for .22 recoil | Should |

Notes:
- **USB 2.0 bandwidth:** 640×480 8-bit mono at 100 fps is 30.7 MB/s raw. That exceeds what USB 2.0 isochronous transfer can deliver (about 24 MB/s). Such cameras therefore typically deliver **MJPEG** at 100 fps, or use bulk transfer. The station handles every format, and the mode picker shows the bandwidth.
- **Typical camera class used by the project:** a generic UVC global-shutter monochrome module, 640×480 at 100 fps. Sensors of this class include OmniVision OV7251 (0.3 MP) and OV9281 (1 MP). These are examples only; always check the actual UVC modes with the station's mode list.
- The software must work with **any** UVC camera, lens and field of view. It calibrates its scale from the target itself (`10-coordinates-and-calibration.md` §4.2).

## 3. Lens and field-of-view selection

Symbols:
- p: pixel pitch (mm).
- f: focal length (mm).
- D_nom: nominal discipline distance (mm).
- D: practice distance from the muzzle (and the camera) to the target (mm).
- e: eye offset, from the eye to the muzzle (mm, default 700).
- k = (D + e) / (D_nom + e): print scale (`10-coordinates-and-calibration.md` §7).
- s: px per nominal mm.

The camera sees the scaled target from D, so:

```
s = f · k / (D · p)            ⇒   f = s · D · p / k
FOV_x (nominal mm) = W_px / s
```

With e = 0, k = D / D_nom and `f = s · D_nom · p`: the focal length depends **only on the discipline**, not on the practice distance. With e > 0 the focal length changes a little with D. For example, 10 m Air Pistol with 100 px black at D = 5 m and e = 0.7 m needs f = 47.3 mm instead of 50 mm. The **lens calculator** in the Tools view (`13-ui-ux-specification.md` §9) uses the full formula.

The black aiming circle must have a diameter of **80 px or more** (60 px is the acceptable minimum). There is no upper limit: more pixels give more precision. The full black area must stay in view during normal aiming wobble.

Worked examples for p = 3 µm, W = 640 px and e = 0. Equivalent setups: any distance with a correctly scaled target.

| Discipline | Black Ø (nominal) | Target black Ø in px | s (px/mm) | f (mm) | FOV_x (nominal mm) |
|---|---|---|---|---|---|
| 10 m Air Pistol | 59.5 mm | 100 | 1.68 | ≈ 50 | 381 |
| 10 m Air Rifle | 30.5 mm | 90 | 2.95 | ≈ 89 | 217 |
| 25 m Precision / 50 m Pistol target at 25 m | 200 mm | 120 | 0.60 | ≈ 45 | 1067 |
| 50 m Pistol (same target) at 50 m | 200 mm | 120 | 0.60 | ≈ 90 | 1067 |
| 25 m Rapid Fire | 500 mm | 150 | 0.30 | ≈ 22 | 2133 |

The setup assistant (`13-ui-ux-specification.md` §7.5) computes these values live from the detected circle. It also has a **lens calculator**: the inputs are pixel pitch, resolution, discipline and desired black Ø in px, and the output is the focal length.

The **lens comparison** (FR-TOOL-006) uses the same formulas for the usual focal lengths: 6, 8, 12, 16, 25, 35, 50, 75, 90 and 100 mm. The room for the aim is `(min(W_px, H_px) / s − black Ø) / 2`: the distance that the aim can move while the whole black area stays in the image. The first choice has a black Ø of 80 px or more and a room of one black diameter or more. From these lenses, it is the one with the black Ø nearest to the wanted one, as a ratio.

## 4. Mounting the camera

| ID | Requirement |
|---|---|
| HW-MNT-01 | **Rigid, play-free** attachment to the gun: rail mount (11 mm dovetail, Weaver or Picatinny), barrel clamp, or a counterweight-rail adapter for pistols. Any play directly becomes aiming error. |
| HW-MNT-02 | Camera optical axis roughly parallel to the line of sight (within ±1°). The residual is removed by zeroing. |
| HW-MNT-03 | Any mounting orientation is allowed. The software corrects rotation in 90° steps, mirroring, and small roll angles (`10-coordinates-and-calibration.md` §3, §4.5). |
| HW-MNT-04 | The cable is routed and strain-relieved so it does not pull the gun. A lightweight, flexible USB cable is recommended. |
| HW-MNT-05 | For .22 live fire: secure the camera against recoil. Verify the zero after the first 5–10 shots (the live-fire drift monitor helps, `09-shot-detection-and-av-sync.md` §6.4). |

**Parallax:** if the camera axis is parallel to the bore but offset by e mm, the recorded aim point is offset by e/k nominal mm. Zeroing absorbs this offset completely. It changes only if the practice distance changes, so zero again after changing distance.

## 5. Target setup

### 5.1 Printing
- Use the built-in **Target print tool** (`13-ui-ux-specification.md` §9). It prints the discipline's official target scaled by k = (D + e)/(D_nom + e) (`10-coordinates-and-calibration.md` §7), plus a true 100 mm **verification ruler** and a 100 nominal-mm ruler. Print the PDF at 100 % ("Actual size"). Measure the true ruler. If it is not 100 mm ± 0.5 mm, enter the measured length in the tool (printer correction) and print again. The tool then scales every item by 100 / measured, so you do not change the printer driver settings.
- Print with **carbon-based black** (laser printer toner) on matte white paper. Many dye-based inkjet inks are nearly transparent in near-infrared and appear white to IR-sensitive monochrome cameras.
- Some disciplines need a target larger than the paper. The tool tiles the target over several sheets, with an overlap of 10 mm and alignment marks. A small card can fill a sheet with several copies.

### 5.2 Height and position
Official target-centre heights above the floor (ISSF General Technical Rules, rule 6.4.6.1):

| Range | Height | Tolerance |
|---|---|---|
| 10 m | 1.40 m | ±0.05 m |
| 25 m | 1.40 m | +0.10 / −0.20 m |
| 50 m | 0.75 m | ±0.50 m |

For a reduced distance, mount the scaled target so that the line of sight has the same elevation angle as on the real range:

```
h = h_eye + (H_official − h_eye) · k        k = (D + e) / (D_nom + e)
```

h_eye is the eye (sight-line) height of the shooter in the shooting position. D is the practice distance from the muzzle, and e is the eye offset from the eye to the muzzle (`10-coordinates-and-calibration.md` §7). The **Reduced distance** tool in the Tools view implements this formula and shows the elevation angle.

### 5.3 Lighting
- Even, diffuse light on the target: ≥ 500 lux recommended, with no glare or shadows across the black area.
- The detection contrast target is (paper − black) ≥ 35 % of full scale at the chosen exposure (`10-coordinates-and-calibration.md` §6.2).
- Optional: an **850 nm IR flood light** at the target, plus an IR-pass filter on the lens. This makes detection independent of room lighting. Mono sensors without an IR-cut filter are well suited to it.
- Avoid other dark, round objects near the target in the field of view. The detector handles them through candidate scoring, but they cost robustness.
- **Flicker:** with short exposures (≤ 2 ms), lights driven from 50/60 Hz mains, or cheap LED drivers, cause frame-to-frame brightness changes. Use flicker-free (DC-driven) LED lighting where possible. Set the camera's **power-line-frequency** control. The station warns when it detects periodic brightness modulation (FR-PAR-011). *Implementation (2026-11-24):* the vision worker takes the mean of every 8th pixel of every 8th row of each frame and correlates the frame means of the last 2 s with 100 Hz and 120 Hz at the frame times (`oosst-core::vision::flicker`). It warns when the amplitude is at least `ui.footer.flicker_warn_pct` (default 2 %) of the mean brightness. A frame rate that divides the light frequency (for example 100 fps at 100 Hz) samples the light at the same phase, so that flicker is not visible in the frames and gives no warning. *Movement (2026-12-31):* the camera is on the gun, so a lift or a slow movement also changes the frame mean. The level of this change falls with the frequency. Thus the detector uses a Hann window and subtracts the level at a neighbour frequency 3 periods per window (1.5 Hz with a full window) nearer to 0 Hz. A light with an alias less than 2 of these distances (3 Hz) from 0 Hz gives no amplitude, because its level and the level of a movement are not different. Before this rule, one lift of the gun at a real rate near 60 fps gave a warning of up to 62 % with a steady light. Now a lift gives less than 1 %. The warning shows in the camera performance line and in the readiness checklist.
- **Plain black disc:** for best detection, print the target in the "plain black disc" style (no ring lines or numbers inside the black area; FR-PAR-010). Commercial optical trainers recommend the same for their sensors. Scoring is unaffected, because it is computed from geometry, not from the printed rings.

## 6. Microphone
- The webcam's built-in microphone on the gun is the default and works well: your own shot is much louder than neighbouring lanes.
- Disable OS "audio enhancements", AGC and noise suppression:
  - Windows: Sound settings → device properties → disable enhancements.
  - Linux (PipeWire/PulseAudio): no echo-cancel module on this source.
- Set the input gain so that your own shot peaks between −12 and 0 dBFS. Brief clipping is acceptable.

## 7. Computer

| ID | Requirement |
|---|---|
| HW-PC-01 | Windows 10/11 x64, or Linux x86-64 (Ubuntu 22.04 or newer, or an equivalent with glibc ≥ 2.35, PipeWire or PulseAudio, V4L2) |
| HW-PC-02 | 4 or more CPU cores (2018 or newer), 8 GB RAM, and ≥ 2 GB free disk space |
| HW-PC-03 | A free USB 2.0/3.x port. Avoid hubs shared with other high-bandwidth devices. |
| HW-PC-04 | Laptop on mains power, with a "high performance" power plan, for stable frame timing |
| HW-PC-05 | Optional: Wi-Fi/LAN for a coach device (the laptop's own hotspot also works) |
| HW-PC-06 | Optional, future: Bluetooth LE for sensors (heart rate and others) |
| HW-PC-07 | Lane station on a Raspberry Pi (NFR-PORT-006, change `raspberry-pi-station`): a Raspberry Pi 4 with 4 GB or more, or a Raspberry Pi 5, with Raspberry Pi OS 12 (64-bit); a fan or a cooling case; the official power supply; a USB UVC camera and a USB microphone. The camera stays on USB, because a ribbon cable to the gun is not practical. Frame rates of 60 fps and 100 fps are the targets; 250 fps is not a target. |

Linux note: the user must have access to `/dev/video*` and audio devices. On a desktop, logind gives the user of the seat an ACL entry on these nodes (`uaccess`). Without it, the user needs membership of the `video` and `audio` groups. The station checks the access to the nodes with access(2), and shows the group command only when no node of a kind gives access (NFR-INST-005).

## 8. First-time setup checklist

1. Print the scaled target. Verify the ruler. Mount the target at the correct height. Light it evenly.
2. Mount the camera on the gun. Connect it to the laptop. Start the station; the browser opens automatically.
3. Settings → Camera: choose the device and mode (for example 640×480 MJPEG at 100 fps).
   - Set exposure to manual, about 1–2 ms. Set gain so the image is bright enough.
   - Turn off auto-exposure priority.
4. Create a shooter profile and an equipment profile, and select them. The calibration belongs to the equipment profile.
5. Run the **Calibration wizard**:
   1. Device and mode check.
   2. Orientation.
   3. Image quality (turn the focus ring until the edge width is as small as possible).
   4. Scale lock.
   5. Roll.
   6. A/V tap test.
   7. MPI zero (5 shots).
   8. Optional: **Teach your shots** (audio fingerprints) for each fire kind. Settings → Sound has the same function.
6. Start a session.

## 9. Safety
- Live fire only at authorised ranges, following all range rules. The camera does not change any firearm safety rule.
- Dry fire: make sure the gun is unloaded, and that no ammunition is in the room.
- Never point the gun at people, even when "just testing the camera".
