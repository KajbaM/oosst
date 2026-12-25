#!/bin/bash
# Installs the Playwright browsers on an Ubuntu CI runner
# (`.github/workflows/ci.yml`, job `e2e`; NFR-MAIN-012).
#
#   install-browsers.sh chromium
#   install-browsers.sh firefox webkit
#
# Chromium and Firefox use no apt package: the runner image has their
# libraries. The other packages that Playwright names for them are fonts, and
# `ffmpeg` for videos, which no test plays. If a library is missing,
# Playwright does not start the browser and names the library.
#
# WebKit needs 161 MB of packages. The apt mirror gave no data for 34 minutes
# (2026-12-04, run 47230157630) and 150 kB/s (2026-12-25, job 159776268549),
# and the job failed. So the workflow keeps the packages in a cache:
#
#   OOSST_APT_CACHE      the folder of the cache (optional)
#   OOSST_APT_CACHE_HIT  `true`: the packages are from the same runner image
#                        and the same Playwright version. Then the script
#                        installs them and downloads nothing.
set -u
cd "$(dirname "$0")/../../web" || exit 1

archives=${OOSST_APT_ARCHIVES:-/var/cache/apt/archives}
mirrors=${OOSST_APT_MIRRORS:-/etc/apt/apt-mirrors.txt}
cache=${OOSST_APT_CACHE:-}

# Runs a command at most 3 times. Each try stops after 8 minutes. apt keeps
# the packages that it has, so the next try continues.
try_3_times() {
  local try
  for try in 1 2 3; do
    timeout 480 "$@" && return 0
    echo "Try $try of '$*' failed or stopped after 8 minutes"
    # `timeout` cannot stop the `apt-get` that sudo started. It would keep the
    # dpkg lock, and each next try would fail at once (2026-12-22, run
    # 51141488940).
    sudo pkill -x apt-get || true
    timeout 60 bash -c 'while pgrep -x apt-get; do sleep 1; done' || true
    sudo dpkg --configure -a || true
    # apt uses the next mirror only when the first one does not answer, and
    # not when it is slow. So the next try starts with the next mirror.
    if [ -f "$mirrors" ] && [ "$(wc -l < "$mirrors")" -gt 1 ]; then
      sudo sed -i 1d "$mirrors"
    fi
  done
  return 1
}

install_webkit_packages() {
  local deb
  if [ -n "$cache" ]; then
    mkdir -p "$cache"
    echo "Packages in the cache: $(find "$cache" -name '*.deb' | wc -l)"
    # apt downloads a package that its mirror has in the same version, also
    # when the command names the local file (84 MB of 159 MB on 2026-12-25,
    # job 160199496358). It takes a file from its own archive folder. So put
    # the packages there first.
    find "$cache" -name '*.deb' -exec sudo cp -t "$archives" {} +
    if [ "${OOSST_APT_CACHE_HIT:-}" = true ] &&
      sudo apt-get install -y --no-install-recommends "$cache"/*.deb; then
      return 0
    fi
  fi
  try_3_times npx playwright install-deps webkit || return 1
  if [ -n "$cache" ]; then
    # Keep the packages that are now installed, not their older versions.
    rm -f "$cache"/*.deb
    dpkg-query -W -f '${Package} ${Version}\n' > "$cache/installed"
    for deb in "$archives"/*.deb; do
      if dpkg-deb -W --showformat '${Package} ${Version}\n' "$deb" |
        grep -qxFf - "$cache/installed"; then
        cp "$deb" "$cache"
      fi
    done
    rm "$cache/installed"
    echo "Packages for the cache: $(find "$cache" -name '*.deb' | wc -l)"
  fi
}

case " $* " in
  *' webkit '*) install_webkit_packages || exit 1 ;;
esac
try_3_times npx playwright install "$@"
