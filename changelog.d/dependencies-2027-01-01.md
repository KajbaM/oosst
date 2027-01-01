### Changed

- Updated Rust packages, among them `tokio` 1.55.1, `thiserror` 2.0.27, `wasm-bindgen` 0.2.131 and `async-trait` 0.1.95, and the development dependencies `vite` 8.4.6 and `typescript-eslint` 8.79.0 of the web client.

### Security

- Updated `zbus` to 6.12.0 (RUSTSEC-2026-0752): a deadlock could stop a D-Bus service from answering calls.
