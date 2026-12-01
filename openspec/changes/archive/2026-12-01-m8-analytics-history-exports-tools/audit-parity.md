# docs/03 parity audit (task 2.4, 2026-11-27)

The audit checked the 69 rows of `oosst-spec/docs/03-analysis-feature-set.md` with the status `v1`. For each row it looked for the code and a test, or a requirement scenario that names a test. Section 10 has no status column; its FR-PAR ids are covered by the rows.

Result: 64 rows are done, 1 row is deferred by the owner, and 2 rows (3 items) were open. The owner decided the open rows on 2026-12-01.

## Closed by `parity-gaps` (2026-11-27)

- `p10_5`, `p10a5` and `L250`: value test `fr_met_001_p10_5_p10a5_and_l250_values`.
- Ring-8 warning (FR-PAR-012): the nudge pad e2e test checks the warning.
- "Centre on MPI" on the composite (docs/13 §6.3): implemented and tested.
- Ctrl+P (docs/13 §5.1): opens the PDF report in History.

## Deferred by the owner

- §6 F coefficient (velocity lead): FR-PAR-013, Q-PAR-1. Only the setting `shot.velocity_lead_ms` exists.

## Open

- §8 target catalogue "with categories": FR-SCO-008 has no categories in its requirement, and no code has them. The custom target editor and the built-in list exist. Owner: decide if v1 needs categories (for example ISSF, Military, Other) and where they are stored.
- §9 Alt+1…Alt+9 for the History analysis tabs (docs/13 §6.3): the History view has no single tab bar with the nine tabs of docs/13 §6.3. The info panel, the trace modes, the scope graphs (Distance, Coordination, Shift, Speed, Intervals, Probability) and the correlation chart are separate panels. Owner: confirm the tab order of §6.3 for the current layout, or drop the keys.
- §9 Alt+N and Ctrl+O: bound and pressed by the e2e test `FR-UI-003 Alt+N opens the new session form and Ctrl+O opens History` (closed 2026-11-27).

Thinner evidence (marked done):
- §5 group preview: a selected shot is highlighted only as the last visible shot.
- §4 metadata: no explicit "time of the first match shot" field.

## Owner decisions (2026-12-01)

- §8 target categories: not in v1. docs/03 §8 now says "v1 (no categories)".
- §9 Alt+1…Alt+9: dropped for v1. docs/03 §9 and docs/13 §6.3 no longer name the keys.
- §6 F coefficient: `remove-velocity-lead` (archived 2026-11-27) removed `shot.velocity_lead_ms`.

Task 2.4 is complete.
