# Brings the bugs recorded on the TV (the wheel button held for 4.5 seconds, or "Record a bug" in Quick Settings;
# scarletd/src/capture.rs) to this PC, into bugs\ of this project. That folder is not in Git and nothing is sent anywhere else.
# Each bug has a folder: screen.jpg (the whole screen), state.json (what Scarlet or the page in front knew of itself),
# service.log and buttons.log (what happened before). They stay on the TV unless -Remove is given.
# Usage:  .\tools\get-bugs.ps1            (TV 10.0.0.6)
#         .\tools\get-bugs.ps1 -Remove    (those that arrived whole are deleted on the TV)
param([string]$Tv = "10.0.0.6", [switch]$Remove)
$ErrorActionPreference = "Stop"
$ssh = "$env:WINDIR\System32\OpenSSH\ssh.exe"
$scp = "$env:WINDIR\System32\OpenSSH\scp.exe"
$key = Join-Path $env:USERPROFILE ".ssh\aurora_tv_ed25519"
$options = @("-i", $key, "-o", "BatchMode=yes", "-o", "ConnectTimeout=8")
$there = "/media/developer/aurora/bugs"
$here = Join-Path (Split-Path $PSScriptRoot -Parent) "bugs"
$names = @(& $ssh @options "root@$Tv" "ls $there 2>/dev/null | grep -E '^bug-[0-9]+$'")
if ($LASTEXITCODE -eq 255) { Write-Host "The TV does not answer." -ForegroundColor Yellow; exit 1 }
if (-not $names) { Write-Host "No bugs recorded on the TV."; exit 0 }
New-Item -ItemType Directory -Force $here | Out-Null
foreach ($name in $names) {
  $folder = Join-Path $here $name
  if (-not (Test-Path (Join-Path $folder "state.json"))) {
    # Into a folder of its own first: what stands under its name here is whole. The TV writes state.json last.
    $new = Join-Path $here ".new"
    if (Test-Path $new) { Remove-Item -Recurse -Force $new }
    New-Item -ItemType Directory -Force $new | Out-Null
    & $scp -q @options -r "root@${Tv}:$there/$name" $new
    $got = Join-Path $new $name
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path (Join-Path $got "state.json"))) { Write-Host "$name did not arrive whole; it stays on the TV." -ForegroundColor Yellow; continue }
    if (Test-Path $folder) { Remove-Item -Recurse -Force $folder }
    Move-Item $got $folder
    Remove-Item -Recurse -Force $new
  }
  try { $state = Get-Content -Raw -Encoding UTF8 (Join-Path $folder "state.json") | ConvertFrom-Json }
  catch { Write-Host "$name arrived, but its state.json cannot be read." -ForegroundColor Yellow; continue }
  Write-Host ("{0}  {1}  in front: {2}  ({3})" -f $name, $state.at, $state.front, $state.how) -ForegroundColor Green
  if ($Remove) { & $ssh @options "root@$Tv" "rm -rf $there/$name" | Out-Null }
}
Write-Host "In $here"
