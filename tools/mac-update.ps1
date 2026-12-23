# Lets Seek on the Mac update itself to a release: signs the release's
# Seek_<version>_mac.app.tar.gz with Seek's update key and adds it to latest.json.
#   powershell -ExecutionPolicy Bypass -File tools\mac-update.ps1 -Tag v2.1.5
# Run it on the owner's PC (the key is there, as for release.ps1), after
# release.ps1 and after "publish linux and mac" has put that file on the release.
# -Dir: use the files in this folder and upload nothing (mac-update.yml's test).
param([Parameter(Mandatory)][string]$Tag, [string]$Dir = "", [string]$Base = "https://github.com/Realdoy/seek/releases/download/$Tag")
$ErrorActionPreference = "Stop"
$version = $Tag.TrimStart("v")
$name = "Seek_${version}_mac.app.tar.gz"
$publish = -not $Dir

if (-not $env:TAURI_SIGNING_PRIVATE_KEY) {
  $keys = Join-Path $env:USERPROFILE ".seek-keys"
  $env:TAURI_SIGNING_PRIVATE_KEY = (Get-Content (Join-Path $keys "seek-updater.key") -Raw).Trim()
  $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = (Get-Content (Join-Path $keys "password.txt") -Raw).Trim()
}

if ($publish) {
  $Dir = Join-Path ([IO.Path]::GetTempPath()) "seek-mac-$version"
  if (Test-Path $Dir) { Remove-Item $Dir -Recurse -Force }
  New-Item $Dir -ItemType Directory | Out-Null
  gh release download $Tag -R Realdoy/seek -D $Dir -p $name -p latest.json
  if ($LASTEXITCODE) { throw "$Tag needs both $name and latest.json" }
}
$Dir = (Resolve-Path $Dir).Path
$file = Join-Path $Dir $name
$latestPath = Join-Path $Dir "latest.json"

# Only sign what it says it is: Seek.app, in this version.
Push-Location $Dir
try { $plist = (tar -xzOf $name "Seek.app/Contents/Info.plist") -join "`n" } finally { Pop-Location }
if ($plist -notmatch "<key>CFBundleShortVersionString</key>\s*<string>$([regex]::Escape($version))</string>") { throw "$name isn't Seek $version" }
$latest = [IO.File]::ReadAllText($latestPath) | ConvertFrom-Json
if ($latest.version -ne $version) { throw "latest.json is for $($latest.version), not $version" }

npx --yes "@tauri-apps/cli@2" signer sign --app-version $version $file | Out-Null
if ($LASTEXITCODE) { throw "signing failed" }
$entry = [pscustomobject]@{ signature = [IO.File]::ReadAllText("$file.sig").Trim(); url = "$Base/$name" }
# One app for both kinds of Mac.
foreach ($mac in "darwin-aarch64", "darwin-x86_64") {
  $latest.platforms | Add-Member -NotePropertyName $mac -NotePropertyValue $entry -Force
}
[IO.File]::WriteAllText($latestPath, ($latest | ConvertTo-Json -Depth 5))
Write-Host "Signed $name and added it to latest.json"

if ($publish) {
  gh release upload $Tag "$file.sig" $latestPath -R Realdoy/seek --clobber
  if ($LASTEXITCODE) { throw "gh release upload failed" }
  Write-Host "Seek on the Mac now updates to $version"
}
