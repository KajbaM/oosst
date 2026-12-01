## MODIFIED Requirements

### Requirement: NFR-I18N-002 Locale-aware number and date formats
The UI SHALL show dates and times in the browser locale. Scores and metric values SHALL use a dot decimal point with the decimals of `13` §10.3 in every language. Units SHALL always be metric.

Priority: M (Must) · Milestone: - · Ref: 13 §10.3, 21 Q-I18N-2 · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the UI formats the score 106 tenths, with any UI language and any browser locale (`web/src/score.test.ts`, `nfr_i18n_002_scores_keep_the_dot_decimal_point_in_every_locale`)
- **THEN** the text is "10.6", with a dot and no comma

#### Scenario: Dates follow the browser locale
- **WHEN** the UI shows the time of a backup, a calibration version, a paired client or a session in a report
- **THEN** it formats the time with `toLocaleString` of the browser locale

### Requirement: NFR-I18N-004 Voice cues come as per-language clip sets, with speech synthesis as…
Voice cues SHOULD come from a recorded clip set of the UI language. When no clip of the cue exists, the client SHALL speak the catalogue text of the cue with speech synthesis.

Priority: C (Could) · Milestone: - · Ref: 12 §3.3 · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a session mode plays the voice cue `start` and the UI has no recorded clip for it (`web/src/signalVoice.test.ts`, `fr_mod_004_voice_text_comes_from_the_catalogue`)
- **THEN** the client speaks the catalogue text `signals.voice.start` with speech synthesis

#### Scenario: A clip set of the UI language
- **WHEN** a recorded clip set exists for the UI language and a mode plays the voice cue `start`
- **THEN** the client plays the clip `start` of that set and does not use speech synthesis (not built: openspec/GAPS.md)
