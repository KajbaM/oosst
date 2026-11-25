## MODIFIED Requirements

### Requirement: NFR-LAT-002 Capture → rendered on the local display (measured by the protocol…
The p95 time from the capture time of an aim sample to its arrival at the local browser, measured with the ping/pong clock sync, SHALL be at most 50 ms; on a coach device over Wi-Fi at most 120 ms. The browser SHALL report it as `e2e_p95_ms` in `client.perf`.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a browser opens the live view of a simulator station with a camera session, alone on the test machine (`web/e2e/wizard.spec.ts`)
- **THEN** the station diagnostics show the `e2e_p95_ms` of the client, and it is above 0 and at most 50 ms
