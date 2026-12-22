## MODIFIED Requirements

### Requirement: FR-DATA-003 Stream kinds aim.v1, audio.env.v1 and sys.perf.v1 stored in chunks
The station SHALL store the `aim.v1`, `audio.env.v1` and `sys.perf.v1` streams of a session as `stream_chunk` rows in the binary chunk format of docs/16 §5, each chunk shorter than 1 s. While a session runs, `aim.v1` SHALL have one record for each processed camera frame, with the flags of the frame.

Priority: M (Must) · Milestone: M4 · Ref: 16 §5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a running session stores 3 s of aim samples with a gap break and a new episode
- **THEN** each `stream_chunk` row spans less than 1 s, the episode boundary starts a new chunk, the open chunk is stored before it closes, and the read gives back each sample with its break flags

#### Scenario: Chunk encoding
- **WHEN** the core encodes an `aim.v1`, `audio.env.v1` or `sys.perf.v1` chunk
- **THEN** the bytes equal the golden bytes of the stream tests, the decode gives back the records bit for bit at any chunk boundary, and a time that goes back is refused with `NonMonotonicTime`

#### Scenario: Audio envelope and perf streams are stored
- **WHEN** a session records with audio on
- **THEN** the library stores audio.env.v1 at 500 Hz and sys.perf.v1 in chunks of at most 1 s, and replay reads them back bit-exact

#### Scenario: Confidence and methods of a camera sample
- **WHEN** a session stores a break, two camera samples with the confidence bytes 100 and 101 and the method masks 1 and 3, and one sample without a camera detection
- **THEN** the `aim.v1` records have the confidence bytes 0, 100, 101 and 255 and the masks 0, 1, 3 and 0

#### Scenario: One record for each processed frame
- **WHEN** a camera session gets 300 frames with two frames that fail the jump gate in a trace, a loss of 50 frames and 20 valid samples outside the canvas while the trace is held
- **THEN** the stream has 300 records with consecutive frame numbers and the reason flags of the rejected frames, and the samples outside each trace have the flag `OFF_TRACE`
- **AND** the stored trace equals the live trace: the two rejected frames are no break, and the loss is a break

#### Scenario: Frame with a wrong time stamp
- **WHEN** a frame without a target has a time 100 ms after the next trace samples
- **THEN** the next writes succeed and store each trace sample
