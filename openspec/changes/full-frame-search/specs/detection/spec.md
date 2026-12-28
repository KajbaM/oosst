## ADDED Requirements

### Requirement: FR-DET-015 Full-frame search in two steps
A full-frame search of a large frame SHALL find possible discs in an image that is reduced by block means, and SHALL confirm at most 4 of them with the configured detector in areas of the full-resolution frame. The reduction SHALL keep the smallest permitted disc and an image width of at least 480 px. A frame without a reduction SHALL use the detector directly. The scale lock SHALL use the same search.

Priority: M (Must) · Milestone: - · Ref: 08 §3

#### Scenario: Dim room with noise
- **WHEN** a 1920×1080 frame shows a disc of 85 px or 40 px on a card in a dim room with dark and light objects and noise σ 15, with and without a locked scale (`crates/oosst-core/src/vision/search_tests.rs`)
- **THEN** the search finds the disc within 0.6 px with a confidence of at least 0.7, and the detector searches at most 4 areas

#### Scenario: Disc at the frame edge and no disc
- **WHEN** 30 % of the disc is outside the frame, and then the room has no disc
- **THEN** the search finds the disc within 1 px with `border_touch`, and gives no candidate above `gate.min_confidence` for the room without a disc

#### Scenario: Small frame
- **WHEN** the frame has 640×480 px
- **THEN** the result is equal to the result of the detector on the full frame
