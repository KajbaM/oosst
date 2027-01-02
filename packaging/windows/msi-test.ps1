# Install, update and uninstall test of the Windows msi (NFR-INST-001,
# NFR-INST-008, ADR-022, release.yml, distribution-packaging task 3.1):
#
# 0. With the msi of the last release: it installs, and the user makes data.
#    The new msi then replaces it: one version is installed, and the new
#    station has all data.
# 1. The msi installs for the current user without a dialog.
# 2. The program and the start menu entries are in the folders of the user.
# 3. The installed station starts (not portable) and makes its library in
#    %LOCALAPPDATA%\OOSST.
# 4. The uninstall removes the program and the start menu entries, and keeps
#    the library.
#
# The test uses the real folders of the user. Run it on a test computer or a
# CI runner only.
#
# Usage: powershell -File packaging\windows\msi-test.ps1 <path of the msi> [<msi of the last release>]
param([Parameter(Mandatory = $true)] [string] $Msi, [string] $OldMsi = '')
$ErrorActionPreference = 'Stop'
$Msi = (Resolve-Path $Msi).Path
$program = Join-Path $env:LOCALAPPDATA 'Programs\OOSST'
$exe = Join-Path $program 'oosst-station.exe'
$menu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\OOSST'
$library = Join-Path $env:LOCALAPPDATA 'OOSST\oosst.db'
$port = 18091
$base = "http://127.0.0.1:$port"
$logs = Split-Path $Msi

function Invoke-Msiexec([string[]] $Arguments, [string] $What) {
    $process = Start-Process -FilePath 'msiexec.exe' -ArgumentList $Arguments -Wait -PassThru
    if ($process.ExitCode -ne 0) {
        throw "msiexec $What failed with exit code $($process.ExitCode)"
    }
}

function Assert-Path([string] $Path, [bool] $Present) {
    if ((Test-Path $Path) -ne $Present) {
        $state = if ($Present) { 'missing' } else { 'still present' }
        throw "$Path is $state"
    }
}

# Starts the installed station, runs $Work and stops the station.
function Use-Station([string] $Name, [scriptblock] $Work) {
    $log = Join-Path $logs "msi-$Name.log"
    $errors = Join-Path $logs "msi-$Name.err.log"
    $station = Start-Process -FilePath $exe -PassThru -NoNewWindow `
        -RedirectStandardOutput $log -RedirectStandardError $errors `
        -ArgumentList @('--no-open', '--no-tray', '--port', "$port")
    try {
        $deadline = (Get-Date).AddSeconds(60)
        $answered = $false
        while (-not $answered -and (Get-Date) -lt $deadline) {
            if ($station.HasExited) { throw 'the installed station stopped' }
            try { $answered = (Invoke-RestMethod "$base/api/v1/about").name -eq 'OOSST' } catch { }
            if (-not $answered) { Start-Sleep -Milliseconds 500 }
        }
        if (-not $answered) { throw 'the installed station did not answer in 60 s' }
        & $Work
    }
    catch {
        Write-Host '--- station output ---'
        Get-Content $log, $errors -ErrorAction SilentlyContinue | Out-Host
        throw
    }
    finally {
        if (-not $station.HasExited) { Stop-Process -Id $station.Id -Force }
        $station.WaitForExit()
    }
}

# The facts that an update must keep.
function Get-Facts {
    $shooters = (Invoke-RestMethod "$base/api/v1/shooters").shooters | Sort-Object id |
        ForEach-Object { "$($_.id) $($_.name)" }
    $settings = (Invoke-RestMethod "$base/api/v1/settings/app").settings
    "$($shooters -join '; ') | $($settings.station.lane_name)"
}

# The installed versions of OOSST, by the upgrade code of oosst.wxs.
function Get-Versions {
    $installer = New-Object -ComObject WindowsInstaller.Installer
    foreach ($product in $installer.RelatedProducts('{1211503C-74C4-47BB-A75D-512982B25F0C}')) {
        $installer.ProductInfo($product, 'VersionString')
    }
}

$before = ''
if ($OldMsi) {
    $OldMsi = (Resolve-Path $OldMsi).Path
    Invoke-Msiexec @('/i', "`"$OldMsi`"", '/qn', '/l*v', "`"$(Join-Path $logs 'msi-old.log')`"") 'install of the last release'
    & $exe --version
    Use-Station 'old-station' {
        $body = '{"name":"Update test"}'
        Invoke-RestMethod -Method Post -ContentType 'application/json' -Body $body "$base/api/v1/shooters" | Out-Null
        $body = '{"station":{"lane_name":"Lane U"}}'
        Invoke-RestMethod -Method Patch -ContentType 'application/json' -Body $body "$base/api/v1/settings/app" | Out-Null
        $script:before = Get-Facts
    }
    if ($before -notlike '*Update test*| Lane U') { throw "the last release did not store the data: $before" }
}

Invoke-Msiexec @('/i', "`"$Msi`"", '/qn', '/l*v', "`"$(Join-Path $logs 'msi-install.log')`"") 'install'
$versions = @(Get-Versions)
if ($versions.Count -ne 1) { throw "$($versions.Count) versions of OOSST are installed: $versions" }
Assert-Path $exe $true
Assert-Path (Join-Path $program 'scenarios\basic_ap10.json') $true
Assert-Path (Join-Path $menu 'OOSST.lnk') $true
Assert-Path (Join-Path $menu 'OOSST simulator.lnk') $true
Assert-Path (Join-Path $menu 'OOSST range hub.lnk') $true
& $exe --version
if ($LASTEXITCODE -ne 0) { throw 'the installed oosst-station --version failed' }

Use-Station 'station' {
    Assert-Path $library $true
    if ($OldMsi) {
        $after = Get-Facts
        if ($after -ne $before) { throw "the update changed the data: $before -> $after" }
        Write-Host "the data is the same after the update: $after"
    }
}

Invoke-Msiexec @('/x', "`"$Msi`"", '/qn', '/l*v', "`"$(Join-Path $logs 'msi-uninstall.log')`"") 'uninstall'
if (@(Get-Versions).Count -ne 0) { throw 'the uninstall left OOSST installed' }
Assert-Path $exe $false
Assert-Path $menu $false
Assert-Path $program $false
Assert-Path $library $true
Write-Output "msi test passed: installed in $program, uninstalled, the library $library stays"
