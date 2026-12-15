## MODIFIED Requirements

### Requirement: NFR-PORT-004 Core without platform assumptions
`oosst-core` SHALL have no platform assumption: it SHALL compile for `wasm32-unknown-unknown` and give the same results there as natively. The station SHALL keep platform code behind `cfg(target_os)`, with a fallback adapter for a platform without a native adapter. macOS is not a release target. Linux arm64 is a release target on the Raspberry Pi (NFR-PORT-006).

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

## ADDED Requirements

### Requirement: NFR-PORT-006 Linux arm64 on the Raspberry Pi
The station SHALL run on Linux arm64 (Raspberry Pi OS 12 or newer, 64-bit) on a Raspberry Pi 4 with 4 GB or more and on a Raspberry Pi 5, with a USB UVC camera and a USB microphone. The station SHALL give the same scores, metrics and golden results on arm64 as on x86-64.

Priority: S (Should) · Milestone: - · Ref: 06, 14 §7 · Origin: project owner request, 2026-12-15

#### Scenario: Golden replay on arm64
- **WHEN** the CI job `rust-arm64` runs `cargo xtask golden` on an arm64 runner
- **THEN** each golden dataset gives the same shots, scores and metrics as `expected.json`, and the job fails for a difference

#### Scenario: Camera and microphone on a Raspberry Pi 4
- **WHEN** the station starts on a Raspberry Pi 4 with a USB UVC camera and a USB microphone
- **THEN** the camera section lists the camera with its modes and controls, the audio section lists the microphone, and a session records aim samples and shots
