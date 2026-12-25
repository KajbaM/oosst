## 1. Reads without a write

- [x] 1.1 Keep the errors of the last re-apply; test `fr_cap_007_the_errors_of_the_last_reapply_stay_until_a_new_value`
- [x] 1.2 Write the stored values at a read of the controls only without a capture, and never for the device list, on Linux and on Windows
- [ ] 1.3 Verify with a real camera on Linux: a value that another program sets during a capture stays after a read of the controls and of the device list
