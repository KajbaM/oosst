# Proposal: preview-window

## Why

The preview is too small to adjust the focus of the lens (GitHub issue 154). The user must also see it when the computer is not next to the gun.

## What Changes

- A running preview can fill the full screen, with the focus bar.
- A running preview can open in its own window. The page `/preview` shows the selected camera on each paired device.
- A large preview uses the width of the camera, unless the user set a maximum preview width.

## Capabilities

### Modified Capabilities

- `settings`: FR-SET-013.

## Impact

- `web/src/PreviewPage.tsx`, `web/src/previewWindow.ts` and `web/src/fullscreen.ts` (new), `web/src/CameraSettings.tsx`, `web/src/previewLimits.tsx`, `web/src/main.tsx`.
- The station does not change: `/preview` gets the page of the application, and its preview stream needs the same access as before.
- Docs: `docs/design/13` §7.1, `docs/design/17` §1, `docs/user/setup/camera-and-microphone.md`.
