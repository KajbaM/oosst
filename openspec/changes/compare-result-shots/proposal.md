# Proposal: compare-result-shots

## Why

The Compare panel of History counted each shot of both sessions, also deleted shots, excluded shots and sighters. The totals, the means and the differences were wrong for a session with such shots. The session info on the same page shows only the result shots. A failed load of a session gave no message.

## What Changes

- The Compare panel uses the result shots of each session: the match shots, else the practice shots (FR-SCO-005).
- A failed load shows its error text.

## Capabilities

### Modified Capabilities

- `history`: FR-HIST-005.

## Impact

- `web`: `SessionCompare.tsx`.
