$ErrorActionPreference = 'Stop'
$exe = Join-Path $PSScriptRoot '..\src-tauri\target\debug\mohov.exe'
Get-Process mohov -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 500
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9222'
$env:MOHOV_FORCE_SHOW = '1'
if ($env:MOHOV_MPV_LOG_PATH) { $env:MOHOV_MPV_LOG = $env:MOHOV_MPV_LOG_PATH }
Start-Process -FilePath (Resolve-Path $exe) -WindowStyle Hidden
$ok = $false
for ($i = 0; $i -lt 40; $i++) {
  Start-Sleep -Milliseconds 250
  try {
    $r = Invoke-WebRequest -Uri 'http://127.0.0.1:9222/json' -UseBasicParsing -TimeoutSec 2
    if ($r.Content -match 'tauri') { $ok = $true; break }
  } catch {}
}
if (-not $ok) { throw 'La app no expuso CDP a tiempo' }
Start-Sleep -Seconds 2
Write-Output 'MoHov debug listo con CDP en 9222'
