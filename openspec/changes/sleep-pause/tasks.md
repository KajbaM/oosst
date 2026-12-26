## 1. Implementation

- [x] 1.1 Time of all sleeps from two clocks of the operating system, on Linux and on Windows
- [x] 1.2 Pause of a running session at the last session time before the sleep, with a message
- [x] 1.3 User guide, docs/14 §10 and `openspec/GAPS.md`

## 2. Tests

- [x] 2.1 Each sleep gives one answer, and the jitter between the clocks gives none
- [x] 2.2 A timed phase keeps its time, with a clock that continues and with a clock that stops
- [x] 2.3 A sleep during a pause or after the end changes nothing
