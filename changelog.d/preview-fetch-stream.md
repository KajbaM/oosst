### Fixed

- The camera preview closes its connection also in Safari. Before, the preview and other requests stopped after 6 opened previews (FR-COACH-002, NFR-PORT-002, `preview-fetch-stream`).
- The camera preview continues when the camera returns after a short loss, or shows why it stopped (NFR-USA-005, `preview-fetch-stream`).
