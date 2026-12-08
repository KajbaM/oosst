#!/usr/bin/env bash
# Test VMs: Windows 10, Windows 11 (windows-support, design decision 8) and
# Ubuntu 22.04 (m9-hardening-release task 1.5). See README.md.
#
# Usage: tools/vm/vm.sh <win10|win11|ubuntu> <action> [arguments]
#        tools/vm/vm.sh <git-serve|setup-serve>
#
# create       Make the VM files. Windows: the disk, the UEFI variables and
#              (win11) the TPM state. Ubuntu: download the cloud image,
#              verify it, make the disk and the cloud-init seed.
# install      (Windows) Start the VM with the Windows ISO attached.
# run          Start the VM from its disk.
# setup        (Ubuntu) Run guest-setup.sh in the running VM over SSH.
#              The VM needs `vm.sh git-serve`.
# ssh          Open a shell in the VM, or run a command there (PowerShell
#              in Windows, bash in Ubuntu).
# wait-ssh [s] Wait at most s seconds (default 300) for the key login.
#              Exit status: 0 login works, 2 key login refused, 1 no answer.
# status       Show if the VM runs. Exit status 0 when it runs.
# stop         Shut down the VM with the ACPI power button. After
#              OOSST_VM_STOP_TIMEOUT seconds, stop QEMU.
# usb-add <vendor:product>  Connect a USB device of the host to the running
#              VM (QMP device_add), for example after an unplug test.
# usb-del <vendor:product>  Disconnect it from the VM (an unplug test).
# git-serve    Serve this repository read-only to the VMs at git://10.0.2.2/<name>.
# setup-serve  Serve guest-setup.ps1 and the SSH public key of the host to
#              the VMs at http://10.0.2.2:8000/.
#
# Environment (all optional):
#   OOSST_VM_DIR      VM files (default: $HOME/vms/oosst)
#   OOSST_VM_ISO_DIR  ISO folder (default: <repository>/windows_iso)
#   OOSST_VM_MEM      memory (default: 8G)
#   OOSST_VM_CPUS     virtual CPUs (default: 8)
#   OOSST_VM_DISK     disk size at create (default: 100G Windows, 60G Ubuntu)
#   OOSST_VM_USB      USB devices to pass through, vendor:product, comma
#                     separated (default Windows: 0c46:64ab and 32e6:9221,
#                     the test cameras with their microphones, when
#                     connected; default Ubuntu: none). Empty: no
#                     passthrough.
#   OOSST_VM_NET      user (default) or none (for a local-account install)
#   OOSST_VM_AUDIO    hda: add an Intel HD Audio card with an input and an
#                     output (no host sound), for the WASAPI checks without
#                     a USB microphone. Default: no sound card.
#   OOSST_VM_DISPLAY  QEMU display (default: gtk). spice-app adds the
#                     shared clipboard (needs virt-viewer on the host).
#                     none starts the VM without a window (for agents).
#   OOSST_VM_USER     user for ssh (default: test)
#   OOSST_VM_SSH_KEY  public key for setup-serve and the Ubuntu seed
#                     (default: ~/.ssh/id_ed25519.pub)
#   OOSST_VM_STOP_TIMEOUT  seconds that stop waits for the shutdown (default: 180)
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
repo=$(cd "$here/../.." && pwd)
vm_dir=${OOSST_VM_DIR:-$HOME/vms/oosst}
iso_dir=${OOSST_VM_ISO_DIR:-$repo/windows_iso}
mem=${OOSST_VM_MEM:-8G}
cpus=${OOSST_VM_CPUS:-8}
net=${OOSST_VM_NET:-user}
ssh_key=${OOSST_VM_SSH_KEY:-$HOME/.ssh/id_ed25519.pub}
ovmf=/usr/share/OVMF

die() { echo "vm.sh: $*" >&2; exit 1; }

if [[ ${1:-} == git-serve ]]; then
  # A worktree serves its main repository: the guests fetch `oosst`, and
  # the worktree shares its commits and branches with it.
  served=$(dirname "$(git -C "$repo" rev-parse --path-format=absolute --git-common-dir)")
  echo "Serving $served at git://10.0.2.2/$(basename "$served") (read-only). Stop with Ctrl-C."
  exec git daemon --reuseaddr --listen=127.0.0.1 --export-all \
    --base-path="$(dirname "$served")" "$served"
