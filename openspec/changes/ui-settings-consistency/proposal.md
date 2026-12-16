## Why
A review of the settings pages and the Diagnostics view on 2026-12-16 found these inconsistencies:

1. Three styles of settings field, with different heights and fonts. The hints of default and range use three formats. Some hints show a raw enum value ("Default center_to_shot."). Each field shows "Source: default".
2. Four ways to apply a change: at once (Camera), per group ("Apply" and "Reset group to defaults"), per section ("Apply tolerances", "Apply trace settings") and separate buttons ("Apply zero", "Apply mode").
3. The preview, zero and lock-scale block is on the Camera page and on the Detection page.
4. Wrong sizes: a very large checkbox in Trace behaviour, a large font in the input select of Sound, a "Stop capture" button on two lines, small native selects, and a large intro text in Scoring and display.
5. Diagnostics: the value column of the Station card has no width, so each value has one character per line. The version is in two cards.
6. Diagnostics and readiness show "Join the groups video and audio" when the user is not in these groups, also when the device ACL gives access (logind `uaccess`). This is wrong for most desktop Linux users.

The project owner decided on 2026-12-16: a valid value applies at once, and each group keeps one "Reset to defaults".

## What Changes
- One settings field component for all pages, with one hint format and translated enum values. A source line shows only for a value that is not the default.
- Apply at once: a valid value applies when the field loses the focus, a select or a checkbox at once. An invalid value shows its error and is not sent. Remove the Apply buttons; keep one "Reset to defaults" per group.
- The Camera page keeps the preview and the camera controls. The zero, Lock scale and Find target stay on the Detection page and on the Calibration page, next to the detection result. They are not on the Camera page (owner decision, 2026-12-16).
- Fix the sizes of item 4, and use the same button style for the same kind of action.
- Diagnostics: fix the width of the value column, and show the version only in About.
- The device-access hint shows only when the station cannot open the device, or when the device node gives the user no access. Group membership alone is not a reason.

## Impact
Capabilities: settings (FR-SET-001), nfr-installability (NFR-INST-005). Code: `web/src/` settings pages, the settings field component, `DiagnosticsView.tsx`, the station permission check (`crates/oosst-station/src/permissions.rs`). No change to the settings schema or the protocol.
