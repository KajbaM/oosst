## ADDED Requirements

### Requirement: FR-UI-014 Browser without site data or HTTPS
When the browser refuses to store a view setting, the change SHALL apply until the page loads again, and the Diagnostics view SHALL show a warning. The pairing page SHALL then tell the reason and SHALL send no pairing and no claim request, because the browser cannot keep the key. "Copy diagnostics" SHALL also work on a page without HTTPS.

Priority: S (Should) · Milestone: M9 · Ref: 13 §12

#### Scenario: View setting without site data
- **WHEN** the browser blocks site data and the user selects the other theme (`web/e2e/restrictedBrowser.spec.ts`, `web/src/browserStorage.test.ts`)
- **THEN** the page uses the selected theme in each view, and the Browser card of the Diagnostics view has a warning

#### Scenario: Pairing without site data
- **WHEN** the browser blocks site data and the user opens the QR address of a pairing
- **THEN** the page shows "This browser blocks site data" with the correction, sends no request to the pairing or the claim route, and keeps the one-time token in the address for a reload

#### Scenario: Copy without HTTPS
- **WHEN** the page has no `navigator.clipboard` and the user clicks "Copy diagnostics"
- **THEN** the button shows "Copied", and the text can be pasted
