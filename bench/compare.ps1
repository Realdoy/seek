# Seek vs other browsers on this PC: memory, idle CPU, start-up time, disk size.
#   powershell -ExecutionPolicy Bypass -File bench\compare.ps1            # 3 runs, ~2 h
#   powershell -ExecutionPolicy Bypass -File bench\compare.ps1 -Quick     # 1 short run, to try it
#
# Fair-play rules it follows:
# - Every browser runs with a fresh, empty temporary profile (Seek too, via SEEK_DATA_DIR),
#   so no extensions, no history, no sync. Your real profiles and open browsers are never touched.
# - Only the processes of the instance it started are measured (its process tree, plus any
#   process whose command line names its temporary profile), and only those are closed.
# - Same sites in the same order, opened 3 s apart, in front; then it waits before measuring.
# - Browsers are started through WMI, outside the Claude app's container, like a normal start.
# Memory = private bytes (what Task Manager calls "Memory"), summed over the instance's processes.
param(
  [int]$Runs = 3,
  [string[]]$Browsers = @("Seek", "Chrome", "Edge", "Brave", "Firefox", "Opera", "Vivaldi"),
  [int]$SettleSec = 60,
  [int]$LongWaitMin = 6,
  [string]$SeekExe = "",   # default: the installed Seek (needs 0.4.0+ for SEEK_DATA_DIR)
  [switch]$Quick,
  [switch]$DryRun          # no browsers: fake numbers, to test saving
)
$ErrorActionPreference = "Stop"
if ($Quick) { $Runs = 1; $SettleSec = 15; $LongWaitMin = 1 }
$root = Split-Path $PSScriptRoot -Parent
$out = Join-Path $PSScriptRoot "results.json"
# Plain strings: lines from Get-Content carry hidden provider data that makes ConvertTo-Json hang.
$sites = @(Get-Content (Join-Path $PSScriptRoot "sites.txt") | Where-Object { $_ -and -not $_.StartsWith("#") } | Select-Object -First 10 | ForEach-Object { [string]$_.ToString() })
$cores = (Get-CimInstance Win32_ComputerSystem).NumberOfLogicalProcessors

