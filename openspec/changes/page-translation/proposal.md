## Why
Chrome and other browsers offer to translate an English page for a user with another language. The translator replaces each text of the page with its own element. The app then changes a text that is no longer in the page. In a test with a real session, the translated page showed the total "0 / 0.0" and the normal page "10 / 10.2". The hold time and the metrics also kept their old values. The page showed no error, so the user could not see that the values were wrong.

`/help/` without a page name opened the app and not the user guide.

## What Changes
- The page of the app tells the browser not to translate it (NFR-I18N-005). The user guide stays translatable.
- `/help` and `/help/` open the first page of the user guide (NFR-USA-008).

## Impact
Capabilities: nfr-i18n (new requirement NFR-I18N-005) and nfr-usability (NFR-USA-008). Code: `web/index.html`, `web_assets.rs`. A user cannot translate the app with the browser. Another language of the app needs a catalogue file (NFR-I18N-003).
