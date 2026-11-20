# OOSST — Open Optical Sport Shooting Trainer: Complete Specification

This folder is the **complete, standalone specification** for building OOSST from zero in a new repository. It needs no access to earlier code. Everything learned from five earlier prototypes, plus research on commercial optical trainers, ISSF rules, browser and WASM capabilities and future sensors, is condensed here.

> **Spec version:** 1.0-draft · **Date:** 2026-10-30 · **Status:** ready for review, then implementation from milestone M0.

## What OOSST is
- A **USB camera mounted on the gun** watches the paper target.
- The software tracks the aim point at 100–250 fps and **hears the shot** through the microphone.
- It **scores the shot to ISSF rules** and shows **classic optical-trainer traces and analytics**.
- A native **station** app (Windows/Linux) serves a **web UI** to the shooter's screen and to coach tablets on the LAN.
- The design is ready for future **heart-rate, breathing, IMU/vibration and trigger-force sensors**.

```
 target ◀── camera+mic on gun ──USB──▶ OOSST station (Rust: core + devices + storage + server) ──WS/HTTP──▶ browsers (shooter, coach)
                                              └─ shared core also compiled to WASM for the UI
```

## How to use this folder in a new repository
1. Copy `AGENTS.md` to the repository root.
2. Copy `docs/`, `data/` and `schemas/` to the repository root (`/docs`, `/data`, `/schemas`).
3. Resolve or acknowledge the items in `docs/21-open-questions-and-assumptions.md`. The licence is decided: AGPL-3.0-or-later (ADR-008).
4. Start with **milestone M0** in `docs/20-roadmap-and-milestones.md`. AI agents follow `AGENTS.md`.

## Contents and reading order

| # | Document | What it covers |
|---|---|---|
| — | [AGENTS.md](AGENTS.md) | Rules and workflow for AI coding agents and humans |
| 00 | [Vision and scope](docs/00-vision-and-scope.md) | Goals, personas, in and out of scope, success criteria |
| 01 | [Glossary](docs/01-glossary.md) | Shooting, analysis and system terms |
| 02 | [Legacy analysis and lessons](docs/02-legacy-analysis-and-lessons.md) | What the five prototypes did, their defects, what to keep |
| 03 | [analysis feature parity](docs/03-analysis-feature-set.md) | Analysis feature inventory mapped to OOSST requirements |
| 04 | [Functional requirements](docs/04-functional-requirements.md) | All FR-* requirements with priority and milestone |
| 05 | [Non-functional requirements](docs/05-non-functional-requirements.md) | Performance, latency, accuracy, reliability, portability, security |
| 06 | [Hardware and physical setup](docs/06-hardware-and-physical-setup.md) | Camera, lens/FOV maths, mounting, target printing and heights, lighting, mic, PC |
| 07 | [Targets and scoring](docs/07-targets-and-scoring.md) | Official ISSF target tables, scoring algorithm (integer/decimal/X), test vectors |
| 08 | [Vision pipeline](docs/08-vision-pipeline.md) | Capture contract, detectors D1–D4, fusion, gating (no spikes or gaps), episodes |
| 09 | [Shot detection and A/V sync](docs/09-shot-detection-and-av-sync.md) | Audio onset, neighbour and handling-noise rejection, tap-test sync, shot position |
| 10 | [Coordinates and calibration](docs/10-coordinates-and-calibration.md) | Frames, transforms, scale, roll, zeroing methods, calibration versions |
| 11 | [Metrics and analytics](docs/11-metrics-and-analytics.md) | classic metrics (T, 10.0, 10a0, S1, S2, DA, …), group statistics, correlations |
| 12 | [Sessions, modes and workflow](docs/12-sessions-modes-and-workflow.md) | Lifecycle, phases, ISSF match/final/25 m presets, drills, signals |
| 13 | [UI/UX specification](docs/13-ui-ux-specification.md) | Views, components, rendering rules, colour modes, shortcuts, visual design |
| 14 | [System architecture](docs/14-system-architecture.md) | Components, threads, clocks, data flows, adapters, deployment, repo layout |
| 15 | [Technology decisions (ADRs)](docs/15-technology-decisions.md) | **WASM vs native analysis**, Rust, React, SQLite, WebSocket, no OpenCV |
| 16 | [Data model and storage](docs/16-data-model-and-storage.md) | SQLite schema, stream encodings, export/import |
| 17 | [API and protocol](docs/17-api-and-protocol.md) | REST + WebSocket protocol, channels, commands, pairing |
| 18 | [Extensibility and future sensors](docs/18-extensibility-and-future-sensors.md) | Stream registry, source adapters, analyzers, Garmin/Polar/DIY sensor notes |
| 19 | [Testing and quality](docs/19-testing-and-quality.md) | Quality gates, simulator, golden datasets, e2e list, release checklist |
| 20 | [Roadmap and milestones](docs/20-roadmap-and-milestones.md) | M0–M9 to v1.0, post-1.0 milestones, acceptance criteria |
| 21 | [Open questions and assumptions](docs/21-open-questions-and-assumptions.md) | Decisions pending, assumptions to verify |
| A | [Configuration reference](docs/appendix-a-configuration-reference.md) | Every setting with default, range, scope |
| B | [Test vectors](docs/appendix-b-test-vectors.md) | Scoring, transform and metric vectors |
| C | [Research sources](docs/appendix-c-research-sources.md) | References (ISSF, browser APIs, sensors, sports science) |

### Machine-readable data
- `data/targets/*.json`: ISSF target definitions (schema `schemas/target.v1.schema.json`).
- `data/presets/*.json`: session mode presets (schema `schemas/preset.v1.schema.json`).
- `data/disciplines.json`: disciplines (distance, height, projectile, scoring, presets) (schema `schemas/disciplines.v1.schema.json`).
- `data/scoring-test-vectors.json`: generated scoring vectors.

All JSON data files validate against their schemas.

## Key decisions at a glance
- **Hybrid architecture.** A native Rust **station** owns the devices, timing and storage. A **web UI** runs in any browser. The **same Rust core is compiled to WASM** for the UI. Browser-only capture was analysed and rejected for v1 (Chromium cannot open GREY-only mono cameras, exposes no gain or exposure-priority controls, and offers weaker timing guarantees). It remains a later experimental option (`docs/15` ADR-001).
- **Accuracy first.** Official ISSF geometry; integer-micrometre scoring; sub-pixel edge-fit detection; driver and ADC timestamps with a tap-test A/V calibration.
- **Trace quality by design.** Per-client sequence-numbered streaming; non-blocking pipeline; spike gating; explicit gaps.
- **Extensible.** Generic time-series streams, source adapters and metric analyzers make future sensors (starting with the Garmin Venu 4 HR broadcast and the Polar H10) plug-ins.