# ---------------------------------------------------------------- the browsers on this PC
function First-Existing([string[]]$paths) { $paths | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1 }
function Folder-MB([string]$dir) {
  if (-not $dir -or -not (Test-Path $dir)) { return $null }
  [math]::Round(((Get-ChildItem $dir -Recurse -File -Force -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum) / 1MB, 1)
}
$known = [ordered]@{
  Seek    = First-Existing @($SeekExe, "$env:LOCALAPPDATA\Seek\seek.exe")
  Chrome  = First-Existing @("$env:ProgramFiles\Google\Chrome\Application\chrome.exe", "$env:LOCALAPPDATA\Google\Chrome\Application\chrome.exe")
  Edge    = First-Existing @("${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe", "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe")
  Brave   = First-Existing @("$env:ProgramFiles\BraveSoftware\Brave-Browser\Application\brave.exe", "$env:LOCALAPPDATA\BraveSoftware\Brave-Browser\Application\brave.exe")
  Firefox = First-Existing @("$env:ProgramFiles\Mozilla Firefox\firefox.exe", "$env:LOCALAPPDATA\Mozilla Firefox\firefox.exe", "$env:LOCALAPPDATA\Microsoft\WindowsApps\firefox.exe")
  Opera   = First-Existing @("$env:LOCALAPPDATA\Programs\Opera\opera.exe")
  Vivaldi = First-Existing @("$env:LOCALAPPDATA\Vivaldi\Application\vivaldi.exe")
}
# "-Browsers Seek,Chrome" arrives as one string when started with -File: split it.
$Browsers = @($Browsers | ForEach-Object { $_ -split "," } | ForEach-Object { $_.Trim() } | Where-Object { $_ })
$list = @($Browsers | Where-Object { $known[$_] })
if (-not $list.Count) { throw "None of these browsers is installed: $($Browsers -join ', ')" }
$skipped = @($Browsers | Where-Object { -not $known[$_] })

function Info($name) {
  $exe = $known[$name]
  $ver = $null; $disk = $null; $extra = @{}
  switch ($name) {
    "Seek" {
      $ver = (Get-Item $exe).VersionInfo.ProductVersion
      $disk = Folder-MB (Split-Path $exe)
      $wv = Get-ChildItem "${env:ProgramFiles(x86)}\Microsoft\EdgeWebView\Application" -Directory -ErrorAction SilentlyContinue | Where-Object Name -match '^\d' | Sort-Object Name | Select-Object -Last 1
      if ($wv) { $extra.webview2_runtime_mb = Folder-MB $wv.FullName; $extra.webview2_version = $wv.Name }
      $setup = Get-ChildItem (Join-Path $root "src-tauri\target\release\bundle\nsis") -Filter "Seek_${ver}_x64-setup.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
      if ($setup) { $extra.installer_mb = [math]::Round($setup.Length / 1MB, 1) }
    }
    "Firefox" {
      $pkg = Get-AppxPackage -Name "Mozilla.MozillaFirefox" -ErrorAction SilentlyContinue | Select-Object -First 1
      if ($pkg -and $exe -like "*WindowsApps*") { $ver = $pkg.Version; $disk = Folder-MB $pkg.InstallLocation }
      else { $ver = (Get-Item $exe).VersionInfo.ProductVersion; $disk = Folder-MB (Split-Path $exe) }
    }
    default {
      $ver = (Get-Item $exe).VersionInfo.ProductVersion
      # Chromium keeps the current version in a subfolder next to the exe; count both.
      $disk = Folder-MB (Split-Path $exe)
    }
  }
  [ordered]@{ version = "$ver"; disk_mb = $disk; extra = $extra }
}

# ---------------------------------------------------------------- processes
function Start-Outside([string]$cmd, [string]$dir = $env:TEMP) {
  # Store-app aliases (WindowsApps\firefox.exe) can't be started directly: let "start" resolve them.
  if ($cmd -match '^"([^"]*\\WindowsApps\\[^"]+)"(.*)$') { $cmd = "cmd /c start `"`" `"$($Matches[1])`"$($Matches[2])" }
  $r = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = $cmd; CurrentDirectory = $dir }
  if ($r.ReturnValue -ne 0) { throw "couldn't start: $cmd" }
  [int]$r.ProcessId
}
function Get-Tree([int[]]$rootIds, [string]$marker) {
  $all = Get-CimInstance Win32_Process
  $ids = New-Object System.Collections.Generic.HashSet[int]
  foreach ($r in $rootIds) { [void]$ids.Add($r) }
  if ($marker) { foreach ($p in $all) { if ($p.CommandLine -and $p.CommandLine.Contains($marker)) { [void]$ids.Add([int]$p.ProcessId) } } }
  do {
    $added = $false
    foreach ($p in $all) {
      if (-not $ids.Contains([int]$p.ProcessId) -and $ids.Contains([int]$p.ParentProcessId)) { [void]$ids.Add([int]$p.ProcessId); $added = $true }
    }
  } while ($added)
  @($ids | ForEach-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue } | Where-Object { $_ })
}
function Mem-MB($procs) { [math]::Round((($procs | Measure-Object PrivateMemorySize64 -Sum).Sum) / 1MB, 1) }
function Cpu-Seconds($procs) {
  $t = @{}
  foreach ($p in $procs) { try { $t[$p.Id] = $p.TotalProcessorTime.TotalSeconds } catch {} }
  $t
}

