### Fixed

- Decimal score of custom targets (FR-SCO-003): the decimal score is always in the ring of the integer score. Before, a target with the highest ring 5 could give 7.4 for a shot in the 5 ring, and a small difference of the ring steps could give 7.9 for an 8. The scores of the built-in targets do not change.
