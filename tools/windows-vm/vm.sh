#!/usr/bin/env bash
# Windows test VMs for the windows-support change (design decision 8).
#
# Usage: tools/windows-vm/vm.sh <win10|win11> <create|install|run|ssh [command]>
#        tools/windows-vm/vm.sh <git-serve|setup-serve>
#
# create       Make the disk, the UEFI variables and (win11) the TPM state.
# install      Start the VM with the Windows ISO attached.
# run          Start the VM from its disk.
# ssh          Open a shell in the VM, or run a PowerShell command there.
# git-serve    Serve this repository read-only to the VMs at git://10.0.2.2/<name>.
# setup-serve  Serve guest-setup.ps1 and the SSH public key of the host to
#              the VMs at http://10.0.2.2:8000/.
#
# Environment (all optional):
#   OOSST_VM_DIR      VM files (default: $HOME/vms/oosst)
#   OOSST_VM_ISO_DIR  ISO folder (default: <repository>/windows_iso)
#   OOSST_VM_MEM      memory (default: 8G)
#   OOSST_VM_CPUS     virtual CPUs (default: 8)
#   OOSST_VM_DISK     disk size at create (default: 100G)
#   OOSST_VM_USB      USB devices to pass through, vendor:product, comma
#                     separated (default: 0c46:64ab, the test camera with
#                     its microphone). Empty: no passthrough.
#   OOSST_VM_NET      user (default) or none (for a local-account install)
#   OOSST_VM_DISPLAY  QEMU display (default: gtk). spice-app adds the
#                     shared clipboard (needs virt-viewer on the host).
#                     none starts the VM without a window (for agents).
#   OOSST_VM_USER     Windows user for ssh (default: test)
#   OOSST_VM_SSH_KEY  public key for setup-serve (default: ~/.ssh/id_ed25519.pub)
set -euo pipefail

repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
vm_dir=${OOSST_VM_DIR:-$HOME/vms/oosst}
iso_dir=${OOSST_VM_ISO_DIR:-$repo/windows_iso}
mem=${OOSST_VM_MEM:-8G}
cpus=${OOSST_VM_CPUS:-8}
disk_size=${OOSST_VM_DISK:-100G}
usb=${OOSST_VM_USB-0c46:64ab}
net=${OOSST_VM_NET:-user}
ovmf=/usr/share/OVMF

die() { echo "vm.sh: $*" >&2; exit 1; }

if [[ ${1:-} == git-serve ]]; then
  echo "Serving $repo at git://10.0.2.2/$(basename "$repo") (read-only). Stop with Ctrl-C."
  exec git daemon --reuseaddr --listen=127.0.0.1 --export-all \
    --base-path="$(dirname "$repo")" "$repo"
fi

if [[ ${1:-} == setup-serve ]]; then
  key=${OOSST_VM_SSH_KEY:-$HOME/.ssh/id_ed25519.pub}
  [[ -r $key ]] || die "no public key $key; make one with ssh-keygen -t ed25519 or set OOSST_VM_SSH_KEY"
  serve=${XDG_RUNTIME_DIR:-/tmp}/oosst-vm-setup-$(id -u)
  mkdir -p "$serve"
  cp "$repo/tools/windows-vm/guest-setup.ps1" "$serve/"
  # .txt, so that the server sends text/plain.
  cp "$key" "$serve/authorized_keys.txt"
  echo "Serving guest-setup.ps1 and $key at http://10.0.2.2:8000/. Stop with Ctrl-C."
  echo "In the VM (administrator PowerShell): irm http://10.0.2.2:8000/guest-setup.ps1 | iex"
  exec python3 -m http.server --bind 127.0.0.1 8000 --directory "$serve"
fi

os=${1:-}; action=${2:-}
case $os in
  win10)
    iso_glob='Win10*.iso'
    code=$ovmf/OVMF_CODE_4M.fd; vars_template=$ovmf/OVMF_VARS_4M.fd
    host_port=18080; ssh_port=12210 ;;
  win11)
    iso_glob='Windows11*.iso'
    # Windows 11 needs UEFI Secure Boot and a TPM 2.0.
    code=$ovmf/OVMF_CODE_4M.secboot.fd; vars_template=$ovmf/OVMF_VARS_4M.ms.fd
    host_port=18081; ssh_port=12211 ;;
  *) die "usage: vm.sh <win10|win11> <create|install|run|ssh> | vm.sh <git-serve|setup-serve>" ;;
esac
dir=$vm_dir/$os
disk=$dir/disk.qcow2
vars=$dir/OVMF_VARS.fd

create() {
  [[ -e $disk ]] && die "$disk exists; remove it first to start again"
  mkdir -p "$dir"
  qemu-img create -f qcow2 "$disk" "$disk_size"
  cp "$vars_template" "$vars"
  if [[ $os == win11 ]]; then mkdir -p "$dir/tpm"; fi
  echo "Created $dir. Next: vm.sh $os install"
}

