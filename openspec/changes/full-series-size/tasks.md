## 1. Implementation

- [x] 1.1 Series size of the phase in each shot, and in the statistics of the core
- [x] 1.2 Series size of an older session from its stored preset
- [x] 1.3 Tens and inner tens of the share image with the counted values
- [x] 1.4 Picture of the share image in the shorter side of its panel
- [x] 1.5 Badge and switch of the sighters, and the graph "Intervals"
- [x] 1.6 docs/11 §4, docs/13 §1.3 and §6.5, docs/17 §3.6

## 2. Tests

- [x] 2.1 Core tests (`session_stats.rs`, `highlights.rs`)
- [x] 2.2 Station tests (`tests_phase_end.rs`, `tests_derive.rs`)
- [x] 2.3 Web tests (`shareImage.test.ts`, `scopeGraphData.test.ts`, `web/e2e/sighters.spec.ts`)

## 3. Review of the match modes

- [x] 3.1 Size of a full series from the window, and extra shots (`Phase::full_series`)
- [x] 3.2 Shots of a series by record number, and the phase in the title
- [x] 3.3 Mark of a shot outside its window in the shot list
- [x] 3.4 Live 10a0 with the centre of the kind group (`kind_center`)
- [x] 3.5 Timer of a hold drill, phase text of the hub, and the offer of an undo
- [x] 3.6 docs/11 §4, docs/12 §4, docs/13 §5.3, docs/17 §3.6
