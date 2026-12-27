## 1. Implementation

- [x] 1.1 Core: rapid-fire window of a shot, trace with several shots, metrics after the previous shot
- [x] 1.2 Setting `trace.rapid_fire_shot_s` with its field in Settings
- [x] 1.3 Station: decision, episode, `more_shots_until_us`
- [x] 1.4 Live view
- [x] 1.5 Refractory time of at most 500 ms in a rapid-fire window

## 2. Tests

- [x] 2.1 Core tests (trace, windows of the bundled presets, metrics)
- [x] 2.2 Station tests (`tests_rapid.rs`)
- [x] 2.3 Browser test of a series in the simulator
- [x] 2.4 Five shots 0.7 s apart through the simulated camera and microphone, with two sound presets
- [ ] 2.5 A rapid-fire series with a real gun, camera and microphone
