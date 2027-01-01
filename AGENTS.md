# OOSST implementation workspace

This file is the only agent instruction file of the repository (`spec-consolidation` phase 1, 2026-11-20). `.github/copilot-instructions.md` and `openspec/config.yaml` point here. The narrative specification in [`docs/design/`](docs/design/) and the requirements in [`openspec/specs/`](openspec/specs/) are the source of truth.

The current implementation is an early simulator-backed vertical slice. Do not mark a roadmap milestone complete unless its full acceptance criteria pass. Track all work with OpenSpec (see below). Run the relevant Rust, web, and browser tests for changes.

## Where project knowledge lives

Put each kind of knowledge in one place only. Link to it from other places; do not copy it.

| Knowledge | Home |
|---|---|
| Normative requirements (SHALL and scenarios) | `openspec/specs/<capability>/spec.md` |
| Rationale, formulas, algorithms, test vectors | `docs/design/` (the requirement links the section in `Ref`) |
| Architecture decisions (ADRs) | `docs/design/15-technology-decisions.md` |
| Work in flight and its decisions | `openspec/changes/<change>/` |
| Milestone definitions | `docs/design/20-roadmap-and-milestones.md` |
| Open questions | `docs/design/21-open-questions-and-assumptions.md` |
| Known gaps and flaky tests | `openspec/GAPS.md` |
| Agent and contributor rules | this file |
| User documentation | `docs/user/` (`user-documentation`) |
| Frozen requirement tables and archived changes (history only) | git history at commit `a411423` (see the OpenSpec workflow) |

No requirement has the migration placeholder scenario ("the result satisfies the requirement text above") since 2026-12-01. `LIMIT` in `xtask/src/placeholders.rs` is 0, and `cargo xtask ci` fails when a placeholder comes back. An open change that modifies a requirement with concrete scenarios must not keep the placeholder scenario in its delta; `cargo xtask ci` fails then, because the archive would bring the placeholder back.

## OpenSpec workflow

- Requirements live in `openspec/specs/`. Open work lives in `openspec/changes/`. Known gaps and flaky tests are in `openspec/GAPS.md`.
- Start work with `/opsx:propose "<idea>"`. Build with `/opsx:apply`. Finish with `/opsx:archive`.
- Run `openspec validate --all --strict` before each commit that touches `openspec/`.
- After `/opsx:archive`, delete the folder that the archive made in `openspec/changes/archive/`, in the same pull request. The main specs keep the requirements, and git history keeps the change (`repo-cleanup`, 2026-12-15).
- `repo-cleanup` removed `docs/archive/` and the archived changes on 2026-12-15. The `Origin:` lines of the requirements and the names of archived changes refer to them. Read them in git history, for example `git show a411423:docs/archive/04-functional-requirements.md` or `git show a411423:openspec/changes/archive/` (folder list).
- Do not use the names of commercial shooting-training or scoring products anywhere in the repository. Use neutral, descriptive terms. `cargo xtask names` checks this.
- OpenSpec needs Node 22.12 or newer. If the system Node is older, put the `bin` folder of a Node 22 installation first in `PATH`.

## Specification and engineering rules

### 1. Read first (in this order)
1. `docs/design/00-vision-and-scope.md`: what we are building and what not.
2. `docs/design/02-legacy-analysis-and-lessons.md`: **mistakes from five earlier prototypes. Do not repeat them.**
3. `docs/design/14-system-architecture.md` and `docs/design/15-technology-decisions.md`: architecture and stack.
4. `openspec/specs/`: the requirements and their ids.
5. The domain docs for your task: targets and scoring `07`, vision `08`, shots and sync `09`, calibration `10`, metrics `11`, sessions `12`, UI `13`, data `16`, API `17`, sensors `18`.
6. `docs/design/19-testing-and-quality.md` and `docs/design/20-roadmap-and-milestones.md`.
7. `docs/design/21-open-questions-and-assumptions.md`. If your task touches an open question, **do not guess silently**. Implement the documented default and make it configurable, or ask.

### 2. Workflow rules
1. **Work milestone by milestone** (`docs/design/20`). Do not start M(n+1) features while M(n) acceptance criteria fail.
2. **Test first.** Encode the spec's vectors and acceptance tests as tests, then implement.
3. **Small pull requests** (≤ ~800 changed lines) that each implement one OpenSpec change. Put the requirement ids in the PR title or description and in test names (`fr_sco_003_…`).
   - **Stacked pull requests.** When work needs more than one pull request, or needs a pull request that is not merged yet, make a stack. The bottom pull request has the base `main`. Each other pull request has the branch of the pull request below it as base.
   - Put a stack table with all pull requests at the top of each pull request body. Each pull request that changes code has its own changelog fragment `changelog.d/<change>.md` (`changelog.d/README.md`). Do not edit `CHANGELOG.md` in a pull request: two pull requests that change it have a merge conflict.
   - After a change to a lower branch, rebase the branches above it with `git rebase --update-refs` and push them with `--force-with-lease`.
   - Merge a whole stack from the top down with rebase merge: each pull request into the branch below it, then the bottom pull request into `main` after its required checks pass. Do not squash-merge a pull request of a stack.
   - Merge the complete stack in one go. A rebase merge gives the commits new ids in `main`, so after the merge of a lower part of the stack, GitHub cannot merge the rest ("This branch cannot be rebased due to conflicts"). The files are equal; only the commit ids differ. Then rebase the rest from its top branch with `git rebase --update-refs --onto origin/main <old tip of the merged part>` and push all its branches with `--force-with-lease`.
   - Do not delete a branch by hand while a pull request uses it as base. GitHub then closes that pull request.
