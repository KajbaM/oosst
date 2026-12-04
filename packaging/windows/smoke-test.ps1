# Smoke test of the Windows zip (NFR-INST-001, release.yml): the packaged
# station starts with the simulator, a session gets camera frames, and the
# station stops. The station runs in portable mode, so it writes only to the
# folder "data" beside the executable.
#
# Usage: powershell -File packaging\windows\smoke-test.ps1 <folder of the zip contents>
param([Parameter(Mandatory = $true)] [string] $Folder)
$ErrorActionPreference = 'Stop'
$exe = Join-Path $Folder 'oosst-station.exe'
$scenario = Join-Path $Folder 'scenarios\basic_ap10.json'
$port = 18090
$base = "http://127.0.0.1:$port"

& $exe --version
if ($LASTEXITCODE -ne 0) { throw 'oosst-station --version failed' }

$log = Join-Path $Folder 'smoke-station.log'
$errors = Join-Path $Folder 'smoke-station.err.log'
$station = Start-Process -FilePath $exe -PassThru -NoNewWindow `
    -RedirectStandardOutput $log -RedirectStandardError $errors `
    -ArgumentList @('--portable', '--no-open', '--no-tray', '--port', "$port", '--simulate', "`"$scenario`"")

function Wait-For([string] $What, [int] $Seconds, [scriptblock] $Check) {
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $deadline) {
        if ($station.HasExited) { throw "The station stopped while the test waited for: $What" }
        try { if (& $Check) { return } } catch { }
        Start-Sleep -Milliseconds 500
    }
    throw "Timeout after $Seconds s: $What"
}

try {
    Wait-For 'the station answers' 60 { (Invoke-RestMethod "$base/api/v1/about").name -eq 'OOSST' }
    $body = '{"title":"Smoke test","target_id":"issf_10m_air_pistol","input_mode":"camera"}'
    $session = Invoke-RestMethod -Method Post -ContentType 'application/json' -Body $body "$base/api/v1/session"
    if ($session.status -ne 'running') { throw "The session did not start: $($session | ConvertTo-Json -Compress)" }
    Wait-For 'the session gets 100 camera frames' 60 {
        (Invoke-RestMethod "$base/api/v1/devices/cameras/oosst-sim-camera/performance").processed -ge 100
    }
    $performance = Invoke-RestMethod "$base/api/v1/devices/cameras/oosst-sim-camera/performance"
    Write-Output ("Smoke test passed: {0} frames captured, {1} processed, {2:N1} fps" -f `
        $performance.captured, $performance.processed, $performance.capture_fps)
}
catch {
    Write-Output '--- station output ---'
    Get-Content $log, $errors -ErrorAction SilentlyContinue
    throw
}
finally {
    if (-not $station.HasExited) { Stop-Process -Id $station.Id -Force }
}
