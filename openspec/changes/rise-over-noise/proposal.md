# Proposal: rise-over-noise

## Why

The rise time of a sound started at 10 % of its peak. When a quiet click was less than about 20 dB above the noise, 10 % of its peak was below the noise. The rise then started at the begin of the window, 5 ms before the click, and gate G2 rejected the click as not sharp. The preset `ultra_sensitive` accepts a sound from 12 dB above the noise, so it rejected most of the quiet clicks that it is made for.

## What Changes

- The rise starts at least 6 dB above the noise floor, and at 50 % of the peak at most. The time is then scaled to the rise from 10 % to 90 %, so a slow sound keeps its long rise.
- A sound that is more than 26 dB above the noise has the same rise time as before.

## Capabilities

### Modified Capabilities

- `shot-detection`: FR-SHOT-003.

## Impact

- `crates/oosst-core/src/audio/features.rs`: `rise_start`.
- The rise time is also a term of the fingerprints. A fingerprint that was taught with quiet clicks in noise can have a too long rise: teach it again.
- No change to the protocol or the database.
