#!/usr/bin/env bash
# One command for the native gates and the same gates in the test VMs
# (m9-hardening-release task 1.5). See README.md, section "Run all gates".
#
# Usage: tools/vm/test-all.sh [--native] [--vm <list>] [--gates <list>]
#                             [--setup] [--keep-running]
#
# Without --native and --vm, the command runs the native gates and the
# gates in each VM that has a disk.
#   --native        Run the gates on this host (the working tree).
#   --vm <list>     Run the gates in these VMs (the host HEAD commit):
#                   win10, win11, ubuntu, comma separated, or all (each VM
#                   that has a disk).
#   --gates <list>  The gates, comma separated: build, ci, web, e2e
#                   (default: all four). ci, web and e2e need build.
#   --setup         Run guest-setup.sh in the Ubuntu VM also when the VM
#                   is set up already.
#   --keep-running  Do not stop the VMs that this command started.
#
# For each VM the command starts the VM without a window (if it does not
# run), starts `vm.sh git-serve` (if no server answers), waits for the SSH
# key login, checks out the host HEAD commit in the guest, runs the gates
# over SSH and stops the VM again (only if this command started it).
# Each gate writes a log file under target/vm-gates/<run>/<platform>/.
#
# Exit status: 0 all gates pass; 1 a gate failed or timed out; 2 no gate
# failed, but a platform did not run (no disk, no SSH login, no start).
#
# Environment (all optional):
#   OOSST_GATE_TIMEOUT      seconds for each gate (default: 5400)
#   OOSST_VM_BOOT_TIMEOUT   seconds to wait for the SSH login (default: 600)
#   OOSST_VM_GATES_DIR      log folder (default: <repository>/target/vm-gates)
#   OOSST_VM_USB            USB passthrough for the VMs that this command
#                           starts (default here: none)
#   and the variables of vm.sh.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
repo=$(cd "$here/../.." && pwd)
vm=$here/vm.sh
vm_dir=${OOSST_VM_DIR:-$HOME/vms/oosst}
gate_timeout=${OOSST_GATE_TIMEOUT:-5400}
boot_timeout=${OOSST_VM_BOOT_TIMEOUT:-600}
out_dir=${OOSST_VM_GATES_DIR:-$repo/target/vm-gates}
# The gates do not need the USB camera. Do not take it from the host.
export OOSST_VM_USB=${OOSST_VM_USB-}
# Node 22 of AGENTS.md, if the default node is older.
[[ -d $HOME/.local/opt/node22/bin ]] && export PATH=$HOME/.local/opt/node22/bin:$PATH

all_gates=(build ci web e2e)
known_vms=(win10 win11 ubuntu)

die() { echo "test-all.sh: $*" >&2; exit 2; }
usage() { sed -n '2,/^set -euo/p' "${BASH_SOURCE[0]}" | sed '$d; s/^# \{0,1\}//'; }

native=0; vms_arg=''; gates_arg=''; force_setup=0; keep=0
while (( $# )); do
  case $1 in
    --native) native=1 ;;
    --vm) vms_arg=${2:?--vm needs a list}; shift ;;
    --vm=*) vms_arg=${1#--vm=} ;;
    --gates) gates_arg=${2:?--gates needs a list}; shift ;;
    --gates=*) gates_arg=${1#--gates=} ;;
    --setup) force_setup=1 ;;
    --keep-running) keep=1 ;;
    -h|--help) usage; exit 0 ;;
    *) die "unknown argument $1 (see --help)" ;;
  esac
  shift
done

has_disk() { [[ -e $vm_dir/$1/disk.qcow2 ]]; }
in_list() { local x=$1; shift; local y; for y in "$@"; do [[ $x == "$y" ]] && return 0; done; return 1; }

# The platforms.
platforms=()
if [[ -z $vms_arg && $native == 0 ]]; then native=1; vms_arg=all; fi
(( native )) && platforms+=(native)
if [[ -n $vms_arg ]]; then
  IFS=',' read -ra req <<<"$vms_arg"
  for os in "${req[@]}"; do
    if [[ $os == all ]]; then
      for k in "${known_vms[@]}"; do
        has_disk "$k" && ! in_list "$k" "${platforms[@]}" && platforms+=("$k")
      done
    elif in_list "$os" "${known_vms[@]}"; then
      in_list "$os" "${platforms[@]}" || platforms+=("$os")
    else
      die "unknown VM $os (win10, win11, ubuntu or all)"
    fi
  done
