## MODIFIED Requirements

### Requirement: FR-SET-003 Microphone page (meter, thresholds, gates, fingerprint, event log, A/V)
The Sound page SHALL have the input device, the level meter with the noise floor and trigger lines, the 5 s envelope, the threshold, the refractory time, the fire kind before teaching, "Teach live shot", "Teach dry shot" and the recent trigger decisions. The advanced mode SHALL add the A/V offset, the gates with plain names and the shot delays. The page SHALL have no fire mode select.

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station audio status has a noise floor of −48 dBFS, a trigger of −28 dBFS, one accepted and one rejected event and a live teach run with 2 samples, and the user opens Settings → Sound (`web/e2e/audio.spec.ts`)
- **THEN** the meter shows "Noise floor −48.0 dBFS" and "Trigger −28.0 dBFS" with their markers, one accepted and one rejected candidate dot, the list "Recent trigger decisions" with "REJECTED · Too quiet (neighbour)", the teach run "Live shot: 2 of 5" with a disabled "Save", and no fire mode select

#### Scenario: Gates and thresholds apply live
- **WHEN** in the advanced mode the user clears the gate "Not much quieter than my shots" or sets "Max rise" to 4.5
- **THEN** the station settings have `shot.gates.relative_level` false or `audio.max_rise_ms` 4.5, the audio preset shows `custom`, and a value outside the schema range is not sent

#### Scenario: Simple mode
- **WHEN** the browser is in the simple mode and opens Settings → Sound (`web/e2e/audio.spec.ts`)
- **THEN** the page shows the input device, the meter, the threshold, the refractory time, "Shots before teaching count as" (Live by default, or Dry), "Teach live shot" and "Teach dry shot" with the state of each fingerprint, and no A/V offset, gate switch or shot delay
