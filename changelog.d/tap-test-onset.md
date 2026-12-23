### Fixed

- The A/V tap test gives the correct offset at each frame rate. At 60 fps, it was about 5 ms too small. Do the tap test again if your camera has 125 frames per second or less (FR-CAL-006).
- The A/V tap test does not use taps with lost frames, and a sound of a neighbour does not block the next tap. The wizard shows why it does not use a sound (FR-CAL-006).
