# Builds the signed Seek installer and publishes it as a GitHub Release that
# installed copies of Seek update themselves from.
#   powershell -ExecutionPolicy Bypass -File release.ps1
# Bump "version" in src-tauri/tauri.conf.json (and Cargo.toml) first, and write
# docs/release-notes-<version>.md: Seek shows it to everyone who updates.
# The signing key stays outside the repo: %USERPROFILE%\.seek-keys
# (seek-updater.key + password.txt). GitHub Actions does the same on a tag
# push when the repo has the TAURI_SIGNING_PRIVATE_KEY(_PASSWORD) secrets.
param([switch]$NoPublish)
$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
$tauri = Join-Path $root "src-tauri"
$version = (Get-Content (Join-Path $tauri "tauri.conf.json") -Raw | ConvertFrom-Json).version
$tag = "v$version"

# What's new, for the release page, the "ready" card and the card after the update
# (built in, so it has to be this file). Without it nothing is released.
$notesPath = Join-Path $root "docs\release-notes-$version.md"
if (-not (Test-Path $notesPath)) { throw "Write what's new in docs\release-notes-$version.md first (a line '- ...' for each thing)." }
$notes = [IO.File]::ReadAllText($notesPath).Replace("`r", "").Trim()
if ($notes -notmatch "(?m)^- \S") { throw "docs\release-notes-$version.md says nothing new (no line '- ...')." }

if (-not $env:TAURI_SIGNING_PRIVATE_KEY) {
  $keys = Join-Path $env:USERPROFILE ".seek-keys"
  $env:TAURI_SIGNING_PRIVATE_KEY = (Get-Content (Join-Path $keys "seek-updater.key") -Raw).Trim()
  $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = (Get-Content (Join-Path $keys "password.txt") -Raw).Trim()
}

Push-Location $tauri
try {
  # seek-mcp.exe goes into the installer as a resource, so build it first.
  # Building anything asks for that file to be there: an empty one in a cleaned folder.
  $mcp = Join-Path $tauri "target\release\seek-mcp.exe"
  if (-not (Test-Path $mcp)) { New-Item $mcp -ItemType File -Force | Out-Null }
  cargo build --release --bin seek-mcp
  if ($LASTEXITCODE) { throw "seek-mcp build failed" }
  npx --yes @tauri-apps/cli@2 build
  if ($LASTEXITCODE) { throw "tauri build failed" }
} finally { Pop-Location }

$nsis = Join-Path $tauri "target\release\bundle\nsis"
$setup = Get-ChildItem $nsis -Filter "Seek_${version}_x64-setup.exe" | Select-Object -First 1
if (-not $setup) { throw "No installer for $version in $nsis" }
$sig = (Get-Content "$($setup.FullName).sig" -Raw).Trim()
$url = "https://github.com/Realdoy/seek/releases/download/$tag/$($setup.Name)"
$latest = [ordered]@{
  version   = $version
  notes     = $notes
  pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
  platforms = [ordered]@{ "windows-x86_64" = [ordered]@{ signature = $sig; url = $url } }
}
$latestPath = Join-Path $nsis "latest.json"
[IO.File]::WriteAllText($latestPath, ($latest | ConvertTo-Json -Depth 5))
Write-Host "Built $($setup.Name) and latest.json"
# The Claude Desktop extension (seek-mcp), as its own download.
& (Join-Path $root "tools\pack-mcpb.ps1")
$mcpb = Join-Path $tauri "target\release\bundle\Seek.mcpb"

if (-not $NoPublish) {
  # The tag must point at exactly what was built: refuse unless HEAD is pushed.
  git -C $root fetch -q origin main
  $head = (git -C $root rev-parse HEAD).Trim()
  git -C $root merge-base --is-ancestor $head origin/main
  if ($LASTEXITCODE) { throw "Push your commits to main first (HEAD $head isn't on origin/main)." }
  gh release create $tag $setup.FullName "$($setup.FullName).sig" $latestPath $mcpb -R Realdoy/seek --target $head --title "Seek $version" --notes-file $notesPath
  if ($LASTEXITCODE) { throw "gh release create failed" }
  Write-Host "Published $tag"
}
