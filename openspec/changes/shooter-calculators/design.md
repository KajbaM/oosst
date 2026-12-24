## Context

The formulas of the tools are in the core and reach the browser through WASM (A2). The inputs are client settings with their range and default in the settings schema (A3).

## Goals / Non-Goals

**Goals:** answers that the user can act on: a lens to buy, a distance to measure, a number of clicks.

**Non-Goals:** ballistics (drop, wind), a database of cameras, lenses or guns, and a change of the equipment profile from a tool.

## Decisions

1. **A fixed list of focal lengths** (6, 8, 12, 16, 25, 35, 50, 75, 90 and 100 mm). These are the usual M12 and CS lenses. A list of products becomes old, and the repository has no product names of this type.
2. **The first choice** has a recommended black diameter and lets the aim move by one black diameter in each direction. From these lenses, it is the lens with the black diameter nearest to the wanted one, as a ratio. When no lens meets the two conditions, the table marks no lens. A wrong recommendation costs the user money.
3. **The room for the aim** uses the shorter side of the image, because the aim moves in all directions.
4. **The distance for a card** reverses the print scale: `D = k · (D_nom + e) − e` with `k = measured / black`. The user measures the black area, because a ruler measures it better than a ring line, and each target has it.
5. **A click is an angle.** The manual of the gun gives the movement at one distance, so the tool scales it to the distance of the discipline.
6. **The group of a session is in nominal mm**, so the clicks refer to the official target. The help text asks for a group of real shots: the zero of the camera is part of a dry-fire group, so this group does not show the error of the sight.
7. **New requirements, no change of FR-TOOL-004.** The open change `robust-detection` changes FR-TOOL-004. Three new requirements prevent two deltas for one requirement.
8. **The two click values are basic settings (FR-UI-008).** When the simple mode hides them, the tool calculates with a value that the user does not see. The project owner approved the list of the basic settings on 2026-12-16, so the two new keys need the approval of the owner with the merge.

## Risks / Trade-offs

- [A camera with other optics, for example a CS lens on a large sensor] → the table uses only the pixel pitch and the image size, so it stays correct.
- [The direction words on a sight turret differ between makers] → the tool tells how the impact moves, not how to turn the screw.
