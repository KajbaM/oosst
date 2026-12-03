## MODIFIED Requirements

### Requirement: NFR-I18N-002 Locale date formats, dot decimal scores and metric units
The UI SHALL show dates and times in the browser locale. Scores and metric values SHALL use a dot decimal point with the decimals of `13` §10.3 in every language. Units SHALL always be metric.

Priority: M (Must) · Milestone: - · Ref: 13 §10.3, 21 Q-I18N-2 · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the UI formats the score 106 tenths, with any UI language and any browser locale (`web/src/score.test.ts`, `nfr_i18n_002_scores_keep_the_dot_decimal_point_in_every_locale`)
- **THEN** the text is "10.6", with a dot and no comma

#### Scenario: Dates follow the browser locale
- **WHEN** the UI shows the time of a backup, a calibration version, a paired client or a session in a report
- **THEN** it formats the time with `toLocaleString` of the browser locale

## RENAMED Requirements

- FROM: `### Requirement: NFR-I18N-002 Locale-aware number and date formats`
- TO: `### Requirement: NFR-I18N-002 Locale date formats, dot decimal scores and metric units`
