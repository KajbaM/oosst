## MODIFIED Requirements

### Requirement: FR-DET-015 Full-frame search in two steps
A full-frame search SHALL find possible discs in an image reduced by block means, and SHALL confirm at most 4 of them with the configured detector in areas of the full frame. The reduction SHALL keep the smallest permitted disc and at least 320 px of width. When these steps find nothing in a frame below 960 px in width, the detector SHALL search the full frame, in a camera stream at least each third time. The scale lock SHALL use the same search.

Priority: M (Must) · Milestone: - · Ref: 08 §3

#### Scenario: Dim room with noise
- **WHEN** a 1920×1080 frame shows a disc of 85 px or 40 px on a card in a dim room with dark and light objects and noise σ 15, with and without a locked scale (`crates/oosst-core/src/vision/search_tests.rs`)
- **THEN** the search finds the disc within 0.6 px with a confidence of at least 0.7, and the detector searches at most 4 areas

#### Scenario: Disc at the frame edge and no disc
- **WHEN** 30 % of the disc is outside the frame, and then the room has no disc
- **THEN** the search finds the disc within 1 px with `border_touch`, and gives no candidate above `gate.min_confidence` for the room without a disc

#### Scenario: Small frame
- **WHEN** a 640×480 frame shows the disc, and then a blank 640×480 frame follows
- **THEN** the centre of the disc has the accuracy of the detector on the full frame, and the detector searches the full blank frame

#### Scenario: Camera stream without a disc
- **WHEN** a 640×480 camera stream shows no disc, and then a disc that only the direct search finds (`crates/oosst-core/src/vision/search_tests.rs`)
- **THEN** the direct search runs on each third frame, it finds the disc at most two frames after its first frame, and it then runs on each frame until the next miss
- **AND** with an open debug view, the direct search runs on each frame without a find (`crates/oosst-station/tests/debug_channel.rs`)
