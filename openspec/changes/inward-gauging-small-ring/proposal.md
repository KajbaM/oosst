# Proposal: inward-gauging-small-ring

## Why

With inward gauging, the largest distance that scores a ring is the ring radius minus the projectile radius (docs/07 §4). For a ring that is smaller than the projectile, this value is negative. The core converted the negative value to a very large positive value, so each shot scored this ring. For example, on a custom target with a 10 ring of 2 mm and a 4.5 mm projectile, a shot 100 mm from the centre scored 10.

The built-in targets use outward gauging, so they are not affected. `openspec/GAPS.md` had inward gauging as an untested path.

## What Changes

- The core gives no score for a ring that is smaller than the projectile with inward gauging.
- The live distance graph shows no reference line for such a ring.
- New tests for inward gauging and for the inner-ten rule `decimal_threshold`.

## Capabilities

### Modified Capabilities

- `scoring`: FR-SCO-002 and FR-SCO-004.

## Impact

- `crates/oosst-core/src/lib.rs`: `score_shot` and `ring_score_limit_mm`.
- A stored session with such a custom target gets the correct scores at the first start of the next version, because the station recomputes the sessions of an older core version (FR-SCO-009).
