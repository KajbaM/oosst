# Test VMs

Three QEMU/KVM virtual machines:

- Windows 10 22H2 and Windows 11, for the `windows-support` change (design decision 8). Use them to build and test OOSST on Windows before a CI run.
- Ubuntu 22.04 LTS, the version of the CI runner (`m9-hardening-release` task 1.5). Use it to run the gates on a clean Linux before a CI run.

`test-all.sh` runs the gates on the host and in the VMs with one command (see "Run all gates").

Timing results in a VM are not valid for NFR-LAT or NFR-PERF. The release checklist runs on real PCs.

## Run all gates

One command runs the gates on the host and in each VM that has a disk, and prints a summary:

```
tools/vm/test-all.sh
```

The gates are these gates of CI (`.github/workflows/ci.yml`), in this order. The coverage gate, `npm audit` and the viewing tests on Firefox and WebKit run only in CI.

| Gate | Command |
|---|---|
| `build` | `npm --prefix web run build` (in a VM: `npm ci --prefix web` first) |
| `ci` | `cargo xtask ci` |
| `web` | `cargo xtask web` |
| `e2e` | `npx --prefix web playwright install chromium`, `cargo build -p oosst-station`, `npm --prefix web run e2e` |

If `build` fails, the command skips the other gates of that platform.

Options:

- `--native`: run the gates on the host only. The host gates test the working tree.
- `--vm <list>`: run the gates in these VMs only: `win10`, `win11`, `ubuntu`, comma separated, or `all` (each VM that has a disk). The VMs test the HEAD commit of the host. Use `--native --vm ubuntu` for the two together.
- `--gates <list>`: run these gates only, for example `--gates build,web`. `ci`, `web` and `e2e` need `build`.
- `--setup`: run `guest-setup.sh` in the Ubuntu VM also when the VM is set up already.
- `--keep-running`: do not stop the VMs that the command started.

For each VM, the command does these steps:

1. It starts `vm.sh git-serve` if no server answers at `git://127.0.0.1/oosst`.
2. It starts the VM without a window, if the VM does not run. It does not pass USB devices through (set `OOSST_VM_USB` to change this).
3. It waits for the SSH key login (at most `OOSST_VM_BOOT_TIMEOUT` seconds, default 600).
4. Ubuntu only: it runs `guest-setup.sh` if the VM is not set up (step `setup`).
5. It checks out the HEAD commit of the host in the guest (step `update`).
6. It runs the gates through `vm.sh <os> ssh`.
7. It stops the VM, but only if the command started it. A VM that ran before keeps running.

The summary shows one row for each gate and one column for each platform: `pass`, `FAIL`, `timeout` or `skip`, with the time. A note under the table tells why a platform did not run, for example `ssh not set up`. Each gate writes a log file: `target/vm-gates/<run>/<platform>/<gate>.log`. The run folder also has `summary.txt` and `results.tsv` (platform, gate, status, time, log). The folder of a VM also has `qemu.log` (the QEMU output) and `vm.log` (the SSH wait and the shutdown).

Exit status: 0 when all gates pass, 1 when a gate fails or times out, 2 when no gate fails but a platform did not run.

Notes:

- The guests get the committed state only. Commit your change before a VM run. The command tells you when the working tree has uncommitted changes.
- From a `git worktree`, `vm.sh git-serve` serves the main repository. The guests then test the HEAD commit of the worktree, because the worktree shares its commits and branches with the main repository.
- Only one run at a time (lock file `~/vms/oosst/test-all.lock`).
- Each gate has a time limit (`OOSST_GATE_TIMEOUT`, default 5400 s).
- If port 18080 of the host is in use (for example by the forward of the Windows 10 VM), the host e2e suite uses a free port (`OOSST_E2E_PORT`).
- An agent runs the command without help. A run takes a long time, so start it in the background and read `summary.txt` at the end.
- The Windows VMs need the key login (see "Agent access"). Without it, the summary shows `ssh not set up` for that VM, and the command continues with the next platform.

## Power-cut test

`power-cut.mjs` checks that a power cut loses no published shot (NFR-REL-001) and no confirmed settings change (NFR-REL-009). It needs the disk of the Ubuntu VM, Node 22 and a debug build of the station on the host.

```
cargo build -p oosst-station
node tools/vm/power-cut.mjs 5     # 5 power cuts, about 2 min
```

The script starts its own VM on a copy-on-write overlay in the temporary folder, so the disk of the Ubuntu VM does not change. For each cut:

