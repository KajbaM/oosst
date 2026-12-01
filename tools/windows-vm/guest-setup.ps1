# Sets up the OOSST build tools in a Windows test VM (windows-support,
# design decision 8). Run in an administrator PowerShell:
#   Set-ExecutionPolicy -Scope Process Bypass
#   .\guest-setup.ps1
# On the host, run `tools/windows-vm/vm.sh git-serve` first.
$ErrorActionPreference = 'Stop'

if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
    throw 'winget is missing. Update "App Installer" in the Microsoft Store, then run this script again.'
}

$packages = @(
    @{ Id = 'Git.Git' },
    @{ Id = 'OpenJS.NodeJS.22' },
    @{ Id = 'Rustlang.Rustup' },
    @{ Id = 'Microsoft.VisualStudio.2022.BuildTools';
       Override = '--wait --quiet --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended' }
)
foreach ($package in $packages) {
    $arguments = @('install', '--exact', '--id', $package.Id, '--accept-package-agreements', '--accept-source-agreements')
    if ($package.Override) { $arguments += @('--override', $package.Override) }
    & winget @arguments
}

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

Write-Host 'Done. Next: cd C:\oosst; npm --prefix web run build; cargo xtask ci; cargo xtask web; npm --prefix web run e2e'
