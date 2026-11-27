# Tasks

- [x] 1.1 Add the value test of `p10_5`, `p10a5` and `L250`. Verify: `cargo test -p oosst-core p10_5_p10a5`.
- [x] 1.2 Check the ring-8 warning in the nudge pad e2e test. Verify: `npx playwright test e2e/ui.spec.ts -g "nudge pad"`.
- [x] 1.3 Add "Centre on MPI" to the composite. Verify: `npx playwright test e2e/ui.spec.ts -g "composite scopes"`.
- [x] 1.4 Bind Ctrl+P to the PDF report in History. Verify: `npm --prefix web test`, `npx playwright test e2e/sessionExport.spec.ts`.
- [x] 1.5 Write the MODIFIED blocks and the doc notes. Verify: `openspec validate --all --strict`.
