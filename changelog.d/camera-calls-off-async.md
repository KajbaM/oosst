### Fixed

- Station (NFR-REL-008): a camera that answers slowly does not stop the live streams and the other requests. Before, some open camera requests stopped the whole station until the camera answered.
- Camera (FR-CAP-007): the station stores a control change and a scale lock also when the page closes before the camera answers.
