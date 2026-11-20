# Design

## Context

- About 310 occurrences of one commercial trainer brand in 86 tracked files (2026-11-20): `oosst-spec/docs`, `web/src`, specs and archives, code comments, one settings enum value (`<brand>_classic`), four file names, i18n keys (`<brand>.*`) and a capability folder. `cargo xtask names` lists them.
- Eight other vendor or product names appear in docs/00, docs/01, docs/03 §11, docs/11 and appendix C.
- AGENTS.md freezes `docs/04`, `docs/05` and `traceability.md`.
- This change's own documents use `<brand>` and "vendor" in place of the names.

## Decisions

1. **Term table** (`<brand>` is the trainer brand; `<vendor>` any other name):

   | Old use | Neutral term |
   |---|---|
   | "<brand>-equivalent shot parameters", "<brand> shot table columns" | "classic shot parameters", "classic columns" |
   | "<brand> graphs", "<brand> analysis graphs" | "scope graphs" (Distance, Coordination, Shift, Speed, Intervals, Probability keep their generic names) |
   | "<brand> classic" time colours, `<brand>_classic` | "classic", `classic` |
   | "<brand> parity", capability `<brand>-parity`, docs/03 file | "analysis feature set", `analysis-parity`, `03-analysis-feature-set.md` |
   | "<brand> F coefficient" | "ballistic lead coefficient" |
   | "<brand> keys", "<brand> General Info" | "conventional keys", "session info" |
   | "<vendor>-style decomposition" | "hold / aim / trigger decomposition" |
   | vendor lists (scoring targets, IMU trainers, sensors, cameras) | generic categories ("electronic scoring targets", "IMU-only motion trainers", "trigger-force sensors", "shot cameras") |
   | appendix C vendor manuals and sites | "commercial trainer manuals (not cited)"; keep only public, neutral sources |
   | code identifiers `<Brand>Graphs`, `<brand>Data`, `<Brand>Classic`, CSS `<brand>-graphs`, i18n `<brand>.*`, e2e `<brand>Graphs.spec.ts` | `ScopeGraphs`, `scopeGraphData`, `Classic`, `scope-graphs`, `scopeGraphs.*`, `scopeGraphs.spec.ts` |

2. **Direct renames, not deltas.** The names check also scans file paths, and a REMOVED delta under the old capability folder would keep the name in the repository. So the change renames the capability folder (`openspec/specs/analysis-parity`), the capability folders in open and archived changes, the archived change folder named after the brand graphs, the docs/03 file and the code files with `git mv`, and edits the texts in place. Requirement ids and meanings do not change. Only NFR-MAIN-007 is a delta.

3. **Legacy settings value.** The time-colour enum variant becomes `Classic`. A serde alias would need the old string, which holds the name. So the enum gets a small `Deserialize` implementation that reads `classic` and also any legacy value that ends in `_classic`. The JSON Schema lists only `classic` (A12). A core test reads a legacy value.

4. **Deny-list check.** `cargo xtask names` reads `xtask/deny-names.txt` (base64, one name per line) and scans `git ls-files`: case-insensitive, at word or camel-case starts, ending before a lower-case letter (so ordinary words such as "scatter" or "Celsius" pass). `cargo xtask ci` runs it after group 3.

5. **Frozen snapshots.** The owner's request overrides the freeze for this change only. AGENTS.md gets a line: "Exception 2026-11-20: commercial names removed from the frozen snapshots."

## Risks / Trade-offs

- [Git history keeps the names] → Out of scope; listed in the proposal for an owner decision.
- [Large diff] → Text-only groups and code groups are separate pull requests.
