# Proposal: number-fields

## Why

Some number fields took each partial text as a value. A user who typed 150 slowly for a camera control sent 1, 15 and 150 to the camera, and could not type a negative value. The fields of the target view and of the replay loop put the former value back when the user cleared them, so a user could not type a new value from the start.

## What Changes

- The number field of a camera control sends a complete value at blur or Enter. The slider still sends each move after 180 ms.
- The number fields of the target view and of the replay loop keep the text during the typing and apply each complete value at once.

## Capabilities

### Modified Capabilities

- `settings`: FR-SET-002.

## Impact

- `web`: `CameraControls.tsx`, `ReplayTransport.tsx`, `TargetView.tsx`, `DraftNumber.tsx`.
