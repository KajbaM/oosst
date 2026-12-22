#!/bin/bash
# Checks the image of `build.sh` without a Raspberry Pi (NFR-INST-010). Run
# it as root: it mounts the two partitions read-only.
#
#   check.sh <image> <version>
set -euo pipefail
image=$1
version=$2
root=$(mktemp -d)
loop=$(losetup --find --show --read-only --partscan "$image")
trap 'umount -R "$root" 2>/dev/null || true; losetup --detach "$loop"; rmdir "$root"' EXIT
udevadm settle || true
mount -o ro,noload "${loop}p2" "$root"
mount -o ro "${loop}p1" "$root/boot/firmware"

failed=0
check() {
    if "${@:2}"; then echo "ok: $1"; else echo "FAILED: $1"; failed=1; fi
}
unit_enabled() { [ -L "$root/etc/systemd/system/multi-user.target.wants/$1" ]; }
deb_version() { [ "$(dpkg-query --admindir="$root/var/lib/dpkg" -W -f '${Version}' oosst)" = "$version" ]; }
# A password field with a hash starts with "$".
no_password() { ! cut -d : -f 2 "$root/etc/shadow" | grep -q '^\$' && ! cut -d : -f 2 "$root/etc/shadow" | grep -qx ''; }
no_ssh_key() {
    [ -z "$(find "$root/etc/ssh" -name 'ssh_host_*')" ] &&
        [ -z "$(find "$root/root" "$root/home" -name authorized_keys -size +0)" ]
}
no_settings() { [ -z "$(find "$root/var/lib/oosst" -type f \( -name '*.json' -o -name '*.db' \))" ]; }
station_user() { grep -q '^oosst:' "$root/etc/passwd" && grep -Eq '^video:.*\boosst\b' "$root/etc/group" && grep -Eq '^audio:.*\boosst\b' "$root/etc/group"; }

check "the .deb $version is installed" deb_version
check "oosst.service is enabled" unit_enabled oosst.service
check "oosst-grow-root.service is enabled" unit_enabled oosst-grow-root.service
check "NetworkManager is enabled" unit_enabled NetworkManager.service
check "rpi-preseed is installed" test -x "$root/usr/bin/rpi-preseed"
check "the first start sets the running host name" test -s "$root/etc/systemd/system/rpi-preseed.service.d/oosst-host-name.conf" -a -x "$root/usr/bin/hostname"
check "the lane file is on the boot partition" test -s "$root/boot/firmware/oosst-firstboot.toml"
check "the unit reads the lane file" grep -q -- '--headless --firstboot /boot/firmware/oosst-firstboot.toml' "$root/usr/lib/systemd/system/oosst.service"
check "the user oosst can use the camera and the microphone" station_user
check "no account has a password" no_password
check "no SSH host key and no authorized key" no_ssh_key
check "the station has no settings and no library" no_settings
check "growpart is installed" test -x "$root/usr/bin/growpart"
exit "$failed"