start_tpm() {
  command -v swtpm >/dev/null || die "swtpm is missing: sudo apt install swtpm"
  # The AppArmor profile of swtpm on Ubuntu allows sockets in /tmp and
  # $HOME only, and a socket path has at most 107 bytes. So the socket is
  # in /tmp, not in $XDG_RUNTIME_DIR or $dir.
  local sock=/tmp/oosst-vm-$(id -u)-$os-swtpm.sock
  if pgrep -f -- "swtpm socket.*$sock" >/dev/null; then
    die "the $os VM runs already (swtpm serves $sock)"
  fi
  rm -f "$sock"
  swtpm socket --tpm2 --tpmstate dir="$dir/tpm" \
    --ctrl type=unixio,path="$sock" --daemon --terminate
  local wait
  for wait in 1 2 3 4 5 6 7 8 9 10; do
    [[ -S $sock ]] && break
    sleep 0.2
  done
  [[ -S $sock ]] || die "swtpm did not make $sock"
  tpm_args=(-chardev "socket,id=chrtpm,path=$sock"
            -tpmdev emulator,id=tpm0,chardev=chrtpm
            -device tpm-tis,tpmdev=tpm0)
}

usb_args() {
  local id vendor product
  IFS=',' read -ra ids <<<"$usb"
  for id in "${ids[@]}"; do
    [[ -z $id ]] && continue
    vendor=${id%%:*}; product=${id##*:}
    if ! lsusb -d "$id" >/dev/null 2>&1; then
      echo "vm.sh: USB device $id is not connected; the VM starts without it" >&2
      continue
    fi
    local node
    node=$(lsusb -d "$id" | head -1 | awk '{printf "/dev/bus/usb/%s/%s", $2, substr($4, 1, 3)}')
    if [[ ! -w $node ]]; then
      echo "vm.sh: no write access to $node ($id). Install tools/windows-vm/99-oosst-vm-usb.rules (see README.md)" >&2
    fi
    qemu_usb+=(-device "usb-host,bus=xhci.0,vendorid=0x$vendor,productid=0x$product")
  done
}

run_vm() {
  [[ -e $disk ]] || die "no disk; run: vm.sh $os create"
  local args=(-name "oosst-$os" -machine q35,accel=kvm,smm=on -cpu host
              -smp "$cpus" -m "$mem"
              -global driver=cfi.pflash01,property=secure,value=on
              -drive "if=pflash,format=raw,readonly=on,file=$code"
              -drive "if=pflash,format=raw,file=$vars"
              -device ahci,id=ahci
              -drive "file=$disk,if=none,id=disk0,format=qcow2,discard=unmap"
              # The disk boots first. An empty disk fails, so the
              # installer CD boots; after a setup reboot the disk boots.
              -device ide-hd,drive=disk0,bus=ahci.0,bootindex=0
              -device qemu-xhci,id=xhci -device usb-tablet,bus=xhci.0
              -vga std -display "${OOSST_VM_DISPLAY:-gtk}" -rtc base=localtime)
  if [[ $1 == install ]]; then
    local iso
    iso=$(find "$iso_dir" -maxdepth 1 -name "$iso_glob" | head -1)
    [[ -n $iso ]] || die "no $iso_glob in $iso_dir"
    args+=(-drive "file=$iso,media=cdrom,if=none,id=cd0,readonly=on"
           -device ide-cd,drive=cd0,bus=ahci.1,bootindex=1)
    echo "Installing from $iso. Press a key in the VM window when it asks to boot from CD."
  fi
  if [[ ${OOSST_VM_DISPLAY:-gtk} == spice-app ]]; then
    # Shared clipboard: the SPICE agent channel. The GTK display of the
    # Ubuntu QEMU has no clipboard support. The guest needs the SPICE guest
    # tools (README.md).
    args+=(-device virtio-serial-pci
           -chardev spicevmc,id=vdagent,name=vdagent
           -device virtserialport,chardev=vdagent,name=com.redhat.spice.0)
  fi
  if [[ $net == user ]]; then
    # The station UI of the VM (port 8080) is at http://127.0.0.1:$host_port
    # on the host, and its SSH server at 127.0.0.1:$ssh_port.
    args+=(-netdev "user,id=n0,hostfwd=tcp:127.0.0.1:$host_port-:8080,hostfwd=tcp:127.0.0.1:$ssh_port-:22"
           -device e1000e,netdev=n0)
  else
    args+=(-nic none)
  fi
  local tpm_args=()
  [[ $os == win11 ]] && start_tpm
  local qemu_usb=()
  [[ -n $usb ]] && usb_args
  exec qemu-system-x86_64 "${args[@]}" "${tpm_args[@]}" "${qemu_usb[@]}"
}

vm_ssh() {
  # The VM is a disposable test machine: accept its host key on the first
  # connection and keep the keys apart from ~/.ssh/known_hosts.
  mkdir -p "$vm_dir"
  exec ssh -p "$ssh_port" -o StrictHostKeyChecking=accept-new \
    -o UserKnownHostsFile="$vm_dir/known_hosts" \
    "${OOSST_VM_USER:-test}@127.0.0.1" "$@"
}

case $action in
  create) create ;;
  install) run_vm install ;;
  run) run_vm run ;;
  ssh) shift 2; vm_ssh "$@" ;;
  *) die "usage: vm.sh $os <create|install|run|ssh [command]>" ;;
esac
