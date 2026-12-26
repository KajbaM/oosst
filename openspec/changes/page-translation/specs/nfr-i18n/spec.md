## ADDED Requirements

### Requirement: NFR-I18N-005 A page translator of the browser does not change the app
The page of the app SHALL tell the browser not to translate it, because a translated live value keeps its old number. The pages of the user guide SHALL stay translatable.

Priority: M (Must) · Milestone: M9 · Ref: 13 §10.4

#### Scenario: Live values with a page translator
- **WHEN** a page translator runs in the browser and the total changes from 0 to 10.2 (`web/e2e/translation.spec.ts`)
- **THEN** the page shows "10 / 10.2", and each view opens without an error

#### Scenario: User guide with a page translator
- **WHEN** a page translator runs in the browser and the user opens `/help/`
- **THEN** the translator changes the texts of the guide
