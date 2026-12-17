# Runs a local shell script on the TV as root (script goes over stdin, so no quoting problems).
param([Parameter(Mandatory = $true)][string]$Script, [string]$Tv = "10.0.0.6", [int]$TimeoutSec = 90)
$ssh = "$env:WINDIR\System32\OpenSSH\ssh.exe"
$key = Join-Path $env:USERPROFILE ".ssh\aurora_tv_ed25519"
$out = [IO.Path]::GetTempFileName(); $err = [IO.Path]::GetTempFileName()
$p = Start-Process -FilePath $ssh -NoNewWindow -PassThru -RedirectStandardInput $Script -RedirectStandardOutput $out -RedirectStandardError $err `
  -ArgumentList @("-i", $key, "-o", "BatchMode=yes", "root@$Tv", "sh -s")
if (-not $p.WaitForExit($TimeoutSec * 1000)) { $p.Kill(); "TIMEOUT" }
Get-Content $out; Get-Content $err
Remove-Item $out, $err
