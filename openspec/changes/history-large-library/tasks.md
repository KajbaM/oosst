## 1. Measurement

- [x] 1.1 Add an ignored test with a large library that measures each read of History

## 2. Reads

- [x] 2.1 Read only the necessary parts of the stored texts for the session list and the progress data, one session at a time
- [x] 2.2 Use the stored session directly for the shot, the metrics, the traces and the statistics, without a second JSON conversion
- [x] 2.3 Schema version 14 with the indexes on `attachment` and `stream`, with a test of all cascades
- [x] 2.4 The text filter of `GET /api/v1/sessions` finds `%`, `_` and `\` as normal characters, with a test

## 3. Documents

- [x] 3.1 Update docs/16 §4.7a and §5
