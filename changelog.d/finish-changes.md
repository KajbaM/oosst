### Fixed

- A change now finishes when the browser closes the connection before the answer. Before, the station could store a new setting and continue with the old one, and the owner claim of a headless station could stay blocked until a restart (NFR-REL-015, `finish-changes`).
