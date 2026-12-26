## Why
The update steps tell the user to stop OOSST first. A user who forgets it installs the new version, clicks the icon, and sees the old version without a word: the second start opens the page of the running station. The user then thinks that the update did not work.

## What Changes
- The second start asks the running station for its version (`GET /api/v1/about`). When it is another version, the page of a failed start (NFR-INST-011) tells it, has a link to the running station, and tells how to stop it.
- With the same version, nothing changes. A station that does not answer this question counts as the same version.

## Impact
Capability: nfr-reliability (NFR-REL-013). Code: `library_lock.rs`, `main.rs`, `start_error_page.rs`. The request goes to a loopback address only.
