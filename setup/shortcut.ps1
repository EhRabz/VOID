$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$version = (Get-Content -Raw -LiteralPath (Join-Path $root 'launcher\src-tauri\tauri.conf.json') | ConvertFrom-Json).version
$desktop = [Environment]::GetFolderPath('DesktopDirectory')
if (-not (Test-Path -LiteralPath $desktop)) { throw 'Desktop directory not found' }
$target = Join-Path $root 'VOID.exe'
if (-not (Test-Path -LiteralPath $target -PathType Leaf)) { throw "VOID executable is missing: $target" }
# VOID's own icon file; the one inside VOID.exe is the same picture, but Windows can keep an old or empty one for a program that was just replaced.
$icon = Join-Path $root 'launcher\src-tauri\icons\void.ico'
if (-not (Test-Path -LiteralPath $icon -PathType Leaf)) { $icon = $target }
$file = Join-Path $desktop "VOID v$version.lnk"
$shell = New-Object -ComObject WScript.Shell
$link = $shell.CreateShortcut($file)
$link.TargetPath = $target
$link.WorkingDirectory = $root
$link.IconLocation = "$icon,0"
$link.Save()
if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "The shortcut is not there after saving it: $file" }
# Have the desktop show the icon at once.
try {
    Add-Type -Namespace VoidSetup -Name Desktop -MemberDefinition '[DllImport("shell32.dll")] public static extern void SHChangeNotify(int what, uint flags, IntPtr one, IntPtr two);'
    [VoidSetup.Desktop]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)
} catch { Write-Host 'The icon may need a moment to show.' }
Write-Host "Created desktop shortcut: $file"