1. A station records a simulator session in the guest. A client on the host follows the shots and the aim samples.
2. The script kills QEMU with SIGKILL: at the arrival of a shot, 0.2 to 1.7 s after a shot, or at the answer to a settings change. The guest loses all data that it did not sync.
3. After the next boot, the script compares the library with the data that the client got, and runs `PRAGMA integrity_check`.

The trace can lose 1 s, and the time of the last two writes more (NFR-REL-001). The client reads this time from `GET /diagnostics` each 50 ms. So a slow disk of the host makes the limit longer, and the output shows the limit of each cut. A published shot is never lost.

A file without a sync is the control. Some of these files must be lost, else the cut does not lose data and the result is not valid.

The second argument is an instance number. Instances 0, 1 and 2 can run at the same time (2 GB of memory each).

Limit: the host keeps each write that the guest sent to its disk. So the test does not find a disk that reports a sync before the data is safe.

## Host requirements

- `qemu-system-x86`, `qemu-utils` (`qemu-img`), OVMF (`/usr/share/OVMF`) and access to `/dev/kvm`.
- `swtpm` for Windows 11.
- `python3`, `git`, `curl`, `flock` and `timeout` (these are on a standard Ubuntu host).
- The Ubuntu VM: `gpgv` and the `ubuntu-cloudimage-keyring` package check the signature of the image checksums. Without them, `create` checks the SHA-256 only and shows a warning.
- The Windows ISO files in `windows_iso/` at the repository root (the folder is not in git). The script finds `Win10*.iso` and `Windows11*.iso`.
- Free disk: about 100 GB for each Windows VM, and at most 60 GB for the Ubuntu VM (the disk files grow as the guests write).
- An SSH key: `~/.ssh/id_ed25519.pub` (set `OOSST_VM_SSH_KEY` for another key).

The Windows VMs use an emulated SATA disk and an Intel network card. Windows has drivers for both, so no driver ISO is necessary. The Ubuntu VM uses virtio.

## Ubuntu VM

Two commands make the Ubuntu VM and run the gates in it. There are no manual steps in the guest.

```
tools/vm/vm.sh ubuntu create
tools/vm/test-all.sh --vm ubuntu
```

`vm.sh ubuntu create` does these steps:

1. It downloads `jammy-server-cloudimg-amd64.img` (the official Ubuntu 22.04 cloud image) from `https://cloud-images.ubuntu.com/jammy/current/` to `~/vms/oosst/images/`. It checks the image against the published `SHA256SUMS`, and the signature of `SHA256SUMS` when the keyring is on the host. A second `create` uses the downloaded image if it agrees with `SHA256SUMS`.
2. It copies the image to `~/vms/oosst/ubuntu/disk.qcow2` and sets the disk size to 60 GB (`OOSST_VM_DISK`). cloud-init grows the root partition at the first boot.
3. It makes the cloud-init NoCloud seed `seed.img`: a FAT disk with the label `cidata`. `qemu-img` makes it from the folder `seed/` (the `vvfat` driver), so the host needs no ISO tool. The seed makes the user `test` with your SSH key, `sudo` without a password, and no password login.
4. It removes the old host key of the VM from `~/vms/oosst/known_hosts`.

The first `test-all.sh` run starts the VM and runs `guest-setup.sh` over SSH (step `setup`). The script does these steps:

- It waits for cloud-init and turns off the automatic apt runs (they lock `dpkg` and use CPU time during the gates).
- It adds a 4 GB swap file. The cloud image has no swap, and the parallel links of the test binaries can need more than the 8 GB of the VM.
- It installs the packages that the CI runner has: `build-essential`, `pkg-config`, `clang` and `libclang-dev` (for `bindgen`), `libssl-dev`, `libasound2`, `git`, `curl` and `xz-utils`.
- It installs Node 22 from nodejs.org (checked against `SHASUMS256.txt`) to `~/.local/opt/node22`, and Rust stable with `clippy`, `rustfmt`, `llvm-tools-preview` and the `wasm32-unknown-unknown` target.
- It installs `cargo-deny`, `wasm-pack` and `cargo-llvm-cov`.
- It writes `~/.oosst-env` (the `PATH` of Node and cargo). A non-interactive SSH command does not read the `PATH` lines of `~/.bashrc`, so the gate commands read this file first.
- It clones the repository from `git://10.0.2.2/oosst` to `~/oosst`, runs `npm ci`, installs the Playwright Chromium with its system libraries (`--with-deps`) and builds `web/dist`.
- At the end, it writes `~/.oosst-guest-setup`. Without this file, `test-all.sh` runs the setup again.

The script can run again. To run it by hand:

