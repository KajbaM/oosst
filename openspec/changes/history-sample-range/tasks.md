## 1. Measurement

- [x] 1.1 Add an ignored test that measures the reads of one session with 250, 500 and 1000 shots
- [x] 1.2 Check each other reader of `stream_chunk`: the envelope, the sample range and the chunk route read one range for each request, and the export and the rewrite of a stream read each chunk one time

## 2. Reads

- [x] 2.1 Read the times of the chunks one time, and select the chunks of each range by the primary key
- [x] 2.2 Use this reader for the metrics, the traces, the episodes, the recompute job and the shot delay
- [x] 2.3 Test the samples of each range with pauses, wrong time stamps, the largest chunk target and an imported long chunk
- [x] 2.4 Test the number of SQLite operations at 20 and 80 shots

## 3. Documents

- [x] 3.1 Update docs/16 §5.1
