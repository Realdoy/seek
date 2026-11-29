# Seek's memory, the honest way: private memory summed over seek.exe and
# every process it started (the WebView2 browser, GPU, utility and page
# processes), grouped by kind. Run while Seek is open:
#
#   powershell -ExecutionPolicy Bypass -File bench\measure.ps1
#
# Private bytes is what Task Manager's "Memory" column shows; working set
# also counts pages shared with other apps, so it reads higher.
param([string]$Name = "seek")

$all = Get-CimInstance Win32_Process
$roots = $all | Where-Object { $_.Name -eq "$Name.exe" }
if (-not $roots) { Write-Host "Seek is not running ($Name.exe not found)."; exit 1 }

$children = @{}
foreach ($p in $all) {
  if (-not $children.ContainsKey([int]$p.ParentProcessId)) { $children[[int]$p.ParentProcessId] = @() }
  $children[[int]$p.ParentProcessId] += $p
}
$found = New-Object System.Collections.ArrayList
$queue = New-Object System.Collections.Queue
foreach ($r in $roots) { $queue.Enqueue($r) }
while ($queue.Count) {
  $p = $queue.Dequeue()
  [void]$found.Add($p)
  foreach ($c in $children[[int]$p.ProcessId]) { $queue.Enqueue($c) }
}

function Kind($p) {
  if ($p.Name -eq "$Name.exe") { return "seek (app + interface host)" }
  if ($p.CommandLine -match '--type=([a-z-]+)') {
    $t = $Matches[1]
    if ($t -eq "utility" -and $p.CommandLine -match '--utility-sub-type=([\w.]+)') { return "utility: " + $Matches[1] }
    return $t
  }
  return "webview2 browser"
}

$rows = foreach ($p in $found) {
  $proc = Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue
  if (-not $proc) { continue }
  [pscustomobject]@{
    Kind      = Kind $p
    PID       = $p.ProcessId
    PrivateMB = [math]::Round($proc.PrivateMemorySize64 / 1MB, 1)
    WorkingMB = [math]::Round($proc.WorkingSet64 / 1MB, 1)
  }
}
$rows | Sort-Object Kind, PID | Format-Table -AutoSize
$browsers = @($rows | Where-Object Kind -eq "webview2 browser").Count
$total = ($rows | Measure-Object PrivateMB -Sum).Sum
"{0} processes, {1} WebView2 browser process(es) (should be 1), total private memory {2:N1} MB" -f @($rows).Count, $browsers, $total

$exe = Get-Item "$PSScriptRoot\..\src-tauri\target\release\$Name.exe" -ErrorAction SilentlyContinue
if ($exe) { "seek.exe on disk: {0:N1} MB" -f ($exe.Length / 1MB) }
$installer = Get-ChildItem "$PSScriptRoot\..\src-tauri\target\release\bundle\nsis\*.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
if ($installer) { "installer: {0} {1:N1} MB" -f $installer.Name, ($installer.Length / 1MB) }
