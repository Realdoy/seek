# Installs the Seek you just built for this Windows user:
#   powershell -ExecutionPolicy Bypass -File install.ps1
# - copies seek.exe and seek-mcp.exe to %LOCALAPPDATA%\Programs\Seek
#   (a fixed place, so rebuilding doesn't break links or the default browser)
# - adds Seek to the Start menu and the desktop
# - registers Seek with Windows so it can be picked under Default apps
# - starts Seek
# Registration and start-up go through WMI, so they happen outside any app
# container: run from inside a Microsoft Store app (like the Claude app's
# terminal), registry writes would otherwise land in that app's private copy.
param([switch]$NoStart)
$ErrorActionPreference = "Stop"

$src = Join-Path $PSScriptRoot "src-tauri\target\release"
$dst = Join-Path $env:LOCALAPPDATA "Programs\Seek"
if (-not (Test-Path "$src\seek.exe")) { throw "Build first: cargo build --release in src-tauri" }

# Close Seek so its file can be replaced.
Get-Process seek -ErrorAction SilentlyContinue | ForEach-Object { $_.CloseMainWindow() | Out-Null }
Start-Sleep -Seconds 3
Get-Process seek -ErrorAction SilentlyContinue | Stop-Process -Force

New-Item -ItemType Directory -Force $dst | Out-Null
Copy-Item "$src\seek.exe" "$dst\seek.exe" -Force
Copy-Item "$src\seek-mcp.exe" "$dst\seek-mcp.exe" -Force
# The copy the Claude app runs (may be in use; then it stays as it is).
$mcp = Join-Path $env:APPDATA "app.seek.browser\seek-mcp.exe"
try { New-Item -ItemType Directory -Force (Split-Path $mcp) | Out-Null; Copy-Item "$src\seek-mcp.exe" $mcp -Force } catch { Write-Host "seek-mcp.exe is in use by Claude; kept the old copy." }

# Start menu and desktop shortcuts.
$shell = New-Object -ComObject WScript.Shell
foreach ($lnk in @((Join-Path ([Environment]::GetFolderPath("Programs")) "Seek.lnk"), (Join-Path ([Environment]::GetFolderPath("Desktop")) "Seek.lnk"))) {
  $s = $shell.CreateShortcut($lnk)
  $s.TargetPath = "$dst\seek.exe"
  $s.WorkingDirectory = $dst
  $s.IconLocation = "$dst\seek.exe,0"
  $s.Description = "Seek browser"
  $s.Save()
}

function Start-Outside([string]$cmd) {
  $r = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = $cmd; CurrentDirectory = $dst }
  if ($r.ReturnValue -ne 0) { throw "Couldn't start: $cmd" }
  $r.ProcessId
}

# Register with Windows and wait for it to finish.
$procId = Start-Outside "`"$dst\seek.exe`" --register-browser"
while (Get-Process -Id $procId -ErrorAction SilentlyContinue) { Start-Sleep -Milliseconds 200 }
Write-Host "Seek installed in $dst and registered with Windows."

if (-not $NoStart) { Start-Outside "`"$dst\seek.exe`"" | Out-Null }
