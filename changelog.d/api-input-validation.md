### Security

- Input checks of the API (NFR-SEC-003, `api-input-validation`): the station refuses each request body that is not a JSON object. Before, `POST /api/v1/session` with the body `[]` created a session, and `POST /api/v1/audio/start` with an unknown field started the microphone. A test checks each write route.

### Changed

- API errors (NFR-SEC-003, `api-input-validation`): each 400 answer has a JSON error body with a code, also for a body that is not JSON and for a wrong path or query value. The web client shows the message of the error, not its JSON text.
