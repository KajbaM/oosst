# AGENTS.md — Instructions for AI Coding Agents (and Humans)

This repository builds **OOSST**, an open-source optical shooting trainer comparable to commercial optical trainers. A camera on the gun tracks the aim point on a paper target. A microphone detects the shot. The software scores the shot to ISSF rules and shows classic optical-trainer traces and analytics. A native station serves a web UI for the shooter and coaches.

**The specification in `/docs` is the source of truth.** Read it before writing code. When the code and the spec disagree, the code is wrong, unless you update the spec in the same change with a clear justification.

---

## 1. Read first (in this order)
1. `docs/00-vision-and-scope.md`: what we are building and what not.
2. `docs/02-legacy-analysis-and-lessons.md`: **mistakes from five earlier prototypes. Do not repeat them.**
3. `docs/14-system-architecture.md` and `docs/15-technology-decisions.md`: architecture and stack.
4. `docs/04-functional-requirements.md` and `docs/05-non-functional-requirements.md`: requirement ids.
5. The domain docs for your task: targets and scoring `07`, vision `08`, shots and sync `09`, calibration `10`, metrics `11`, sessions `12`, UI `13`, data `16`, API `17`, sensors `18`.
6. `docs/19-testing-and-quality.md` and `docs/20-roadmap-and-milestones.md`.
7. `docs/21-open-questions-and-assumptions.md`. If your task touches an open question, **do not guess silently**. Implement the documented default and make it configurable, or ask.

## 2. Workflow rules
1. **Work milestone by milestone** (`docs/20`). Do not start M(n+1) features while M(n) acceptance criteria fail.
2. **Test first.** Encode the spec's vectors and acceptance tests as tests, then implement.
3. **Small pull requests** (≤ ~800 changed lines) that each implement one OpenSpec change. Put the requirement ids in the PR title or description and in test names (`fr_sco_003_…`).
4. **Track requirements in OpenSpec** (`openspec/specs/`, `openspec/changes/`). `docs/traceability.md` is archived. Test names carry the ids.
5. **Update the spec** in the same change when you refine behaviour: delta specs for requirements, `docs/` for narrative. Record architectural changes as a new ADR in `docs/15`.
6. **Never weaken a test tolerance or delete a test** to make CI pass without a spec change approved by a human.
7. **Golden datasets** (`testdata/golden`) are updated only through `oosst-station replay --emit`, with human approval noted in the PR.
8. If a requirement is ambiguous, add an entry to `docs/21-open-questions-and-assumptions.md` and continue with the most conservative, configurable default.

## 3. Architecture rules (hard constraints)
| # | Rule |
|---|---|
| A1 | **`oosst-core` is pure.** No I/O, no threads, no clocks, no randomness without an injected seed, no global state, `#![forbid(unsafe_code)]`. It must compile for `wasm32-unknown-unknown`. |
| A2 | **One implementation of every domain rule** (scoring, transforms, metrics, gates, session rules), in the core. The UI uses `oosst-wasm`; it never re-implements formulas in TypeScript. |
| A3 | **Defaults are defined once**, in the settings schema in the core. The UI reads the generated JSON Schema. No duplicated literals. |
| A4 | **The real-time path never blocks.** Capture, vision, audio-callback and DSP threads never wait on network, disk, encoding or locks held by slow code. Use bounded lock-free queues with drop-oldest **plus a counter**. |
| A5 | **Single writer:** only the session actor mutates session state. Other components send messages. No `Arc<Mutex<…>>` around domain state shared with the web layer. |
| A6 | **Per-client, sequence-numbered streams.** Never consume or clear a shared buffer on read. Gaps are always explicit (`gap` message). |
| A7 | **Time is `i64` µs on the session monotonic clock.** Use driver/ADC timestamps, mid-exposure for frames. Never accumulate time as `dt/1000` integer milliseconds. |
| A8 | **Space is nominal millimetres** (`f64` in computation, `f32` in storage). Scoring uses **integer micrometres** (`docs/07` §4). |
| A9 | **Record raw, derive everything.** Raw detections and events are persisted. Scores and metrics are recomputable and stamped with the core version. |
| A10 | **No silent drops or ignores.** Every dropped frame, rejected detection, rejected sound and ignored setting is counted, logged, and visible in the UI or diagnostics. |
| A11 | **Every UI control is wired and tested** (`docs/19` §6). No placeholder controls in released builds. |
| A12 | **Data formats are versioned** (`schema` fields, `user_version`). Any change needs a migration and a spec update. |
| A13 | **No OpenCV (or similar heavy CV library) at runtime** (ADR-006). Offline comparison tools are fine. |
| A14 | **No outbound network calls** from the product (NFR-SEC-002). |
| A15 | **Determinism** (`docs/14` §1, principle 8): use the `libm` crate for transcendental functions (ban the inherent `f64` methods via clippy `disallowed_methods`), seeded `ChaCha8Rng` for all randomness, no FMA intrinsics, and deterministic iteration order. |
| A16 | **Decimal scores are integer tenths** (`score_tenths`) everywhere: storage, protocol, tests. Only formatting produces "10.6". |

