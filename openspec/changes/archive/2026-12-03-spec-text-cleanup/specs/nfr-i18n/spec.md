## MODIFIED Requirements

### Requirement: NFR-I18N-004 Voice clip sets per language with a speech fallback
Voice cues SHOULD come from a recorded clip set of the UI language. When no clip of the cue exists, the client SHALL speak the catalogue text of the cue with speech synthesis.

Priority: C (Could) · Milestone: - · Ref: 12 §3.3 · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a session mode plays the voice cue `start` and the UI has no recorded clip for it (`web/src/signalVoice.test.ts`, `fr_mod_004_voice_text_comes_from_the_catalogue`)
- **THEN** the client speaks the catalogue text `signals.voice.start` with speech synthesis

#### Scenario: A clip set of the UI language
- **WHEN** a recorded clip set exists for the UI language and a mode plays the voice cue `start`
- **THEN** the client plays the clip `start` of that set and does not use speech synthesis

## RENAMED Requirements

- FROM: `### Requirement: NFR-I18N-004 Voice cues come as per-language clip sets, with speech synthesis as…`
- TO: `### Requirement: NFR-I18N-004 Voice clip sets per language with a speech fallback`
