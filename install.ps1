# Installs the Seek you just built for this Windows user, the same way the
# auto-updater does: by running Seek's own installer (per-user, no admin).
#   powershell -ExecutionPolicy Bypass -File release.ps1 -NoPublish   # build the installer
#   powershell -ExecutionPolicy Bypass -File install.ps1              # install it
# Seek ends up in %LOCALAPPDATA%\Seek with a Start menu and a desktop shortcut,
# registered with Windows (for Default apps) by the installer, and started.
# The installer and Seek are started through WMI, i.e. outside any app
# container: from inside a Microsoft Store app (like the Claude app's
# terminal), registry writes would otherwise land in that app's private copy.
param([switch]$NoStart)
$ErrorActionPreference = "Stop"

$nsis = Join-Path $PSScriptRoot "src-tauri\target\release\bundle\nsis"
$version = (Get-Content (Join-Path $PSScriptRoot "src-tauri\tauri.conf.json") -Raw | ConvertFrom-Json).version
$setup = Join-Path $nsis "Seek_${version}_x64-setup.exe"
if (-not (Test-Path $setup)) { throw "Build the installer first: release.ps1 -NoPublish" }
$dst = Join-Path $env:LOCALAPPDATA "Seek"

function Start-Outside([string]$cmd, [string]$dir) {
  $r = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = $cmd; CurrentDirectory = $dir }
  if ($r.ReturnValue -ne 0) { throw "Couldn't start: $cmd" }
  $r.ProcessId
}

# Close Seek so its files can be replaced.
Get-Process seek -ErrorAction SilentlyContinue | ForEach-Object { $_.CloseMainWindow() | Out-Null }
Start-Sleep -Seconds 3
Get-Process seek -ErrorAction SilentlyContinue | Stop-Process -Force

$procId = Start-Outside "`"$setup`" /S" $nsis
while (Get-Process -Id $procId -ErrorAction SilentlyContinue) { Start-Sleep -Milliseconds 300 }
if (-not (Test-Path "$dst\seek.exe")) { throw "The installer didn't put Seek in $dst" }

# The copy the Claude app runs (may be in use; then it stays as it is).
$mcp = Join-Path $env:APPDATA "app.seek.browser\seek-mcp.exe"
try { Copy-Item "$dst\seek-mcp.exe" $mcp -Force } catch { Write-Host "seek-mcp.exe is in use by Claude; kept the old copy." }

# Start menu and desktop shortcuts point at the installed Seek.
$shell = New-Object -ComObject WScript.Shell
foreach ($lnk in @((Join-Path ([Environment]::GetFolderPath("Programs")) "Seek.lnk"), (Join-Path ([Environment]::GetFolderPath("Desktop")) "Seek.lnk"))) {
  $s = $shell.CreateShortcut($lnk)
  $s.TargetPath = "$dst\seek.exe"
  $s.WorkingDirectory = $dst
  $s.IconLocation = "$dst\seek.exe,0"
  $s.Description = "Seek browser"
  $s.Save()
}

# The older hand-copied install, if any.
$old = Join-Path $env:LOCALAPPDATA "Programs\Seek"
if (Test-Path $old) { Remove-Item $old -Recurse -Force -ErrorAction SilentlyContinue }

Write-Host "Seek $version installed in $dst."
if (-not $NoStart) { Start-Outside "`"$dst\seek.exe`"" $dst | Out-Null }
