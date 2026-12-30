### Fixed

- A short network failure at the start of the page could leave the Live view without a target until the next session, and the New session dialog without targets or shooters. A range hub could show the page of a lane. Failed reads start again now, and the page shows the error (NFR-USA-010, `first-reads-retry`).