```
OOSST_VM_DISPLAY=none tools/vm/vm.sh ubuntu run &
tools/vm/vm.sh git-serve &
tools/vm/vm.sh ubuntu wait-ssh
tools/vm/vm.sh ubuntu setup
tools/vm/vm.sh ubuntu ssh '. ~/.oosst-env && cd ~/oosst && cargo xtask ci'
tools/vm/vm.sh ubuntu stop
```

To start again from a new image: `tools/vm/vm.sh ubuntu stop`, `rm -r ~/vms/oosst/ubuntu`, then `tools/vm/vm.sh ubuntu create`.

## USB passthrough

The script passes the USB test cameras `0c46:64ab` and `32e6:9221` (video and microphone; each one when it is connected) to the Windows VMs. While the VM runs, the host cannot use the camera. The Ubuntu VM and `test-all.sh` pass no USB device by default: the simulator is enough for the gates.

QEMU needs write access to the USB device node. Install the udev rule once:

```
sudo rm -f /etc/udev/rules.d/99-oosst-vm-usb.rules
sudo cp tools/vm/70-oosst-vm-usb.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger
```

Then disconnect the camera and connect it again. Check: `getfacl /dev/bus/usb/<bus>/<device>` (the numbers from `lsusb -d 0c46:64ab`) shows a line `user:<your user>:rw-`. The file number must be below 73, because `73-seat-late.rules` applies the `uaccess` tag. For other devices, add a line to the rule and set `OOSST_VM_USB` (for example `OOSST_VM_USB=0c46:64ab,046d:0825`). Set `OOSST_VM_USB=` to start without passthrough.

## Install Windows

Do these steps for `win10` first. It is the main development VM.

1. Make the VM files: `tools/vm/vm.sh win10 create`.
2. Start the installer: `tools/vm/vm.sh win10 install`. Press a key in the VM window when it asks to boot from the CD.
3. Choose "I don't have a product key". Choose the Pro edition. Choose "Custom" installation on the empty disk.
4. For a local account without a Microsoft account, start the install without network: `OOSST_VM_NET=none tools/vm/vm.sh win10 install`. On Windows 11, if setup still asks for a network, press Shift+F10 and run `start ms-cxh:localonly`.
5. After setup, stop the VM. Start it from now on with `tools/vm/vm.sh win10 run`.

For Windows 11, use `win11` in the same commands. The script adds UEFI Secure Boot and a TPM 2.0 (`swtpm`).

## Set up the build tools in the Windows VMs

1. On the host, serve the repository: `tools/vm/vm.sh git-serve`. The VMs read it at `git://10.0.2.2/oosst`. They get the committed state only.
2. On the host, in a second terminal, serve the setup script and your SSH public key: `tools/vm/vm.sh setup-serve`. The key is `~/.ssh/id_ed25519.pub` (set `OOSST_VM_SSH_KEY` for another key).
3. In the VM, open PowerShell as administrator (right-click Start, then "Windows PowerShell (Admin)" or "Terminal (Admin)"). Run:

   ```
   irm http://10.0.2.2:8000/guest-setup.ps1 | iex
   ```

   The command runs the script text directly, so the execution policy does not apply. With a copy of the file, run `powershell -ExecutionPolicy Bypass -File .\guest-setup.ps1` instead. The script can run again after an error or on a VM that is already set up.

4. Stop the two servers. In the VM, open a new terminal (so that it reads `LIBCLANG_PATH`) and run the gates:

   ```
   cd C:\oosst
   npm --prefix web run build
   cargo xtask ci
   cargo xtask web
   npm --prefix web run e2e
   ```

To test a new commit, run `git pull` and `npm --prefix web run build` in `C:\oosst` (with `vm.sh git-serve` on the host), or use `test-all.sh`.

`guest-setup.ps1` does these steps. Each one fixes a failure that occurred in the first VM setup:

- It sets the execution policy of the user to `RemoteSigned`. `npm` and `npx` start through PowerShell scripts, and the default policy of Windows 11 blocks them.
- It installs Git, Node 22, Rust (MSVC) and the Visual Studio C++ build tools.
- It installs LLVM 18.1.8 and sets `LIBCLANG_PATH`. `bindgen` (for the miniaudio bindings) needs libclang. `bindgen` 0.71 makes opaque structs with libclang 22 or newer, so the script removes another LLVM version first.
- It installs the OpenSSH server with key login (see "Agent access").
- It installs `cargo-deny`, `wasm-pack` and `cargo-llvm-cov`, clones the repository to `C:\oosst`, installs the web packages and the Playwright Chromium for the e2e tests, and builds `web/dist` (the station embeds it at compile time, so `cargo xtask ci` fails without it).

