#!/bin/bash
# Install, update and remove test of the Debian package (NFR-INST-007,
# NFR-INST-008, release.yml):
#
# 1. The package of the last release installs, and its service starts.
# 2. The user has a stored session, a shooter and a changed setting.
# 3. The new package replaces it. The service starts again by itself with the
#    new program, and all data is there.
# 4. The removal stops the service and keeps the data.
# 5. The user deletes all data and installs the package again. The service
#    starts with an empty library.
#
# The test deletes /var/lib/oosst.
# The test installs a package and a service. Run it on a test computer or a CI
# runner only.
#
# Usage: sudo packaging/linux/deb-test.sh <new package> <package of the last release>
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
here=$(cd "$(dirname "$0")" && pwd)
new=$(realpath "$1")
old=$(realpath "$2")
# Each later version reads this file (NFR-DATA-002).
session_file=$here/../../testdata/releases/0.8.0/session.oosst.zst
api=http://127.0.0.1:8080/api/v1
data=/var/lib/oosst
work=$(mktemp -d)

end() {
  code=$?
  if [ "$code" -ne 0 ]; then
    echo '--- log of the service ---'
    journalctl -u oosst --no-pager | tail -50 || true
  fi
  rm -rf "$work"
  exit "$code"
}
trap end EXIT
die() { echo "deb test failed: $*" >&2; exit 1; }

# field <JSON text> <Python expression with d>
field() { python3 -c 'import json, sys; d = json.loads(sys.argv[1]); print(eval(sys.argv[2]))' "$1" "$2"; }

# The version of a package, as the station tells it (1.0.0~rc.1 is 1.0.0-rc.1).
version_of() { dpkg-deb --field "$1" Version | tr '~' '-'; }

wait_for_station() {
  local info version=none
  for _ in $(seq 120); do
    if info=$(curl -fsS "$api/info" 2>/dev/null); then
      version=$(field "$info" 'd["version"]')
      [ "$version" = "$1" ] && return
    fi
    sleep 0.5
  done
  die "no station with version $1 in 60 s (last answer: $version)"
}

# The facts that an update must keep.
facts() {
  local sessions shooters settings
  sessions=$(curl -fsS "$api/history/sessions")
  shooters=$(curl -fsS "$api/shooters")
  settings=$(curl -fsS "$api/settings/app")
  python3 - "$sessions" "$shooters" "$settings" <<'PY'
import json, sys
sessions, shooters, settings = map(json.loads, sys.argv[1:])
for row in sorted(sessions, key=lambda row: row["id"]):
    totals = row["analysis"]
    print("session", row["id"], row["notes"], totals["shots"], totals["total_tenths"])
print("shooters", sorted((row["id"], row["name"]) for row in shooters["shooters"]))
print("lane", settings["settings"]["station"]["lane_name"])
PY
}

echo "1. install $(basename "$old")"
apt-get install -y "$old" >"$work/apt.log" 2>&1 || { cat "$work/apt.log"; die 'the install'; }
systemctl is-enabled oosst >/dev/null 2>&1 && die 'the package enabled the service'
systemctl enable --now oosst
wait_for_station "$(version_of "$old")"

echo '2. make data'
zstd -dq "$session_file" -o "$work/session.oosst"
curl -fsS -X POST --data-binary "@$work/session.oosst" \
  -H 'content-type: application/octet-stream' "$api/history/import" >/dev/null
curl -fsS -X POST -H 'content-type: application/json' -d '{"name":"Update test"}' "$api/shooters" >/dev/null
curl -fsS -X PATCH -H 'content-type: application/json' -d '{"station":{"lane_name":"Lane U"}}' \
  "$api/settings/app" >/dev/null
facts >"$work/before"
cat "$work/before"
grep -q '^session ' "$work/before" || die 'the session is not in the library'
program=$(systemctl show -p MainPID --value oosst)

echo "3. update to $(basename "$new")"
apt-get install -y --reinstall "$new" >"$work/apt.log" 2>&1 || { cat "$work/apt.log"; die 'the update'; }
wait_for_station "$(version_of "$new")"
[ "$(systemctl show -p MainPID --value oosst)" != "$program" ] || die 'the service did not start again'
facts >"$work/after"
diff "$work/before" "$work/after" || die 'the update changed the data'
systemctl is-enabled oosst >/dev/null || die 'the update turned the service off'

echo '4. remove'
apt-get remove -y oosst >"$work/apt.log" 2>&1 || { cat "$work/apt.log"; die 'the removal'; }
if systemctl is-active oosst >/dev/null 2>&1; then die 'the service still runs'; fi
[ ! -e /usr/bin/oosst-station ] || die 'the program is still there'
find "$data" -name oosst.db | grep -q . || die "the removal deleted the library in $data"

echo '5. install after the user deleted all data'
rm -rf "$data"
apt-get install -y "$new" >"$work/apt.log" 2>&1 || { cat "$work/apt.log"; die 'the second install'; }
systemctl enable --now oosst
wait_for_station "$(version_of "$new")"
[ "$(curl -fsS "$api/history/sessions")" = '[]' ] || die 'the library is not empty'
[ "$(stat -c '%U %a' "$data")" = 'oosst 750' ] || die "the rights of $data: $(stat -c '%U %a' "$data")"
echo "deb test passed: $(version_of "$old") to $(version_of "$new")"
