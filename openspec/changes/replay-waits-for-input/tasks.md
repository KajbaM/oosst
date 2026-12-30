## 1. Correction

- [x] 1.1 The vision thread of a lossless source waits for the input loop of a session.
- [x] 1.2 Tests: a slow input loop gets each sample, and only a session makes the vision thread wait.
- [x] 1.3 A replay of each synthetic golden dataset with 3 s for each sync of the disk gives the shots of `expected.json`.
