# Nfr Portability Specification

## Purpose
Requirements for nfr portability. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: NFR-PORT-001 Station runs on Windows 10/11 x64 and Linux x86-64 (Ubuntu 22.04+,…
The system SHALL satisfy this requirement: Station runs on **Windows 10/11 x64** and **Linux x86-64** (Ubuntu 22.04+, Debian 12+, Fedora 39+; glibc ≥ 2.35).

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-PORT-002 Station UI fully works in current Chrome and Edge (last 2 versions)
The system SHALL satisfy this requirement: Station UI fully works in current **Chrome and Edge** (last 2 versions). Viewing (live, replay) works in current **Firefox** and **Safari** (iPadOS 17+).

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-PORT-003 Any UVC camera with MJPEG, YUYV, GREY, NV12 or Y16 output works…
The system SHALL satisfy this requirement: Any UVC camera with MJPEG, YUYV, GREY, NV12 or Y16 output works (`06-hardware-and-physical-setup.md`).

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-PORT-004 Linux arm64 and macOS builds are possible (no platform assumptions in…
The system SHALL satisfy this requirement: Linux arm64 and macOS builds are *possible* (no platform assumptions in the core). Not release targets.

Priority: C (Could) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-PORT-005 Exported .oosst files open on any supported OS and, later, in…
The system SHALL satisfy this requirement: Exported `.oosst` files open on any supported OS and, later, in browser-only analysis mode.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
