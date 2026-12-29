## ADDED Requirements

### Requirement: FR-TRK-008 Change from a wrong disc to the target
While the aim point is more than 3 disc radii from the tracked disc, the tracker SHALL search the full frame every 100 ms, and again in the next frame when it finds another disc. It SHALL change to a disc that both searches find, that is nearer to the aim point, and that looks like the target at least 0.8 times as much. The trace SHALL break at the change. The tracker SHALL NOT do this search while the aim is nearer to the tracked disc.

Priority: M (Must) · Milestone: - · Ref: 08 §3

#### Scenario: Object in the image before the target
- **WHEN** the tracker follows a dark object, and then the target comes to the aim point while the object stays in the image (`crates/oosst-core/src/vision/rival_tests.rs`)
- **THEN** the samples come from the target after at most 0.2 s, and the first of them starts a new part of the trace

#### Scenario: Target of the next lane
- **WHEN** two targets with almost the same look are in the image, and the gun moves from one to the other
- **THEN** the tracker changes one time to the target at the aim point

#### Scenario: Aim on the target
- **WHEN** the aim moves up to 2.9 radii from the disc for 3 s, and an object with a better look is in the image
- **THEN** the tracker does no full-frame search and all samples are valid
