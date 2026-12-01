# Clean screenshots of Seek for the website: no personal tabs or data.
#   powershell -ExecutionPolicy Bypass -File bench\shots.ps1
# Runs the installed Seek with a throwaway profile (SEEK_DATA_DIR) and demo
# tabs, in Light and Dark, side and top layout, plus the command bar, split
# view, Settings and the welcome tour. Saves PNGs to assets\shots.
# The window is captured from the screen, so keep it uncovered while it runs.
param([string]$SeekExe = "$env:LOCALAPPDATA\Seek\seek.exe")
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rt, B; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hgt, bool repaint);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out R r, int size);
}
"@
$root = Split-Path $PSScriptRoot -Parent
$out = Join-Path $root "assets\shots"
New-Item -ItemType Directory -Force $out | Out-Null
$demo = @("https://en.wikipedia.org/wiki/Web_browser", "https://github.com/tauri-apps/tauri", "https://www.theverge.com", "https://www.youtube.com", "https://news.ycombinator.com")

function Start-Seek([hashtable]$settings) {
  $tmp = Join-Path $env:TEMP ("seek-shots-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
  New-Item -ItemType Directory $tmp | Out-Null
  $settings.autoUpdate = $false; $settings.askedDefault = $true; $settings.restoreSession = $false; $settings.claudeControl = $true
  if (-not $settings.ContainsKey("onboardingDone")) { $settings.onboardingDone = "9.9.9" }
  ($settings | ConvertTo-Json) | Set-Content (Join-Path $tmp "settings.json") -Encoding ascii
  $shield = Join-Path $env:APPDATA "app.seek.browser\shield.dat"
  if (Test-Path $shield) { Copy-Item $shield $tmp }
  $r = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = "cmd /c set SEEK_DATA_DIR=$tmp&& set WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333&& `"$SeekExe`""; CurrentDirectory = $env:TEMP }
  for ($i = 0; $i -lt 100 -and -not (Test-Path "$tmp\control.json"); $i++) { Start-Sleep -Milliseconds 200 }
  Start-Sleep 2
  $seek = Get-CimInstance Win32_Process -Filter "ParentProcessId=$($r.ProcessId)" | Where-Object Name -eq "seek.exe" | Select-Object -First 1
  [pscustomobject]@{ dir = $tmp; ctl = (Get-Content "$tmp\control.json" -Raw | ConvertFrom-Json); pid = $seek.ProcessId; cmd = $r.ProcessId }
}
function Call($s, $tool, $params) {
  $body = @{ tool = $tool; args = $params } | ConvertTo-Json -Compress
  Invoke-WebRequest -UseBasicParsing -Method Post -Uri "http://127.0.0.1:$($s.ctl.port)/call" -Headers @{ Authorization = "Bearer $($s.ctl.token)" } -Body $body -ContentType "application/json" -TimeoutSec 60 | Out-Null
}
function Ui([string]$js) {
  # Runs JavaScript in Seek's own interface (DevTools port of the throwaway profile).
  $t = (Invoke-WebRequest -UseBasicParsing http://127.0.0.1:9333/json).Content | ConvertFrom-Json | Where-Object { $_.url -like "http://tauri.localhost/*" -and $_.url -notmatch "window=settings" } | Select-Object -First 1
  node -e "const ws=new WebSocket(process.argv[1]);ws.onopen=()=>ws.send(JSON.stringify({id:1,method:'Runtime.evaluate',params:{expression:process.argv[2],awaitPromise:true}}));ws.onmessage=()=>{ws.close();process.exit(0)}" $t.webSocketDebuggerUrl $js
}
function Shot($s, [string]$name, [string]$title = "") {
  Start-Sleep -Milliseconds 900
  $p = Get-Process -Id $s.pid
  $h = $p.MainWindowHandle
  if ($title) { $h = (Get-Process | Where-Object { $_.MainWindowTitle -like "*$title*" } | Select-Object -First 1).MainWindowHandle }
  [W]::SetForegroundWindow($h) | Out-Null
  Start-Sleep -Milliseconds 400
  $r = New-Object W+R
  [W]::DwmGetWindowAttribute($h, 9, [ref]$r, 16) | Out-Null   # the visible frame, without the invisible resize border
  $bmp = New-Object System.Drawing.Bitmap ($r.Rt - $r.L), ($r.B - $r.T)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($r.L, $r.T, 0, 0, $bmp.Size)
  $bmp.Save((Join-Path $out "$name.png"), [System.Drawing.Imaging.ImageFormat]::Png)
  Write-Output "saved $name.png ($($bmp.Width)x$($bmp.Height))"
}
function Stop-Seek($s) {
  Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -and $_.CommandLine.Contains($s.dir) -or $_.ProcessId -eq $s.pid -or $_.ProcessId -eq $s.cmd } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
  Start-Sleep 3
  Remove-Item $s.dir -Recurse -Force -ErrorAction SilentlyContinue
}

foreach ($theme in "light", "dark") {
  foreach ($layout in "side", "top") {
    $s = Start-Seek @{ theme = $theme; layout = $layout; glass = $false; newTabLook = "gradient" }
    $h = (Get-Process -Id $s.pid).MainWindowHandle
    [W]::MoveWindow($h, 80, 40, 1440, 900, $true) | Out-Null
    foreach ($u in $demo) { Call $s "open_url" @{ url = $u; background = $false }; Start-Sleep 2 }
    Call $s "select_tab" @{ tabId = 2 }
    Start-Sleep 5
    Shot $s "$theme-$layout"
    if ($layout -eq "side") {
      Ui "Seek.openPalette('new')"; Shot $s "$theme-command-bar"; Ui "Seek.closeOverlay(true)"
      Ui "window.__TAURI_INTERNALS__.invoke('shortcut',{name:'split'})"; Start-Sleep 3; Shot $s "$theme-split"; Ui "window.__TAURI_INTERNALS__.invoke('shortcut',{name:'split'})"
      Ui "window.__TAURI_INTERNALS__.invoke('open_settings_window',{panel:'settings',section:'look',arg:null})"; Start-Sleep 3; Shot $s "$theme-settings" "Seek Settings"
      Ui "window.__TAURI_INTERNALS__.invoke('close_settings_window')"
      Ui "Seek.welcome()"; Start-Sleep 2; Shot $s "$theme-welcome"
    }
    Stop-Seek $s
  }
}
Write-Output "Done: $out"