fi

if [[ ${1:-} == setup-serve ]]; then
  [[ -r $ssh_key ]] || die "no public key $ssh_key; make one with ssh-keygen -t ed25519 or set OOSST_VM_SSH_KEY"
  serve=${XDG_RUNTIME_DIR:-/tmp}/oosst-vm-setup-$(id -u)
  mkdir -p "$serve"
  cp "$here/guest-setup.ps1" "$serve/"
  # .txt, so that the server sends text/plain.
  cp "$ssh_key" "$serve/authorized_keys.txt"
  echo "Serving guest-setup.ps1 and $ssh_key at http://10.0.2.2:8000/. Stop with Ctrl-C."
  echo "In the VM (administrator PowerShell): irm http://10.0.2.2:8000/guest-setup.ps1 | iex"
  exec python3 -m http.server --bind 127.0.0.1 8000 --directory "$serve"
fi

usage="usage: vm.sh <win10|win11|ubuntu> <create|install|run|setup|ssh|wait-ssh|status|stop> | vm.sh <git-serve|setup-serve>"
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
  ubuntu)
    host_port=18082; ssh_port=12222 ;;
  *) die "$usage" ;;
esac
if [[ $os == ubuntu ]]; then
  # The simulator is enough for the Ubuntu gates.
  usb=${OOSST_VM_USB-}
  disk_size=${OOSST_VM_DISK:-60G}
else
  usb=${OOSST_VM_USB-0c46:64ab,32e6:9221}
  disk_size=${OOSST_VM_DISK:-100G}
fi
dir=$vm_dir/$os
disk=$dir/disk.qcow2
vars=$dir/OVMF_VARS.fd
seed=$dir/seed.img
# QMP socket for `stop`. A socket path has at most 107 bytes.
qmp_sock=$dir/qmp.sock
known_hosts=$vm_dir/known_hosts

# The PID of the QEMU process of this VM, or nothing.
vm_pid() {
  pgrep -f -- "^qemu-system-x86_64 -name oosst-$os( |\$)" | head -1 || true
}

forget_host_key() {
  [[ -e $known_hosts ]] && ssh-keygen -R "[127.0.0.1]:$ssh_port" -f "$known_hosts" >/dev/null 2>&1
  return 0
}

create_windows() {
  mkdir -p "$dir"
  qemu-img create -f qcow2 "$disk" "$disk_size"
  cp "$vars_template" "$vars"
  if [[ $os == win11 ]]; then mkdir -p "$dir/tpm"; fi
  echo "Created $dir. Next: vm.sh $os install"
}

# Ubuntu 22.04 LTS (the version of the CI runner), official cloud image.
ubuntu_url=https://cloud-images.ubuntu.com/jammy/current
ubuntu_image=jammy-server-cloudimg-amd64.img

