# Tasks

## 1. Rules (phase 1)

- [x] 1.1 Write the source-of-truth rules into the root `AGENTS.md`; move the architecture rules A1–A16 and the conventions from `oosst-spec/AGENTS.md` into it; make `oosst-spec/AGENTS.md` and `.github/copilot-instructions.md` short pointers; shorten the `openspec/config.yaml` context. Verify: review, and no rule is lost (diff list in this change).
  - Result (2026-11-20): the root `AGENTS.md` has the homes table and all sections 1–9 of the former `oosst-spec/AGENTS.md` (paths now `oosst-spec/docs/…`); `oosst-spec/AGENTS.md` and `.github/copilot-instructions.md` point to it; the `openspec/config.yaml` context is five lines.
- [x] 1.2 Reword NFR-MAIN-005 to name the homes (a small change with a MODIFIED delta). Verify: `openspec validate --all --strict`.

## 2. Real scenarios (phase 2)

- [x] 2.1 Add a GAPS counter of placeholder requirements per capability and an xtask report. Verify: the report lists 181 today.
  - Result (2026-11-21): `cargo xtask placeholders` (per capability, `--list`, `--max N`); `cargo xtask ci` runs the ratchet with `LIMIT` = 181; GAPS has the counter.
- [ ] 2.2 Convert the placeholder scenarios capability by capability (one change each, or inside the feature change that touches the capability). Verify: the counter reaches 0.
- [x] 2.3 Reduce the milestone umbrella changes to acceptance tasks and id lists. Verify: `openspec validate --all --strict`.
  - Result (2026-12-01): the priority C requirements of the M8 and M9 umbrellas moved to `could-requirements-backlog`. The M8 umbrella is archived; the M9 umbrella has tasks only (`skip_specs: true`). `m10-hole-detection` stays: it holds one requirement (FR-CAL-013) with its build tasks. `openspec validate --all --strict` passes.

## 3. Retire the frozen tables (phase 3)

- [ ] 3.1 Move `docs/04`, `docs/05` and `traceability.md` to `oosst-spec/archive/` with the header, and add the id check. Verify: the check passes; the AGENTS rule is updated.

## 4. Layout (phase 4)

- [ ] 4.1 After `neutral-terminology`: move `oosst-spec/docs` → `docs/design`, `oosst-spec/data` → `data`, `oosst-spec/schemas` → `schemas`, add `docs/dev/`, remove `oosst-spec/`. Verify: link check, no `oosst-spec/` reference left, `cargo xtask ci`, web tests and e2e pass.

## Workflow follow-up

- Archive this change with `/opsx:archive` when all phases are done.