## 4. Rust conventions
- Stable toolchain, edition 2021 or newer. `rustfmt`. `clippy -D warnings` (plus selected pedantic lints configured in `clippy.toml`).
- Errors: `thiserror` in libraries; `anyhow` only in the binary's top level. No `unwrap()` or `expect()` on runtime data paths; they are allowed in tests and for proven invariants with a comment.
- Logging: `tracing`, structured fields, no logging in audio callbacks.
- Concurrency: channels (`crossbeam`, `tokio::sync`), lock-free SPSC rings for frames and audio, and a `parking_lot` mutex only for non-real-time, short sections.
- Numeric code: `f64` for geometry and metrics. Deterministic iteration (no `HashMap` iteration order in outputs; use `BTreeMap` or sorted vectors).
- Doc comments on public items reference requirement ids, for example `/// Implements FR-SCO-003 (docs/07 §4.2)`.
- Keep modules focused; prefer files ≤ ~600 lines.

## 5. TypeScript / React conventions
- `strict: true`, no `any` (use `unknown` + narrowing), ESLint + Prettier.
- Function components and hooks. Live state in a small store (for example Zustand). **Renderers** (target, trace, lanes) are framework-agnostic TS modules that draw on Canvas. React hosts them.
- Protocol and settings types are **generated** from the Rust definitions. Do not hand-write them.
- All user-visible strings go through the i18n catalogue (`en` complete). Use no inline colours or sizes; use design tokens (CSS custom properties).
- Per-client view settings go in localStorage under `oosst.v1.view.*` (`docs/13` §1).

## 6. Testing rules (summary of `docs/19`)
- Unit, property, synthetic-vision, audio, golden, e2e (Playwright + simulator), benchmarks and soak tests.
- Must-have regression tests: **multi-client identical streams (E2E-02)**, reconnect without gaps (E2E-03), the scoring vectors, the A/V tap-test synthetic, crash recovery.
- Develop and test with the **simulator** (`--simulate <scenario.json>`). Real hardware is needed only for M6 and the release checklist.

## 7. Expected developer commands (created in M0; keep them working)
```
cargo xtask ci                          # all Rust gates (fmt, clippy, tests, golden, deny)
cargo run -p oosst-station -- --simulate testdata/scenarios/basic_ap10.json --open
cargo run -p oosst-station -- replay testdata/golden/<name> --emit /tmp/out.json
cargo bench -p oosst-core
npm --prefix web run dev                # UI dev server proxied to a running station
npm --prefix web test                   # vitest
npm --prefix web run e2e                # playwright (starts station in simulator mode)
```

## 8. Never do (seen in earlier prototypes)
- Hard-code ring tables or decimal formulas. Use `data/targets/*.json` and the core scoring module.
- Take the shot position from "the next frame after the audio callback". Interpolate at the shot time (`docs/09` §7).
- Encode preview JPEGs, write files or serialise JSON inside the capture/vision loop.
- Drain a shared "pending points" buffer per HTTP or SSE request.
- Show a setting in the UI that the backend ignores. Keep separate defaults in CLI, config and UI.
- Use DirectShow-style exposure scales on V4L2, or forget to re-apply camera controls after reopening.
- Finalise a trace at the shot. The post-shot follow-through window must be recorded.
- Implement "discard" as anything other than deleting what was saved. Implement "pause" without stopping the timers.
- Build features without tests, or keep tests out of the build.

## 9. Definition of done
See `docs/19-testing-and-quality.md` §9: requirement implemented + spec updated + tests on Windows and Linux CI + no warnings + i18n strings + usable from the UI.
