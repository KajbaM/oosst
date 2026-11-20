# Design

## Context

- `.github/workflows/ci.yml`: ubuntu-22.04 (required) and windows-latest (non-blocking); Rust gates, web gates, coverage, Playwright.
- `cargo xtask ci` holds the Rust gates; `cargo xtask web` the web gates.
- docs/19 §8 has a release checklist; docs/20 M9 the 1.0 acceptance.

## Decisions

1. **Workflows.** Three files: `ci.yml` (pull requests and pushes), `nightly.yml` (cron, 02:00 UTC), `release.yml` (tags). Shared steps in a composite action `.github/actions/setup` (Node 22, Rust stable with wasm32, caches, wasm-pack, cargo-deny).
2. **Release workflow.** Jobs: `check` (tag versus version, changelog section, `cargo xtask release-check`), `gates` (as CI), `build-linux` (ubuntu-22.04), `build-windows` (windows-latest, after `windows-support`), `publish-draft` (gh release create --draft, upload). No secret is needed except the optional Windows signing certificate.
3. **Versioning.** The workspace version in the root `Cargo.toml` (`[workspace.package] version`), inherited by the crates; `xtask version` also writes `web/package.json`. Pre-releases `-rc.N` before 1.0.0.
4. **Changelog.** Keep a Changelog format; a CI check that a pull request that changes code also changes `CHANGELOG.md` (label `no-changelog` skips it).
5. **Hardware matrix.** `RELEASING.md` lists the reference hardware (two UVC cameras, one USB microphone, one built-in microphone, Linux and Windows machines) and the steps, taken from docs/19 and the M6 hardware checks.

## Risks / Trade-offs

- [The 2 h soak exceeds the time of a hosted runner job with a margin] → GitHub-hosted jobs allow 6 h; the soak uses the simulator at 250 fps.
- [Windows blocks 1.0] → `windows-support` is scheduled before the release candidate.
