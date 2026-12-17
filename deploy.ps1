# Deploys Aurora to a rooted LG webOS TV over SSH (Homebrew Channel -> Settings -> SSH Server ON).
# Usage:  .\deploy.ps1            (defaults to 10.0.0.6)
#         .\deploy.ps1 -Tv 10.0.0.6
param([string]$Tv = "10.0.0.6", [switch]$RemoteButtons, [switch]$SoundbarButton, [switch]$DisableMicrophoneButton,
  [switch]$BlockStockHome, [switch]$InputButton,
  [ipaddress]$PlexServerAddress, [ipaddress]$PlexGatewayAddress)
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

$plexRoute = ""
if ($PlexServerAddress -or $PlexGatewayAddress) {
  if (!$PlexServerAddress -or !$PlexGatewayAddress -or
      $PlexServerAddress.AddressFamily -ne "InterNetwork" -or $PlexGatewayAddress.AddressFamily -ne "InterNetwork") {
    throw "Supply both Plex route addresses as IPv4 addresses."
  }
  $plexRoute = "AURORA_PLEX_HOST=$PlexServerAddress AURORA_PLEX_GATEWAY=$PlexGatewayAddress "
}

if (-not (Test-NetConnection $Tv -Port 22 -InformationLevel Quiet -WarningAction SilentlyContinue)) {
  # A TV in standby (Quick Start+) is suspended and answers nothing until it is woken (2.5.4: tools\wake-tv.ps1).
  & (Join-Path $PSScriptRoot "tools\wake-tv.ps1") -Tv $Tv
  if ($LASTEXITCODE -ne 0) {
    Write-Host "SSH (port 22) on $Tv is closed. Turn the TV on, or on the TV: Homebrew Channel > Settings > enable 'SSH Server', then retry." -ForegroundColor Yellow
    exit 1
  }
}

$ssh = "$env:WINDIR\System32\OpenSSH\ssh.exe"
if (-not (Test-Path $ssh)) { $ssh = (Get-Command ssh).Source }
$tar = "$env:WINDIR\System32\tar.exe"
if (-not (Test-Path $tar)) { $tar = (Get-Command tar).Source }

$bundle = Join-Path $env:TEMP "aurora-bundle.tar"
Remove-Item $bundle -ErrorAction SilentlyContinue
& $tar --format ustar -cf $bundle tv dist app
if (-not (Test-Path $bundle)) { Write-Host "Could not create the bundle." -ForegroundColor Red; exit 1 }

Write-Host ""
Write-Host "Connecting to the TV as root..." -ForegroundColor Cyan
Write-Host "(Uses this PC's SSH key; if it asks for a password, the default is alpine.)" -ForegroundColor Cyan
Write-Host ""

$applyButtons = if ($RemoteButtons) { "1" } else { "0" }
$applySoundbarButton = if ($SoundbarButton) { "1" } else { "0" }
$applyMicrophoneButton = if ($DisableMicrophoneButton) { "1" } else { "0" }
$applyInputButton = if ($InputButton) { "1" } else { "0" }
$applyBlockStockHome = if ($BlockStockHome) { "1" } else { "0" }
$remote = "rm -rf /tmp/aurora-dl && mkdir -m 700 /tmp/aurora-dl && tar -xf - -C /tmp/aurora-dl && AURORA_REMOTE_BUTTONS=$applyButtons AURORA_SOUNDBAR_BUTTON=$applySoundbarButton AURORA_MIC_BUTTON=$applyMicrophoneButton AURORA_INPUT_BUTTON=$applyInputButton AURORA_BLOCK_STOCK_HOME=$applyBlockStockHome ${plexRoute}sh /tmp/aurora-dl/tv/install.sh"
$key = Join-Path $env:USERPROFILE ".ssh\aurora_tv_ed25519"
$args2 = @("-o", "StrictHostKeyChecking=accept-new")
if (Test-Path $key) { $args2 += @("-i", $key) }
$p = Start-Process -FilePath $ssh -NoNewWindow -Wait -PassThru -RedirectStandardInput $bundle `
  -ArgumentList ($args2 + @("root@$Tv", "`"$remote`""))
Remove-Item $bundle -ErrorAction SilentlyContinue

if ($p.ExitCode -eq 0) { Write-Host "`nAurora installed." -ForegroundColor Green }
else { Write-Host "`nInstall failed (ssh exit code $($p.ExitCode))." -ForegroundColor Red; exit $p.ExitCode }

# Bug reports the TV kept (no GitHub token on the TV): filed as GitHub issues with this PC's GitHub CLI (2.5.3).
try { & (Join-Path $PSScriptRoot "tools\upload-reports.ps1") -Tv $Tv } catch { Write-Host "Reports not filed: $($_.Exception.Message)" -ForegroundColor Yellow }