If the script stops with "winget is missing", update "App Installer" in the Microsoft Store, then run it again.

## Agent access

An agent on the host (or you) can run commands in a VM through SSH, without a window:

```
OOSST_VM_DISPLAY=none tools/vm/vm.sh win10 run &
tools/vm/vm.sh git-serve &
tools/vm/vm.sh win10 wait-ssh
tools/vm/vm.sh win10 ssh "cd C:\oosst; git pull; cargo xtask ci"
tools/vm/vm.sh win10 stop
```

- `vm.sh <os> ssh` connects to `127.0.0.1:12210` (Windows 10), `127.0.0.1:12211` (Windows 11) or `127.0.0.1:12222` (Ubuntu). The port forward listens on the loopback address of the host only.
- The login is the user `test` (set `OOSST_VM_USER` for another user) with your SSH key. Without a terminal, `vm.sh` uses `BatchMode`, so it never waits for a password.
- Windows: the key comes from `vm.sh setup-serve` and `guest-setup.ps1`. The user must be an administrator, because the key is in `C:\ProgramData\ssh\administrators_authorized_keys`. The remote shell is Windows PowerShell. Separate commands with `;`.
- Ubuntu: the key comes from the cloud-init seed. The remote shell is bash. Read `~/.oosst-env` first for Node and cargo.
- `vm.sh <os> wait-ssh [seconds]` waits for the key login. Exit status 0: the login works. 2: the VM refuses the key (Windows: run `guest-setup.ps1` again with `vm.sh setup-serve`). 1: no answer.
- `vm.sh <os> status` tells if the VM runs. `vm.sh <os> stop` pushes the ACPI power button through the QMP socket of QEMU (`~/vms/oosst/<os>/qmp.sock`) and waits for the shutdown (`OOSST_VM_STOP_TIMEOUT`, default 180 s). Then it stops QEMU. A VM that an older `vm.sh` started has no QMP socket: shut it down in the guest.
- `vm.sh <os> usb-del <vendor:product>` disconnects a passed-through USB device from the running VM, and `vm.sh <os> usb-add <vendor:product>` connects it again (QMP `device_del` and `device_add`). Use them for the unplug tests of the camera and the microphone (FR-CAP-008, E2E-13).
- `OOSST_VM_AUDIO=hda` adds an Intel HD Audio card with a silent input ("Line In"). Use it for the WASAPI checks when no USB microphone is connected.
- The host keys of the VMs are in `~/vms/oosst/known_hosts`, not in `~/.ssh/known_hosts`.

An agent with this access is an administrator of the VM. Keep the VMs free of personal data and credentials.

## Shared clipboard

The GTK window of the Ubuntu QEMU has no clipboard support. Use the SPICE viewer for a shared clipboard:

1. On the host, install the viewer once: `sudo apt install virt-viewer`.
2. Start the VM with `OOSST_VM_DISPLAY=spice-app tools/vm/vm.sh win10 run`.
3. In the VM, install the SPICE guest tools once: `spice-guest-tools-latest.exe` from https://www.spice-space.org/download.html (Windows binaries). The installer adds the virtio-serial driver and the SPICE agent.
4. Restart the VM. Copy and paste then work in the two directions.

## Station UI from the host

The host forwards `127.0.0.1:18080` (Windows 10), `127.0.0.1:18081` (Windows 11) and `127.0.0.1:18082` (Ubuntu) to port 8080 of the VM. The station listens on the loopback address by default, so the forward works only after you set `network.lan_enabled` in the VM station (Settings → Station → Network). The host is then a LAN client and needs pairing (docs/17 §2). For most checks, use the browser in the VM.

## Settings

`vm.sh` reads these variables: `OOSST_VM_DIR` (VM files, default `~/vms/oosst`), `OOSST_VM_ISO_DIR`, `OOSST_VM_MEM` (default `8G`), `OOSST_VM_CPUS` (default `8`), `OOSST_VM_DISK` (default `100G` for Windows, `60G` for Ubuntu), `OOSST_VM_USB`, `OOSST_VM_NET` (`user` or `none`), `OOSST_VM_DISPLAY` (default `gtk`; `spice-app` for the clipboard, `none` without a window), `OOSST_VM_USER` (default `test`), `OOSST_VM_SSH_KEY` and `OOSST_VM_STOP_TIMEOUT` (default 180).

`test-all.sh` also reads `OOSST_GATE_TIMEOUT` (default 5400), `OOSST_VM_BOOT_TIMEOUT` (default 600) and `OOSST_VM_GATES_DIR` (default `target/vm-gates`).
