# Proposal

## Why

The lens calculator reads `lens.focal_mm` and `lens.pixel_pitch_mm` of the current equipment profile as start values (docs/13 §9), but no UI control set them; the settings coverage test still called the calculator "not implemented".

## What Changes

- Settings → Equipment profiles has the form "Lens of this profile" with the two keys (schema validation, Apply, Reset).
- The settings coverage test drops the two gap exemptions.

## Capabilities

### Modified Capabilities

- `tools`: FR-TOOL-004.

## Impact

Web `EquipmentProfiles.tsx`, `settingFields.ts`, `i18n.ts`, `settingsCoverage.test.ts`, e2e `lensProfile.spec.ts`, `playwright.config.ts`; docs/13 §9.
