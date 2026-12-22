#!/bin/bash
# Builds the Raspberry Pi image of OOSST (NFR-INST-010) from the arm64 .deb.
#
#   packaging/rpi-image/build.sh <oosst_<version>_arm64.deb> <output folder>
#
# Run it on arm64 Debian or Ubuntu, as a normal user that can use sudo. It
# writes to the output folder:
#   oosst-<version>-rpi-arm64.img.xz                    the image
#   oosst-<version>-rpi-arm64.img.xz.sha256             its checksum
#   oosst-<version>-rpi-arm64.rpi-imager-manifest       the list for
#     Raspberry Pi Imager 2.0.11 or newer. It tells Imager that the image
#     accepts the host name, the Wi-Fi network and SSH (`rpi-preseed`).
set -euo pipefail

# rpi-image-gen has no release with the layer rpi-preseed yet (2026-12-22),
# so this is a commit of its main branch.
TOOL_URL=https://github.com/raspberrypi/rpi-image-gen.git
TOOL_COMMIT=42aff1e6fc044f80e07d2666e162bbf9170bf5b2

deb=$(realpath "$1")
out=$(mkdir -p "$2" && realpath "$2")
here=$(dirname "$(realpath "$0")")
version=$(dpkg-deb --field "$deb" Version)
[ "$(dpkg-deb --field "$deb" Architecture)" = arm64 ] || { echo "$deb is not an arm64 package" >&2; exit 1; }
name="oosst-$version-rpi-arm64"

work=$(mktemp -d)
# The user namespace of the build must be able to read this folder.
chmod 755 "$work"
mkdir "$work/build"
git init -q "$work/tool"
git -C "$work/tool" fetch -q --depth 1 "$TOOL_URL" "$TOOL_COMMIT"
git -C "$work/tool" checkout -q FETCH_HEAD
sudo "$work/tool/install_deps.sh"
"$work/tool/rpi-image-gen" build -S "$here" -c oosst.yaml -B "$work/build" -- IGconf_oosst_deb="$deb"

image=$(echo "$work"/build/image-*/oosst-rpi-arm64.img)
[ -f "$image" ] || { echo "rpi-image-gen made no image" >&2; exit 1; }
sudo "$here/check.sh" "$image" "$version"
"$here/boot-test.sh" "$image"

extract_size=$(stat -c %s "$image")
extract_sha256=$(sha256sum "$image" | cut -d ' ' -f 1)
xz -T0 -6 --stdout "$image" > "$out/$name.img.xz"
(cd "$out" && sha256sum "$name.img.xz" > "$name.img.xz.sha256")
release=https://github.com/KajbaM/oosst/releases/download/v$version
jq -n \
    --arg version "$version" --arg url "$release/$name.img.xz" \
    --arg icon "https://raw.githubusercontent.com/KajbaM/oosst/v$version/packaging/linux/oosst.png" \
    --arg sha "$extract_sha256" --arg date "$(date -u +%F)" \
    --argjson size "$extract_size" --argjson download "$(stat -c %s "$out/$name.img.xz")" \
    '{
      imager: {devices: [
        {name: "Raspberry Pi 5", description: "Raspberry Pi 5", tags: ["pi5-64bit"], matching_type: "exclusive"},
        {name: "Raspberry Pi 4", description: "Raspberry Pi 4 Model B", tags: ["pi4-64bit"], matching_type: "inclusive"}
      ]},
      os_list: [{
        name: "OOSST station \($version)",
        description: "A training station without a screen, for a Raspberry Pi 4 or 5",
        icon: $icon, url: $url,
        extract_size: $size, extract_sha256: $sha, image_download_size: $download,
        release_date: $date, init_format: "rpi-preseed",
        devices: ["pi5-64bit", "pi4-64bit"], capabilities: []
      }]
    }' > "$out/$name.rpi-imager-manifest"
rm -rf "$work" 2>/dev/null || sudo rm -rf "$work"
ls -l "$out"
