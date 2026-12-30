# The Settings page stays inside the width of a phone

## Why

At a width of 390 px, the path of the camera device did not break into lines. The page was then 100 px wider than the screen and moved sideways. FR-SET-013 says that the phone layout has no page scroll to the side. The test checked only one of the seven groups.

## What Changes

- The path of the camera breaks at any character.
- The test checks each group of the Settings page.

## Impact

`web/src/styles.css`, `web/e2e/settingsGroups.spec.ts`. No change of a requirement.
