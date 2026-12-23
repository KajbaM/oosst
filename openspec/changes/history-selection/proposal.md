# Proposal: history-selection

## Why

The History page kept a part of the former selection in some cases. After an episode replay, "Shot group", "Previous shot" and "Next shot" still showed the episode. After an import, the page kept the number of the former shot, so it could show a shot that the imported session does not have. The timeline lanes of a session with two targets used the face of the session and not the face of the shot. An open session also stopped its updates after one failed read, until the user loaded the page again.

## What Changes

- Each selection of a shot or of the shot group closes the episode.
- An imported session opens like a session from the list, with its own last shot.
- The timeline lanes use the face and the projectile of the shot.
- A failed read of an open session shows the error, the next read follows after 1 s, and a success clears the error.

## Capabilities

### Modified Capabilities

- `replay`: FR-REP-001, FR-REP-005.
- `data-storage`: FR-DATA-005.

## Impact

- `web`: `HistoryView.tsx`.
