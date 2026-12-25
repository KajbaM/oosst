## 1. Capture thread

- [x] 1.1 Test first: the capture of a preview reads its frames on the thread `cam-capture` (`nfr_perf_011_the_capture_of_a_preview_has_its_own_thread`)
- [x] 1.2 Start the capture of a preview client on its own thread, and keep the start lock until the capture has its counters
- [x] 1.3 Update `docs/design/14` §3
