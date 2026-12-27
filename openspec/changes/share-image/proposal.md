## Why
The project owner asked on 2026-12-27 for an image that a shooter can show on social media. The image shows what went well in a session. It also tells other shooters that OOSST exists.

## What Changes
- The History session header has the button **Share image**. It opens a dialog with a preview of the image.
- The core selects the highlights of the session and puts the strongest one first. Each highlight is a fact from the stored shots.
- The image shows the headline, the best shot with its trace (or all shots), other highlights, and the name and the address of OOSST.
- The user selects the format, the picture, the date and the shooter name. The name is off at first.
- The user selects decimal scores, integer scores or both, the headline, up to eight facts and the session name (request of the project owner of 2026-12-27). The number of shots is always in the automatic selection.
- The user saves the image as a PNG file, or gives it to an app of the device. OOSST sends nothing to the internet.

## Impact
Capability: replay (new FR-REP-010). Code: `crates/oosst-core/src/highlights.rs`, `crates/oosst-wasm/src/lib.rs`, `web/src/share/`, `web/src/HistoryView.tsx`. No change of the stored data, the settings or the REST API.