fi
(( ${#platforms[@]} )) || die "no platform to test (no VM has a disk in $vm_dir)"

# The gates.
gates=()
if [[ -z $gates_arg ]]; then
  gates=("${all_gates[@]}")
else
  IFS=',' read -ra req <<<"$gates_arg"
  for g in "${all_gates[@]}"; do in_list "$g" "${req[@]}" && gates+=("$g"); done
  for g in "${req[@]}"; do in_list "$g" "${all_gates[@]}" || die "unknown gate $g (build, ci, web, e2e)"; done
fi

# One run at a time: the runs share the VMs, the ports and target/.
mkdir -p "$vm_dir" "$out_dir"
exec 9>"$vm_dir/test-all.lock"
flock -n 9 || die "another test-all.sh run is active ($vm_dir/test-all.lock)"

run_id=$(date +%Y%m%d-%H%M%S)
run_dir=$out_dir/$run_id
mkdir -p "$run_dir"
head_sha=$(git -C "$repo" rev-parse HEAD)
dirty=''
if [[ -n $(git -C "$repo" status --porcelain --untracked-files=no) ]]; then
  dirty=yes
fi

declare -A result=() note=()
rows=()
add_row() { in_list "$1" "${rows[@]}" || rows+=("$1"); }
fmt_time() { printf '%dm%02ds' $(($1 / 60)) $(($1 % 60)); }
say() { printf '[%s] %s\n' "$(date +%H:%M:%S)" "$*"; }

# run_gate <platform> <gate> <command...>: run one gate, keep its status.
run_gate() {
  local platform=$1 gate=$2; shift 2
  local log=$run_dir/$platform/$gate.log start=$SECONDS rc=0 status
  mkdir -p "$run_dir/$platform"
  add_row "$gate"
  say "$platform: $gate ..."
  timeout -k 60 "$gate_timeout" "$@" >"$log" 2>&1 </dev/null || rc=$?
  case $rc in
    0) status=pass ;;
    124|137) status=timeout ;;
    *) status=FAIL ;;
  esac
  result[$platform:$gate]="$status $(fmt_time $((SECONDS - start)))"
  say "$platform: $gate ${result[$platform:$gate]} (exit $rc, $log)"
  [[ $status == pass ]]
}

skip_rest() {  # skip_rest <platform> <gates...>
  local platform=$1 g; shift
  for g in "$@"; do
    add_row "$g"
    [[ -n ${result[$platform:$g]:-} ]] || result[$platform:$g]=skip
  done
}

# run_gates <platform> <runner> <command prefix> <build> <ci> <web> <e2e>
run_gates() {
  local platform=$1 runner=$2 prefix=$3; shift 3
  local -A cmd=([build]=$1 [ci]=$2 [web]=$3 [e2e]=$4)
  local g
  for g in "${gates[@]}"; do
    if [[ $g != build ]] && in_list build "${gates[@]}" && [[ ${result[$platform:build]%% *} != pass ]]; then
      skip_rest "$platform" "$g"
      continue
    fi
    if [[ $runner == native ]]; then
      run_gate "$platform" "$g" bash -c "cd \"\$1\" && $prefix${cmd[$g]}" bash "$repo" || true
    else
      run_gate "$platform" "$g" "$vm" "$runner" ssh "$prefix${cmd[$g]}" || true
    fi
  done
}

# Native gates on the working tree. No npm ci: other sessions can use
# web/node_modules of this checkout.
native_gates() {
  local e2e_env=''
  if (exec 3<>/dev/tcp/127.0.0.1/"${OOSST_E2E_PORT:-18080}") 2>/dev/null; then
    # The port is in use (for example the forward of the win10 VM).
    local port
    port=$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
    e2e_env="OOSST_E2E_PORT=$port "
    note[native]="e2e on port $port (port ${OOSST_E2E_PORT:-18080} is in use)"
  fi
  run_gates native native '' \
    'npm --prefix web run build' \
    'cargo xtask ci' \
    'cargo xtask web' \
    "npx --prefix web playwright install chromium && cargo build -p oosst-station && ${e2e_env}npm --prefix web run e2e"
}

