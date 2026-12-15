## Why
The project owner asked on 2026-12-15 for a review of the UI against the `no-slop-ui` rules, and of the texts against the `unslop` rules. The review found decorative parts that do not help the shooter or the coach: two decorative gradients, two glows, shadows with a blur of up to 70 px, a font list with `Segoe UI`, upper-case headings, 19 "eyebrow" labels above headings, and text sizes of 7 px to 9 px. The light theme also gave overlays a white shadow, because the `--n-00-*` tints invert in that theme.

## What Changes
- Style sheets (task 1): one overlay shadow token `--shadow-overlay` with a dark value in both themes; no glows; solid backgrounds in place of the gradients of the session bar and the target stage; the system UI font; headings in sentence case; consistent text sizes for the readiness checklist and the device selects.
- FR-UI-006: add a scenario for the overlay shadow token.
- Markup and strings (task 2): remove the eyebrow labels that repeat the heading, and keep a label only where it gives information.
- Text size floor (task 3): an owner decision on a minimum text size, because a change moves the layout of many views.
- Texts (task 4): the `unslop` review of `web/src/i18n.ts`, `docs/user/` and `README.md`, in separate pull requests.

## Impact
Capabilities: ui-general (FR-UI-006). Code: `web/src/*.css`, later `web/src/*.tsx` and `web/src/i18n.ts`. No change to the station or the protocol.
