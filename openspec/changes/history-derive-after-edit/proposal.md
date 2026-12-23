# Proposal: history-derive-after-edit

## Why

Two History jobs left wrong derived values in a stored session. A miss outside its series window has the score 0. When a correction moved it onto the target, the recompute could not see that the `zero` policy of the phase applies, and the shot counted. After an exclusion or a kind change, the other shots kept their old metrics: the interval to the previous shot, the distance to the group centre and the 10a hold values still used the changed shot.

## What Changes

- The recompute counts a shot by the out-of-window policy that the session stores for its phase. A session without a stored policy keeps its counting decision, as before.
- An exclusion and a kind change in History derive the metrics of all shots again, with the stored control time.
- A live session that takes over the result of a History job takes the stored counted values.

## Capabilities

### Modified Capabilities

- `data-storage`: FR-DATA-007.
- `sessions`: FR-SES-005.

## Impact

- `oosst-core`: `Shot::rescore_with`.
- `oosst-station`: `history/recompute.rs`, `history/exclusion.rs`, `history/kind.rs`, `session_actor/lifecycle.rs`.
- `docs/design/16` §6. No schema change.
