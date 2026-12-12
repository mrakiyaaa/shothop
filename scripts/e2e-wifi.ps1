<#
.SYNOPSIS
  End-to-end test of ShotHop over Wi-Fi on a real Android phone.

.DESCRIPTION
  Needs a phone on USB (USB debugging allowed) that is on the same Wi-Fi as this PC.
    1. Runs the cable-once setup through ShotHop's own code
       (`shothop-dev wifi cable`): reads the phone's Wi-Fi IP, `adb tcpip 5555`,
       `adb connect <ip>:5555`.
    2. Runs scripts/e2e-device.ps1 against the Wi-Fi serial (screenshot to clipboard).
    3. Drops the Wi-Fi connection with `adb disconnect` and checks ShotHop
       reconnects within -ReconnectLimit seconds (`shothop-dev wifi drop-test`).
    4. Always restores USB mode (`adb -s <usb-serial> usb`) and disconnects Wi-Fi.

  Exits 0 when every step passes, 1 on any failure. With no USB phone attached
  it prints a message and exits 0 without testing.

.EXAMPLE
  powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e-wifi.ps1
.EXAMPLE
  powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e-wifi.ps1 -Iterations 5 -Release
#>
[CmdletBinding()]
param(
  # Screenshot runs over Wi-Fi.
  [ValidateRange(1, 1000)][int]$Iterations = 3,
  # The USB phone to use (default: the first ready USB phone).
  [string]$Serial,
  # Seconds ShotHop may take to reconnect after the drop.
  [ValidateRange(1, 120)][int]$ReconnectLimit = 10,
  # Build and run shothop-dev with the release profile.
  [switch]$Release
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repoRoot = Split-Path -Parent $PSScriptRoot
$tauriDir = Join-Path $repoRoot 'app\src-tauri'
$adb = Join-Path $tauriDir 'binaries\adb-x86_64-pc-windows-msvc.exe'

if (-not (Test-Path $adb)) {
  Write-Host "adb not found at $adb. Run: pnpm fetch-adb"
  exit 1
}

function Invoke-Adb([string]$Arguments) {
  $psi = New-Object System.Diagnostics.ProcessStartInfo
  $psi.FileName = $adb
  $psi.Arguments = $Arguments
  $psi.UseShellExecute = $false
  $psi.RedirectStandardOutput = $true
  $psi.RedirectStandardError = $true
  $psi.CreateNoWindow = $true
  $proc = [System.Diagnostics.Process]::Start($psi)
  $out = $proc.StandardOutput.ReadToEndAsync()
  $err = $proc.StandardError.ReadToEndAsync()
  if (-not $proc.WaitForExit(30000)) {
    try { $proc.Kill() } catch { }
    throw "adb $Arguments did not finish within 30 s"
  }
  [pscustomobject]@{ Code = $proc.ExitCode; Out = $out.Result; Err = $err.Result }
}

# --- A USB phone? (serials with ':' or mDNS names are Wi-Fi) ----------------
$list = Invoke-Adb 'devices'
$usb = @()
foreach ($line in ($list.Out -split "`r?`n")) {
  if ($line -match '^(\S+)\s+device(\s|$)' -and $Matches[1] -notmatch ':|\._adb') { $usb += $Matches[1] }
}
if ($Serial) { $usb = @($usb | Where-Object { $_ -eq $Serial }) }
if ($usb.Count -eq 0) {
  Write-Host 'No USB phone in the device state: skipping the Wi-Fi end-to-end test (nothing was tested).'
  exit 0
}
$usbSerial = $usb[0]
Write-Host "Testing Wi-Fi with USB phone $usbSerial"

# --- Build shothop-dev ------------------------------------------------------
$profileName = if ($Release) { 'release' } else { 'debug' }
$targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $tauriDir 'target' }
$devExe = Join-Path $targetDir "$profileName\shothop-dev.exe"
Push-Location $tauriDir
try {
  $cargoArgs = @('build', '--features', 'dev-cli', '--bin', 'shothop-dev')
  if ($Release) { $cargoArgs += '--release' }
  & cargo @cargoArgs
  if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
} finally { Pop-Location }

$failed = $false
$wifiSerial = $null
try {
  # 1. Cable once.
  $setup = & $devExe wifi cable --serial $usbSerial --adb $adb 2>&1
  $setup | ForEach-Object { Write-Host "  $_" }
  if ($LASTEXITCODE -ne 0) { throw 'cable-once setup failed' }
  $line = $setup | Where-Object { "$_" -match '^wifi-serial: (\S+)' } | Select-Object -First 1
  if (-not $line) { throw 'shothop-dev did not print the Wi-Fi serial' }
  $null = "$line" -match '^wifi-serial: (\S+)'
  $wifiSerial = $Matches[1]
  Write-Host "Wi-Fi serial: $wifiSerial"

  # 2. Screenshots over Wi-Fi.
  $e2eArgs = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', (Join-Path $PSScriptRoot 'e2e-device.ps1'),
    '-Serial', $wifiSerial, '-Iterations', $Iterations, '-SkipBuild')
  if ($Release) { $e2eArgs += '-Release' }
  & powershell @e2eArgs
  if ($LASTEXITCODE -ne 0) { throw 'screenshot test over Wi-Fi failed' }

  # 3. Drop and reconnect.
  & $devExe wifi drop-test --address $wifiSerial --timeout $ReconnectLimit --adb $adb
  if ($LASTEXITCODE -ne 0) { throw "ShotHop did not reconnect within $ReconnectLimit s" }
  Write-Host 'PASS: Wi-Fi end-to-end test'
} catch {
  Write-Host "FAIL: $_"
  $failed = $true
} finally {
  # 4. Leave the phone as we found it.
  if ($wifiSerial) { Invoke-Adb "disconnect $wifiSerial" | Out-Null }
  $restore = Invoke-Adb "-s $usbSerial usb"
  Write-Host "Restored USB mode: $(($restore.Out + $restore.Err).Trim())"
}
if ($failed) { exit 1 }
exit 0
