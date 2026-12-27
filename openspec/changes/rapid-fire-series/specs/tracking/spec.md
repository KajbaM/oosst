## ADDED Requirements

### Requirement: FR-TRK-006 Several shots in one trace in a rapid-fire window
In a rapid-fire window with shots left, the station SHALL accept the next shot without a target exit, in the same trace and episode, and the refractory time SHALL be at most 500 ms. A rapid-fire window has 2 or more shots and at most `trace.rapid_fire_shot_s` (default 10, 0 = off) for each shot. The metrics of a shot SHALL use only the samples after the previous counted shot.

Priority: M (Must) · Milestone: M8 · Ref: 08 §7, 11 §2.1 · Origin: `rapid-fire-series`

#### Scenario: Five shots in 4 s
- **WHEN** a window of 4 s takes 5 shots, and the user fires 5 shots with the aim always on the target
- **THEN** the station accepts the 5 shots with the numbers 1 to 5, they have one episode, each shot has its follow-through, and the aiming time of the shots 2 to 5 starts after the previous shot

#### Scenario: Slow shots in a rapid-fire window
- **WHEN** the shots of a window of 20 s for 5 shots come each 4 s, later than the post-shot window of the previous shot
- **THEN** the station accepts them in one episode, which ends with the window when shots are missing

#### Scenario: End of the series
- **WHEN** the last shot of the window is accepted, and a sound comes 3 s later with the aim still on the target
- **THEN** the station rejects the sound with `not_aiming`

#### Scenario: Target exit in the window
- **WHEN** the aim is off the target for 2 s in a rapid-fire window with shots left and then comes back
- **THEN** a new trace starts, and it takes the next shot

#### Scenario: Other windows
- **WHEN** a window has 5 shots in 51 s, or one shot, or `trace.rapid_fire_shot_s` is 0
- **THEN** the station rejects a second shot without a target exit with `not_aiming`

#### Scenario: Sound preset for cartridge guns
- **WHEN** the sound preset is `live_cartridge` (refractory time 800 ms), and five shots come 0.7 s apart in a rapid-fire window
- **THEN** the station accepts the five shots, and in each other window it rejects a sound 700 ms after a shot with `refractory`

#### Scenario: Live view
- **WHEN** the station accepts a shot in a rapid-fire window with shots left
- **THEN** `shot.created` has `more_shots_until_us`, and the live target continues the trace without the text about a target exit
