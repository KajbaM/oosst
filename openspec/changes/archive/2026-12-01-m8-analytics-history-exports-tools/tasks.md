# Tasks

## 1. Scope
- [x] 1.1 The full metric set (`11`), group statistics, correlation charts, timeline lanes, brush selection, multi-shot overlay, non-shot episode analysis. Linked changes: `m8-metric-engine` (FR-MET-003, FR-MET-008), `m8-metric-params` (FR-MET-002, FR-MET-006), `m8-replay-timeline`, `m8-trace-overlays`, `m8-episode-replay`, `m8-analysis-charts`, `m8-session-info`.
- [x] 1.2 **scope graphs** (Distance, Coordination, Shift, Speed, Intervals, Probability), **All traces**, **Compare with model**, the **session info panel** and PDF report sections (FR-PAR-004/005/006/007/015). Linked changes: `m8-scope-graphs`, `m8-model-compare`, `m8-trace-overlays`, `m8-session-info`, `m8-pdf-report`.
- [x] 1.3 History/progress view. Linked changes: `m8-history-progress`, `m8-session-compare`.
- [x] 1.4 Exports (CSV, JSON, `.oosst`, PDF report, PNG/SVG) and import. Linked changes: `m8-exports`, `m8-oosst-archive`, `m8-pdf-report`, `m8-settings-transfer`, `m8-data-page`.
- [x] 1.5 Tools: target print (PDF/SVG + ruler + plain-black-disc style), height, distance and lens calculators. Linked changes: `m8-tools-calculators` (FR-TOOL-002, FR-TOOL-003, FR-TOOL-004) and `m8-target-print` (FR-TOOL-001, FR-PAR-010).

## 2. Acceptance
- [x] 2.1 E2E-10 passes (`crates/oosst-station/tests/session_archive.rs`, `e2e_10_export_delete_import_gives_identical_data`).
- [x] 2.2 PDF and print verified at 100 % scale with a ruler. The owner confirmed the check on 2026-12-01.
- [x] 2.3 Metric values match the reference computations (Appendix B metric vectors). Audit: `audit-appendix-b.md` (2026-11-27).
- [x] 2.4 The `03` parity checklist is complete for every v1 item. Audit: `audit-parity.md` (owner decisions 2026-12-01).