ubuntu_prefix='. ~/.oosst-env && cd ~/oosst && '
# PowerShell 5.1 has no &&: Check stops at the first program that fails.
# The Windows OpenSSH server gives the command to powershell.exe -c, so the
# command has no double quotes. The machine and user PATH and LIBCLANG_PATH
# are read again, because sshd can have an older environment.
windows_prefix=$(cat <<'EOF'
function Check { if ($LASTEXITCODE) { exit $LASTEXITCODE } };
$env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User') + ';' + $env:USERPROFILE + '\.cargo\bin';
if (-not $env:LIBCLANG_PATH) { $env:LIBCLANG_PATH = 'C:\Program Files\LLVM\bin' };
Set-Location -ErrorAction Stop C:\oosst;
EOF
)
windows_prefix="${windows_prefix//$'\n'/ } "

vm_gates() {
  local os=$1
  if [[ $os == ubuntu ]]; then
    run_gate "$os" update "$vm" "$os" ssh \
      "${ubuntu_prefix}git fetch --quiet origin && git checkout --quiet --force --detach $head_sha && git log -1 --oneline" ||
      { skip_rest "$os" "${gates[@]}"; return; }
    run_gates "$os" "$os" "$ubuntu_prefix" \
      'npm ci --prefix web && npm --prefix web run build' \
      'cargo xtask ci' \
      'cargo xtask web' \
      'npx --prefix web playwright install chromium && cargo build -p oosst-station && npm --prefix web run e2e'
  else
    run_gate "$os" update "$vm" "$os" ssh \
      "${windows_prefix}git fetch --quiet origin; Check; git checkout --quiet --force --detach $head_sha; Check; git log -1 --oneline; Check" ||
      { skip_rest "$os" "${gates[@]}"; return; }
    run_gates "$os" "$os" "$windows_prefix" \
      'npm ci --prefix web; Check; npm --prefix web run build; Check' \
      'cargo xtask ci; Check' \
      'cargo xtask web; Check' \
      'npx --prefix web playwright install chromium; Check; cargo build -p oosst-station; Check; npm --prefix web run e2e; Check'
  fi
}

started=()
git_pid=''
stop_vm() {
  local os=$1
  say "$os: stop the VM (started by this run) ..."
  "$vm" "$os" stop >>"$run_dir/$os/vm.log" 2>&1 || say "$os: stop failed, see $run_dir/$os/vm.log"
}
cleanup() {
  local os
  for os in "${started[@]}"; do
    if (( keep )); then say "$os: the VM keeps running (--keep-running)"; else stop_vm "$os"; fi
  done
  started=()
  if [[ -n $git_pid ]]; then kill "$git_pid" 2>/dev/null || true; git_pid=''; fi
}
trap cleanup EXIT
trap 'exit 130' INT TERM

# A worktree serves its main repository (vm.sh git-serve).
served_name=$(basename "$(dirname "$(git -C "$repo" rev-parse --path-format=absolute --git-common-dir)")")
git_served() { timeout 10 git ls-remote --heads "git://127.0.0.1/$served_name" >/dev/null 2>&1; }

ensure_git_serve() {
  git_served && return 0
  say "start vm.sh git-serve"
  "$vm" git-serve >"$run_dir/git-serve.log" 2>&1 </dev/null 9>&- &
  git_pid=$!
  local i
  for i in $(seq 1 20); do git_served && return 0; sleep 0.5; done
  return 1
}

