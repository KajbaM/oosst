# Tasks

## 1. Stall check

- [x] 1.1 Test: late samples and groups of samples give no loss; a silent camera and a pipeline without samples give one
- [x] 1.2 Use the time of the newest frame read and of the newest release

## 2. Decode

- [x] 2.1 Move the luma decoder and the check for lost image data to `oosst-codec`
- [x] 2.2 Read a Huffman code and its extra bits in one step
- [x] 2.3 Load test with large frames and restart markers in a development build

## 3. Documents

- [x] 3.1 docs/08 §7 and §9, changelog fragment

## 4. Test with the camera

- [ ] 4.1 The owner tests 1920×1080 at 120 fps: the Live view shows a trace without breaks
