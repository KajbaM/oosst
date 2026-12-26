## Why
An old tablet can have a browser that cannot read the script of the app. The page then stayed empty, without a reason. The page also stayed empty when the script did not arrive, for example over a weak Wi-Fi connection. A test with Chromium 102 shows that this version still runs the app.

## What Changes
- When the app does not start in 10 s, the page tells the user what to do (NFR-PORT-002). The app replaces the text when it starts.
- The text is English and is in `web/index.html`. The message catalogue is a part of the script, so it is not available here (NFR-I18N-001).

## Impact
Capability: nfr-portability (NFR-PORT-002). Code: `web/index.html`. The text needs no script, so it also works in an old browser.
