## MODIFIED Requirements

### Requirement: FR-SHOT-009 Store audio snippets of candidates (configurable)
The station SHALL keep a 16-bit PCM snippet of [t_onset − 200 ms, t_onset + 400 ms] of each candidate as `audio.save_snippets` sets (`accepted+rejected` by default, `accepted` or `off`), SHALL store at most 300 rejected snippets per session, and SHALL count and show the snippets that it does not store.

Priority: S (Should) · Milestone: M4 · Ref: 09 §8 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a candidate is detected at 48 kHz
- **THEN** its snippet has 9600 samples before and 19 200 samples after the onset as PCM16, the window is zero-padded near the stream start, and after 5 s the window is lost

#### Scenario: Policy and cap
- **WHEN** a camera session logs 301 rejected decisions with snippets under the default policy
- **THEN** each decision is a sound event, the session keeps 300 snippets, `snippets_stored` is 300 and `snippets_capped` is 1, and with `accepted` the station keeps no rejected snippet

#### Scenario: Snippet as WAV
- **WHEN** a client reads the snippet of a candidate with `GET /api/v1/audio/snippets/{id}`
- **THEN** the answer is a WAV file of the candidate at 48 000 Hz, and an unknown id gives 404

#### Scenario: Stored snippet
- **WHEN** a session with the snippet of a rejected decision is stored (`crates/oosst-station/src/history/tests.rs`)
- **THEN** the session has one attachment of the kind `audio_snippet` with the onset time and the sample rate, and the sound event has the id of the attachment

#### Scenario: Snippets that are not stored
- **WHEN** 17 snippets wait for a decision that does not come, or the session has more rejected snippets than the limit (`crates/oosst-station/src/session_actor/tests_storage.rs`, `web/src/coach/SoundLogPanel.test.tsx`)
- **THEN** `snippets_dropped` or `snippets_capped` counts each lost snippet, each client gets the new count, and the sound event log panel shows each count that is not 0

#### Scenario: Rejection counts of gates and engine
- **WHEN** the sound gates refuse 5 sounds with `preview` and the engine then refuses a manual camera shot with `preview`
- **THEN** the session has 6 sound events and the count 6 for `preview`

#### Scenario: Sound that belongs to no session
- **WHEN** 40 snippets come after the end of a camera session, or during a simulator session (`crates/oosst-station/src/session_actor/tests_storage.rs`)
- **THEN** `snippets_dropped` stays 0, the station does not write the session again, and `updated_utc` does not change
