# Windows test VMs

Two QEMU/KVM virtual machines for the `windows-support` change (design decision 8): Windows 10 22H2 and Windows 11. Use them to build and test OOSST on Windows before a CI run.

Timing results in a VM are not valid for NFR-LAT or NFR-PERF. The release checklist runs on real PCs.

## Host requirements

- `qemu-system-x86`, OVMF (`/usr/share/OVMF`) and access to `/dev/kvm`.
- `swtpm` for Windows 11.
- The ISO files in `windows_iso/` at the repository root (the folder is not in git). The script finds `Win10*.iso` and `Windows11*.iso`.
- About 100 GB of free disk for each VM (the disk file grows as Windows writes).

The VMs use an emulated SATA disk and an Intel network card. Windows has drivers for both, so no driver ISO is necessary.

## USB passthrough

The script passes the USB test camera `0c46:64ab` (video and microphone) to the VM. While the VM runs, the host cannot use the camera.

QEMU needs write access to the USB device node. Install the udev rule once:

```
sudo cp tools/windows-vm/99-oosst-vm-usb.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger
```

Then disconnect the camera and connect it again. For other devices, add a line to the rule and set `OOSST_VM_USB` (for example `OOSST_VM_USB=0c46:64ab,046d:0825`). Set `OOSST_VM_USB=` to start without passthrough.

## Install Windows

Do these steps for `win10` first. It is the main development VM.

1. Make the VM files: `tools/windows-vm/vm.sh win10 create`.
2. Start the installer: `tools/windows-vm/vm.sh win10 install`. Press a key in the VM window when it asks to boot from the CD.
3. Choose "I don't have a product key". Choose the Pro edition. Choose "Custom" installation on the empty disk.
4. For a local account without a Microsoft account, start the install without network: `OOSST_VM_NET=none tools/windows-vm/vm.sh win10 install`. On Windows 11, if setup still asks for a network, press Shift+F10 and run `start ms-cxh:localonly`.
5. After setup, stop the VM. Start it from now on with `tools/windows-vm/vm.sh win10 run`.

For Windows 11, use `win11` in the same commands. The script adds UEFI Secure Boot and a TPM 2.0 (`swtpm`).

## Set up the build tools in the VM

1. On the host, serve the repository: `tools/windows-vm/vm.sh git-serve`. The VMs read it at `git://10.0.2.2/oosst`. They get the committed state only.
2. On the host, in a second terminal, serve the setup script and your SSH public key: `tools/windows-vm/vm.sh setup-serve`. The key is `~/.ssh/id_ed25519.pub` (set `OOSST_VM_SSH_KEY` for another key).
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

To test a new commit, run `git pull` and `npm --prefix web run build` in `C:\oosst` (with `vm.sh git-serve` on the host).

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
OOSST_VM_DISPLAY=none tools/windows-vm/vm.sh win10 run &
tools/windows-vm/vm.sh git-serve &
tools/windows-vm/vm.sh win10 ssh "cd C:\oosst; git pull; cargo xtask ci"
```

- `vm.sh <os> ssh` connects to `127.0.0.1:12210` (Windows 10) or `127.0.0.1:12211` (Windows 11). The port forward listens on the loopback address of the host only.
- The login is the Windows user `test` (set `OOSST_VM_USER` for another user) with the key from `vm.sh setup-serve`. The user must be an administrator, because the key is in `C:\ProgramData\ssh\administrators_authorized_keys`.
- The remote shell is Windows PowerShell. Separate commands with `;`.
- The host keys of the VMs are in `~/vms/oosst/known_hosts`, not in `~/.ssh/known_hosts`.

An agent with this access is an administrator of the VM. Keep the VMs free of personal data and credentials.

## Shared clipboard

The GTK window of the Ubuntu QEMU has no clipboard support. Use the SPICE viewer for a shared clipboard:

1. On the host, install the viewer once: `sudo apt install virt-viewer`.
2. Start the VM with `OOSST_VM_DISPLAY=spice-app tools/windows-vm/vm.sh win10 run`.
3. In the VM, install the SPICE guest tools once: `spice-guest-tools-latest.exe` from https://www.spice-space.org/download.html (Windows binaries). The installer adds the virtio-serial driver and the SPICE agent.
4. Restart the VM. Copy and paste then work in the two directions.

## Station UI from the host

The host forwards `127.0.0.1:18080` (Windows 10) and `127.0.0.1:18081` (Windows 11) to port 8080 of the VM. The station listens on the loopback address by default, so the forward works only after you set `network.lan_enabled` in the VM station (Settings → Network). The host is then a LAN client and needs pairing (docs/17 §2). For most checks, use the browser in the VM.

## Settings

`vm.sh` reads these variables: `OOSST_VM_DIR` (VM files, default `~/vms/oosst`), `OOSST_VM_ISO_DIR`, `OOSST_VM_MEM` (default `8G`), `OOSST_VM_CPUS` (default `8`), `OOSST_VM_DISK` (default `100G`), `OOSST_VM_USB`, `OOSST_VM_NET` (`user` or `none`), `OOSST_VM_DISPLAY` (default `gtk`; `spice-app` for the clipboard, `none` without a window), `OOSST_VM_USER` (default `test`) and `OOSST_VM_SSH_KEY`.