fetch_ubuntu_image() {
  local images=$vm_dir/images sums
  mkdir -p "$images"
  sums=$images/SHA256SUMS
  if curl -fsSL -o "$sums.new" "$ubuntu_url/SHA256SUMS" &&
     curl -fsSL -o "$sums.gpg.new" "$ubuntu_url/SHA256SUMS.gpg"; then
    mv "$sums.new" "$sums"; mv "$sums.gpg.new" "$sums.gpg"
  else
    rm -f "$sums.new" "$sums.gpg.new"
    [[ -e $sums ]] || die "cannot download $ubuntu_url/SHA256SUMS"
    echo "vm.sh: no network; using the saved $sums" >&2
  fi
  # The signature check needs the keyring of the ubuntu-cloudimage-keyring
  # package. The SHA-256 check below always runs.
  local keyring=/usr/share/keyrings/ubuntu-cloudimage-keyring.gpg
  if [[ -r $keyring && -e $sums.gpg ]] && command -v gpgv >/dev/null; then
    gpgv --keyring "$keyring" "$sums.gpg" "$sums" 2>/dev/null ||
      die "the signature of $sums is not valid"
    echo "SHA256SUMS: good signature (Ubuntu cloud image key)."
  else
    echo "vm.sh: $keyring or gpgv is missing; the SHA256SUMS signature is not checked" >&2
  fi
  local expected
  expected=$(awk -v f="*$ubuntu_image" '$2 == f { print $1 }' "$sums")
  [[ -n $expected ]] || die "$ubuntu_image is not in $sums"
  image=$images/$ubuntu_image
  if [[ -e $image ]] && echo "$expected  $image" | sha256sum --check --quiet - 2>/dev/null; then
    echo "Using $image (SHA-256 OK)."
    return
  fi
  echo "Downloading $ubuntu_url/$ubuntu_image ..."
  curl -fL --retry 3 -o "$image.part" "$ubuntu_url/$ubuntu_image"
  echo "$expected  $image.part" | sha256sum --check --quiet - ||
    { rm -f "$image.part"; die "the SHA-256 of $ubuntu_image does not agree with $sums"; }
  mv "$image.part" "$image"
  echo "Downloaded $image (SHA-256 OK)."
}

# The cloud-init NoCloud seed: a FAT disk with the label cidata. qemu-img
# makes it from a folder (the vvfat driver), so the host needs no ISO tool.
make_seed() {
  [[ -r $ssh_key ]] || die "no public key $ssh_key; make one with ssh-keygen -t ed25519 or set OOSST_VM_SSH_KEY"
  local src=$dir/seed
  rm -rf "$src"; mkdir -p "$src"
  cat >"$src/meta-data" <<EOF
instance-id: oosst-ubuntu-$(date +%Y%m%d%H%M%S)
local-hostname: oosst-ubuntu
EOF
  # Key login only. The user test has sudo without a password, so the
  # setup script and the Playwright dependencies install without a prompt.
  cat >"$src/user-data" <<EOF
#cloud-config
users:
  - name: ${OOSST_VM_USER:-test}
    gecos: OOSST test
    groups: [adm, sudo, audio, video]
    shell: /bin/bash
    sudo: "ALL=(ALL) NOPASSWD:ALL"
    lock_passwd: true
    ssh_authorized_keys:
      - '$(sed "s/'/''/g" "$ssh_key")'
ssh_pwauth: false
disable_root: true
EOF
  rm -f "$seed"
  qemu-img convert -O raw \
    "json:{\"driver\":\"vvfat\",\"dir\":\"$src\",\"label\":\"cidata\",\"floppy\":true,\"fat-type\":12}" \
    "$seed"
}

create_ubuntu() {
  local image
  fetch_ubuntu_image
  mkdir -p "$dir"
  qemu-img convert -O qcow2 "$image" "$disk"
  # cloud-init grows the root partition to the new size at the first boot.
  qemu-img resize -q "$disk" "$disk_size"
  make_seed
  echo "Created $dir ($disk_size disk, user ${OOSST_VM_USER:-test}, key $ssh_key)."
  echo "Next: tools/vm/test-all.sh --vm ubuntu (it runs guest-setup.sh on the first run)."
}

create() {
  [[ -e $disk ]] && die "$disk exists; remove $dir to start again"
  forget_host_key
  if [[ $os == ubuntu ]]; then create_ubuntu; else create_windows; fi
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
      echo "vm.sh: no write access to $node ($id). Install tools/vm/70-oosst-vm-usb.rules (see README.md)" >&2
    fi
    qemu_usb+=(-device "usb-host,bus=xhci.0,id=usb-$vendor$product,vendorid=0x$vendor,productid=0x$product")
  done
}

