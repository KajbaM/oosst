# Proposal

## Why

The repository names commercial products: one commercial trainer brand (about 310 occurrences in 86 files: specs, docs, code identifiers, UI strings, a settings enum value, file names) and, in fewer places, eight other vendor and product names (the deny list in `xtask/deny-names.txt`). For legal reasons the project must not link its features to commercial products or use their names. The public release (1.0) needs a repository without these names.

## What Changes

- Replace every commercial product name with neutral, descriptive terms in:
  - specs (`openspec/specs`, open and archived changes), including requirement titles and the capability named after the brand, which becomes `analysis-parity`;
  - narrative docs (`oosst-spec/docs`), including the feature-parity document, renamed to `03-analysis-feature-set.md` and the research sources (appendix C);
  - code: identifiers, comments, i18n keys, UI strings, test names and e2e files (for example the brand-named graphs panel becomes `ScopeGraphs`, "<brand> columns" becomes "Classic columns").
- The settings enum value `display.trace_colors` preset `<brand>_classic` becomes `classic`. Stored values keep working through a serde alias and a settings migration note (A12).
- Add a CI check (`cargo xtask names`) that fails when a name of a deny list appears in tracked files.
- The frozen snapshots `oosst-spec/docs/04`, `05` and `traceability.md` are also edited. The project owner asked for this on 2026-11-20; it is the only exception to the frozen-snapshot rule, and AGENTS.md records it.

Requirement ids: NFR-MAIN-007 (new). The FR-PAR-* ids stay; their titles and texts change.

Out of scope:
- Rewriting the git history. Old commits keep the names. The owner decides separately whether a history rewrite is needed before the repository becomes public.
- Feature changes. Only names and wording change.

## Capabilities

### New Capabilities

- `analysis-parity`: the requirements of the brand-named parity capability, with neutral titles and texts (the capability moves; the ids stay).

### Modified Capabilities

- `nfr-maintainability`: NFR-MAIN-007 (ADDED).
- The brand-named parity capability: every requirement moves to `analysis-parity` (REMOVED there, ADDED here).
- `replay`, `metrics`, `live-view` and other capabilities whose texts name a commercial product: MODIFIED with neutral wording.

## Impact

- About 90 files. Mostly text. Code renames in `web/src` (components, i18n keys, CSS classes), `crates/oosst-core` (enum variant with alias, comments) and `xtask` (the new check).
- Saved user settings with the old `<brand>_classic` value still load (alias).
