## MODIFIED Requirements

### Requirement: NFR-PORT-001 Windows 10/11 x64 and Linux x86-64
The station SHALL run on Windows 10/11 x64 and on Linux x86-64 (Ubuntu 22.04+, Debian 12+, Fedora 39+; glibc ≥ 2.35).

Priority: M (Must) · Milestone: - · Ref: 15, 21 Q-PLAT-2 · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** CI builds and tests the station on `ubuntu-22.04` (glibc 2.35), and `cargo xtask package linux` writes the deb (`xtask/src/package.rs`, `nfr_port_001_deb_needs_glibc_2_35_only`)
- **THEN** all gates pass, and the deb asks for no glibc newer than 2.35

#### Scenario: Windows 10 and 11
- **WHEN** the station runs on Windows 10 or 11 x64 with a USB camera and a microphone
- **THEN** it captures, detects shots and serves the UI as on Linux

### Requirement: NFR-PORT-002 Station UI fully works in current Chrome and Edge (last 2 versions)
The station UI SHALL fully work in the last 2 versions of Chrome and Edge. Viewing (live, replay) SHALL work in the current Firefox and Safari (iPadOS 17+).

Priority: M (Must) · Milestone: - · Ref: 13, 19 §2.6 · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** CI runs the full Playwright suite with the `Desktop Chrome` device on Chromium (`web/playwright.config.ts`)
- **THEN** every test passes

#### Scenario: Edge, Firefox and Safari
- **WHEN** the Playwright suite runs on Edge, and the live and replay tests run on Firefox and WebKit
- **THEN** every test passes

## RENAMED Requirements

- FROM: `### Requirement: NFR-PORT-001 Station runs on Windows 10/11 x64 and Linux x86-64 (Ubuntu 22.04+,…`
- TO: `### Requirement: NFR-PORT-001 Windows 10/11 x64 and Linux x86-64`

- FROM: `### Requirement: NFR-PORT-003 Any UVC camera with MJPEG, YUYV, GREY, NV12 or Y16 output works…`
- TO: `### Requirement: NFR-PORT-003 UVC pixel formats`

- FROM: `### Requirement: NFR-PORT-004 Linux arm64 and macOS builds are possible (no platform assumptions in…`
- TO: `### Requirement: NFR-PORT-004 Core without platform assumptions`

- FROM: `### Requirement: NFR-PORT-005 Exported .oosst files open on any supported OS and, later, in…`
- TO: `### Requirement: NFR-PORT-005 Portable session files`