run_vm() {
  [[ -e $disk ]] || die "no disk; run: vm.sh $os create"
  local pid
  pid=$(vm_pid)
  [[ -z $pid ]] || die "the $os VM runs already (PID $pid)"
  local args=(-name "oosst-$os" -cpu host -smp "$cpus" -m "$mem"
              -qmp "unix:$qmp_sock,server=on,wait=off"
              -device qemu-xhci,id=xhci -device usb-tablet,bus=xhci.0
              -vga std -display "${OOSST_VM_DISPLAY:-gtk}")
  local nic=e1000e
  if [[ $os == ubuntu ]]; then
    [[ -e $seed ]] || die "no $seed; remove $dir and run: vm.sh ubuntu create"
    [[ $1 == install ]] && die "the Ubuntu VM has no install step; run: vm.sh ubuntu run"
    # SeaBIOS boots the cloud image. Virtio disk and network.
    args+=(-machine q35,accel=kvm
           -drive "file=$disk,if=none,id=disk0,format=qcow2,discard=unmap"
           -device virtio-blk-pci,drive=disk0,bootindex=0
           -drive "file=$seed,if=none,id=seed,format=raw,readonly=on"
           -device virtio-blk-pci,drive=seed)
    nic=virtio-net-pci
  else
    args+=(-machine q35,accel=kvm,smm=on
           -global driver=cfi.pflash01,property=secure,value=on
           -drive "if=pflash,format=raw,readonly=on,file=$code"
           -drive "if=pflash,format=raw,file=$vars"
           -device ahci,id=ahci
           -drive "file=$disk,if=none,id=disk0,format=qcow2,discard=unmap"
           # The disk boots first. An empty disk fails, so the
           # installer CD boots; after a setup reboot the disk boots.
           -device ide-hd,drive=disk0,bus=ahci.0,bootindex=0
           -rtc base=localtime)
  fi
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
           -device "$nic,netdev=n0")
  else
    args+=(-nic none)
  fi
  local tpm_args=()
  [[ $os == win11 ]] && start_tpm
  local qemu_usb=()
  [[ -n $usb ]] && usb_args
  if [[ ${OOSST_VM_AUDIO:-} == hda ]]; then
    # The guest sees "Line In" and "Speakers (High Definition Audio
    # Device)". The input gives silence.
    args+=(-audiodev none,id=snd0 -device ich9-intel-hda
           -device hda-duplex,audiodev=snd0)
  fi
  exec qemu-system-x86_64 "${args[@]}" "${tpm_args[@]}" "${qemu_usb[@]}"
}

ssh_args() {
  # The VM is a disposable test machine: accept its host key on the first
  # connection and keep the keys apart from ~/.ssh/known_hosts.
  mkdir -p "$vm_dir"
  ssh_opts=(-p "$ssh_port" -o StrictHostKeyChecking=accept-new
            -o UserKnownHostsFile="$known_hosts"
            -o ServerAliveInterval=30 -o ServerAliveCountMax=10)
  # Without a terminal (an agent or a script), never wait for a password.
  [[ -t 0 ]] || ssh_opts+=(-o BatchMode=yes)
  login=${OOSST_VM_USER:-test}@127.0.0.1
}

vm_ssh() {
  ssh_args
  exec ssh "${ssh_opts[@]}" "$login" "$@"
}

wait_ssh() {
  local timeout=${1:-300} start=$SECONDS denied=0 out=''
  ssh_args
  while (( SECONDS - start < timeout )); do
    if out=$(ssh "${ssh_opts[@]}" -o BatchMode=yes -o ConnectTimeout=10 "$login" exit 0 2>&1 </dev/null); then
      return 0
    fi
    if [[ $out == *'Permission denied'* ]]; then
      denied=$((denied + 1))
      # Ubuntu: cloud-init adds the key during the first boot, so wait.
      # Windows: sshd refuses the key until guest-setup.ps1 has run.
      if [[ $os != ubuntu ]] && (( denied >= 3 )); then break; fi
    fi
    sleep 5
  done
  if (( denied > 0 )); then
    echo "vm.sh: the $os VM refuses the key login of $login: ${out##*$'\n'}" >&2
    return 2
  fi
  echo "vm.sh: no SSH login to the $os VM in $timeout s: ${out##*$'\n'}" >&2
  return 1
}

