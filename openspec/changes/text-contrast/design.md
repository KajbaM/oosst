# Design: text-contrast

## Decisions

- **The limit applies to the raised surface.** In the light theme, the raised surface (`--n-16-2`) is the darkest common background, so a text colour that passes there passes on the page, the panels and the surface. A rule with its own background has its own pair.
- **The token values change, not the rules, in the light theme.** The hue and the saturation of each token stay. Only the lightness decreases, until the ratio is 4.5:1.
- **The rules change in the dark theme.** The darkest greys are also colours of borders and tracks. Those must not get lighter, so the text uses another token.
- **Two tests.** The token test is fast and covers rules of views that the browser test does not open, for example an error banner. The browser test covers the real background, with opacity and nested panels.

## Not in this change

- WCAG 2.1 SC 1.4.11 asks for 3:1 for the border of an input. The inputs and selects have 1.7:1 to 2.1:1 in the dark theme and 1.4:1 to 1.7:1 in the light theme. The text of NFR-USA-004 names text only. Stronger borders change the look of every form, so the project owner decides. `openspec/GAPS.md` has the values.
