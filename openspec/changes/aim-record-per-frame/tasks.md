# Tasks: aim-record-per-frame

- [x] 1.1 Core: flag `OFF_TRACE`.
- [x] 1.2 Station: record the frames that are in no trace, write both lists in time order, camera frame number and tracker flags in each record.
- [x] 1.3 Readers: leave out the frames that are in no trace; a break marker is the only break.
- [x] 1.4 Tests: 300 frames with rejections, a loss and samples off the canvas give 300 records, and the stored trace equals the live trace; a wrong time stamp does not stop the writes.
- [x] 1.5 Documents: docs/08 §8.1, docs/16 §5.3, docs/21 Q-DATA-5, `openspec/GAPS.md`.
