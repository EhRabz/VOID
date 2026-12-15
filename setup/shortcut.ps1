$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$version = (Get-Content -Raw -LiteralPath (Join-Path $root 'launcher\src-tauri\tauri.conf.json') | ConvertFrom-Json).version
$desktop = [Environment]::GetFolderPath('DesktopDirectory')
if (-not (Test-Path -LiteralPath $desktop)) { throw 'Desktop directory not found' }
$shell = New-Object -ComObject WScript.Shell
$link = $shell.CreateShortcut((Join-Path $desktop "VOID v$version.lnk"))
$link.TargetPath = Join-Path $root 'VOID.exe'
$link.WorkingDirectory = $root
# Use the icon embedded in the packed launcher, independent of versioned asset names.
$icon = $link.TargetPath
if (-not (Test-Path -LiteralPath $icon -PathType Leaf)) { throw "VOID executable is missing: $icon" }
$link.IconLocation = "$icon,0"
$link.Save()
Write-Host "Created desktop shortcut: VOID v$version"
