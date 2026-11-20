# Design

## Context

Measured on 2026-11-20:

| Item | Count |
|---|---|
| Narrative docs in `oosst-spec/docs` | 26 |
| Capabilities / requirements in `openspec/specs` | 31 / 236 |
| Requirements with the placeholder scenario | 181 |
| Agent instruction files | 3 (+ `openspec/config.yaml` context) |
| Code references to `oosst-spec/data` or `schemas` | 38 files |

## Decisions

1. **Order.** Phase 1 (rules, cheap) first, so new work follows them at once. Phase 2 runs per capability, in milestone order, alongside feature work: a feature change that touches a capability converts its placeholder scenarios in the same change. Phase 3 when phase 2 is complete. Phase 4 after `neutral-terminology` (it renames `03-analysis-feature-set.md`; one move instead of two) and before the public release.
2. **Scenario mechanics.** OpenSpec does not let a MODIFIED block drop a scenario name. So a converted requirement keeps the placeholder scenario name "Behaviour matches the referenced specification" with concrete WHEN/THEN steps, and adds more named scenarios as needed.

3. **Scenario source.** Each converted scenario comes from the narrative doc section in the requirement's `Ref`, and names the test that checks it (`fr_xxx_nnn_…` or the Playwright title). A requirement without a test gets a scenario and a GAPS entry.
4. **Move mechanics (phase 4).** One script moves the folders with `git mv`, rewrites relative links and code paths, and a link check over all Markdown and a grep for `oosst-spec/` prove the result. One pull request, no content edits.
5. **Freeze rule.** The rule "do not edit docs/04, 05, traceability" ends in phase 3; the archive rule replaces it ("do not edit the archive; `openspec/specs` is normative").

## Risks / Trade-offs

- [Phase 2 is large (181 requirements)] → Spread over feature work; a GAPS counter shows the progress.
- [Moves break external links] → The repository is not public yet; do phase 4 before the release.
