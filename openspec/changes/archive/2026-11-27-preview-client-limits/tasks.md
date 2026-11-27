# Tasks

- [x] 1.1 Apply the client limits to the preview stream, and let a sharing client start the capture again. Verify: `cargo test -p oosst-station preview`, `cargo test -p oosst-station --test preview_limits`.
- [x] 1.2 Show the limits of this browser in Settings → Camera and drop the gap exemptions. Verify: `npm --prefix web test`, `npx playwright test e2e/previewLimits.spec.ts`.
- [x] 1.3 Write the MODIFIED block and the doc notes. Verify: `openspec validate --all --strict`.
