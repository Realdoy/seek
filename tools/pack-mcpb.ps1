# Packs seek-mcp as a Claude Desktop extension (Seek.mcpb): double-click it,
# or drag it into Claude Desktop › Settings › Extensions, and Claude can see
# and use Seek's tabs (Seek › Settings › Claude › "Let Claude control Seek").
#   powershell -ExecutionPolicy Bypass -File tools\pack-mcpb.ps1
# Needs target\release\seek-mcp.exe (release.ps1 builds it). Writes
# src-tauri\target\release\bundle\Seek.mcpb.
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$tauri = Join-Path $root "src-tauri"
$version = (Get-Content (Join-Path $tauri "tauri.conf.json") -Raw | ConvertFrom-Json).version
$exe = Join-Path $tauri "target\release\seek-mcp.exe"
if (-not (Test-Path $exe)) { throw "Build seek-mcp first: cargo build --release --bin seek-mcp" }

$work = Join-Path $env:TEMP ("seek-mcpb-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
New-Item -ItemType Directory (Join-Path $work "server") | Out-Null
Copy-Item $exe (Join-Path $work "server\seek-mcp.exe")
Copy-Item (Join-Path $tauri "icons\icon.png") (Join-Path $work "icon.png")
Copy-Item (Join-Path $root "ui\licences.txt") (Join-Path $work "licences.txt")

$tool = { param($n, $d) [ordered]@{ name = $n; description = $d } }
$manifest = [ordered]@{
  manifest_version = "0.2"
  name             = "seek-browser"
  display_name     = "Seek browser"
  version          = $version
  description      = "Lets Claude see and use the tabs in Seek, your browser on this PC."
  long_description = "Claude can list your Seek tabs, open pages, read them, click, type and take screenshots. It sees the page you're on when you say 'this page', and asks you on a card in Seek before it buys, sends or posts anything. Turn it on in Seek: Settings > AI agents > Let AI agents use Seek. Reading tools are marked read-only, so you can always-allow them in one go. Private tabs are never shown, and password fields are never typed into."
  author           = [ordered]@{ name = "Realdoy"; url = "https://github.com/Realdoy/seek" }
  homepage         = "https://github.com/Realdoy/seek"
  icon             = "icon.png"
  server           = [ordered]@{
    type        = "binary"
    entry_point = "server/seek-mcp.exe"
    mcp_config  = [ordered]@{ command = '${__dirname}/server/seek-mcp.exe'; args = @(); env = [ordered]@{} }
  }
  tools            = @(
    (& $tool "user_view" "See the page you're on in Seek and the text you selected"),
    (& $tool "ask_user" "Ask you something on a card in Seek (before buying, sending or posting)"),
    (& $tool "list_tabs" "List the tabs open in Seek"),
    (& $tool "open_url" "Open an address or a search in a new tab (in Claude's own space, in the background)"),
    (& $tool "select_tab" "Bring a tab to the front"),
    (& $tool "close_tab" "Close a tab"),
    (& $tool "navigate" "Go to an address in a tab"),
    (& $tool "go" "Back, forward or reload"),
    (& $tool "read_page" "Read a page's text, links, buttons and fields, also in frames and shadow DOM"),
    (& $tool "click" "Click a link or button"),
    (& $tool "type" "Type into a field"),
    (& $tool "press_key" "Press a key (Escape, Enter, arrows, shortcuts)"),
    (& $tool "upload_file" "Put files from allowed folders into a page's upload box"),
    (& $tool "scroll" "Scroll a page"),
    (& $tool "wait" "Wait for text to show up on a page"),
    (& $tool "run_steps" "Do several steps in one go"),
    (& $tool "save_routine" "Save what Claude did as a one-click routine"),
    (& $tool "run_routine" "Run one of your saved routines"),
    (& $tool "screenshot" "See what a tab looks like")
  )
  compatibility    = [ordered]@{ platforms = @("win32") }
  license          = "MIT"
}
[IO.File]::WriteAllText((Join-Path $work "manifest.json"), ($manifest | ConvertTo-Json -Depth 6))

$out = Join-Path $tauri "target\release\bundle\Seek.mcpb"
New-Item -ItemType Directory (Split-Path $out) -Force | Out-Null
if (Test-Path $out) { Remove-Item $out }
# Entry names with "/" (Windows PowerShell's own zip writes "\", which other tools misread).
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$zip = [IO.Compression.ZipFile]::Open($out, "Create")
foreach ($f in Get-ChildItem $work -Recurse -File) {
  $name = $f.FullName.Substring($work.Length + 1).Replace("\", "/")
  [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $f.FullName, $name)
}
$zip.Dispose()
Remove-Item $work -Recurse -Force
Write-Host "Packed $out"
