## 1. Implementation

- [x] 1.1 Integrity check, value types, required values and JSON of a session file
- [x] 1.2 Decode the stream parts of a session file
- [x] 1.3 Target definitions of a file with the check of a custom target, and the size limit
- [x] 1.4 400 for a wrong `cursor`

## 2. Tests

- [x] 2.1 Unit tests of each refusal, and of a file without damage
- [x] 2.2 Random damage: 5700 changed files gave no answer 500 and no panic. Before, one file in about 40 gave one
- [x] 2.3 The import time of a file with a 2 h session at 250 frames per second (45 MB, 1.8 million samples): 0.4 s with all checks, release build on the development computer. The integrity check needs 0.05 s of it
