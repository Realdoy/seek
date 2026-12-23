# Seek alone: memory, CPU and GPU, split by process kind, for before/after checks.
#   powershell -ExecutionPolicy Bypass -File bench\perf.ps1 -SeekExe <path> -Label before
# Same 10 sites as compare.ps1, fresh temporary profile, started through WMI.
# Writes bench\perf-<Label>.json. Never touches your real Seek or its profile.
param(
  [string]$SeekExe = "$env:LOCALAPPDATA\Seek\seek.exe",
  [string]$Label = "run",
  [int]$SettleSec = 45,
  [int]$LongWaitMin = 6,
  [string]$ExtraArgs = "",   # WebView2 browser arguments to try (merged into Seek's own, 1.7.2+)
  [string]$OutDir = $PSScriptRoot
)
$ErrorActionPreference = "Stop"
$sites = @(Get-Content (Join-Path $PSScriptRoot "sites.txt") | Where-Object { $_ -and -not $_.StartsWith("#") } | Select-Object -First 10 | ForEach-Object { [string]$_.ToString() })
$cores = (Get-CimInstance Win32_ComputerSystem).NumberOfLogicalProcessors
$tmp = Join-Path $env:TEMP ("seek-perf-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
New-Item -ItemType Directory $tmp | Out-Null
'{"autoUpdate":false,"askedDefault":true,"onboardingDone":"9.9.9","restoreSession":false,"claudeControl":true}' | Set-Content (Join-Path $tmp "settings.json") -Encoding ascii
# From 2.0.0 Seek asks before an app opens pages: allowed here, in this throwaway profile only.
'{"version":1,"agents":{"Your agent":{"*":{"read":"allow","act":"allow"}}}}' | Set-Content (Join-Path $tmp "permissions.json") -Encoding ascii
$shield = Join-Path $env:APPDATA "app.seek.browser\shield.dat"
if (Test-Path $shield) { Copy-Item $shield $tmp }
$envArgs = if ($ExtraArgs) { "set SEEK_BROWSER_ARGS=$ExtraArgs&& " } else { "" }
$r = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = "cmd /c set SEEK_DATA_DIR=$tmp&& set SEEK_TIMING=1&& $envArgs`"$SeekExe`" 2> `"$tmp.log`""; CurrentDirectory = $env:TEMP }
$rootId = [int]$r.ProcessId

function Tree {
  $all = Get-CimInstance Win32_Process
  $ids = New-Object System.Collections.Generic.HashSet[int]; [void]$ids.Add($rootId)
  foreach ($p in $all) { if ($p.CommandLine -and $p.CommandLine.Contains($tmp)) { [void]$ids.Add([int]$p.ProcessId) } }
  do { $added = $false; foreach ($p in $all) { if (-not $ids.Contains([int]$p.ProcessId) -and $ids.Contains([int]$p.ParentProcessId)) { [void]$ids.Add([int]$p.ProcessId); $added = $true } } } while ($added)
  @($all | Where-Object { $ids.Contains([int]$_.ProcessId) } | ForEach-Object {
    $gp = Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue
    if ($gp) {
      $kind = if ($_.Name -eq "seek.exe") { "seek" } elseif ($_.CommandLine -match "--type=gpu-process") { "gpu" } elseif ($_.CommandLine -match "--type=renderer") { "renderer" } elseif ($_.CommandLine -match "--type=") { "helper" } elseif ($_.Name -eq "msedgewebview2.exe") { "browser" } else { "other" }
      [pscustomobject]@{ id = [int]$_.ProcessId; kind = $kind; mem = $gp.PrivateMemorySize64; cpu = $gp.TotalProcessorTime.TotalSeconds }
    }
  })
}
function Mem($procs) {
  $o = [ordered]@{ total_mb = [math]::Round((($procs | Measure-Object mem -Sum).Sum) / 1MB, 1) }
  foreach ($k in "seek", "browser", "gpu", "renderer", "helper") { $o["${k}_mb"] = [math]::Round((($procs | Where-Object kind -eq $k | Measure-Object mem -Sum).Sum) / 1MB, 1) }
  $o.processes = $procs.Count
  $o
}
function Cpu([int]$sec) {
  $a = @{}; foreach ($p in (Tree)) { $a[$p.id] = $p }
  Start-Sleep -Seconds $sec
  $b = Tree
  $o = [ordered]@{}
  $sum = @{}
  foreach ($p in $b) { $prev = if ($a.ContainsKey($p.id)) { $a[$p.id].cpu } else { 0 }; $sum[$p.kind] = [double]$sum[$p.kind] + ($p.cpu - $prev) }
  $o.total_core_pct = [math]::Round(100 * (($sum.Values | Measure-Object -Sum).Sum) / $sec, 2)
  foreach ($k in "seek", "browser", "gpu", "renderer") { $o["${k}_core_pct"] = [math]::Round(100 * [double]$sum[$k] / $sec, 2) }
  $o
}
$res = [ordered]@{ label = $Label; exe = $SeekExe; version = (Get-Item $SeekExe).VersionInfo.ProductVersion; args = $ExtraArgs; when = (Get-Date -Format s) }
try {
  $cf = Join-Path $tmp "control.json"
  for ($i = 0; $i -lt 900 -and -not (Test-Path $cf); $i++) { Start-Sleep -Milliseconds 100 }
  if (-not (Test-Path $cf)) {
    $alive = @(Tree).Count
    throw "Seek wrote no control.json in 90 s ($alive processes alive). Files: $((Get-ChildItem $tmp -Name) -join ', '). Log ($tmp.log): $(if (Test-Path "$tmp.log") { Get-Content "$tmp.log" -Raw })"
  }
  $ctl = Get-Content $cf -Raw | ConvertFrom-Json
  function Open([string]$url) {
    $body = @{ tool = "open_url"; args = @{ url = $url; background = $false } } | ConvertTo-Json -Compress
    Invoke-WebRequest -UseBasicParsing -Method Post -Uri "http://127.0.0.1:$($ctl.port)/call" -Headers @{ Authorization = "Bearer $($ctl.token)" } -Body $body -ContentType "application/json" -TimeoutSec 60 | Out-Null
  }
  Start-Sleep -Seconds $SettleSec
  $res.empty = Mem (Tree)
  $res.empty_cpu = Cpu 30
  foreach ($u in $sites) { Open $u; Start-Sleep -Seconds 3 }
  $opened = Get-Date
  Start-Sleep -Seconds $SettleSec
  $res.tabs10 = Mem (Tree)
  $res.tabs10_cpu = Cpu 60
  $wait = $opened.AddMinutes($LongWaitMin) - (Get-Date)
  if ($wait.TotalSeconds -gt 0) { Start-Sleep -Seconds ([int]$wait.TotalSeconds) }
  $res.tabs10_after = Mem (Tree)
  $res.tabs10_after_cpu = Cpu 60
} finally {
  foreach ($p in (Tree)) { try { Stop-Process -Id $p.id -Force -ErrorAction SilentlyContinue } catch {} }
  Start-Sleep -Seconds 3
  for ($i = 0; $i -lt 10 -and (Test-Path $tmp); $i++) { Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue; Start-Sleep -Seconds 1 }
}
$json = $res | ConvertTo-Json -Depth 5
$json | Set-Content (Join-Path $OutDir "perf-$Label.json") -Encoding utf8
$json
