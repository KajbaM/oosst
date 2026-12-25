#!/bin/bash
# Installs the Playwright browsers and their system packages on an Ubuntu
# CI runner (`.github/workflows/ci.yml`, job `e2e`).
#
#   install-browsers.sh chromium
#   install-browsers.sh firefox webkit
#
# The apt mirror stalled once for 34 minutes (2026-12-04, run 47230157630).
# So each try stops after 8 minutes, and the script tries 3 times. The
# browsers are not cached: their system packages must be installed in each
# run.
set -u
cd "$(dirname "$0")/../../web" || exit 1

for try in 1 2 3; do
  timeout 480 npx playwright install --with-deps "$@" && exit 0
  echo "Browser install try $try failed or stopped after 8 minutes"
  # `timeout` cannot stop the `apt-get` that sudo started. It would keep the
  # dpkg lock, and each next try would fail at once (2026-12-22, run
  # 51141488940).
  sudo pkill -x apt-get || true
  timeout 60 bash -c 'while pgrep -x apt-get; do sleep 1; done' || true
  sudo dpkg --configure -a || true
done
exit 1
