## Context

`rust-embed` puts `web/dist` into the executable. The build puts a hash of the content in the name of each file in `assets/`. The other files (`index.html`, the user guide, the icon) have fixed names.

## Goals / Non-Goals

**Goals:** a small first load, and a reload that moves almost nothing.

**Non-Goals:** compression of the REST answers and of the live streams, and a service worker.

## Decisions

1. **Compression in the build, not in the station.** A Raspberry Pi then uses no CPU time for it during a session. The alternative, a compression layer in the server, compresses the same files for each client.
2. **gzip only.** All browsers read it. Brotli saves about 15 % more, but browsers accept it only over HTTPS, and the station uses HTTP in the LAN.
3. **`immutable` only for files in `assets/`.** The other files have `no-cache` and an `ETag`, so a new version of the station shows its UI at the next load. A request for a script of an old version gets `index.html`, and this answer has the rule of `index.html`.
4. **The executable has both forms.** A client without gzip gets the file itself.

## Risks / Trade-offs

- [A build without the plugin has no gzip files] → the station sends the file itself, as before.
