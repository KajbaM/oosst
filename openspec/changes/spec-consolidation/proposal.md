# Proposal

## Why

Two folders hold overlapping project knowledge:

- `oosst-spec/` (26 docs, data, schemas, its own `AGENTS.md`): the narrative spec, ADRs, formulas, test vectors, and the frozen requirement tables `docs/04`, `docs/05` and `traceability.md`.
- `openspec/` (31 capabilities, 236 requirements, changes, `GAPS.md`): the normative requirements and the work in flight.

The overlap costs time and tokens on every change:

- 181 of 236 requirements in `openspec/specs` still have the migration placeholder scenario ("the result satisfies the requirement text above"), so an agent must read `docs/04`/`05` and the narrative docs to know what a requirement means.
- The requirement text lives twice (frozen `docs/04`/`05` and `openspec/specs`), and the milestone umbrella changes hold a third copy of open requirements with placeholder scenarios.
- Three agent instruction files (`AGENTS.md`, `oosst-spec/AGENTS.md`, `.github/copilot-instructions.md`) and the `openspec/config.yaml` context repeat rules.
- Status lives in four places: `docs/20` (milestones), `openspec/GAPS.md`, `docs/21` (open questions) and the umbrella change task lists.

## What Changes

A plan in phases, each a small change of its own:

1. **One home per kind of knowledge** (rules, recorded in the root `AGENTS.md`):
   - Normative requirements (SHALL + scenarios): `openspec/specs` only.
   - Rationale, formulas, algorithms, test vectors, ADRs: the narrative docs only; specs link to the section.
   - Work in flight and its decisions: `openspec/changes`.
   - Open questions: `docs/21` only; known gaps: `openspec/GAPS.md` only; milestone definitions: `docs/20` only.
   - Agent rules: the root `AGENTS.md` only; the other files point to it.
2. **Real scenarios** for the 181 placeholder requirements, one capability per change, taken from the narrative docs and the existing tests (each scenario names the test id). The milestone umbrella changes keep only their acceptance tasks and a list of ids, not copies of requirements.
3. **Retire the frozen tables**: when every id of `docs/04`/`05` has real scenarios in `openspec/specs`, move `docs/04`, `docs/05` and `traceability.md` to `oosst-spec/archive/` with a header that `openspec/specs` is the source; a CI check that each FR/NFR id in the archive exists in `openspec/specs`.
4. **Layout for the public repository**:
   - `docs/design/` (today `oosst-spec/docs` without the archive), `docs/user/` (`user-documentation`), `docs/dev/` (setup, workflow, testing for contributors);
   - `data/` and `schemas/` at the root (today `oosst-spec/data` and `oosst-spec/schemas`; 38 code references);
   - `oosst-spec/` is removed after the move.
5. **Leaner agent context**: `openspec/config.yaml` context lists only the pointers; each change reads the specs of its capabilities and the linked doc sections, not whole documents.

Requirement ids: none (process and layout). NFR-MAIN-005 ("the spec is updated in the same pull request") is reworded to name the new homes.

Out of scope:
- Changes to behaviour.
- Rewriting the narrative docs beyond link fixes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-maintainability`: NFR-MAIN-005 (MODIFIED: names the homes). Phase 2 changes modify requirements (scenarios only).

## Impact

- Phase 1: `AGENTS.md`, `oosst-spec/AGENTS.md`, `.github/copilot-instructions.md`, `openspec/config.yaml`.
- Phase 2: `openspec/specs/*` (scenarios), umbrella changes.
- Phase 3: `oosst-spec/docs/04`, `05`, `traceability.md` (moved; the owner's freeze rule is replaced by the archive rule), `xtask` check.
- Phase 4: every link to `oosst-spec/`, the 38 code references to `oosst-spec/data` and `schemas`, CI paths.
