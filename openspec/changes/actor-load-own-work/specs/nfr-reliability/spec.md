## MODIFIED Requirements

### Requirement: NFR-REL-002 Two-hour soak without degradation
A simulated camera session of 2 hours at 250 fps with 2 connected clients SHALL show no degradation: resident memory growth below 50 MB after a warm-up of 600 s, no pipeline drop, no accumulating aim latency, and no gap for the clients (`19-testing-and-quality.md` §2.7). The warm-up lets the bounded replay rings of the hub fill (docs/17 §3.3).

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the nightly workflow runs the ignored test `nfr_rel_002_soak_memory_drops_and_latency_stay_bounded` in release mode with `OOSST_SOAK_SECONDS` 7200, on `basic_ap10.json` at 250 fps with 2 WebSocket clients
- **THEN** the resident memory at the end is less than 50 MB above the value after the 600 s warm-up, `camera.performance.pipeline_drops_since_station_start` is 0 (the drops of all starts of the camera pipeline, also before the reconnect of the scenario), the aim latency p95 at the end is at most the larger of 1.1 × the p95 at 60 s and the p95 at 60 s + 1 ms, and each client receives more than 50 aim messages per second and no `gap` message

#### Scenario: The drift limit has a floor of 1 ms
- **WHEN** the aim latency p95 is 2.33 ms at 60 s and 2.56 ms at the end of the soak
- **THEN** the drift check passes, because the limit is 3.33 ms (the p95 at 60 s + 1 ms is larger than 1.1 × 2.33 ms)

#### Scenario: The ring fill is not growth
- **WHEN** the resident memory grows by 10 MB in the first 600 s while the replay rings fill, and by 30 MB from 600 s to the end of the 2 h soak
- **THEN** the memory check passes, because the growth after the warm-up is 30 MB

#### Scenario: A short manual soak still measures growth
- **WHEN** a developer runs the soak with `OOSST_SOAK_SECONDS` 600
- **THEN** the memory start value is read after 150 s (a quarter of the soak), and the latency start value after 60 s

#### Scenario: Actor work does not grow with the session
- **WHEN** the ignored actor load test `nfr_rel_002_actor_load_at_900_shots` runs in release mode a recording camera session at 250 fps with a shot every 8 s, up to 900 shots
- **THEN** at 900 shots the p50 time of a shot is at most 2 ms and the p50 time of the work of the session actor in a write after a change (its start step and its end step, without the wait for the History writer) is at most 15 ms, the p50 time of each other step of the session actor (a camera sample, a periodic write and `publish_state`) is at most 2 × its p50 time at 100 shots, and the metric values of each shot are equal to a recompute of the stored session

#### Scenario: The disk time is not work of the actor
- **WHEN** the History writer needs 500 ms for the commit of a write after a change
- **THEN** the actor load test does not count the 500 ms as work of the actor, and it prints the time of the whole write and of its phases (statements, commit and checkpoint)

#### Scenario: A full write does not rewrite the shot list
- **WHEN** the ignored actor load test `nfr_rel_002_actor_load_at_900_shots` reaches 900 shots
- **THEN** the session row text of the last full write (`history.snapshot_json_bytes`) is at most 25 % of the JSON text of the whole session snapshot, the full write writes only the shot rows of the shots that changed since the last write, and a read of the stored session gives a snapshot equal to the snapshot of the actor
