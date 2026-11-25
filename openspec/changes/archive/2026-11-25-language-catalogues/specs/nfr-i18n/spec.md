## MODIFIED Requirements

### Requirement: NFR-I18N-003 Adding a language needs no code changes (catalogue file only)
A language SHALL be added with one catalogue file `web/src/locales/<code>.json` and no code change. A message that the catalogue does not have SHALL use the English text. Each browser SHALL select its language (`oosst.v1.view.ui.language`). Slovenian is planned.

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a catalogue `{code: "xx", messages: {"report.page": "Stran", "readiness.disk.free": "{free} prosto"}}` is the active language (`web/src/i18nLanguages.test.ts`)
- **THEN** `t` gives "Stran" and "2 GB prosto", falls back to "Cancel" for a key without a message, ignores an unknown key, and an unknown code selects English

#### Scenario: Catalogue files are checked
- **WHEN** `npm --prefix web test` runs
- **THEN** each file in `web/src/locales` must have a valid code that matches its file name, only known keys, and the `{name}` arguments of the English message
