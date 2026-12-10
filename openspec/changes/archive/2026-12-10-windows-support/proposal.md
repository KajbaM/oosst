# Proposal

## Why

Q-PLAT-2 deferred Windows: M0–M6 closed on Linux, and "Windows adapters (Media Foundation, KS controls, WASAPI), the Windows CI job and Windows packaging move to a later milestone before 1.0". NFR-PORT-001 requires Windows 10/11 x64. The release (1.0) cannot ship without it.

## What Changes

- Camera capture on Windows through Media Foundation (formats of NFR-PORT-003), with device controls through the KS property interfaces, behind the existing capture adapter trait.
- Audio capture on Windows through WASAPI (shared mode, the sample rates of docs/09), behind the existing audio adapter trait.
- Device enumeration and hot-plug on Windows (FR-CAP device recovery).
- The Windows CI job becomes required; Windows hardware checks join the release checklist.
- Paths and the data directory on Windows (docs/16 §2: the settings in `%APPDATA%\OOSST\`, the library in `%LOCALAPPDATA%\OOSST\`, portable mode next to the executable).

Requirement ids: NFR-PORT-001 (Windows part), NFR-MAIN-004 (Windows CI). No new requirement.

Out of scope: macOS (Q-PLAT-1), Windows on ARM.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. The existing requirements apply on Windows; the change adds the adapters and the CI evidence.

## Impact

- `crates/oosst-station` (or a platform crate): `camera/windows.rs`, `audio/windows.rs`, feature-gated `windows` crate dependencies (ADR for the crate choice).
- CI and packaging (`ci-release-process`, `distribution-packaging`).
- docs/21 Q-PLAT-2 gets the status Closed when the adapters pass the hardware checks.
