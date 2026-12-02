# Sets up the OOSST build tools in a Windows test VM (windows-support,
# design decision 8). On the host, run `tools/windows-vm/vm.sh git-serve` and
# `python3 -m http.server --bind 127.0.0.1 8000 --directory tools/windows-vm`.
# Then, in an administrator PowerShell in the VM:
#   irm http://10.0.2.2:8000/guest-setup.ps1 | iex
# With a copy of this file:
#   powershell -ExecutionPolicy Bypass -File .\guest-setup.ps1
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
    @{ Id = 'Microsoft.VisualStudio.2022.BuildTools';
       Override = '--wait --quiet --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended' }
)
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
            "$env:USERPROFILE\.cargo\bin"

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

Write-Host 'Done. Next: cd C:\oosst; npm --prefix web run build; cargo xtask ci; cargo xtask web; npm --prefix web run e2e'
