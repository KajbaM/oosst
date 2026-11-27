# Proposal

## Why

`metrics.release_quality_weights` is one object setting (`x-leaf`) that the core metrics read, but the generic settings form had no object editor. The settings coverage test kept a gap exemption for it (FR-SET-006).

## What Changes

- The generic settings form has the field kind `numbers`: an object leaf whose properties are all numbers. It shows one number input per property, with the schema default in the label. The draft is the JSON text of the object; the core validator checks it, and the patch sets the whole object.
- The Metrics form of Settings → Scoring and metrics has the nine release-quality weights. The coverage test drops the gap exemption.

## Capabilities

### Modified Capabilities

- `settings`: FR-SET-006.

## Impact

Web `settingFields.ts`, `SettingsForm.tsx`, `i18n.ts`, `styles.css`, `settingFields.test.ts`, `settingsCoverage.test.ts`, e2e `settingsEffect.spec.ts`; docs/13 §7.4.
