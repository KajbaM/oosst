# Proposal: control-border-contrast

## Why

The border of the inputs and selects had a contrast of 1.3:1 to 2.1:1. WCAG 2.1 SC 1.4.11 asks for 3:1, so that a user can see where a field is. The project owner asked for stronger borders on 2026-12-22.

## What Changes

- A new design token `--control-border-color` in the dark and the light theme.
- Each select, text area and text or number input uses this token. The rules of the components do not repeat a border colour.
- The contrast test also checks the field borders, and it opens the New session form.

## Capabilities

### Modified Capabilities

- `nfr-usability`: NFR-USA-004.

## Impact

- `web/src/theme.css`, `web/src/controls.css` and the style sheets of the components. The size of the controls does not change.
- Buttons, checkboxes and sliders do not change.
