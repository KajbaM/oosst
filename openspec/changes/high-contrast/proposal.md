## Why
Windows has contrast themes for persons with low vision. The browser then replaces the colours of each page with the palette of the user (`forced-colors: active`) and removes each background colour. A check of all views in this mode found four defects:

- The selected view, tab, settings group and tool look the same as the others. A switched-on button looks the same as a switched-off button.
- The legends of the trace, the graphs and the sound envelope have no colours, so nobody can read them.
- The bars of the microphone level, the focus, the disk space and the statistics are empty.
- The charts use the theme that the user selected in OOSST. The dark theme on a light palette gives light lines on a white page.

## What Changes
- New requirement FR-UI-012: the selected item has the selection colours of the palette, and legends, bars and marks keep their own colours.
- The palette selects the theme. The Theme select is not available in this mode and tells the reason. The browser keeps the stored theme.

## Impact
Capability: ui-general. Code: `web/src/forcedColors.css` (new), `theme.ts`, `ThemeSelect.tsx` and the five chart modules. Without the high-contrast mode, nothing changes.
