# Nfr Performance Specification

## Purpose
Requirements for nfr performance. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: NFR-PERF-001 Sustain the camera's frame rate up to 250 fps at 640×480 in track…
The system SHALL satisfy this requirement: Sustain the camera's frame rate up to **250 fps at 640×480** in track mode, with **0 pipeline drops** over 10 minutes, on the reference laptop.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-PERF-002 Vision processing per frame (track mode, cascade)
The system SHALL satisfy this requirement: Vision processing per frame (track mode, cascade): **p50 ≤ 1.5 ms, p95 ≤ 2.5 ms**, including MJPEG luma decode.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-PERF-003 Total station CPU ≤ 35 % of one core at 100 fps (MJPEG 640×480, audio…
The system SHALL satisfy this requirement: Total station CPU ≤ **35 % of one core** at 100 fps (MJPEG 640×480, audio on, 2 connected clients, preview off).

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-PERF-004 Station resident memory ≤ 300 MB in steady state
The system SHALL satisfy this requirement: Station resident memory ≤ **300 MB** in steady state. Growth ≤ 50 MB over a 2-hour session.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-PERF-005 UI live-target rendering ≤ 4 ms per frame at 60 Hz on the reference…
The system SHALL satisfy this requirement: UI live-target rendering ≤ **4 ms per frame** at 60 Hz on the reference laptop; ≥ 30 fps on a 2019-class tablet.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-PERF-006 Station start to "ready" (UI reachable, devices opened) ≤ 5 s,…
The system SHALL satisfy this requirement: Station start to "ready" (UI reachable, devices opened) ≤ **5 s**, excluding slow camera firmware initialisation.

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-PERF-007 Open a 90-minute session in Replay (summary, shots, first trace) ≤ 2 s
The system SHALL satisfy this requirement: Open a 90-minute session in Replay (summary, shots, first trace) ≤ **2 s**.

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-PERF-008 WASM core bundle ≤ 1.5 MB (gzip)
The system SHALL satisfy this requirement: WASM core bundle ≤ 1.5 MB (gzip). UI initial load ≤ 2 s on localhost.

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
