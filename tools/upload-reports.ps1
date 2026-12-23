# Files the bug reports the TV kept (Launcher settings > System > Send a report to GitHub, and the automatic report after a
# kernel fault; /media/developer/aurora/reports/report-*.md) as GitHub issues labelled "crash-report", with the GitHub CLI
# signed in on this PC. A filed report is removed from the TV. deploy.ps1 runs this after every install.
# Usage:  .\tools\upload-reports.ps1            (TV 10.0.0.6)
#         .\tools\upload-reports.ps1 -Tv 10.0.0.6 -Repo Kurrokin/scarlet
param([string]$Tv = "10.0.0.6", [string]$Repo = "Kurrokin/scarlet")
$ErrorActionPreference = "Stop"
[Console]::OutputEncoding = [Text.Encoding]::UTF8   # the reports are UTF-8 text
$gh = Get-Command gh -ErrorAction SilentlyContinue
if (-not $gh) { Write-Host "GitHub CLI (gh) not found: the reports stay on the TV." -ForegroundColor Yellow; exit 0 }
& $gh.Source auth status *> $null
if ($LASTEXITCODE -ne 0) { Write-Host "GitHub CLI is not signed in: the reports stay on the TV." -ForegroundColor Yellow; exit 0 }
$ssh = "$env:WINDIR\System32\OpenSSH\ssh.exe"
$key = Join-Path $env:USERPROFILE ".ssh\aurora_tv_ed25519"
$sshArgs = @("-i", $key, "-o", "BatchMode=yes", "-o", "ConnectTimeout=8", "root@$Tv")
$names = & $ssh @sshArgs "ls /media/developer/aurora/reports/ 2>/dev/null | grep -E '^report-[0-9]+\.md$'"
if (-not $names) { Write-Host "No reports waiting on the TV."; exit 0 }
# A repository without the label gets the report without it (2026-12-23): it used to stay on the TV then.
$label = @()
if (@(& $gh.Source label list --repo $Repo --limit 200 --json name --jq ".[].name" 2>$null) -contains "crash-report") { $label = @("--label", "crash-report") }
$temp = Join-Path $env:TEMP "aurora-report.md"
foreach ($name in @($names)) {
  $text = & $ssh @sshArgs "cat /media/developer/aurora/reports/$name"
  if (-not $text) { continue }
  $lines = @($text)
  $title = ($lines[0] -replace '^#\s*', '').Trim()
  if (-not $title) { $title = "Report from the TV ($name)" }
  [IO.File]::WriteAllText($temp, (($lines | Select-Object -Skip 1) -join "`n"), (New-Object Text.UTF8Encoding $false))
  $url = & $gh.Source issue create --repo $Repo --title $title --body-file $temp @label
  if ($LASTEXITCODE -eq 0) {
    & $ssh @sshArgs "rm -f /media/developer/aurora/reports/$name" | Out-Null
    Write-Host "Filed $name -> $url" -ForegroundColor Green
  } else {
    Write-Host "Could not file $name; it stays on the TV." -ForegroundColor Yellow
  }
}
Remove-Item $temp -ErrorAction SilentlyContinue
