# Proposal

## Why

The docs/03 parity audit for M8 task 2.4 found v1 rows that were only partly done (`openspec/changes/m8-analytics-history-exports-tools/audit-parity.md`): no value test for `p10_5`, `p10a5` and `L250`; no web test of the ring-8 warning; no "Centre on MPI" toggle on the composite (docs/13 §6.3); Ctrl+P was kept free although the PDF report now exists (docs/13 §5.1).

## What Changes

- Core test `fr_met_001_p10_5_p10a5_and_l250_values` checks the values of `p10_5`, `p10a5` and `L250`.
- The nudge pad e2e test checks the warning of a zero change beyond the ring-8 radius (FR-PAR-012).
- The composite has the toggle "Centre on MPI" (view setting `oosst.v1.view.composite.center_mpi`, off): the drawing moves the group so its MPI is at the target centre; the scores and the statistics do not change.
- Ctrl+P in History opens the PDF report dialog of the open session (shortcut `print_report`, changeable in the help overlay).

## Capabilities

### Modified Capabilities

- `coach-view`: FR-COACH-003.
- `ui-general`: FR-UI-003.

## Impact

Core `metrics/tests.rs`; web `CompositeView.tsx`, `SessionExport.tsx`, `shortcuts.ts`, `shortcuts.test.ts`, `i18n.ts`, e2e `ui.spec.ts`, `sessionExport.spec.ts`; docs/13 §1.1, §5.1, §6.3.
