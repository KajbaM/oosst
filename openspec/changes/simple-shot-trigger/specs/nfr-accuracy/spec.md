## MODIFIED Requirements

### Requirement: NFR-ACC-007 Neighbour-shot rejection (live .22 with G7 on)
Neighbour-shot rejection SHALL be ≥ 95 % in live .22 with G7 on, and ≥ 80 % (best effort) in air and dry fire with G4 to G6 on. On synthetic data, G7 SHALL reject a bang without recoil motion, and G5 or G6 SHALL reject quieter or different neighbour shots.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `shot.gates.recoil` is on and a candidate labelled `live` on a cartridge equipment profile arrives while the aim stays steady in the confirmation window (AT-SHOT-09)
- **THEN** the candidate is rejected with `no_recoil`, and an own shot whose target leaves the frame 8 ms after the shot is accepted (AT-SHOT-10)

#### Scenario: Quieter neighbours without G7
- **WHEN** the core corpus test plays a neighbour shot 16 dB below and 1.3 s after each of the own shots 4 to 10, with `shot.gates.aiming` and `shot.gates.relative_level` on, at 44.1 kHz and at 48 kHz
- **THEN** no neighbour shot is accepted, and at least 5 are rejected with `relative_level`

#### Scenario: Different sound with a fingerprint
- **WHEN** a fingerprint is trained on 5 own shots, `shot.gates.fingerprint` is on, and a neighbour of the same level but a different sound arrives with G5 off
- **THEN** a new own shot is accepted with a similarity of at least 0.6, and the neighbour is rejected with `fingerprint`
