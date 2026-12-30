## 1. Search

- [x] 1.1 The search of a camera stream pauses the direct search after a miss.
- [x] 1.2 Tests: the frames with a direct search, single images, and the survey.
- [x] 1.3 Measure the time for a frame without a target on a Raspberry Pi 4 with a real camera in a dark room, MJPEG 640×480 at 100 fps (2026-12-31).
  - At 1500 MHz: 7.8 ms before, 4.8 ms now. 0 dropped frames in 5 minutes.
  - At 600 MHz: 18.5 ms before (61 of 100 frames processed), 11.6 ms now (100 of 100 frames).
  - A lit room with dark objects has possible discs, so the direct search did not run there before. The time of 7 to 10 ms for the search does not change much.
