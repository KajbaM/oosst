# Proposal

## Why

The repository names commercial products: SCATT (311 occurrences in 86 files: specs, docs, code identifiers, UI strings, a settings enum value, file names) and, in fewer places, Noptel, RIKA, MantisX, ShotKam, Meyton, SIUS, HoldMasterX and Dvorak. For legal reasons the project must not link its features to commercial products or use their names. The public release (1.0) needs a repository without these names.

## What Changes

- Replace every commercial product name with neutral, descriptive terms in:
  - specs (`openspec/specs`, open and archived changes), including requirement titles and the capability `scatt-parity`, which becomes `analysis-parity`;
  - narrative docs (`oosst-spec/docs`), including `03-scatt-feature-parity.md` → `03-analysis-feature-set.md` and the research sources (appendix C);
  - code: identifiers (`ScattGraphs` → `ScopeGraphs`, `scattData` → `scopeGraphData`, `ScattClassic` → `ClassicTime`), comments, i18n keys and UI strings ("SCATT graphs" → "Scope graphs", "SCATT columns" → "Classic columns", "SCATT classic" → "Classic"), test names and e2e files.
- The settings enum value `display.trace_colors` preset `scatt_classic` becomes `classic`. Stored values keep working through a serde alias and a settings migration note (A12).
- Add a CI check (`cargo xtask names`) that fails when a name of a deny list appears in tracked files.
- The frozen snapshots `oosst-spec/docs/04`, `05` and `traceability.md` are also edited. The project owner asked for this on 2026-11-20; it is the only exception to the frozen-snapshot rule, and AGENTS.md records it.

Requirement ids: NFR-MAIN-007 (new). The FR-PAR-* ids stay; their titles and texts change.

Out of scope:
- Rewriting the git history. Old commits keep the names. The owner decides separately whether a history rewrite is needed before the repository becomes public.
- Feature changes. Only names and wording change.

## Capabilities

### New Capabilities

- `analysis-parity`: the requirements of `scatt-parity`, with neutral titles and texts (the capability moves; the ids stay).

### Modified Capabilities

- `nfr-maintainability`: NFR-MAIN-007 (ADDED).
- `scatt-parity`: every requirement moves to `analysis-parity` (REMOVED here, ADDED there).
- `replay`, `metrics`, `live-view` and other capabilities whose texts name a commercial product: MODIFIED with neutral wording.

## Impact

- About 90 files. Mostly text. Code renames in `web/src` (components, i18n keys, CSS classes), `crates/oosst-core` (enum variant with alias, comments) and `xtask` (the new check).
- Saved user settings with `scatt_classic` still load (alias).
