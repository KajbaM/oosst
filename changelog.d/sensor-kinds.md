### Added

- Stream kind `resp.rate.v1` for the respiration rate, the tenth kind of the registry (FR-EXT-001, `sensor-streams`). This is the first part of the common base for sensors. No sensor can connect yet.

### Removed

- The key `reserved` of a stream kind in `GET /api/v1/devices/sources`. The station can store each kind of the registry (FR-EXT-001, `sensor-streams`).
