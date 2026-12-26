## MODIFIED Requirements

### Requirement: NFR-PORT-002 Station UI fully works in current Chrome and Edge (last 2 versions)
The station UI SHALL fully work in the last 2 versions of Chrome and Edge. Viewing (live, replay) SHALL work in the current Firefox and Safari (iPadOS 17+). When the app does not start, the page SHALL tell the user what to do.

Priority: M (Must) · Milestone: - · Ref: 13, 19 §2.6 · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** CI runs the full Playwright suite with the `Desktop Chrome` device on Chromium (`web/playwright.config.ts`)
- **THEN** every test passes

#### Scenario: Edge, Firefox and Safari
- **WHEN** the Windows CI job runs the Playwright suite on Edge (`OOSST_E2E_CHANNEL=msedge`), and the Ubuntu CI job runs the tests tagged `@viewing` (live view, trace renderer, WebSocket stream, replay transport, Replay view, History replay) with `OOSST_E2E_BROWSERS=firefox,webkit` on the `Desktop Firefox` and `Desktop Safari` devices
- **THEN** every test passes

#### Scenario: Browser that cannot run the app
- **WHEN** the browser cannot read the script of the app, or does not get it (`web/e2e/noApp.spec.ts`)
- **THEN** after 10 s the page tells the user to load the page again, and then to update the browser or to use another one
