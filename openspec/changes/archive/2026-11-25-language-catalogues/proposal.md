# Proposal

## Why

NFR-I18N-003 asks that adding a language needs only a catalogue file; Slovenian is planned. The English catalogue was an object in `web/src/i18n.ts`, and no other language could load.

## What Changes

- `web/src/i18n.ts` loads every `web/src/locales/<code>.json` (`{code, name, messages}`) at build time. `t` uses the message of the active language and falls back to English per key. The active language is the client view setting `oosst.v1.view.ui.language`.
- The top bar shows a language select only when a catalogue file exists (A11); a choice reloads the page.
- A test checks each catalogue file: known keys, and the same `{name}` arguments as English.
- `docs/dev/README.md` tells how to add a language; `docs/21` §9 records the defaults (A-I18N-1). No Slovenian catalogue is shipped yet.
- A concrete scenario replaces the placeholder. `LIMIT` goes down by 1.

## Capabilities

### Modified Capabilities

- `nfr-i18n`: NFR-I18N-003.

## Impact

`web/src/i18n.ts`, `LanguageSelect.tsx`, `App.tsx`, `web/src/locales/`, tests, docs.