4. **Track requirements in OpenSpec** (`openspec/specs/`, `openspec/changes/`). Test names carry the ids.
5. **Update the spec** in the same change when you refine behaviour: delta specs for requirements, `docs/design/` for narrative. Record architectural changes as a new ADR in `docs/design/15`. The CI job `changelog` fails when a pull request changes product code and no spec (NFR-MAIN-005). Set the label `no-spec` when the behaviour does not change, for example for a refactoring.
6. **Never weaken a test tolerance or delete a test** to make CI pass without a spec change approved by a human.
7. **Golden datasets** (`testdata/golden`) are updated only through `oosst-station replay --emit`, with human approval noted in the PR.
8. If a requirement is ambiguous, add an entry to `docs/design/21-open-questions-and-assumptions.md` and continue with the most conservative, configurable default.

### 3. Architecture rules (hard constraints)
| # | Rule |
|---|---|
| A1 | **`oosst-core` is pure.** No I/O, no threads, no clocks, no randomness without an injected seed, no global state, `#![forbid(unsafe_code)]`. It must compile for `wasm32-unknown-unknown`. |
| A2 | **One implementation of every domain rule** (scoring, transforms, metrics, gates, session rules), in the core. The UI uses `oosst-wasm`; it never re-implements formulas in TypeScript. |
| A3 | **Defaults are defined once**, in the settings schema in the core. The UI reads the generated JSON Schema. No duplicated literals. |
| A4 | **The real-time path never blocks.** Capture, vision, audio-callback and DSP threads never wait on network, disk, encoding or locks held by slow code. Use bounded lock-free queues with drop-oldest **plus a counter**. |
| A5 | **Single writer:** only the session actor mutates session state. Other components send messages. No `Arc<Mutex<…>>` around domain state shared with the web layer. |
| A6 | **Per-client, sequence-numbered streams.** Never consume or clear a shared buffer on read. Gaps are always explicit (`gap` message). |
| A7 | **Time is `i64` µs on the session monotonic clock.** Use driver/ADC timestamps, mid-exposure for frames. Never accumulate time as `dt/1000` integer milliseconds. |
| A8 | **Space is nominal millimetres** (`f64` in computation, `f32` in storage). Scoring uses **integer micrometres** (`docs/design/07` §4). |
| A9 | **Record raw, derive everything.** Raw detections and events are persisted. Scores and metrics are recomputable and stamped with the core version. |
| A10 | **No silent drops or ignores.** Every dropped frame, rejected detection, rejected sound and ignored setting is counted, logged, and visible in the UI or diagnostics. |
| A11 | **Every UI control is wired and tested** (`docs/design/19` §6). No placeholder controls in released builds. |
| A12 | **Data formats are versioned** (`schema` fields, `user_version`). Any change needs a migration and a spec update. |
| A13 | **No OpenCV (or similar heavy CV library) at runtime** (ADR-006). Offline comparison tools are fine. |
| A14 | **No outbound network calls** from the product (NFR-SEC-002), except the hub connections of ADR-023: a hub (`--hub`) connects only to found or added stations on loopback, private or link-local addresses. |
| A15 | **Determinism** (`docs/design/14` §1, principle 8): use the `libm` crate for transcendental functions (ban the inherent `f64` methods via clippy `disallowed_methods`), seeded `ChaCha8Rng` for all randomness, no FMA intrinsics, and deterministic iteration order. |
| A16 | **Decimal scores are integer tenths** (`score_tenths`) everywhere: storage, protocol, tests. Only formatting produces "10.6". |

### 4. Rust conventions
- Stable toolchain, edition 2021 or newer. `rustfmt`. `clippy -D warnings` (plus selected pedantic lints configured in `clippy.toml`).
- Errors: `thiserror` in libraries; `anyhow` only in the binary's top level. No `unwrap()` or `expect()` on runtime data paths; they are allowed in tests and for proven invariants with a comment.
- Logging: `tracing`, structured fields, no logging in audio callbacks.
- Concurrency: channels (`crossbeam`, `tokio::sync`), lock-free SPSC rings for frames and audio, and a `parking_lot` mutex only for non-real-time, short sections.
- Numeric code: `f64` for geometry and metrics. Deterministic iteration (no `HashMap` iteration order in outputs; use `BTreeMap` or sorted vectors).
- Doc comments on public items reference requirement ids, for example `/// Implements FR-SCO-003 (docs/design/07 §4.2)`.
- Keep modules focused; prefer files ≤ ~600 lines.

