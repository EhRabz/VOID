$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$targets = @((Join-Path $root 'VOID.exe'), (Join-Path $root 'bin\larp.exe'), (Join-Path $root 'bin\void-native.exe'), (Join-Path $root '.void-update\void-update-worker.exe'))
foreach ($p in Get-Process -Name VOID,larp,void-native,void-update-worker -ErrorAction SilentlyContinue) {
    try { $path = $p.Path } catch { $path = $null }
    if (-not $path -or $targets -contains $path) {
        Write-Host "Close $($p.ProcessName) (PID $($p.Id)) before building." -ForegroundColor Yellow
        exit 1
    }
}
if (Test-Path (Join-Path $root '.void-update\pending')) {
    Write-Host 'Finish the pending VOID update before building.'
    exit 1
}
Write-Host 'Build preflight OK.'
