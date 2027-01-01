# NFR Internationalisation (i18n) Specification

## Purpose
Languages and formats: the message catalogue, number and date formats, added languages and voice cues. Narrative: `docs/design/13-ui-ux-specification.md` §10.3 and `docs/design/21-open-questions-and-assumptions.md` §9.

## Requirements

### Requirement: NFR-I18N-001 All user-visible strings are in a message catalogue (ICU MessageFormat)
The web UI SHALL take each user-visible string from the message catalogue in `web/src/i18n.ts`, with named `{name}` arguments, and the English catalogue SHALL be complete.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the catalogue test parses each source module of `web/src` (not tests, not `generated/`, not `i18n.ts`)
- **THEN** it finds no JSX text, no visible attribute or property and no other literal that reads as text outside the catalogue, except the entries of the allow-list, and each allow-list entry has a reason and still matches a finding

#### Scenario: Each key has a message
- **WHEN** the code asks for a literal catalogue key, or builds a key from data with a known prefix
- **THEN** the English catalogue has a message for the key or at least one message for the prefix, and no message is empty

#### Scenario: One thing
- **WHEN** a message tells a number of things, for example shots, days or phases, and the number is 1 (`web/src/i18n.test.ts`)
- **THEN** the message has the singular form, for example "1 phase" and "Calibrated 1 day ago"

#### Scenario: One shot in the charts and the messages of History
- **WHEN** a histogram or a scope graph has one shot, a shot delay moves one shot, or an import of the settings changes one setting (`web/src/AnalysisCharts.test.tsx`, `web/src/i18n.test.ts`, `web/src/historySession.test.tsx`, `web/src/importPlan.test.ts`)
- **THEN** the texts are "1 value", "Mean of 1 shot", "Shots moved: 1" and "1 setting changes"

#### Scenario: Named arguments
- **WHEN** the UI formats a message with values for its `{name}` arguments
- **THEN** each argument with a value is replaced, an argument without a value stays as `{name}`, and a key that is not in the catalogue shows the key

### Requirement: NFR-I18N-002 Locale date formats, dot decimal scores and metric units
The UI SHALL show dates and times in the browser locale. Scores and metric values SHALL use a dot decimal point with the decimals of `13` §10.3 in every language. Units SHALL always be metric.

Priority: M (Must) · Milestone: - · Ref: 13 §10.3, 21 Q-I18N-2 · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the UI formats the score 106 tenths, with any UI language and any browser locale (`web/src/score.test.ts`, `nfr_i18n_002_scores_keep_the_dot_decimal_point_in_every_locale`)
- **THEN** the text is "10.6", with a dot and no comma

#### Scenario: Dates follow the browser locale
- **WHEN** the UI shows the time of a backup, a calibration version, a paired client or a session in a report
- **THEN** it formats the time with `toLocaleString` of the browser locale

#### Scenario: Value that rounds to zero
- **WHEN** a position is −0.004 mm, and the view shows two decimals (`web/src/decimalText.test.ts`)
- **THEN** the view shows `0.00`, without a minus sign

### Requirement: NFR-I18N-003 Adding a language needs no code changes (catalogue file only)
A language SHALL be added with one catalogue file `web/src/locales/<code>.json` and no code change. A message that the catalogue does not have SHALL use the English text. Each browser SHALL select its language (`oosst.v1.view.ui.language`). Slovenian is planned.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a catalogue `{code: "xx", messages: {"report.page": "Stran", "readiness.disk.free": "{free} prosto"}}` is the active language (`web/src/i18nLanguages.test.ts`)
- **THEN** `t` gives "Stran" and "2 GB prosto", falls back to "Cancel" for a key without a message, ignores an unknown key, and an unknown code selects English

#### Scenario: Catalogue files are checked
- **WHEN** `npm --prefix web test` runs
- **THEN** each file in `web/src/locales` must have a valid code that matches its file name, only known keys, and the `{name}` arguments of the English message

### Requirement: NFR-I18N-004 Voice clip sets per language with a speech fallback
Voice cues SHOULD come from a recorded clip set of the UI language. When no clip of the cue exists, the client SHALL speak the catalogue text of the cue with speech synthesis.

Priority: C (Could) · Milestone: - · Ref: 12 §3.3 · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a session mode plays the voice cue `start` and the UI has no recorded clip for it (`web/src/signalVoice.test.ts`, `fr_mod_004_voice_text_comes_from_the_catalogue`)
- **THEN** the client speaks the catalogue text `signals.voice.start` with speech synthesis

#### Scenario: A clip set of the UI language
- **WHEN** a recorded clip set exists for the UI language and a mode plays the voice cue `start`
- **THEN** the client plays the clip `start` of that set and does not use speech synthesis

### Requirement: NFR-I18N-005 A page translator of the browser does not change the app
The page of the app SHALL tell the browser not to translate it, because a translated live value keeps its old number. The pages of the user guide SHALL stay translatable.

Priority: M (Must) · Milestone: M9 · Ref: 13 §10.4

#### Scenario: Live values with a page translator
- **WHEN** a page translator runs in the browser and the total changes from 0 to 10.2 (`web/e2e/translation.spec.ts`)
- **THEN** the page shows "10 / 10.2", and each view opens without an error

#### Scenario: User guide with a page translator
- **WHEN** a page translator runs in the browser and the user opens `/help/`
- **THEN** the translator changes the texts of the guide
