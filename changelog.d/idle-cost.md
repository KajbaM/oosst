### Changed

- OOSST uses about a third of the processor time while no session runs (Raspberry Pi 4: 5 % of a core before, 1.7 % now). It checks for work less often, and on Linux it lists the audio inputs only when the sound cards change or each 5 s (FR-CAP-009, `idle-cost`).
