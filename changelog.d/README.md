# Changelog fragments

Each pull request that changes code writes its changelog entries in its own file in this folder (NFR-MAIN-011). Two open pull requests then do not change the same file, so they do not have a merge conflict in `CHANGELOG.md`.

- Use the name of the OpenSpec change as the file name: `changelog.d/<change>.md`. Each other unique kebab-case name is also correct.
- Use the groups of [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) as headings: `### Added`, `### Changed`, `### Deprecated`, `### Removed`, `### Fixed`, `### Security`.
- Start each entry with `- `. Indent a continuation line of an entry by two spaces.
- `cargo xtask changelog` checks the fragments and shows the "Unreleased" section with them. `cargo xtask ci` also checks them.
- `cargo xtask version <x.y.z>` adds the entries of all fragments to the new release section of `CHANGELOG.md` and deletes the fragments. `cargo xtask release-check` fails while a fragment is left.

Example (`changelog.d/thread-start-priority.md`):

```markdown
### Changed

- Start of the real-time threads (NFR-PERF-011, `thread-start-priority`): the camera, vision and audio threads have their raised priority from their start.
```
