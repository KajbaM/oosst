# OOSST — Open Optical Sport Shooting Trainer: Complete Specification

This folder is the narrative specification of OOSST. Everything learned from five earlier prototypes, plus research on commercial optical trainers, ISSF rules, browser and WASM capabilities and future sensors, is condensed here.

> **Spec version:** 1.0-draft · **First date:** 2026-10-30 · **Status:** implementation in progress. The milestone state is in [`20`](20-roadmap-and-milestones.md) and in `openspec/changes/`. These documents are kept up to date with the code.

## What OOSST is
- A **USB camera mounted on the gun** watches the paper target.
- The software tracks the aim point at 100–250 fps and **hears the shot** through the microphone.
- It **scores the shot to ISSF rules** and shows **classic optical-trainer traces and analytics**.
- A native **station** app (Windows, Linux, Raspberry Pi) serves a **web UI** to the shooter's screen and to coach tablets on the LAN. A **hub** shows the stations of a whole range on one page.
- The design is ready for future **heart-rate, breathing, IMU/vibration and trigger-force sensors**.

```
 target ◀── camera+mic on gun ──USB──▶ OOSST station (Rust: core + devices + storage + server) ──WS/HTTP──▶ browsers (shooter, coach)
                                              └─ shared core also compiled to WASM for the UI
```

## Repository layout
- `docs/design/` (this folder): the narrative specification.
- `data/` and `schemas/` at the repository root: the machine-readable data and its schemas.
- `openspec/specs/`: the normative requirements. The root [`AGENTS.md`](../../AGENTS.md) names the home of each kind of project knowledge.

## Contents and reading order

| # | Document | What it covers |
|---|---|---|
| — | [AGENTS.md](../../AGENTS.md) | Rules and workflow for AI coding agents and humans |
| 00 | [Vision and scope](00-vision-and-scope.md) | Goals, personas, in and out of scope, success criteria |
| 01 | [Glossary](01-glossary.md) | Shooting, analysis and system terms |
| 02 | [Legacy analysis and lessons](02-legacy-analysis-and-lessons.md) | What the five prototypes did, their defects, what to keep |
| 03 | [Analysis feature set](03-analysis-feature-set.md) | Analysis feature inventory mapped to OOSST requirements |
| 04, 05 | Functional and non-functional requirements | Removed on 2026-12-15 (`repo-cleanup`). The requirements are in `openspec/specs/`. The frozen tables of 2026-11-09 are in git history at commit `a411423`, folder `docs/archive/`. |
| 06 | [Hardware and physical setup](06-hardware-and-physical-setup.md) | Camera, lens/FOV maths, mounting, target printing and heights, lighting, mic, PC |
| 07 | [Targets and scoring](07-targets-and-scoring.md) | Official ISSF target tables, scoring algorithm (integer/decimal/X), test vectors |
| 08 | [Vision pipeline](08-vision-pipeline.md) | Capture contract, detectors D1–D3, fusion, gating (no spikes or gaps), episodes |
| 09 | [Shot detection and A/V sync](09-shot-detection-and-av-sync.md) | Audio onset, neighbour and handling-noise rejection, tap-test sync, shot position |
| 10 | [Coordinates and calibration](10-coordinates-and-calibration.md) | Frames, transforms, scale, roll, zeroing methods, calibration versions |
| 11 | [Metrics and analytics](11-metrics-and-analytics.md) | Classic metrics (T, 10.0, 10a0, S1, S2, DA, …), group statistics, correlations |
| 12 | [Sessions, modes and workflow](12-sessions-modes-and-workflow.md) | Lifecycle, phases, ISSF match/final/25 m presets, drills, signals |
| 13 | [UI/UX specification](13-ui-ux-specification.md) | Views, components, rendering rules, colour modes, shortcuts, visual design |
| 14 | [System architecture](14-system-architecture.md) | Components, threads, clocks, data flows, adapters, deployment, repo layout |
| 15 | [Technology decisions (ADRs)](15-technology-decisions.md) | **WASM vs native analysis**, Rust, React, SQLite, WebSocket, no OpenCV |
| 16 | [Data model and storage](16-data-model-and-storage.md) | SQLite schema, stream encodings, export/import |
| 17 | [API and protocol](17-api-and-protocol.md) | REST + WebSocket protocol, channels, commands, pairing |
| 18 | [Extensibility and future sensors](18-extensibility-and-future-sensors.md) | Stream registry, source adapters, sensor clocks, analyzers, Garmin/Polar/DIY sensor notes |
| 19 | [Testing and quality](19-testing-and-quality.md) | Quality gates, simulator, golden datasets, e2e list, release checklist |
| 20 | [Roadmap and milestones](20-roadmap-and-milestones.md) | M0–M9 to v1.0, post-1.0 milestones, acceptance criteria |
| 21 | [Open questions and assumptions](21-open-questions-and-assumptions.md) | Decisions pending, assumptions to verify |
| A | [Configuration reference](appendix-a-configuration-reference.md) | Every setting with default, range, scope |
| B | [Test vectors](appendix-b-test-vectors.md) | Scoring, transform and metric vectors |
| C | [Research sources](appendix-c-research-sources.md) | References (ISSF, browser APIs, sensors, sports science) |

### Machine-readable data
- `data/targets/*.json`: ISSF target definitions (schema `schemas/target.v1.schema.json`).
- `data/presets/*.json`: session mode presets (schema `schemas/preset.v1.schema.json`).
- `data/disciplines.json`: disciplines (distance, height, projectile, scoring, presets) (schema `schemas/disciplines.v1.schema.json`).
- `data/comparisons.json`: world records and competition results for the share image (`11` §6.2), with their sources. A core test checks it.
- `data/scoring-test-vectors.json`: generated scoring vectors.

All JSON data files validate against their schemas.

## Key decisions at a glance
- **Hybrid architecture.** A native Rust **station** owns the devices, timing and storage. A **web UI** runs in any browser. The **same Rust core is compiled to WASM** for the UI. Browser-only capture was analysed and rejected for v1 (Chromium cannot open GREY-only mono cameras, exposes no gain or exposure-priority controls, and offers weaker timing guarantees). It remains a later experimental option (`docs/15` ADR-001).
- **Accuracy first.** Official ISSF geometry; integer-micrometre scoring; sub-pixel edge-fit detection; driver and ADC timestamps with a tap-test A/V calibration.
- **Trace quality by design.** Per-client sequence-numbered streaming; non-blocking pipeline; spike gating; explicit gaps.
- **Extensible.** Generic time-series streams, source adapters and metric analyzers make future sensors (starting with the Garmin Venu 4 HR broadcast and the Polar H10) plug-ins.
