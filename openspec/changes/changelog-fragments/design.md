# Design

## Context

`CHANGELOG.md` follows Keep a Changelog. `cargo xtask version` moves the entries of `## [Unreleased]` to a new `## [x.y.z] - date` section (`xtask/src/release.rs`). The CI job `changelog` requires a change of `CHANGELOG.md` when a pull request changes `crates/`, `web/src/` or `xtask/`.

## Goals / Non-Goals

**Goals:**

- Two open pull requests never change the same changelog file.
- The release section has the same form as before.

**Non-Goals:**

- A new changelog format or a tool outside the repository.
- A move of the existing "Unreleased" entries.

## Decisions

### D1: One file for each change in `changelog.d/`

The file name is the OpenSpec change name (`changelog.d/<change>.md`), or another unique kebab-case name. `changelog.d/README.md` explains the format and is not a fragment.

### D2: The release adds the fragments

`cargo xtask version` adds the entries of each fragment (in file name order) to the top of the same group of the "Unreleased" section, then moves the section as before, then deletes the fragments. A group that the section does not have yet goes to the end of the section. Reason: the release section then contains all entries, and the maintainer reads it before the tag (RELEASING.md step 3).

### D3: Format check in `cargo xtask ci`

A fragment that has a line other than a group heading, an entry (`- `), a continuation line of an entry, or a blank line fails `cargo xtask ci` and `cargo xtask changelog`. An unknown group name and a fragment without an entry also fail. Reason: a wrong fragment shows in the pull request, not at the release.

### D4: The CI job accepts both

The job `changelog` accepts a new or changed `changelog.d/*.md` (not `README.md`) or a change of `CHANGELOG.md`. Reason: the open stack can merge with its `CHANGELOG.md` lines.

### D5: `release-check` refuses left fragments

A tag with a fragment in `changelog.d/` means that `cargo xtask version` did not run after the last merge, so the release section misses entries.

## Risks / Trade-offs

- A contributor can still change `CHANGELOG.md` directly. AGENTS.md tells the fragment rule; the conflict then only returns for this pull request.
