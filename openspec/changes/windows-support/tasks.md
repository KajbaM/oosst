# Tasks

## 1. Design

- [ ] 1.1 Write the design: the Windows API crates (`windows` or `nokhwa`/`cpal` backends), the adapter boundaries, the threading model (A4), and the ADR. Verify: review.

## 2. Adapters

- [ ] 2.1 Media Foundation camera adapter with format negotiation and KS controls, with the adapter conformance tests that run on Linux adapters today. Verify: tests pass on windows-latest CI (with a virtual camera where available) and on a real UVC camera (manual).
- [ ] 2.2 WASAPI audio adapter with the audio conformance tests. Verify: tests pass on CI and on a real microphone (manual).
- [ ] 2.3 Device enumeration and hot-plug. Verify: E2E-13 passes on Windows with the simulator and a manual unplug test passes.

## 3. Platform

- [ ] 3.1 Windows paths and portable mode (docs/16 §2). Verify: station tests pass on Windows.
- [ ] 3.2 Make the Windows CI job required (with `ci-release-process` 4.1). Verify: CI passes.

## Workflow follow-up

- Close Q-PLAT-2 in docs/21 after the hardware checks.
