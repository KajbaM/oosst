# Tasks

## 1. Guard and term table

- [x] 1.1 Write the test first: `cargo xtask names` with a fixture that has a deny-listed word (fails) and `mantissa` (passes). Add the deny list (encoded) and the check; do not add it to `cargo xtask ci` yet. Verify: the xtask test passes and the check lists today's occurrences.
- [x] 1.2 Add the term table to `design.md` with every occurrence class. Verify: review.

## 2. Specs and docs

- [x] 2.1 Rename the brand-named capability folders (main specs, open and archived changes) to `analysis-parity` and edit the requirement texts in place (design decision 2). Verify: `openspec validate --all --strict` passes.
- [x] 2.2 Rewrite `oosst-spec/docs` (rename the feature-parity document, fix links), the open changes and the archived change texts, README and AGENTS files (with the freeze exception line). Verify: `cargo xtask names` reports no file under `oosst-spec`, `openspec`, `README.md` or `AGENTS.md`.

## 3. Code

- [x] 3.1 Write the test first: a core settings test that reads the old `<brand>_classic` value as `classic`. Rename the enum variant with the suffix-matching deserializer (design decision 3), regenerate the JSON Schema, rename web files, components, i18n keys, CSS classes, e2e files and comments. Verify: `cargo xtask ci`, `npm --prefix web test` and `npm --prefix web run e2e` pass.

## 4. Gate

- [x] 4.1 Add `cargo xtask names` to `cargo xtask ci` and to the CI workflow. Verify: `cargo xtask names` passes on the whole repository.
  - Result (2026-11-20): `cargo xtask names` passes on the whole repository (355 occurrences before). `cargo xtask ci` runs it and passes. `npm --prefix web test` passes (253 tests). `npm --prefix web run e2e` passes (141 tests). `openspec validate --all --strict` passes.

## Workflow follow-up

- The owner decides whether to rewrite the git history before the repository becomes public.
- Archive this change with `/opsx:archive` after review.
