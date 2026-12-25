## 1. Trace as numbers

- [x] 1.1 Give the segments and the live graphs as numbers, and the state as a small JSON text, with tests
- [x] 1.2 Read the target and the display settings only after a change
- [x] 1.3 Drop the oldest samples of a full trace in steps of 1000, with a test
- [x] 1.4 Draw the target, the brush, the heading and the previous trace from the numbers

## 2. Page without a render for each frame

- [x] 2.1 Move the live trace to a store and subscribe only in the parts that show it, with a test
- [x] 2.2 Keep the shot list when a `state` message has the same shots, with a test

## 3. Checks

- [x] 3.1 Compare the pictures of the target canvas before and after
- [x] 3.2 Measure the frame in the core and the main thread of the browser before and after
- [x] 3.3 Update docs/13
