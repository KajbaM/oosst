### Fixed

- Detection in very dim light (FR-DET-020, `dim-light-edge`): with a dark camera image, the station did not accept the target, also when the image had little noise. The limits for the edge and for the automatic noise filter now follow the brightness of the image. The trace also has fewer breaks when the noise of the image is near these limits.
