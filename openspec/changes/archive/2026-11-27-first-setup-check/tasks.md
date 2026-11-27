# Tasks

- [x] 1.1 Add the manual first-setup check and the concrete scenario; lower the placeholder limit. Verify: `cargo xtask placeholders`, `openspec validate --all --strict`.
- [x] 1.2 Tag the existing tests with their requirement ids and add the FR-LIVE-008 e2e test. Verify: `cargo xtask traceability --list`, `npx playwright test e2e/onTarget.spec.ts`.
