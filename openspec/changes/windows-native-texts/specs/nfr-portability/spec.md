## MODIFIED Requirements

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