# Send one QMP command to the QEMU of this VM. The optional second
# argument is the JSON object of the command arguments.
qmp() {
  python3 - "$qmp_sock" "$1" "${2:-}" <<'EOF'
import json, socket, sys
s = socket.socket(socket.AF_UNIX)
s.settimeout(10)
s.connect(sys.argv[1])
f = s.makefile('rw')
f.readline()  # greeting
arguments = json.loads(sys.argv[3]) if sys.argv[3] else None
for command in ('qmp_capabilities', sys.argv[2]):
    message = {'execute': command}
    if command != 'qmp_capabilities' and arguments is not None:
        message['arguments'] = arguments
    f.write(json.dumps(message) + '\n')
    f.flush()
    while True:
        line = f.readline()
        if not line:
            sys.exit(0)  # QEMU stopped (after quit)
        reply = json.loads(line)
        if 'return' in reply or 'error' in reply:
            break
    if 'error' in reply:
        sys.exit(reply['error'].get('desc', 'QMP error'))
EOF
}

wait_exit() {
  local pid=$1 timeout=$2 start=$SECONDS
  while kill -0 "$pid" 2>/dev/null; do
    (( SECONDS - start >= timeout )) && return 1
    sleep 2
  done
  return 0
}

stop_vm() {
  local pid timeout=${OOSST_VM_STOP_TIMEOUT:-180}
  pid=$(vm_pid)
  if [[ -z $pid ]]; then echo "The $os VM does not run."; return 0; fi
  [[ -S $qmp_sock ]] || die "the $os VM (PID $pid) has no QMP socket $qmp_sock; it was started by an older vm.sh. Shut it down in the guest."
  echo "Shutting down the $os VM (PID $pid, ACPI power button) ..."
  qmp system_powerdown || true
  if wait_exit "$pid" "$timeout"; then echo "The $os VM stopped."; return 0; fi
  echo "vm.sh: the $os VM did not shut down in $timeout s; stopping QEMU" >&2
  qmp quit || true
  wait_exit "$pid" 20 || kill "$pid"
}

# usb-add and usb-del: the QMP id is usb-<vendor><product>.
usb_hotplug() {
  local action=$1 id=${2:-}
  [[ $id =~ ^([0-9a-fA-F]{4}):([0-9a-fA-F]{4})$ ]] || die "usage: vm.sh $os $action <vendor:product>"
  local vendor=${BASH_REMATCH[1]} product=${BASH_REMATCH[2]}
  [[ -n $(vm_pid) ]] || die "the $os VM does not run"
  if [[ $action == usb-del ]]; then
    qmp device_del "{\"id\": \"usb-$vendor$product\"}"
    echo "Disconnected $id from the $os VM."
    return
  fi
  lsusb -d "$id" >/dev/null 2>&1 || die "USB device $id is not connected to the host"
  qmp device_add "{\"driver\": \"usb-host\", \"bus\": \"xhci.0\", \"id\": \"usb-$vendor$product\", \"vendorid\": $((16#$vendor)), \"productid\": $((16#$product))}"
  echo "Connected $id to the $os VM."
}

setup_ubuntu() {
  [[ $os == ubuntu ]] || die "setup is for the Ubuntu VM. Windows: see README.md (guest-setup.ps1)."
  [[ -n $(vm_pid) ]] || die "the ubuntu VM does not run; start it with: OOSST_VM_DISPLAY=none vm.sh ubuntu run &"
  ssh_args
  # Copy the script first. With `bash -s`, a command of the script that
  # reads stdin (apt-get, sudo) would read the rest of the script.
  ssh "${ssh_opts[@]}" "$login" 'cat > ~/guest-setup.sh' <"$here/guest-setup.sh"
  ssh "${ssh_opts[@]}" "$login" 'bash ~/guest-setup.sh' </dev/null
}

case $action in
  create) create ;;
  install) run_vm install ;;
  run) run_vm run ;;
  setup) setup_ubuntu ;;
  ssh) shift 2; vm_ssh "$@" ;;
  wait-ssh) wait_ssh "${3:-300}" ;;
  status)
    pid=$(vm_pid)
    if [[ -n $pid ]]; then echo "The $os VM runs (PID $pid)."; else echo "The $os VM does not run."; exit 1; fi ;;
  stop) stop_vm ;;
  usb-add|usb-del) usb_hotplug "$action" "${3:-}" ;;
  *) die "$usage" ;;
esac
