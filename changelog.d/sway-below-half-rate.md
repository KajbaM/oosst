### Fixed

- Sway frequency (FR-MET-003): a camera with 40 frames per second or fewer no longer gives a false high value. Before, a sway of 10.5 Hz at 30 fps could show as 19.8 Hz. The search now ends at half of the frame rate.
