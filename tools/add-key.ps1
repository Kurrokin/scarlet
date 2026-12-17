# One-time setup: create an SSH key for this PC and add it to the TV's root login.
# The root password (Homebrew Channel default: alpine) is typed by YOU into a small Windows dialog,
# because console password prompts did not accept keyboard input on this PC.
param([string]$Tv = "10.0.0.6")
$ErrorActionPreference = "Stop"
$sshDir = Join-Path $env:USERPROFILE ".ssh"
$key = Join-Path $sshDir "aurora_tv_ed25519"
New-Item -ItemType Directory -Force $sshDir | Out-Null
if (-not (Test-Path $key)) { & "$env:WINDIR\System32\OpenSSH\ssh-keygen.exe" -q -t ed25519 -N '""' -C "aurora-pc" -f $key }

# Build the password dialog (askpass.exe) from tools/askpass.cs
$askpass = Join-Path $PSScriptRoot "askpass.exe"
if (-not (Test-Path $askpass)) {
  Add-Type -TypeDefinition (Get-Content (Join-Path $PSScriptRoot "askpass.cs") -Raw) -OutputAssembly $askpass `
    -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing
}
$env:SSH_ASKPASS = $askpass
$env:SSH_ASKPASS_REQUIRE = "force"
$env:DISPLAY = "localhost:0"

$pub = (Get-Content "$key.pub" -Raw).Trim()
& "$env:WINDIR\System32\OpenSSH\ssh.exe" -o StrictHostKeyChecking=accept-new -o PreferredAuthentications=password,keyboard-interactive `
  "root@$Tv" "mkdir -p ~/.ssh && chmod 700 ~/.ssh && { grep -qF '$pub' ~/.ssh/authorized_keys 2>/dev/null || echo '$pub' >> ~/.ssh/authorized_keys; } && chmod 600 ~/.ssh/authorized_keys && echo KEY_ADDED_OK"
