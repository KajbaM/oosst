## MODIFIED Requirements

### Requirement: FR-SHOT-013 Live audio meter
The Settings view SHALL show a live audio meter with the level, the noise floor, the effective trigger level, a peak hold of 1.5 s with a reset button, and a dot for each recent decision coloured by decision with the reason in the tooltip. Under the meter it SHALL show a 5 s scrolling envelope plot.

Priority: M (Must) · Milestone: M6 · Ref: 09 §9 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the audio status has a noise floor of −48 dBFS, a trigger level of −28 dBFS, one accepted decision and one decision rejected with `relative_level`
- **THEN** the meter shows "Noise floor −48.0 dBFS" and "Trigger −28.0 dBFS" with their markers, and two dots: one accepted and one rejected with the reason in its title

#### Scenario: Peak hold and reset
- **WHEN** a transient at −6 dBFS is followed by quiet samples
- **THEN** the peak hold keeps −6 dBFS for 1.5 s and then shows the quiet level, and "Reset peak" clears the peak hold and the maximum (409 without a running capture)

#### Scenario: Live threshold
- **WHEN** the user changes the threshold while the capture runs
- **THEN** the station applies it without a restart of the capture, and refuses a value outside the schema range

#### Scenario: Scrolling envelope plot
- **WHEN** the Microphone page is open
- **THEN** the meter shows a 5 s scrolling envelope with the noise floor, the threshold, peak-hold and candidate markers

#### Scenario: The meter has 20 updates each second
- **WHEN** the Sound page is open and the input runs (`web/e2e/audio.spec.ts`)
- **THEN** the page reads the level every 50 ms, and the time of a read does not make the period longer

#### Scenario: Changes while the capture is stopped
- **WHEN** the capture is stopped and the user changes the microphone, the threshold, the refractory time and the A/V offset to −12.5 ms (`web/src/AudioSettings.test.tsx`)
- **THEN** the station stores each value at once, the next camera session opens the microphone with these values, and a refused value shows the value of the station again

#### Scenario: Late answer with old values
- **WHEN** the page reads the audio status, the user changes the threshold to −25 dBFS, and the answer with the old threshold −30 dBFS comes after the station stored the change (`web/src/AudioSettings.test.tsx`)
- **THEN** the page keeps −25 dBFS
