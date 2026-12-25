#!/bin/bash
# Starts a copy of the image in QEMU and checks its first and second start
# (NFR-INST-010). QEMU has no Raspberry Pi 4 with a network, so the test uses
# the machine `virt` with a kernel of Ubuntu. It tests all parts of the image
# except the Raspberry Pi kernel, the boot firmware, Wi-Fi and the USB
# devices.
#
#   boot-test.sh <image>
#
# Run it on Ubuntu arm64, as a normal user that can use sudo.
set -euo pipefail
image=$(realpath "$1")
# The station accepts only its own port in the header `Host` (FR-NET-009).
port=8080
host=range-pi.local
work=$(mktemp -d)
root="$work/root"
mkdir "$root"
loop=""
qemu=""
cleanup() {
    [ -z "$qemu" ] || kill "$qemu" 2>/dev/null || true
    sudo umount -R "$root" 2>/dev/null || true
    [ -z "$loop" ] || sudo losetup --detach "$loop" 2>/dev/null || true
    sudo rm -rf "$work"
}
trap cleanup EXIT
fail() {
    echo "FAILED: $1"
    [ ! -f "$work/console.log" ] || tail -n 60 "$work/console.log"
    exit 1
}
mount_disk() {
    loop=$(sudo losetup --find --show --partscan "$work/disk.img")
    sudo udevadm settle || true
    sudo mount "${loop}p2" "$root"
    sudo mount "${loop}p1" "$root/boot/firmware"
}
unmount_disk() {
    sudo umount -R "$root"
    sudo losetup --detach "$loop"
    loop=""
}

sudo apt-get install -y -qq qemu-system-arm jq >/dev/null
kernel=$(apt-cache depends linux-image-virtual | sed -n 's/.*Depends: \(linux-image-[0-9].*\)/\1/p' | head -n 1)
version=${kernel#linux-image-}
(cd "$work" && apt-get download "$kernel" "linux-modules-$version")
for deb in "$work"/*.deb; do dpkg -x "$deb" "$work/kernel"; done

# The card is larger than the image, and the user set the customisation of
# Raspberry Pi Imager and the lane.
cp "$image" "$work/disk.img"
truncate -s +3G "$work/disk.img"
mount_disk
modules=$(find "$work/kernel" -type d -path "*/modules/$version" | head -n 1)
sudo cp -a "$modules" "$root/usr/lib/modules/"
sudo depmod -b "$root" "$version"
sudo tee "$root/boot/firmware/rpi-preseed.toml" >/dev/null <<'TOML'
config_version = "1.1"

[system]
hostname = "range-pi"

[ssh]
enabled = true
TOML
printf 'lane_number = 3\r\nlane_name = "Lane 3"\r\n' | sudo tee "$root/boot/firmware/oosst-firstboot.toml" >/dev/null
size_before=$(df --output=size -B1M "$root" | tail -n 1)
unmount_disk

start() {
    qemu-system-aarch64 -M virt -cpu cortex-a72 -smp 4 -m 2048 -display none \
        -kernel "$work/kernel/boot/vmlinuz-$version" \
        -append "root=/dev/vda2 rootfstype=ext4 rw rootwait console=ttyAMA0 systemd.journald.forward_to_console=1" \
        -drive "file=$work/disk.img,format=raw,if=virtio" \
        -netdev "user,id=net,hostfwd=tcp:127.0.0.1:$port-:$port" -device virtio-net-pci,netdev=net \
        -monitor "unix:$work/monitor,server,nowait" -serial "file:$work/console.log" &
    qemu=$!
    for _ in $(seq 60); do
        if get /api/v1/info >"$work/info.json" 2>/dev/null; then return; fi
        kill -0 "$qemu" 2>/dev/null || fail "QEMU stopped"
        sleep 5
    done
    fail "the station does not answer within 5 min"
}
# Presses the power button of the virtual machine.
press_power() {
    python3 - "$work/monitor" <<'PY'
import socket, sys
monitor = socket.socket(socket.AF_UNIX)
monitor.connect(sys.argv[1])
monitor.recv(4096)
monitor.sendall(b"system_powerdown\n")
monitor.recv(4096)
PY
}
# The station answers before the start of the system is complete. Until then,
# no program reads the power button and a press has no effect. So the test
# presses the button again each 10 s. The limit is 2 min.
stop() {
    for second in $(seq 0 2 118); do
        kill -0 "$qemu" 2>/dev/null || break
        # QEMU can stop between the two commands.
        if [ $((second % 10)) = 0 ]; then press_power 2>/dev/null || true; fi
        sleep 2
    done
    if kill -0 "$qemu" 2>/dev/null; then fail "the system does not stop"; fi
    qemu=""
}
# The request of a LAN client: its address is not loopback in the guest.
get() { curl -sf -m 20 --resolve "$host:$port:127.0.0.1" "${@:2}" "http://$host:$port$1"; }
expect() { [ "$2" = "$3" ] && echo "ok: $1" || fail "$1: '$2', not '$3'"; }

start
expect "the lane of the boot partition" "$(jq -c '[.lane_number, .station_name]' "$work/info.json")" '[3,"Lane 3"]'
expect "the owner claim is open" "$(get /api/v1/pairing/claim | jq .open)" true
token=$(get /api/v1/pairing/claim -H 'Content-Type: application/json' \
    --data '{"client_id":"boot-test","client_name":"Boot test"}' | jq -r .client_token) || fail "the owner claim"
diagnostics() { get /api/v1/diagnostics -H "Authorization: Bearer $token"; }
expect "the lane file is applied" "$(diagnostics | jq -r .station.first_boot.status)" applied
expect "a second claim is refused" "$(get /api/v1/pairing/claim | jq .open)" false
stop
start
expect "the lane stays after a restart" "$(jq .lane_number "$work/info.json")" 3
expect "the owner stays after a restart" "$(diagnostics | jq -r .station.first_boot.status)" not_first_start
stop

mount_disk
expect "the host name of Raspberry Pi Imager" "$(sudo cat "$root/etc/hostname")" range-pi
size_after=$(df --output=size -B1M "$root" | tail -n 1)
[ "$size_after" -gt $((size_before + 2500)) ] || fail "the root file system has $size_after MB, before $size_before MB"
echo "ok: the root file system grew from $size_before to $size_after MB"
[ -n "$(sudo find "$root/etc/ssh" -name 'ssh_host_*_key')" ] || fail "no new SSH host keys"
echo "ok: the first start made new SSH host keys"
unmount_disk
