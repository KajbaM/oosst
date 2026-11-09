## Why
Roadmap milestone M8 — Analytics, history, exports and tools is not built yet. This change holds its requirements until the milestone acceptance criteria pass.

## What Changes
- Add the requirements listed in the delta specs (44 total).
- Source: `oosst-spec/docs/20-roadmap-and-milestones.md`.

## Impact
Capabilities: calibration, data-storage, detection, extensibility, history, live-view, metrics, replay, scatt-parity, scoring, settings, shot-detection, tools, ui-general.

## Milestone definition (from the roadmap)
**Scope:**
- The full metric set (`11`), group statistics, correlation charts, timeline lanes, brush selection, multi-shot overlay, non-shot episode analysis.
- **SCATT analysis graphs** (Distance, Coordination, Shift, Speed, Intervals, Probability), **All traces**, **Compare with model**, the **session info panel** and PDF report sections (FR-PAR-004/005/006/007/015).
- History/progress view.
- Exports (CSV, JSON, `.oosst`, PDF report, PNG/SVG) and import.
- Tools: target print (PDF/SVG + ruler + plain-black-disc style), height, distance and lens calculators.

**Areas:** FR-MET, FR-REP, FR-HIST, FR-DATA (export/import), FR-TOOL, FR-PAR-004…015.

**Acceptance:**
- E2E-10 passes.
- PDF and print verified at 100 % scale with a ruler.
- Metric values match the reference computations (Appendix B metric vectors).
- The `03` parity checklist is complete for every v1 item.
