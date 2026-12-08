# Sets up the OOSST build tools in a Windows test VM (windows-support,
# design decision 8). On the host, run `tools/vm/vm.sh git-serve` and
# `tools/vm/vm.sh setup-serve`. Then, in an administrator PowerShell
# in the VM:
#   irm http://10.0.2.2:8000/guest-setup.ps1 | iex
# With a copy of this file:
#   powershell -ExecutionPolicy Bypass -File .\guest-setup.ps1
# The script can run again: it skips or repeats each step without harm.
$ErrorActionPreference = 'Stop'

# npm and npx start through .ps1 shims. The default policy of Windows 11
# ("Restricted") blocks them in PowerShell. RemoteSigned runs local
# scripts and requires a signature on downloaded scripts.
Set-ExecutionPolicy -Scope CurrentUser RemoteSigned -Force

if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
    throw 'winget is missing. Update "App Installer" in the Microsoft Store, then run this script again.'
}

$packages = @(
    @{ Id = 'Git.Git' },
    @{ Id = 'OpenJS.NodeJS.22' },
    @{ Id = 'Rustlang.Rustup' },
    # libclang for bindgen (the miniaudio bindings). The windows-latest CI
    # runner has LLVM already. bindgen 0.71 makes opaque structs with
    # libclang 22 or newer, so keep the version of the Linux host (18).
    @{ Id = 'LLVM.LLVM'; Version = '18.1.8' },
    # The .NET SDK runs WiX 5, which builds the msi (ADR-022).
    @{ Id = 'Microsoft.DotNet.SDK.8' },
    @{ Id = 'Microsoft.VisualStudio.2022.BuildTools';
       Override = '--wait --quiet --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended' }
)
# winget does not change an LLVM of another version. Remove it first.
$clang = 'C:\Program Files\LLVM\bin\clang.exe'
if ((Test-Path $clang) -and -not ((& $clang --version) -match 'version 18\.1\.8')) {
    & winget uninstall --exact --id LLVM.LLVM
}
foreach ($package in $packages) {
    $arguments = @('install', '--exact', '--id', $package.Id, '--accept-package-agreements', '--accept-source-agreements')
    if ($package.Version) { $arguments += @('--version', $package.Version) }
    if ($package.Override) { $arguments += @('--override', $package.Override) }
    & winget @arguments
}

[Environment]::SetEnvironmentVariable('LIBCLANG_PATH', 'C:\Program Files\LLVM\bin', 'Machine')
$env:LIBCLANG_PATH = 'C:\Program Files\LLVM\bin'

# Make the new tools visible in this session.
$env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' +
            [Environment]::GetEnvironmentVariable('Path', 'User') + ';' +
            "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\.dotnet\tools"

# WiX 5 for `cargo xtask package windows` (the version of release.yml).
if (-not (Get-Command wix -ErrorAction SilentlyContinue)) {
    & dotnet tool install --global wix --version 5.0.2
}

# SSH access from the host (`vm.sh <os> ssh`, also for agents). The port
# forward of vm.sh listens on the loopback address of the host only. Key
# login only: the key comes from `vm.sh setup-serve`.
$capability = 'OpenSSH.Server~~~~0.0.1.0'
if ((Get-WindowsCapability -Online -Name $capability).State -ne 'Installed') {
    Add-WindowsCapability -Online -Name $capability | Out-Null
}
Set-Service -Name sshd -StartupType Automatic
Start-Service sshd
if (-not (Get-NetFirewallRule -Name 'OpenSSH-Server-In-TCP' -ErrorAction SilentlyContinue)) {
    New-NetFirewallRule -Name 'OpenSSH-Server-In-TCP' -DisplayName 'OpenSSH Server (sshd)' `
        -Enabled True -Direction Inbound -Protocol TCP -Action Allow -LocalPort 22 | Out-Null
}
# The OpenSSH capability makes its rule for the Private profile only. The VM
# network can be Public (Windows 11, 2026-12-08): then the firewall drops the
# SSH connections of the host.
Set-NetFirewallRule -Name 'OpenSSH-Server-In-TCP' -Profile Any -Enabled True
New-ItemProperty -Path 'HKLM:\SOFTWARE\OpenSSH' -Name DefaultShell -PropertyType String -Force `
    -Value 'C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe' | Out-Null
try {
    $key = Invoke-RestMethod -UseBasicParsing 'http://10.0.2.2:8000/authorized_keys.txt'
} catch {
    $key = $null
    Write-Warning 'No SSH key at http://10.0.2.2:8000/authorized_keys.txt. Run vm.sh setup-serve on the host for SSH access.'
}
if ($key) {
    # An administrator logs in with this file, not with ~\.ssh\authorized_keys.
    $keys = 'C:\ProgramData\ssh\administrators_authorized_keys'
    Set-Content -Path $keys -Value $key.Trim() -Encoding ascii
    # Administrators (S-1-5-32-544) and SYSTEM (S-1-5-18) only, or sshd ignores the file.
    icacls $keys /inheritance:r /grant '*S-1-5-32-544:F' /grant '*S-1-5-18:F' | Out-Null
}

rustup default stable-x86_64-pc-windows-msvc
rustup component add clippy rustfmt llvm-tools-preview
rustup target add wasm32-unknown-unknown
cargo install --locked cargo-deny wasm-pack cargo-llvm-cov

$checkout = 'C:\oosst'
if (-not (Test-Path $checkout)) {
    git clone git://10.0.2.2/oosst $checkout
}
Set-Location $checkout
npm ci --prefix web
# The browser for the e2e tests (the CI job runs the same command).
npx --prefix web playwright install chromium
# The station embeds web/dist at compile time, so cargo xtask ci needs it.
npm --prefix web run build

Write-Host 'Done. Open a new terminal (for LIBCLANG_PATH), then: cd C:\oosst; cargo xtask ci; cargo xtask web; npm --prefix web run e2e'
