### Changed

- The requests `POST /api/v1/audio/start` and `PATCH /api/v1/calibration-profiles/{id}` read their body directly into the type of the route (NFR-SEC-003). A body without the JSON content type gets 400 `invalid_args`, as on the other routes.
