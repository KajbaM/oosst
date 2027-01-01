#!/usr/bin/env python3
"""List the tests that passed only on the retry in the last CI runs (docs/19 §2.6).

Usage: tools/ci/retries.py [number of runs] [workflow file]

CI runs a failed test once more, so a test that fails sometimes does not make
a run red. This report shows these tests. It reads the logs of the completed
runs with the GitHub CLI (`gh`) and changes nothing.

The exit code is 1 when a test needed the retry, and 2 when a log is missing.
"""

import json
import re
import subprocess
import sys
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor

TIME = re.compile(r"^\ufeff?\d{4}-\d\d-\d\dT[\d:.]+Z ?")
COLOUR = re.compile(r"\x1b\[[0-9;]*m")
RUST = re.compile(r"xtask: FLAKY: (.+?) failed, then passed on the retry")
# The summary of Playwright: a line "  2 flaky", then one line for each test.
FLAKY_COUNT = re.compile(r"^\s+\d+ flaky\s*$")
TEST_LINE = re.compile(r"^\s+\[[\w-]+\] › ")


def gh(*args):
    """The output of `gh`, or None when the command fails three times."""
    for _ in range(3):
        result = subprocess.run(["gh", *args], capture_output=True, check=False)
        if result.returncode == 0:
            return result.stdout.decode("utf-8", "replace")
    return None


def retried(log):
    """The names of the tests in `log` that passed only on the retry."""
    names = []
    in_summary = False
    for raw in log.splitlines():
        line = COLOUR.sub("", TIME.sub("", raw)).rstrip()
        if found := RUST.search(line):
            names.append(found.group(1))
        elif FLAKY_COUNT.match(line):
            in_summary = True
        elif in_summary and TEST_LINE.match(line):
            names.append(line.strip(" ─"))
        else:
            in_summary = False
    return names


def main():
    count = int(sys.argv[1]) if len(sys.argv) > 1 else 100
    workflow = sys.argv[2] if len(sys.argv) > 2 else "ci.yml"
    repository = gh("repo", "view", "--json", "nameWithOwner", "-q", ".nameWithOwner").strip()
    fields = "databaseId,conclusion,createdAt"
    listed = json.loads(gh("run", "list", "--workflow", workflow, "--status", "completed", "--limit", str(2 * count), "--json", fields))
    runs = [run for run in listed if run["conclusion"] in ("success", "failure")][:count]

    def jobs(run):
        path = f"repos/{repository}/actions/runs/{run['databaseId']}/jobs?per_page=100"
        query = '.jobs[] | select(.conclusion == "success" or .conclusion == "failure") | [.id, .name] | @tsv'
        text = gh("api", path, "--jq", query)
        return [(run, *line.split("\t")) for line in (text or "").splitlines()], text is None

    def read(job):
        run, number, name = job
        return run, name, gh("api", f"repos/{repository}/actions/jobs/{number}/logs")

    tests = defaultdict(list)
    missing = 0
    with ThreadPoolExecutor(12) as pool:
        all_jobs = []
        for some, failed in pool.map(jobs, runs):
            all_jobs += some
            missing += failed
        for run, name, log in pool.map(read, all_jobs):
            if log is None:
                missing += 1
                continue
            for test in retried(log):
                tests[test].append(f"{run['databaseId']} ({name}, {run['createdAt'][:10]})")

    failed_runs = sum(run["conclusion"] == "failure" for run in runs)
    print(f"{len(runs)} runs of {workflow}, {len(all_jobs)} jobs: {failed_runs} runs failed, {missing} logs missing")
    print(f"{len(tests)} tests passed only on the retry")
    for test, places in sorted(tests.items(), key=lambda item: (-len(item[1]), item[0])):
        print(f"{len(places):4} x {test}")
        for place in places:
            print(f"         {place}")
    return 2 if missing else 1 if tests else 0


if __name__ == "__main__":
    sys.exit(main())
