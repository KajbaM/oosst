## ADDED Requirements

### Requirement: FR-DET-019 Threshold of a searched area
In a full-frame search, D1 SHALL start in each area with the threshold that found the possible disc, and SHALL NOT store the result. Track mode SHALL start with the threshold of the accepted disc. A search for an unknown disc SHALL stop at the first disc that the tracker gates accept. The search SHALL NOT use a threshold that only divides noise.

Priority: M (Must) · Milestone: - · Ref: 08 §3

#### Scenario: Change of the light
- **WHEN** the tracker follows a target in bright light, then sees a bright wall for 300 ms, and then a target in dim light (`crates/oosst-core/src/vision/search_threshold_tests.rs`)
- **THEN** the first frame with the dim target has a valid sample, and each sample is within 0.3 px without a second search in track mode

#### Scenario: Search during track mode
- **WHEN** a search for a better disc (FR-TRK-008) measures areas with other light
- **THEN** the threshold of the tracked disc does not change

#### Scenario: Three equal targets
- **WHEN** a frame shows three equal targets
- **THEN** the search for an unknown disc measures one of them, and the search for a better disc measures all three

#### Scenario: Noise in blank paper
- **WHEN** a frame shows only paper with noise σ 30
- **THEN** the search has no possible disc
