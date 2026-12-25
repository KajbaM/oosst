### Changed

- Detection defaults for robust tracking (FR-DET-001, FR-DET-002, FR-DET-008, `robust-detection`): maximum radius 45 % of the image width, minimum edge gradient 4, radius tolerance 20 % and jump tolerance 3 %. A value that you changed stays; "Reset to defaults" gives the new values.
- The black disc has no maximum size any more (NFR-ACC-003, FR-TOOL-004): the scale lock, the calibration wizard and the lens calculator warn only about a disc that is too small.
- The simple mode of Settings shows no tab for a group without visible content (FR-UI-008).

### Fixed

- The cascade detection does not lose its confidence when the distance to the target changes after the scale lock, when the camera is not square to the target, or when the disc is large (FR-DET-002, FR-DET-005). In these cases the centre could also be wrong by 1 px or more.
