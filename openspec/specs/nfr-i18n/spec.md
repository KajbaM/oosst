# Nfr I18N Specification

## Purpose
Requirements for nfr i18n. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: NFR-I18N-001 All user-visible strings are in a message catalogue (ICU MessageFormat)
The web UI SHALL take each user-visible string from the message catalogue in `web/src/i18n.ts`, with named `{name}` arguments, and the English catalogue SHALL be complete.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the catalogue test parses each source module of `web/src` (not tests, not `generated/`, not `i18n.ts`)
- **THEN** it finds no JSX text, no visible attribute or property and no other literal that reads as text outside the catalogue, except the entries of the allow-list, and each allow-list entry has a reason and still matches a finding

#### Scenario: Each key has a message
- **WHEN** the code asks for a literal catalogue key, or builds a key from data with a known prefix
- **THEN** the English catalogue has a message for the key or at least one message for the prefix, and no message is empty

#### Scenario: Named arguments
- **WHEN** the UI formats a message with values for its `{name}` arguments
- **THEN** each argument with a value is replaced, an argument without a value stays as `{name}`, and a key that is not in the catalogue shows the key

### Requirement: NFR-I18N-002 Locale-aware number and date formats
The system SHALL satisfy this requirement: Locale-aware number and date formats. Units are always metric.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-I18N-003 Adding a language needs no code changes (catalogue file only)
The system SHALL satisfy this requirement: Adding a language needs no code changes (catalogue file only). Slovenian is planned.

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-I18N-004 Voice cues come as per-language clip sets, with speech synthesis as…
The system SHALL satisfy this requirement: Voice cues come as per-language clip sets, with speech synthesis as the fallback.

Priority: C (Could) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
