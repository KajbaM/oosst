### Fixed

- Search for the target in a room with other round dark objects (FR-DET-018, `round-object-search`): the search could take a lamp or a shadow and not the target. It now prefers the object with the best circle shape and contrast. It also finds the target on a wall that is brighter than the paper.
