#!/usr/bin/env bash
# Sets up the OOSST build tools in the Ubuntu test VM (m9-hardening-release
# task 1.5). The Linux counterpart of guest-setup.ps1. The host runs it over
# SSH, with `tools/vm/vm.sh git-serve` on the host:
#   tools/vm/vm.sh ubuntu setup
# tools/vm/test-all.sh runs it when the VM is not set up.
# The script can run again: it skips or repeats each step without harm.
set -euo pipefail

repo_url=${OOSST_REPO_URL:-git://10.0.2.2/oosst}
checkout=$HOME/oosst
node_dir=$HOME/.local/opt/node22
env_file=$HOME/.oosst-env
marker=$HOME/.oosst-guest-setup
export DEBIAN_FRONTEND=noninteractive

step() { printf '\n== %s\n' "$*"; }

# cloud-init and the apt timers of the first boot lock dpkg.
step 'Wait for cloud-init'
sudo cloud-init status --wait >/dev/null || true
apt_get() { sudo -E apt-get -o DPkg::Lock::Timeout=900 "$@"; }

# Automatic apt runs take the dpkg lock and CPU time during the gates.
step 'Disable the automatic apt runs'
sudo systemctl disable --now apt-daily.timer apt-daily-upgrade.timer unattended-upgrades.service 2>/dev/null || true

# The cloud image has no swap. The parallel links of the test binaries can
# need more than the memory of the VM.
step 'Add a swap file'
if ! swapon --show=NAME --noheadings | grep -qx /swapfile; then
  [[ -e /swapfile ]] || { sudo fallocate -l 4G /swapfile && sudo chmod 600 /swapfile && sudo mkswap /swapfile; }
  sudo swapon /swapfile
fi
grep -q '^/swapfile ' /etc/fstab || echo '/swapfile none swap sw 0 0' | sudo tee -a /etc/fstab >/dev/null

# The CI runner image (ubuntu-22.04) has these packages. bindgen (for the
# miniaudio and the V4L2 bindings) needs libclang; the C sources of
# miniaudio, SQLite and zstd need a C compiler. libasound2 is the ALSA
# library that miniaudio opens at run time.
step 'Install the apt packages'
apt_get update
apt_get install -y --no-install-recommends \
  build-essential pkg-config clang libclang-dev libssl-dev libasound2 \
  git curl ca-certificates xz-utils

# The environment of the gates. A non-interactive SSH command does not read
# the PATH lines of ~/.bashrc, so the gate commands of test-all.sh read
# this file first.
step "Write $env_file"
cat >"$env_file" <<EOF
# Written by tools/vm/guest-setup.sh.
export PATH="$node_dir/bin:\$HOME/.cargo/bin:\$PATH"
EOF
grep -qxF ". $env_file" "$HOME/.profile" 2>/dev/null || echo ". $env_file" >>"$HOME/.profile"
# shellcheck source=/dev/null
. "$env_file"

# Node 22 (the version of the CI job), from nodejs.org, checked against
# the published SHA-256 sums.
step 'Install Node 22'
if ! node --version 2>/dev/null | grep -q '^v22\.'; then
  base=https://nodejs.org/dist/latest-v22.x
  sums=$(curl -fsSL "$base/SHASUMS256.txt")
  file=$(awk '$2 ~ /^node-v22\.[0-9.]+-linux-x64\.tar\.xz$/ { print $2 }' <<<"$sums")
  [[ -n $file ]] || { echo 'No Node 22 linux-x64 archive in SHASUMS256.txt' >&2; exit 1; }
  tmp=$(mktemp -d)
  curl -fsSL -o "$tmp/$file" "$base/$file"
  (cd "$tmp" && grep " $file\$" <<<"$sums" | sha256sum --check --quiet -)
  rm -rf "$node_dir"
  mkdir -p "$node_dir"
  tar -xJf "$tmp/$file" -C "$node_dir" --strip-components=1
  rm -rf "$tmp"
fi
node --version

# Rust stable with the components and the target of the CI job.
step 'Install Rust'
if ! command -v rustup >/dev/null; then
  curl -fsSL https://sh.rustup.rs | sh -s -- -y --no-modify-path --profile minimal
fi
rustup toolchain install stable --profile minimal \
  --component clippy,rustfmt,llvm-tools-preview --target wasm32-unknown-unknown
rustup default stable

# The cargo tools of the CI job (.github/actions/setup).
step 'Install the cargo tools'
for tool in cargo-deny wasm-pack cargo-llvm-cov; do
  command -v "$tool" >/dev/null || cargo install --locked "$tool"
done

step "Clone $repo_url to $checkout"
if [[ ! -d $checkout/.git ]]; then
  git clone "$repo_url" "$checkout"
else
  git -C "$checkout" fetch origin
fi
cd "$checkout"

step 'Install the web packages and the Playwright Chromium'
npm ci --prefix web
# --with-deps installs the system libraries of Chromium with sudo apt-get.
npx --prefix web playwright install --with-deps chromium

# The station embeds web/dist at compile time, so cargo xtask ci needs it.
step 'Build web/dist'
npm --prefix web run build

date -u +%Y-%m-%dT%H:%M:%SZ >"$marker"
step "Done. Gates: cd ~/oosst && cargo xtask ci && cargo xtask web && npm --prefix web run e2e"
