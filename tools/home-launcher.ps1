# Which launcher is the TV's Home: Scarlet or Aurora. They are separate programs, so neither has a switch for the other.
# Usage:  .\tools\home-launcher.ps1                 says which one it is
#         .\tools\home-launcher.ps1 -To scarlet     or  -To aurora
param([ValidateSet("", "scarlet", "aurora")][string]$To = "", [string]$Tv = "10.0.0.6")
$ErrorActionPreference = "Stop"
$ssh = "$env:WINDIR\System32\OpenSSH\ssh.exe"
$key = Join-Path $env:USERPROFILE ".ssh\aurora_tv_ed25519"
$options = @("-i", $key, "-o", "BatchMode=yes", "-o", "ConnectTimeout=8", "root@$Tv")
$url = "http://127.0.0.1:7777/scarlet/home"
if ($To) {
  $on = if ($To -eq "scarlet") { "true" } else { "false" }
  # The first change to Scarlet installs its package, which takes up to a minute.
  $answer = & $ssh @options "curl -s -m 150 -H 'Content-Type: application/json' -d '{\""on\"":$on}' $url"
} else {
  $answer = & $ssh @options "curl -s -m 10 $url"
}
if ($LASTEXITCODE -ne 0 -or !$answer) { Write-Host "The TV did not answer. Is it on, and is aurorad running?" -ForegroundColor Red; exit 1 }
$state = $answer | ConvertFrom-Json
if ($To -and !$state.ok) { Write-Host "Not changed: $($state.error)" -ForegroundColor Red; exit 1 }
$now = if ($To) { $To } elseif ($state.scarletHome) { "scarlet" } else { "aurora" }
Write-Host "Home is $now." -ForegroundColor Green
if ($state.note) { Write-Host $state.note -ForegroundColor Yellow }