vm_platform() {
  local os=$1 pid rc
  mkdir -p "$run_dir/$os"
  if ! has_disk "$os"; then
    note[$os]="not created (no $vm_dir/$os/disk.qcow2)"
    skip_rest "$os" update "${gates[@]}"; return
  fi
  if ! ensure_git_serve; then
    note[$os]="git-serve does not answer (see $run_dir/git-serve.log)"
    skip_rest "$os" update "${gates[@]}"; return
  fi
  if "$vm" "$os" status >/dev/null; then
    say "$os: the VM runs already; it keeps running after the gates"
  else
    say "$os: start the VM without a window"
    # setsid: Ctrl-C on this command does not stop QEMU without a shutdown.
    # 9>&-: QEMU does not keep the lock of this run.
    OOSST_VM_DISPLAY=none setsid "$vm" "$os" run >"$run_dir/$os/qemu.log" 2>&1 </dev/null 9>&- &
    sleep 3
    if ! "$vm" "$os" status >/dev/null; then
      note[$os]="the VM did not start (see $run_dir/$os/qemu.log)"
      skip_rest "$os" update "${gates[@]}"; return
    fi
    started+=("$os")
  fi
  say "$os: wait for the SSH key login (at most $boot_timeout s)"
  rc=0
  "$vm" "$os" wait-ssh "$boot_timeout" >>"$run_dir/$os/vm.log" 2>&1 || rc=$?
  if (( rc != 0 )); then
    if (( rc == 2 )) && [[ $os != ubuntu ]]; then
      note[$os]="ssh not set up: the VM refuses the key login. Run guest-setup.ps1 again with vm.sh setup-serve (README.md)"
    elif (( rc == 2 )); then
      note[$os]="ssh not set up: the VM refuses the key login (see $run_dir/$os/vm.log)"
    else
      note[$os]="ssh not set up: no SSH login in $boot_timeout s (see $run_dir/$os/vm.log)"
    fi
    say "$os: ${note[$os]}"
    skip_rest "$os" update "${gates[@]}"
  else
    if [[ $os == ubuntu ]]; then
      if (( force_setup )) || ! "$vm" "$os" ssh 'test -f ~/.oosst-guest-setup' </dev/null 2>/dev/null; then
        run_gate "$os" setup "$vm" "$os" setup ||
          { skip_rest "$os" update "${gates[@]}"; note[$os]='guest-setup.sh failed'; }
      fi
    fi
    [[ ${result[$os:setup]:-pass} == pass* ]] && vm_gates "$os"
  fi
  if in_list "$os" "${started[@]}" && (( ! keep )); then
    stop_vm "$os"
    local rest=() s
    for s in "${started[@]}"; do [[ $s == "$os" ]] || rest+=("$s"); done
    started=("${rest[@]}")
  fi
}

say "run $run_id: platforms ${platforms[*]}; gates ${gates[*]}; logs $run_dir"
if [[ -n $dirty && ${platforms[*]} != native ]]; then
  say "note: the working tree has uncommitted changes. The native gates test them; the VMs test commit ${head_sha:0:12} only."
fi
for p in "${platforms[@]}"; do
  if [[ $p == native ]]; then native_gates; else vm_platform "$p"; fi
done
cleanup

# The summary: gate x platform.
summary() {
  local p g row cell
  echo "OOSST gates, run $run_id, commit ${head_sha:0:12}${dirty:+ (native: with uncommitted changes)}"
  printf '%-8s' gate
  for p in "${platforms[@]}"; do printf '  %-14s' "$p"; done
  echo
  for g in setup update build ci web e2e; do
    in_list "$g" "${rows[@]}" || continue
    printf '%-8s' "$g"
    for p in "${platforms[@]}"; do
      cell=${result[$p:$g]:--}
      printf '  %-14s' "$cell"
    done
    echo
  done
  for p in "${platforms[@]}"; do
    [[ -n ${note[$p]:-} ]] && echo "note $p: ${note[$p]}"
  done
  for p in "${platforms[@]}"; do
    for g in setup update build ci web e2e; do
      cell=${result[$p:$g]:-}
      [[ $cell == FAIL* || $cell == timeout* ]] && echo "log $p/$g: $run_dir/$p/$g.log"
    done
  done
  echo "logs: $run_dir"
}
{
  for p in "${platforms[@]}"; do
    for g in setup update build ci web e2e; do
      [[ -n ${result[$p:$g]:-} ]] && printf '%s\t%s\t%s\t%s\n' "$p" "$g" "${result[$p:$g]}" "$run_dir/$p/$g.log"
    done
  done
} >"$run_dir/results.tsv"
echo
summary | tee "$run_dir/summary.txt"

status=0
for p in "${platforms[@]}"; do
  [[ -n ${note[$p]:-} && $p != native ]] && status=2
done
for key in "${!result[@]}"; do
  [[ ${result[$key]} == FAIL* || ${result[$key]} == timeout* ]] && status=1
done
exit $status
