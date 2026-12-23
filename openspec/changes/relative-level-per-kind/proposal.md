# Proposal: relative-level-per-kind

## Why

Gate G5 compared each sound with the median level of the last accepted shots, of both fire kinds. In a session with live and dry shots, each dry click after 3 live shots was much quieter and was rejected with `relative_level`. A rejected sound does not change the median, so the rejection went on until the next session.

## What Changes

- G5 compares a sound with the last 5 accepted shots of the same fire kind, when 3 exist.
- Before that, G5 skips a sound that matches a taught fingerprint. A sound that matches no taught shot is compared with all accepted shots, as before. Thus a quiet neighbour shot with the label `dry` is still rejected.

## Capabilities

### Modified Capabilities

- `shot-detection`: FR-SHOT-004.

## Impact

- `crates/oosst-core/src/audio/gates.rs`: `AcceptedHistory`.
- The live decision and the what-if replay use the same rule.
- No change for a session with one fire kind, and no change without fingerprints.
