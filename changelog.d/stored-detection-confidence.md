### Fixed

- Stored sessions keep the detection confidence and the detection methods of each camera sample (FR-DATA-003, A9, `stored-detection-confidence`). Before, each stored sample had full confidence and no method. The method mask of a cascade detection now has the bits of both methods.