# ---------------------------------------------------------------- one browser, one run
function Run-One([string]$name) {
  $exe = $known[$name]
  $tmp = Join-Path $env:TEMP ("seek-compare-" + $name.ToLower() + "-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
  New-Item -ItemType Directory $tmp | Out-Null
  $chromium = $name -in @("Chrome", "Edge", "Brave", "Opera", "Vivaldi")
  $flags = "--user-data-dir=`"$tmp`" --no-first-run --no-default-browser-check --disable-sync --window-size=1280,820"
  $control = $null
  switch ($name) {
    "Seek" {
      '{"autoUpdate":false,"askedDefault":true,"onboardingDone":"9.9.9","restoreSession":false,"claudeControl":true}' | Set-Content (Join-Path $tmp "settings.json") -Encoding ascii
      # From 2.0.0 Seek asks before an app opens pages: allowed here, in this throwaway profile only.
      '{"version":1,"agents":{"Your agent":{"*":{"read":"allow","act":"allow"}}}}' | Set-Content (Join-Path $tmp "permissions.json") -Encoding ascii
      $shield = Join-Path $env:APPDATA "app.seek.browser\shield.dat"
      if (Test-Path $shield) { Copy-Item $shield $tmp }   # same ad-block lists as the real Seek, without a download
      $launch = "cmd /c set SEEK_DATA_DIR=$tmp&& `"$exe`""
    }
    "Firefox" {
      @(
        'user_pref("browser.shell.checkDefaultBrowser", false);',
        'user_pref("browser.aboutwelcome.enabled", false);',
        'user_pref("browser.startup.homepage_override.mstone", "ignore");',
        'user_pref("startup.homepage_welcome_url", "");',
        'user_pref("startup.homepage_welcome_url.additional", "");',
        'user_pref("browser.startup.page", 0);',
        'user_pref("browser.startup.homepage", "about:blank");',
        'user_pref("browser.newtabpage.enabled", false);',
        'user_pref("datareporting.policy.dataSubmissionPolicyBypassNotification", true);',
        'user_pref("toolkit.telemetry.reportingpolicy.firstRun", false);',
        'user_pref("trailhead.firstrun.didSeeAboutWelcome", true);',
        'user_pref("browser.tabs.warnOnClose", false);'
      ) | Set-Content (Join-Path $tmp "user.js") -Encoding ascii
      $launch = "`"$exe`" -profile `"$tmp`" -width 1280 -height 820 about:blank"
    }
    default { $launch = "`"$exe`" $flags about:blank" }
  }

  $res = [ordered]@{}
  $rootIds = @()
  try {
  $sw = [Diagnostics.Stopwatch]::StartNew()
  $rootId = Start-Outside $launch
  $rootIds = @($rootId)
  # Start-up: until the instance shows a window.
  $startup = $null
  while ($sw.Elapsed.TotalSeconds -lt 30) {
    $w = Get-Tree $rootIds $tmp | Where-Object { $_.MainWindowHandle -ne 0 }
    if ($w) { $startup = [int]$sw.Elapsed.TotalMilliseconds; break }
    Start-Sleep -Milliseconds 50
  }
  $res.startup_ms = $startup

  function Open-Site([string]$url) {
    if ($name -eq "Seek") {
      if (-not $script:ctl) {
        $cf = Join-Path $tmp "control.json"
        for ($i = 0; $i -lt 100 -and -not (Test-Path $cf); $i++) { Start-Sleep -Milliseconds 100 }
        $script:ctl = Get-Content $cf -Raw | ConvertFrom-Json
      }
      $body = @{ tool = "open_url"; args = @{ url = $url; background = $false } } | ConvertTo-Json -Compress
      Invoke-WebRequest -UseBasicParsing -Method Post -Uri "http://127.0.0.1:$($script:ctl.port)/call" -Headers @{ Authorization = "Bearer $($script:ctl.token)" } -Body $body -ContentType "application/json" -TimeoutSec 60 | Out-Null
    } elseif ($name -eq "Firefox") {
      Start-Outside "`"$exe`" -profile `"$tmp`" -new-tab `"$url`"" | Out-Null
    } else {
      Start-Outside "`"$exe`" --user-data-dir=`"$tmp`" `"$url`"" | Out-Null
    }
  }
  $script:ctl = $null

  Start-Sleep -Seconds $SettleSec
  $res.ram_idle_mb = Mem-MB (Get-Tree $rootIds $tmp)

  foreach ($u in $sites[0..4]) { Open-Site $u; Start-Sleep -Seconds 3 }
  Start-Sleep -Seconds $SettleSec
  $res.ram_5tabs_mb = Mem-MB (Get-Tree $rootIds $tmp)

  foreach ($u in $sites[5..9]) { Open-Site $u; Start-Sleep -Seconds 3 }
  $tenOpened = Get-Date
  Start-Sleep -Seconds $SettleSec
  $procs = Get-Tree $rootIds $tmp
  $res.ram_10tabs_mb = Mem-MB $procs
  $res.processes_10tabs = $procs.Count

  # Idle CPU with 10 tabs: CPU time used over 60 s, as % of the whole machine (all cores).
  $a = Cpu-Seconds $procs; $t0 = Get-Date
  Start-Sleep -Seconds ([math]::Min(60, $SettleSec))
  $procs2 = Get-Tree $rootIds $tmp; $b = Cpu-Seconds $procs2; $span = ((Get-Date) - $t0).TotalSeconds
  $used = 0.0
  foreach ($id in $b.Keys) { $used += $b[$id] - ($(if ($a.ContainsKey($id)) { $a[$id] } else { 0 })) }
  $res.cpu_idle_10tabs_pct = [math]::Round(100 * $used / ($span * $cores), 2)
  $res.cpu_idle_10tabs_core_pct = [math]::Round(100 * $used / $span, 1)

  # After a few minutes: Seek puts background tabs to sleep; others use their defaults.
  $wait = $tenOpened.AddMinutes($LongWaitMin) - (Get-Date)
  if ($wait.TotalSeconds -gt 0) { Start-Sleep -Seconds ([int]$wait.TotalSeconds) }
  $res.ram_10tabs_after_6min_mb = Mem-MB (Get-Tree $rootIds $tmp)
  } finally {
    # Close only this instance (also after a failure), then remove its temporary profile.
    $procs = Get-Tree $rootIds $tmp
    foreach ($p in $procs) { try { [void]$p.CloseMainWindow() } catch {} }
    Start-Sleep -Seconds 4
    foreach ($p in (Get-Tree $rootIds $tmp)) { try { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue } catch {} }
    Start-Sleep -Seconds 3
    for ($i = 0; $i -lt 10 -and (Test-Path $tmp); $i++) { Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue; Start-Sleep -Seconds 1 }
  }
  $res
}

# ---------------------------------------------------------------- run everything
$os = Get-CimInstance Win32_OperatingSystem
$machine = "{0}, {1} GB RAM, {2} build {3}" -f (Get-CimInstance Win32_Processor).Name.Trim(), [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB), $os.Caption, $os.BuildNumber
$infos = @{}
foreach ($n in $list) { Write-Output ("[{0}] info {1}" -f (Get-Date -Format "HH:mm:ss"), $n); $infos[$n] = Info $n }
Write-Output ("[{0}] browsers: {1}" -f (Get-Date -Format "HH:mm:ss"), ($list -join ", "))
$raw = @{}
foreach ($n in $list) { $raw[$n] = New-Object System.Collections.ArrayList }
$metrics = @("startup_ms", "ram_idle_mb", "ram_5tabs_mb", "ram_10tabs_mb", "ram_10tabs_after_6min_mb", "cpu_idle_10tabs_pct", "cpu_idle_10tabs_core_pct")

function Median($xs) {
  $v = @($xs | Where-Object { $_ -ne $null } | Sort-Object)
  if (-not $v.Count) { return $null }
  if ($v.Count % 2) { return $v[[int][math]::Floor($v.Count / 2)] }
  [math]::Round(($v[$v.Count / 2 - 1] + $v[$v.Count / 2]) / 2, 2)
}

function Save {
  # Plain objects and arrays only: Windows PowerShell's ConvertTo-Json chokes on nested lists.
  $browsers = @(foreach ($n in $list) {
    $o = [ordered]@{ name = $n; version = $infos[$n].version; installer_mb = $null; disk_mb = $infos[$n].disk_mb }
    foreach ($k in $infos[$n].extra.Keys) { $o[$k] = $infos[$n].extra[$k] }
    foreach ($m in $metrics) { $o[$m] = Median @($raw[$n] | ForEach-Object { $_.$m }) }
    $o.runs = $raw[$n].Count
    [pscustomobject]$o
  })
  $rawOut = [ordered]@{}
  foreach ($n in $list) { $rawOut[$n] = @($raw[$n] | ForEach-Object { $_ }) }; if ($DryRun) { Write-Output "  save: raw ok" }
  $doc = [ordered]@{
    measured = (Get-Date).ToString("yyyy-MM-dd")
    machine = $machine
    notes = "Each browser started with a fresh temporary profile (Seek: SEEK_DATA_DIR) and no extensions, through WMI. Memory is private bytes summed over that instance's processes only. Sites from bench/sites.txt (first 10), opened 3 s apart in front: idle = 1 blank tab after $SettleSec s; 5 and 10 tabs measured $SettleSec s after the last one opened; 'after 6 min' is $LongWaitMin min after the 10th tab (Seek puts hidden tabs to sleep; other browsers use their own defaults). CPU = CPU time over 60 s idle with 10 tabs, as % of all $cores logical cores (core_pct = % of one core). Start-up = launch to first window. Medians of $Runs run(s); run order rotates. Ad blocking is on by default in Seek and Brave, not in Chrome, Edge or Firefox, which changes memory on ad-heavy sites. Seek's disk_mb is Seek alone; it also needs the Microsoft Edge WebView2 Runtime that Windows already has (webview2_runtime_mb). The PC was in normal use, so numbers can wobble."
    skipped = @($skipped | ForEach-Object { "$_ (not installed)" })
    sites = @($sites | ForEach-Object { "$_" })
    browsers = $browsers
    raw = [pscustomobject]$rawOut
  }
  if ($DryRun) { Write-Output "  save: doc ok" }; $json = [pscustomobject]$doc | ConvertTo-Json -Depth 8; if ($DryRun) { Write-Output "  save: json ok" }; [IO.File]::WriteAllText($out, $json)
}

for ($r = 0; $r -lt $Runs; $r++) {
  $order = @($list[$r..($list.Count - 1)]) + @(if ($r) { $list[0..($r - 1)] })
  $order = @($order | Where-Object { $_ })
  foreach ($n in $order) {
    Write-Output ("[{0}] run {1}/{2}: {3}" -f (Get-Date -Format "HH:mm:ss"), ($r + 1), $Runs, $n)
    try {
      $res = if ($DryRun) { [ordered]@{ startup_ms = 500; ram_idle_mb = 200.5; ram_5tabs_mb = 1000; ram_10tabs_mb = 1800; processes_10tabs = 20; cpu_idle_10tabs_pct = 0.1; cpu_idle_10tabs_core_pct = 2; ram_10tabs_after_6min_mb = 1600 } } else { Run-One $n }
      $res.run = $r + 1
      [void]$raw[$n].Add([pscustomobject]$res)
      Write-Output ("    " + (($res.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" }) -join "  "))
    } catch { Write-Output "    failed: $_ $($_.ScriptStackTrace)" }
    Write-Output ("[{0}] saving" -f (Get-Date -Format "HH:mm:ss"))
    Save
    Write-Output ("[{0}] saved" -f (Get-Date -Format "HH:mm:ss"))
  }
}
Save

# ---------------------------------------------------------------- RESULTS.md (English + German)
$doc = Get-Content $out -Raw | ConvertFrom-Json
function Cell($v, $unit) { if ($null -eq $v) { "–" } else { "$v$unit" } }
$rows = foreach ($b in $doc.browsers) {
  "| $($b.name) $($b.version) | $(Cell $b.ram_idle_mb ' MB') | $(Cell $b.ram_5tabs_mb ' MB') | $(Cell $b.ram_10tabs_mb ' MB') | $(Cell $b.ram_10tabs_after_6min_mb ' MB') | $(Cell $b.cpu_idle_10tabs_pct ' %') | $(Cell $b.startup_ms ' ms') | $(Cell $b.disk_mb ' MB') |"
}
$md = @"
# Browser comparison / Browser-Vergleich

Measured $($doc.measured) on $($doc.machine). Medians of $Runs run(s). Lower is better everywhere.
Gemessen am $($doc.measured) auf $($doc.machine). Median aus $Runs Durchgängen. Überall gilt: weniger ist besser.

## English

| Browser | RAM, 1 blank tab | RAM, 5 tabs | RAM, 10 tabs | RAM, 10 tabs after $LongWaitMin min | CPU idle, 10 tabs | Start-up | Disk |
|---|---|---|---|---|---|---|---|
$($rows -join "`n")

How: every browser starts with a fresh, empty profile and no extensions; memory is the private memory of that browser's own processes; the same $($sites.Count) sites open in the same order. CPU is the share of all $cores logical cores used while idle. Start-up is launch to first window.

Caveats: Seek and Brave block ads by default, Chrome and Firefox don't, which lowers memory on ad-heavy sites. Seek's disk size doesn't include the Microsoft Edge WebView2 Runtime that Windows already has ($((($doc.browsers | Where-Object name -eq 'Seek').webview2_runtime_mb)) MB). Each browser's own memory saver was left at its default; Seek puts hidden tabs to sleep after a few minutes. The PC was in normal use. $(if ($doc.skipped.Count) { "Not measured: " + ($doc.skipped -join ', ') + "." })

## Deutsch

| Browser | RAM, 1 leerer Tab | RAM, 5 Tabs | RAM, 10 Tabs | RAM, 10 Tabs nach $LongWaitMin Min. | CPU im Leerlauf, 10 Tabs | Start | Speicherplatz |
|---|---|---|---|---|---|---|---|
$($rows -join "`n")

So gemessen: Jeder Browser startet mit einem frischen, leeren Profil ohne Erweiterungen; gemessen wird der private Arbeitsspeicher seiner eigenen Prozesse; dieselben $($sites.Count) Seiten in derselben Reihenfolge. CPU ist der Anteil aller $cores logischen Kerne im Leerlauf. Start = vom Aufruf bis zum ersten Fenster.

Hinweise: Seek und Brave blockieren Werbung von Haus aus, Chrome und Firefox nicht – das senkt den Speicherbedarf auf werbelastigen Seiten. Seeks Speicherplatz enthält nicht die Microsoft-Edge-WebView2-Runtime, die Windows schon mitbringt. Die Speichersparfunktionen der Browser blieben auf Standard; Seek schickt versteckte Tabs nach ein paar Minuten schlafen. Der PC wurde nebenbei normal benutzt.

Raw numbers: [results.json](results.json). Script: [compare.ps1](compare.ps1).
"@
[IO.File]::WriteAllText((Join-Path $PSScriptRoot "RESULTS.md"), $md, (New-Object System.Text.UTF8Encoding $false))
Write-Output "Saved $out and RESULTS.md"
