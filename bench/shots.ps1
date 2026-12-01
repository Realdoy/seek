# Clean screenshots of Seek for the website: no personal tabs or data.
#   powershell -ExecutionPolicy Bypass -File bench\shots.ps1
# Runs the installed Seek with a throwaway profile (SEEK_DATA_DIR) and demo
# tabs, in Light and Dark, side and top layout, plus the command bar, split
# view, Settings and the welcome tour. Saves PNGs to assets\shots.
# The window is captured from the screen, so keep it uncovered while it runs.
param([string]$SeekExe = "$env:LOCALAPPDATA\Seek\seek.exe", [string]$OutDir = "")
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
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out R r);
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  public static IntPtr Find(string part) { IntPtr found = IntPtr.Zero; EnumWindows((h, l) => { if (!IsWindowVisible(h)) return true; var sb = new System.Text.StringBuilder(256); GetWindowText(h, sb, 256); if (sb.ToString().Contains(part)) { found = h; return false; } return true; }, IntPtr.Zero); return found; }
}
"@
$root = Split-Path $PSScriptRoot -Parent
$out = if ($OutDir) { $OutDir } else { Join-Path $root "assets\shots" }
New-Item -ItemType Directory -Force $out | Out-Null
$demo = @("https://en.wikipedia.org/wiki/Web_browser", "https://github.com/tauri-apps/tauri", "https://www.theverge.com", "https://www.youtube.com", "https://news.ycombinator.com")

function Start-Seek([hashtable]$settings) {
  $port = Get-Random -Minimum 9400 -Maximum 9900   # its own DevTools port: no clash with a copy still shutting down
  $tmp = Join-Path $env:TEMP ("seek-shots-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
  New-Item -ItemType Directory $tmp | Out-Null
  $settings.autoUpdate = $false; $settings.askedDefault = $true; $settings.restoreSession = $false; $settings.claudeControl = $true
  if (-not $settings.ContainsKey("onboardingDone")) { $settings.onboardingDone = "9.9.9" }
  ($settings | ConvertTo-Json) | Set-Content (Join-Path $tmp "settings.json") -Encoding ascii
  $shield = Join-Path $env:APPDATA "app.seek.browser\shield.dat"
  if (Test-Path $shield) { Copy-Item $shield $tmp }
  $r = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = "cmd /c set SEEK_DATA_DIR=$tmp&& set WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=$port&& `"$SeekExe`""; CurrentDirectory = $env:TEMP }
  for ($i = 0; $i -lt 100 -and -not (Test-Path "$tmp\control.json"); $i++) { Start-Sleep -Milliseconds 200 }
  Start-Sleep 2
  $seek = Get-CimInstance Win32_Process -Filter "ParentProcessId=$($r.ProcessId)" | Where-Object Name -eq "seek.exe" | Select-Object -First 1
  $script:uiPort = $port
  [pscustomobject]@{ dir = $tmp; ctl = (Get-Content "$tmp\control.json" -Raw | ConvertFrom-Json); pid = $seek.ProcessId; cmd = $r.ProcessId }
}
function Call($s, $tool, $params) {
  $body = @{ tool = $tool; args = $params } | ConvertTo-Json -Compress
  Invoke-WebRequest -UseBasicParsing -Method Post -Uri "http://127.0.0.1:$($s.ctl.port)/call" -Headers @{ Authorization = "Bearer $($s.ctl.token)" } -Body $body -ContentType "application/json" -TimeoutSec 60 | Out-Null
}
function Ui([string]$js) {
  # Runs JavaScript in Seek's own interface (DevTools port of the throwaway profile).
  $pages = (Invoke-WebRequest -UseBasicParsing "http://127.0.0.1:$($script:uiPort)/json").Content | ConvertFrom-Json   # stored first: piped directly, PS 5.1 passes the whole array as one item
  $t = $pages | Where-Object { $_.url -like "http://tauri.localhost/*" -and $_.url -notmatch "window=settings" } | Select-Object -First 1
  node (Join-Path $PSScriptRoot "ui-eval.mjs") $t.webSocketDebuggerUrl $js   # a file: Windows PowerShell mangles long quoted "node -e" code
}
function Shot($s, [string]$name, [string]$title = "") {
  Start-Sleep -Milliseconds 900
  $h = (Get-Process -Id $s.pid).MainWindowHandle
  if ($title) { $h = [W]::Find($title) }
  if ($h -eq [IntPtr]::Zero) { Write-Output "no window for $name"; return }
  # PrintWindow with "full content" draws the window itself, even if something covers it.
  $r = New-Object W+R
  [W]::GetClientRect($h, [ref]$r) | Out-Null
  $bmp = New-Object System.Drawing.Bitmap ($r.Rt - $r.L), ($r.B - $r.T)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $hdc = $g.GetHdc()
  [W]::PrintWindow($h, $hdc, 3) | Out-Null
  $g.ReleaseHdc($hdc)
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
    if ($layout -eq "side") { Start-Sleep 3; Ui "Seek.closeOverlay && Seek.closeOverlay(true)"; Shot $s "$theme-new-tab" }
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
