#!/bin/sh
# Checks the changed files of a pull request (`.github/workflows/ci.yml`,
# job `changelog`). The file names come on the standard input, one on each
# line.
#
#   check-pr-files.sh changelog   A pull request that changes code has a
#                                 changelog fragment (NFR-MAIN-009,
#                                 NFR-MAIN-011).
#   check-pr-files.sh spec        A pull request that changes product code
#                                 changes the spec too (NFR-MAIN-005).
#
# The labels `no-changelog` and `no-spec` skip a check.
set -eu

files=$(cat)

# True when a file name matches the pattern $1 and not the pattern $2.
has() {
  printf '%s\n' "$files" | grep -E "$1" | grep -qvE "${2:-^$}"
}

case "${1:-}" in
  changelog)
    if has '^(crates|web/src|xtask)/' &&
      ! has '^(CHANGELOG\.md|changelog\.d/[^/]+\.md)$' '^changelog\.d/README\.md$'; then
      echo 'Add a changelog fragment changelog.d/<change>.md (see changelog.d/README.md), or set the label no-changelog.'
      exit 1
    fi
    ;;
  spec)
    # Product code: the crates, the web UI and the target data. Test files
    # and generated files do not count.
    tests='/tests?(_[a-z0-9_]+)?\.rs$|_tests?\.rs$|/tests/|\.test\.tsx?$|/generated/|/benches/'
    if has '^(crates/[^/]+/src|web/src|data)/' "$tests" &&
      ! has '^(openspec/(specs|changes)|docs/design)/'; then
      echo 'This pull request changes product code and no spec. Update openspec/ or docs/design/ (AGENTS.md §2.5), or set the label no-spec when the behaviour does not change.'
      exit 1
    fi
    ;;
  *)
    echo "usage: check-pr-files.sh changelog|spec < file-list" >&2
    exit 2
    ;;
esac
