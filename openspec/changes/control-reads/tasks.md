## 1. Reads without a write

- [x] 1.1 Keep the errors of the last re-apply; test `fr_cap_007_the_errors_of_the_last_reapply_stay_until_a_new_value`
- [x] 1.2 Write the stored values at a read of the controls only without a capture, and never for the device list, on Linux and on Windows
- [x] 1.3 Verify with a real camera on Linux: a value that another program sets during a capture stays after a read of the controls and of the device list
  - Result (Raspberry Pi 4, USB camera, 2026-12-25): the station stored the brightness 10 and another program set 20 during the preview. The value 20 stayed after one read of the controls and three reads of the device list. After the capture, the next read of the controls wrote 10 again. The installed older program wrote 10 at the first read during the capture.
