# Install and uninstall test of the Windows msi (NFR-INST-001, ADR-022,
# release.yml, distribution-packaging task 3.1):
#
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
# Usage: powershell -File packaging\windows\msi-test.ps1 <path of the msi>
param([Parameter(Mandatory = $true)] [string] $Msi)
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

Invoke-Msiexec @('/i', "`"$Msi`"", '/qn', '/l*v', "`"$(Join-Path $logs 'msi-install.log')`"") 'install'
Assert-Path $exe $true
Assert-Path (Join-Path $program 'scenarios\basic_ap10.json') $true
Assert-Path (Join-Path $menu 'OOSST.lnk') $true
Assert-Path (Join-Path $menu 'OOSST simulator.lnk') $true
Assert-Path (Join-Path $menu 'OOSST range hub.lnk') $true
& $exe --version
if ($LASTEXITCODE -ne 0) { throw 'the installed oosst-station --version failed' }

$log = Join-Path $logs 'msi-station.log'
$errors = Join-Path $logs 'msi-station.err.log'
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
    Assert-Path $library $true
}
catch {
    Write-Output '--- station output ---'
    Get-Content $log, $errors -ErrorAction SilentlyContinue
    throw
}
finally {
    if (-not $station.HasExited) { Stop-Process -Id $station.Id -Force }
    $station.WaitForExit()
}

Invoke-Msiexec @('/x', "`"$Msi`"", '/qn', '/l*v', "`"$(Join-Path $logs 'msi-uninstall.log')`"") 'uninstall'
Assert-Path $exe $false
Assert-Path $menu $false
Assert-Path $program $false
Assert-Path $library $true
Write-Output "msi test passed: installed in $program, uninstalled, the library $library stays"