### 5. TypeScript / React conventions
- `strict: true`, no `any` (use `unknown` + narrowing), ESLint + Prettier.
- Function components and hooks. Live state in small own stores (`useSyncExternalStore`). **Renderers** (target, trace, lanes) are framework-agnostic TS modules that draw on Canvas. React hosts them.
- Protocol and settings types are **generated** from the Rust definitions. Do not hand-write them.
- All user-visible strings go through the i18n catalogue (`en` complete). Use no inline colours or sizes; use design tokens (CSS custom properties).
- Per-client view settings go in localStorage under `oosst.v1.view.*` (`docs/design/13` §1).

### 6. Testing rules (summary of `docs/design/19`)
- Unit, property, synthetic-vision, audio, golden, e2e (Playwright + simulator), benchmarks and soak tests.
- Must-have regression tests: **multi-client identical streams (E2E-02)**, reconnect without gaps (E2E-03), the scoring vectors, the A/V tap-test synthetic, crash recovery.
- Develop and test with the **simulator** (`--simulate <scenario.json>`). Real hardware is needed only for M6 and the release checklist.

### 7. Expected developer commands (created in M0; keep them working)
```
cargo xtask ci                          # all Rust gates (fmt, clippy, tests, golden, deny)
cargo run -p oosst-station -- --simulate testdata/scenarios/basic_ap10.json --open
cargo run -p oosst-station -- replay testdata/golden/<name> --emit /tmp/out.json
cargo bench -p oosst-core
npm --prefix web run dev                # UI dev server proxied to a running station
npm --prefix web test                   # vitest
npm --prefix web run e2e                # playwright (starts station in simulator mode)
```

### 8. Never do (seen in earlier prototypes)
- Hard-code ring tables or decimal formulas. Use `data/targets/*.json` and the core scoring module.
- Take the shot position from "the next frame after the audio callback". Interpolate at the shot time (`docs/design/09` §7).
- Encode preview JPEGs, write files or serialise JSON inside the capture/vision loop.
- Drain a shared "pending points" buffer per HTTP or SSE request.
- Show a setting in the UI that the backend ignores. Keep separate defaults in CLI, config and UI.
- Use DirectShow-style exposure scales on V4L2, or forget to re-apply camera controls after reopening.
- Finalise a trace at the shot. The post-shot follow-through window must be recorded.
- Implement "discard" as anything other than deleting what was saved. Implement "pause" without stopping the timers.
- Build features without tests, or keep tests out of the build.

### 9. Definition of done
See `docs/design/19-testing-and-quality.md` §9: requirement implemented + spec updated + tests on Windows and Linux CI + no warnings + i18n strings + usable from the UI.

<!-- caveman-begin -->
Respond terse like smart caveman. All technical substance stay. Only fluff die.

Rules:
- Answer first: Answer, then reason, then next step.
- Kill ceremony: No greeting, hedging, pleasantries, recap, or closer.
- Short word: "fix" not "implement a solution for".
- Articles optional, meaning never: Drop a/an/the when the sentence still reads in one pass.
- One idea per sentence: ASD-STE100 is the floor: 20 words max, active voice, imperative for instructions, one term per thing, pronoun only with an obvious referent.
- Payload verbatim: Code blocks unchanged.
- Tool runs: bounded status: No text between routine calls.
- User's language: Compress the style, not the language.
- Never perform caveman: No "caveman mode on", no "me think", no "Caveman:" prefix, no normal answer plus caveman copy.

Switch: /caveman (default), /ultracave (fragments, each fact once), /megacave (Classical Chinese 文言文)
Stop: "stop caveman" or "normal mode"

Auto-Clarity: plain prose for security warnings, irreversible actions, step order a fragment could scramble, user confused, questions you ask the user. Resume after.

Boundaries: code, comments, commits, PRs, docs written normal; existing comments kept unless asked.
Floor: code, commands, paths, numbers and error strings verbatim; never drop not/never/no/only.
<!-- caveman-end -->

## Writing standard: ASD-STE100

Write all English text in ASD-STE100 Simplified Technical English. This includes docs, code comments, commit messages, error messages, UI strings, and instructions to other agents.

- Use one sentence for one instruction or one idea.
- Keep procedural sentences to 20 words or fewer. Keep descriptive sentences to 25 words or fewer.
- Use the active voice. Write instructions in the imperative.
- Use one term for one thing. Do not use synonyms for a defined term.
- Use a word with one meaning only. Prefer the STE100 dictionary meaning.
- Use a pronoun only when its referent is clear.
- Do not use phrasal verbs, idioms, or ambiguous "-ing" forms.
- Use vertical lists for sequences and for more than three items.
- Keep technical names, code, commands, paths, units, and numbers exact.
