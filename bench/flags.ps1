# Tries WebView2 start-up switches one after another with bench\perf.ps1 (fresh
# profile each, same 10 sites) and prints a table. Never touches your own Seek.
#   powershell -ExecutionPolicy Bypass -File bench\flags.ps1 -SeekExe src-tauri\target\release\seek.exe
param(
  [string]$SeekExe = "$env:LOCALAPPDATA\Seek\seek.exe",
  [int]$Rounds = 1,
  [int]$LongWaitMin = 0,
  [string]$OutDir = (Join-Path $env:TEMP "seek-flags")
)
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory $OutDir -Force | Out-Null
$configs = [ordered]@{
  "base"          = ""
  "nospare"       = "--disable-features=SpareRendererForSitePerProcess"
  "v8size"        = "--js-flags=--optimize-for-size"
  "gpucache"      = "--force-gpu-mem-discardable-limit-mb=96"
  "persite"       = "--process-per-site"
  "limit4"        = "--renderer-process-limit=4"
  "nogpuraster"   = "--disable-gpu-rasterization"
}
for ($r = 1; $r -le $Rounds; $r++) {
  foreach ($k in $configs.Keys) {
    Write-Host "== round $r  $k  $($configs[$k])"
    & (Join-Path $PSScriptRoot "perf.ps1") -SeekExe $SeekExe -Label "$k-$r" -ExtraArgs $configs[$k] -LongWaitMin $LongWaitMin -OutDir $OutDir | Out-Null
  }
}
$rows = foreach ($f in Get-ChildItem $OutDir -Filter "perf-*.json") {
  $d = Get-Content $f.FullName -Raw | ConvertFrom-Json
  [pscustomobject]@{ run = $d.label; empty = $d.empty.total_mb; tabs10 = $d.tabs10.total_mb; gpu = $d.tabs10.gpu_mb; renderer = $d.tabs10.renderer_mb; procs = $d.tabs10.processes; cpu10 = $d.tabs10_cpu.total_core_pct; after = $d.tabs10_after.total_mb }
}
$rows | Sort-Object run | Format-Table -AutoSize | Out-String -Width 200
