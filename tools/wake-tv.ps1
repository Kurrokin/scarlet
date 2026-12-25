# Wakes the TV with Wake-on-LAN and waits until SSH (port 22) answers (2.5.4).
# With Quick Start+ on, a TV that is "off" is suspended: it answers neither ping nor SSH until it is woken. The C4 wakes on
# a magic packet to its Wi-Fi or wired address ("Turn on via Wi-Fi" / "Turn on via LAN" in the TV's settings).
# Usage:  .\tools\wake-tv.ps1            (10.0.0.6, the C4's Wi-Fi and wired addresses)
#         .\tools\wake-tv.ps1 -Tv 10.0.0.6 -Mac 02:00:5e:10:00:01 -WaitSec 60
# The addresses of your own TV go into tools\tv-mac.txt, one per line; Git leaves that file alone.
param([string]$Tv = "10.0.0.6", [string[]]$Mac = @(), [int]$WaitSec = 60)
if (-not $Mac) {
  $own = Join-Path $PSScriptRoot "tv-mac.txt"
  if (-not (Test-Path $own)) { throw "Give the TV's address with -Mac, or write it into tools\tv-mac.txt" }
  $Mac = Get-Content $own | Where-Object { $_ -match "\S" } | ForEach-Object { $_.Trim() }
}
$ErrorActionPreference = "Stop"

function Test-Ssh([string]$HostName) {
  $client = New-Object System.Net.Sockets.TcpClient
  try {
    $wait = $client.BeginConnect($HostName, 22, $null, $null)
    if (-not $wait.AsyncWaitHandle.WaitOne(1500)) { return $false }
    $client.EndConnect($wait); return $true
  } catch { return $false } finally { $client.Close() }
}

if (Test-Ssh $Tv) { Write-Host "The TV answers SSH ($Tv)."; exit 0 }

$targets = @([System.Net.IPAddress]::Broadcast)
$parts = $Tv.Split(".")
if ($parts.Count -eq 4) { $targets += [System.Net.IPAddress]::Parse("$($parts[0]).$($parts[1]).$($parts[2]).255") }
$udp = New-Object System.Net.Sockets.UdpClient
$udp.EnableBroadcast = $true
try {
  foreach ($address in $Mac) {
    $bytes = $address -split "[:-]" | ForEach-Object { [Convert]::ToByte($_, 16) }
    if ($bytes.Count -ne 6) { throw "Not a MAC address: $address" }
    $packet = [byte[]](@(0xFF) * 6 + ($bytes * 16))
    foreach ($target in $targets) {
      foreach ($port in 9, 7) { [void]$udp.Send($packet, $packet.Length, (New-Object System.Net.IPEndPoint($target, $port))) }
    }
  }
} finally { $udp.Close() }
Write-Host "Wake-on-LAN sent to $($Mac -join ', '); waiting for SSH on $Tv..."

$until = (Get-Date).AddSeconds($WaitSec)
while ((Get-Date) -lt $until) {
  if (Test-Ssh $Tv) { Write-Host "The TV answers SSH ($Tv)." -ForegroundColor Green; exit 0 }
  Start-Sleep -Seconds 2
}
Write-Host "The TV did not answer SSH within $WaitSec s." -ForegroundColor Yellow
exit 1
