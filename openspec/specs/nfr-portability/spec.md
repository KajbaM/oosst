# NFR Portability Specification

## Purpose
The supported operating systems, browsers and camera formats, the platform rules of the core, and session files that open on each platform. Narrative: `docs/design/15-technology-decisions.md` and `docs/design/14-system-architecture.md` §8.

## Requirements

### Requirement: NFR-PORT-001 Windows 10/11 x64 and Linux x86-64
The station SHALL run on Windows 10/11 x64 and on Linux x86-64 (Ubuntu 22.04+, Debian 12+, Fedora 39+; glibc ≥ 2.35). The UI SHALL name the platform components of the running station, and SHALL NOT show a text of one platform on the other.

Priority: M (Must) · Milestone: - · Ref: 15, 21 Q-PLAT-2 · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** CI builds and tests the station on `ubuntu-22.04` (glibc 2.35), and `cargo xtask package linux` writes the deb (`xtask/src/package.rs`, `nfr_port_001_deb_needs_glibc_2_35_only`)
- **THEN** all gates pass, and the deb asks for no glibc newer than 2.35

#### Scenario: Windows 10 and 11
- **WHEN** the station runs on Windows 10 or 11 x64 with a USB camera and a microphone
- **THEN** it captures, detects shots and serves the UI as on Linux

#### Scenario: Camera back end in the UI
- **WHEN** the owner opens Settings → Camera on a station on Windows, on Linux, or with `--simulate`
- **THEN** `platform.camera_backend` of `GET /api/v1/info` is `media_foundation`, `v4l2` or `simulator`, the camera section names "Media Foundation", "V4L2" or "Simulator", the empty list says "No cameras found (<back end>)", and the device cards of Settings → Devices show the same name as the transport

#### Scenario: Windows privacy block of the microphone
- **WHEN** the Windows privacy settings block the microphone for desktop apps, and the station opens the audio input
- **THEN** the error is "Windows blocks access to the microphone. Open Settings > Privacy > Microphone and allow desktop apps to use the microphone.", not the miniaudio text "access denied"

#### Scenario: No Linux group warning on Windows
- **WHEN** the station runs on Windows
- **THEN** `station.permissions` of `GET /api/v1/diagnostics` is `null`, and the Diagnostics view shows no group warning

### Requirement: NFR-PORT-002 Station UI fully works in current Chrome and Edge (last 2 versions)
The station UI SHALL fully work in the last 2 versions of Chrome and Edge. Viewing (live, replay) SHALL work in the current Firefox and Safari (iPadOS 17+). When the app does not start, the page SHALL tell the user what to do.

Priority: M (Must) · Milestone: - · Ref: 13, 19 §2.6 · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** CI runs the full Playwright suite with the `Desktop Chrome` device on Chromium (`web/playwright.config.ts`)
- **THEN** every test passes

#### Scenario: Edge, Firefox and Safari
- **WHEN** the Windows CI job runs the Playwright suite on Edge (`OOSST_E2E_CHANNEL=msedge`), and the Ubuntu CI job runs the tests tagged `@viewing` (live view, trace renderer, WebSocket stream, replay transport, Replay view, History replay) with `OOSST_E2E_BROWSERS=firefox,webkit` on the `Desktop Firefox` and `Desktop Safari` devices
- **THEN** every test passes

#### Scenario: Browser that cannot run the app
- **WHEN** the browser cannot read the script of the app, or does not get it (`web/e2e/noApp.spec.ts`)
- **THEN** after 10 s the page tells the user to load the page again, and then to update the browser or to use another one

### Requirement: NFR-PORT-003 UVC pixel formats
The station SHALL get the luma plane of camera frames in the formats MJPEG, YUYV, GREY, NV12 and Y16 (`06-hardware-and-physical-setup.md`) through the one core luma extractor, and SHALL refuse a frame of another format with a clear message.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station decodes a V4L2 frame with the FourCC `MJPG`, `YUYV`, `GREY`, `NV12` or `Y16 `
- **THEN** the luma plane equals the plane of the core extractor for that pixel format, the station decodes MJPEG first, and a Y16 frame uses the bit depth of `camera.y16_bits`

#### Scenario: Unsupported or incomplete frame
- **WHEN** a frame has the FourCC `RGB3`, or has fewer bytes than its mode needs
- **THEN** the station refuses the frame with "The station does not support RGB3 frames" or "Camera returned an incomplete frame"

### Requirement: NFR-PORT-004 Core without platform assumptions
`oosst-core` SHALL have no platform assumption: it SHALL compile for `wasm32-unknown-unknown` and give the same results there as natively. The station SHALL keep platform code behind `cfg(target_os)`, with a fallback adapter for a platform without a native adapter. Linux arm64 and macOS are not release targets.

Priority: C (Could) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `cargo xtask ci` runs
- **THEN** it runs `cargo clippy -p oosst-core --target wasm32-unknown-unknown -- -D warnings`, and the gate fails for a warning or a build error of the core on that target

#### Scenario: Native and wasm32 give the same results
- **WHEN** the nightly workflow runs `cargo xtask crosscheck`
- **THEN** the cross-check corpus gives the same report in the wasm32 build and in the native build, section by section, and the command fails for a difference

#### Scenario: Platform without a native camera adapter
- **WHEN** the station runs on an operating system other than Linux
- **THEN** the camera adapter lists no camera, and each camera call fails with a message such as "Native camera capture is not implemented for this platform"

### Requirement: NFR-PORT-005 Portable session files
An exported `.oosst` file SHALL be a self-contained SQLite file that opens on each supported OS and, later, in the browser-only analysis mode. A station that imports it SHALL get the same session data: snapshot, target, shots, traces and metrics.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** station A exports a session with 3 simulated shots and station B, with another data folder, imports the file (`crates/oosst-station/tests/session_archive.rs`)
- **THEN** the file starts with `SQLite format 3`, the import gives `imported`, station B has the same number of shots and one more equipment profile, and its metrics route gives 200

#### Scenario: Export, delete and import give identical data
- **WHEN** a station exports a session, deletes it and imports the file again (`crates/oosst-station/tests/session_archive.rs`, E2E-10)
- **THEN** the snapshot, the target, the metrics and the traces of every shot are equal to the values before the export
