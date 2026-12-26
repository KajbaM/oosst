### Fixed

- The answer to a refused settings patch names each refused setting and its limit (NFR-SEC-003). Before, a value outside the type of the setting gave only the first problem, without the name of the setting.
- The answer to a refused preset or target names the path of each wrong field, for example `$.phases[0].kind`.

### Changed

- Each route with a JSON body refuses a body without the JSON content type with 400 `invalid_args` (NFR-SEC-003). A script that calls the API must send `Content-Type: application/json`.
