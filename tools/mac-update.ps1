# Lets Seek on the Mac and on Linux update itself to a release: signs the release's
# Seek_<version>_mac.app.tar.gz, .deb and .rpm (those that are there) with Seek's
# update key and adds them to latest.json.
#   powershell -ExecutionPolicy Bypass -File tools\mac-update.ps1 -Tag v2.1.5
# Run it on the owner's PC (the key is there, as for release.ps1), after
# release.ps1 and after "publish linux and mac" has put that file on the release.
# -Dir: use the files in this folder and upload nothing (mac-update.yml's test).
param([Parameter(Mandatory)][string]$Tag, [string]$Dir = "", [string]$Base = "https://github.com/Realdoy/seek/releases/download/$Tag")
$ErrorActionPreference = "Stop"
$version = $Tag.TrimStart("v")
$name = "Seek_${version}_mac.app.tar.gz"
$deb = "Seek_${version}_amd64.deb"
$rpm = "Seek-${version}-1.x86_64.rpm"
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
  gh release download $Tag -R Realdoy/seek -D $Dir -p $name -p $deb -p $rpm -p latest.json
  if ($LASTEXITCODE) { throw "the files of $Tag didn't come" }
}
$Dir = (Resolve-Path $Dir).Path
$latestPath = Join-Path $Dir "latest.json"
if (-not (Test-Path $latestPath)) { throw "$Tag has no latest.json" }
$latest = [IO.File]::ReadAllText($latestPath) | ConvertFrom-Json
if ($latest.version -ne $version) { throw "latest.json is for $($latest.version), not $version" }
$signed = @()

function Add-Entry([string]$name, [string[]]$systems) {
  $file = Join-Path $Dir $name
  npx --yes "@tauri-apps/cli@2" signer sign --app-version $version $file | Out-Null
  if ($LASTEXITCODE) { throw "signing $name failed" }
  $entry = [pscustomobject]@{ signature = [IO.File]::ReadAllText("$file.sig").Trim(); url = "$Base/$name" }
  foreach ($s in $systems) { $latest.platforms | Add-Member -NotePropertyName $s -NotePropertyValue $entry -Force }
  $script:signed += "$file.sig"
  Write-Host "Signed $name"
}

# Only sign what it says it is: Seek, in this version.
Push-Location $Dir
try {
  if (Test-Path $name) {
    $plist = (tar -xzOf $name "Seek.app/Contents/Info.plist") -join "`n"
    if ($plist -notmatch "<key>CFBundleShortVersionString</key>\s*<string>$([regex]::Escape($version))</string>") { throw "$name isn't Seek $version" }
    Add-Entry $name "darwin-aarch64", "darwin-x86_64" # one app for both kinds of Mac
  } else { Write-Host "No $name, so the Mac doesn't update itself to this one" }
  if (Test-Path $deb) {
    tar -xf $deb control.tar.gz
    $control = (tar -xzOf control.tar.gz ./control) -join "`n"
    Remove-Item control.tar.gz
    if ($control -notmatch "(?m)^Package: seek$" -or $control -notmatch "(?m)^Version: $([regex]::Escape($version))$") { throw "$deb isn't Seek $version" }
    Add-Entry $deb "linux-x86_64-deb"
  } else { Write-Host "No $deb, so Ubuntu and Debian don't update themselves to this one" }
  if (Test-Path $rpm) {
    # Its own description (the header): name and version. The first 96 bytes only have its name.
    $b = [IO.File]::ReadAllBytes((Join-Path $Dir $rpm))
    function Read-Number([int]$at) { ([int]$b[$at] -shl 24) -bor ([int]$b[$at + 1] -shl 16) -bor ([int]$b[$at + 2] -shl 8) -bor [int]$b[$at + 3] }
    $says = @{}
    if ([BitConverter]::ToString($b, 0, 4) -eq "ED-AB-EE-DB") {
      # The signature comes first, in the same form, filled up to 8 bytes.
      $at = 96 + 16 + 16 * (Read-Number 104) + (Read-Number 108)
      $at += (8 - $at % 8) % 8
      if ([BitConverter]::ToString($b, $at, 3) -eq "8E-AD-E8") {
        $count = Read-Number ($at + 8)
        for ($i = 0; $i -lt $count; $i++) {
          $e = $at + 16 + 16 * $i
          $what = Read-Number $e
          if ($what -ne 1000 -and $what -ne 1001) { continue }
          $from = $at + 16 + 16 * $count + (Read-Number ($e + 8))
          $says[$what] = [Text.Encoding]::ASCII.GetString($b, $from, [Array]::IndexOf($b, [byte]0, $from) - $from)
        }
      }
    }
    if ($says[1000] -ne "seek" -or $says[1001] -ne $version) { throw "$rpm isn't Seek $version" }
    Add-Entry $rpm "linux-x86_64-rpm"
  } else { Write-Host "No $rpm, so Fedora doesn't update itself to this one" }
} finally { Pop-Location }
if (-not $signed) { throw "Nothing to sign in $Dir" }
[IO.File]::WriteAllText($latestPath, ($latest | ConvertTo-Json -Depth 5))
Write-Host "Added to latest.json"

if ($publish) {
  gh release upload $Tag $signed $latestPath -R Realdoy/seek --clobber
  if ($LASTEXITCODE) { throw "gh release upload failed" }
  Write-Host "Seek on the Mac and Linux now updates to $version"
}
