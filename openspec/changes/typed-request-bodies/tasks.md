## 1. Implementation

- [x] 1.1 The typed body from the JSON extractor in each handler with a JSON body
- [x] 1.2 One extractor for the two routes that accept a request without a body
- [x] 1.3 The schema check before the parse for the settings patch, `calib.mpi_zero`, and the presets and targets of a client
- [x] 1.4 The former value names `classic` and `all` get their current names before the check
- [x] 1.5 The CodeQL model of the check
- [x] 1.6 Failure messages of the tests without a session id

## 2. Tests

- [x] 2.1 Each write route refuses a body without the JSON content type
- [x] 2.2 The two routes with optional fields accept a request without a body
- [x] 2.3 The answer to a refused settings patch names each refused setting, and a stored document with a former value name loads
- [x] 2.4 A local CodeQL run (2.27.7) reports 17 places on `main`, no place on this branch, and 1 place on this branch without the model
