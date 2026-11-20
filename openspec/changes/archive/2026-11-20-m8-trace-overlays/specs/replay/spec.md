## ADDED Requirements

### Requirement: FR-REP-004 Overlay comparison of up to 10 shot traces aligned at the shot time
History SHALL overlay the traces of up to 10 shots that the user selects, each in the window from −C to +`metrics.followthrough_ms` around its shot time, either moved so its shot point is at the target centre or in absolute coordinates. Each trace SHALL have its own colour, and a legend SHALL name the shots.

Priority: S (Should) · Milestone: M8 · Ref: 13 §6.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Compare three shots at the shot point
- **WHEN** the user ticks shots 1, 2 and 4 in the History shot list and selects Compare with "At shot point"
- **THEN** the target shows three traces in three colours, each shot point is at the target centre, and the legend lists shots 1, 2 and 4

#### Scenario: Absolute coordinates
- **WHEN** the user selects "Absolute"
- **THEN** each trace keeps its recorded coordinates, and its shot point is at the shot position

#### Scenario: At most 10 shots
- **WHEN** 10 shots are ticked
- **THEN** the other tick boxes are disabled, and the list says that the limit is 10 shots

#### Scenario: Traces route
- **WHEN** a client calls `GET /api/v1/history/sessions/{id}/traces?shots=1,2&before_ms=1000&after_ms=500`
- **THEN** the response has one entry per shot with `number`, `t_us`, `x_mm`, `y_mm` and the `points` in [t_us − 1000 ms, t_us + 500 ms]
- **AND WHEN** a shot number does not exist, or more than 200 shots are requested
- **THEN** the route answers 404 for the unknown shot and 400 for too many shots
