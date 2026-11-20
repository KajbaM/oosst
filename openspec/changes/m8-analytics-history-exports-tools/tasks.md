# Tasks

## 1. Scope
- [ ] 1.1 The full metric set (`11`), group statistics, correlation charts, timeline lanes, brush selection, multi-shot overlay, non-shot episode analysis. Linked changes: `m8-metric-engine` (FR-MET-003, FR-MET-008) and `m8-metric-params` (FR-MET-002, FR-MET-006).
- [ ] 1.2 **SCATT analysis graphs** (Distance, Coordination, Shift, Speed, Intervals, Probability), **All traces**, **Compare with model**, the **session info panel** and PDF report sections (FR-PAR-004/005/006/007/015).
- [ ] 1.3 History/progress view.
- [ ] 1.4 Exports (CSV, JSON, `.oosst`, PDF report, PNG/SVG) and import.
- [x] 1.5 Tools: target print (PDF/SVG + ruler + plain-black-disc style), height, distance and lens calculators. Linked changes: `m8-tools-calculators` (FR-TOOL-002, FR-TOOL-003, FR-TOOL-004) and `m8-target-print` (FR-TOOL-001, FR-PAR-010).

## 2. Acceptance
- [ ] 2.1 E2E-10 passes.
- [ ] 2.2 PDF and print verified at 100 % scale with a ruler.
- [ ] 2.3 Metric values match the reference computations (Appendix B metric vectors).
- [ ] 2.4 The `03` parity checklist is complete for every v1 item.
