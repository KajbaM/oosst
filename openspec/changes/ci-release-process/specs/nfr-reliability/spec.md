## MODIFIED Requirements

### Requirement: NFR-REL-002 Two-hour soak without degradation
A simulated camera session of 2 hours at 250 fps with 2 connected clients SHALL show no degradation: resident memory growth below 50 MB after a warm-up of 600 s, no pipeline drop, no accumulating aim latency, and no gap for the clients (`19-testing-and-quality.md` §2.7). The warm-up lets the bounded replay rings of the hub fill (docs/17 §3.3).

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the ignored test `nfr_rel_002_soak_memory_drops_and_latency_stay_bounded` runs in release mode on the idle development host with `OOSST_SOAK_SECONDS` 7200, on `basic_ap10.json` at 250 fps with 2 WebSocket clients (the release reference, `RELEASING.md`)
- **THEN** the resident memory at the end is less than 50 MB above the value after the 600 s warm-up, `camera.performance.pipeline_drops` is 0, the aim latency p95 at the end is at most 1.1 × the p95 at 60 s, and each client receives more than 50 aim messages per second and no `gap` message

#### Scenario: Nightly soak at a lower frame rate
- **WHEN** the nightly workflow runs the same test with `OOSST_SOAK_SECONDS` 7200 and `OOSST_SOAK_FPS` 100, because its 4 vCPU runner cannot render the simulated camera at 250 fps
- **THEN** the same memory, drop, drift and client checks apply, the aim latency limit is 25 ms plus one frame period (35 ms at 100 fps, NFR-LAT-001), and a failed check fails the nightly run

#### Scenario: The ring fill is not growth
- **WHEN** the resident memory grows by 10 MB in the first 600 s while the replay rings fill, and by 30 MB from 600 s to the end of the 2 h soak
- **THEN** the memory check passes, because the growth after the warm-up is 30 MB

#### Scenario: A short manual soak still measures growth
- **WHEN** a developer runs the soak with `OOSST_SOAK_SECONDS` 600
- **THEN** the memory start value is read after 150 s (a quarter of the soak), and the latency start value after 60 s

#### Scenario: Actor work does not grow with the session
- **WHEN** the ignored actor load test `nfr_rel_002_actor_load_at_900_shots` runs in release mode a recording camera session at 250 fps with a shot every 8 s, up to 900 shots
- **THEN** at 900 shots the p50 time of each step of the session actor (a camera sample, a shot, a write after a change, a periodic write and `publish_state`) is at most 2 × its p50 time at 100 shots, and the metric values of each shot are equal to a recompute of the stored session
