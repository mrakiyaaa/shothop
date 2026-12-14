<#
.SYNOPSIS
  End-to-end test of the screenshot pipeline on a real Android phone over USB.

.DESCRIPTION
  For each run:
    1. starts `shothop-dev watch --once` and waits until it's watching the phone,
    2. takes a screenshot on the phone with `adb shell screencap` (no need to touch it),
    3. waits for shothop-dev to report the screenshot on the clipboard,
    4. checks the Windows clipboard holds an image with the screenshot's width and height,
    5. prints the latency and cleans up the phone and temp files.

  With -Reconnect it also runs the disconnect test: it schedules a screenshot on
  the phone, drops the USB connection with `adb reconnect` so the screenshot is
  taken while disconnected, and checks it reaches the clipboard after the phone
  comes back.

  Exits 0 when every run passes, 1 on any failure. With no phone attached (no
  device in the `device` state) it prints a message and exits 0 without testing.

.EXAMPLE
  powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e-device.ps1
.EXAMPLE
  powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e-device.ps1 -Iterations 20 -Reconnect -Release
#>
[CmdletBinding()]
param(
  # How many screenshot runs to do in a row.
  [ValidateRange(1, 1000)][int]$Iterations = 1,
  # The phone to test (default: the only or first ready phone).
  [string]$Serial,
  # Also run the disconnect test.
  [switch]$Reconnect,
  # Build and run shothop-dev with the release profile (latency closer to the app).
  [switch]$Release,
  # Use the existing shothop-dev build.
  [switch]$SkipBuild,
  # Seconds shothop-dev waits for each screenshot.
  [ValidateRange(5, 300)][int]$Timeout = 15
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repoRoot = Split-Path -Parent $PSScriptRoot
$tauriDir = Join-Path $repoRoot 'app\src-tauri'
$adb = Join-Path $tauriDir 'binaries\adb-x86_64-pc-windows-msvc.exe'
$phoneFolder = '/sdcard/Pictures/Screenshots'
$phonePrefix = 'shothop_e2e_'

function Invoke-Adb {
  <# Runs adb and returns its exit code, stdout and stderr, without PowerShell
     turning stderr lines into errors. #>
  param([Parameter(Mandatory)][string]$Arguments, [int]$TimeoutSeconds = 30)
  $psi = New-Object System.Diagnostics.ProcessStartInfo
  $psi.FileName = $adb
  $psi.Arguments = $Arguments
  $psi.UseShellExecute = $false
  $psi.RedirectStandardOutput = $true
  $psi.RedirectStandardError = $true
  $psi.CreateNoWindow = $true
  $proc = [System.Diagnostics.Process]::Start($psi)
  $outTask = $proc.StandardOutput.ReadToEndAsync()
  $errTask = $proc.StandardError.ReadToEndAsync()
  if (-not $proc.WaitForExit($TimeoutSeconds * 1000)) {
    try { $proc.Kill() } catch { }
    throw "adb $Arguments did not finish within $TimeoutSeconds s"
  }
  [pscustomobject]@{ Code = $proc.ExitCode; Out = $outTask.Result; Err = $errTask.Result }
}

function Invoke-Sta([string]$Script) {
  <# Runs $Script in a new STA PowerShell (the Windows Forms clipboard needs
     one). Passed encoded: Windows PowerShell strips quotes inside a plain
     -Command argument. #>
  $Script = "`$ProgressPreference = 'SilentlyContinue'; " + $Script
  $encoded = [Convert]::ToBase64String([System.Text.Encoding]::Unicode.GetBytes($Script))
  & powershell -NoProfile -STA -EncodedCommand $encoded
}

function Get-ClipboardImageSize {
  <# Width x height of the image on the clipboard, or 'none'. #>
  $result = Invoke-Sta ('Add-Type -AssemblyName System.Windows.Forms; ' +
    'if ([System.Windows.Forms.Clipboard]::ContainsImage()) { ' +
    '$i = [System.Windows.Forms.Clipboard]::GetImage(); "{0}x{1}" -f $i.Width, $i.Height; $i.Dispose() } ' +
    'else { "none" }')
  ($result | Select-Object -Last 1).Trim()
}

function Clear-ClipboardImage {
  Invoke-Sta 'Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Clipboard]::Clear()' | Out-Null
}

function Get-PngSize([string]$Path) {
  <# Width x height from a PNG's IHDR chunk. #>
  $bytes = [System.IO.File]::ReadAllBytes($Path)
  if ($bytes.Length -lt 24 -or $bytes[1] -ne 0x50 -or $bytes[2] -ne 0x4E -or $bytes[3] -ne 0x47) {
    throw "$Path is not a PNG"
  }
  $w = ([int]$bytes[16] -shl 24) -bor ([int]$bytes[17] -shl 16) -bor ([int]$bytes[18] -shl 8) -bor [int]$bytes[19]
  $h = ([int]$bytes[20] -shl 24) -bor ([int]$bytes[21] -shl 16) -bor ([int]$bytes[22] -shl 8) -bor [int]$bytes[23]
  "{0}x{1}" -f $w, $h
}

function Read-Shared([string]$Path) {
  <# Reads a file another process is still writing. #>
  if (-not (Test-Path $Path)) { return '' }
  $fs = [System.IO.File]::Open($Path, 'Open', 'Read', 'ReadWrite')
  try { (New-Object System.IO.StreamReader($fs)).ReadToEnd() } finally { $fs.Dispose() }
}

function Get-Median([double[]]$Values) {
  $sorted = $Values | Sort-Object
  $n = $sorted.Count
  if ($n -eq 0) { return 0 }
  if ($n % 2 -eq 1) { return $sorted[[int][math]::Floor($n / 2)] }
  ($sorted[$n / 2 - 1] + $sorted[$n / 2]) / 2
}

if (-not (Test-Path $adb)) {
  Write-Host "adb not found at $adb. Run: pnpm fetch-adb"
  exit 1
}

# --- Is a phone attached? ---------------------------------------------------
$devices = Invoke-Adb 'devices'
$startedServer = $devices.Err -match 'daemon not running|daemon started'
$ready = @()
$unauthorized = @()
foreach ($line in ($devices.Out -split "`r?`n")) {
  if ($line -match '^(\S+)\s+device(\s|$)') { $ready += $Matches[1] }
  elseif ($line -match '^(\S+)\s+unauthorized') { $unauthorized += $Matches[1] }
}
if ($Serial) { $ready = @($ready | Where-Object { $_ -eq $Serial }) }

if ($ready.Count -eq 0) {
  if ($unauthorized.Count -gt 0) {
    Write-Host "No usable phone: $($unauthorized -join ', ') is waiting for you to tap Allow on the phone."
  } elseif ($Serial) {
    Write-Host "No phone connected with serial $Serial in the 'device' state."
  } else {
    Write-Host "No phone connected: 'adb devices' lists no phone in the 'device' state."
  }
  Write-Host 'Skipping the device end-to-end test (nothing was tested).'
  if ($startedServer) { Invoke-Adb 'kill-server' | Out-Null }
  exit 0
}
$Serial = $ready[0]
Write-Host "Testing on phone $Serial"

# --- Build shothop-dev ------------------------------------------------------
$profileName = if ($Release) { 'release' } else { 'debug' }
$targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $tauriDir 'target' }
$devExe = Join-Path $targetDir "$profileName\shothop-dev.exe"
if (-not $SkipBuild) {
  Write-Host "Building shothop-dev ($profileName)..."
  Push-Location $tauriDir
  try {
    $cargoArgs = @('build', '--features', 'dev-cli', '--bin', 'shothop-dev')
    if ($Release) { $cargoArgs += '--release' }
    & cargo @cargoArgs
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
  } finally { Pop-Location }
}
if (-not (Test-Path $devExe)) { throw "$devExe not found (build it or drop -SkipBuild)" }

$work = Join-Path ([System.IO.Path]::GetTempPath()) ("shothop-e2e-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null

function Start-Watcher([string]$Name) {
  $out = Join-Path $work "$Name.out.txt"
  $err = Join-Path $work "$Name.err.txt"
  $saveDir = Join-Path $work 'saved'
  $argList = "watch --once --timeout $Timeout --serial $Serial --save-dir `"$saveDir`""
  $proc = Start-Process -FilePath $devExe -ArgumentList $argList -NoNewWindow -PassThru `
    -RedirectStandardOutput $out -RedirectStandardError $err
  $null = $proc.Handle  # keeps ExitCode available after the process ends
  $deadline = (Get-Date).AddSeconds(20)
  while ((Read-Shared $out) -notmatch 'ready: watching') {
    if ($proc.HasExited) { throw "shothop-dev stopped before watching: $(Read-Shared $err)" }
    if ((Get-Date) -gt $deadline) {
      try { $proc.Kill() } catch { }
      throw "shothop-dev didn't start watching within 20 s: $(Read-Shared $err)"
    }
    Start-Sleep -Milliseconds 100
  }
  [pscustomobject]@{ Proc = $proc; Out = $out; Err = $err }
}

function Wait-Watcher($Watcher, [string]$PhonePath) {
  <# Waits for shothop-dev, then checks the clipboard against the phone file.
     Returns the reported latency in ms. #>
  if (-not $Watcher.Proc.WaitForExit(($Timeout + 10) * 1000)) {
    try { $Watcher.Proc.Kill() } catch { }
    throw "shothop-dev didn't finish within $($Timeout + 10) s"
  }
  $out = Read-Shared $Watcher.Out
  if ($Watcher.Proc.ExitCode -ne 0) {
    throw "shothop-dev failed (exit $($Watcher.Proc.ExitCode)): $(Read-Shared $Watcher.Err)"
  }
  if ($out -notmatch 'copied (\S+) (\d+)x(\d+) latency_ms=(\d+)') { throw "unexpected shothop-dev output: $out" }
  $file = $Matches[1]; $latency = [int]$Matches[4]
  $expectedName = Split-Path -Leaf $PhonePath
  if ($file -ne $expectedName) { throw "copied $file, expected $expectedName" }

  $local = Join-Path $work $expectedName
  $pull = Invoke-Adb "-s $Serial pull $PhonePath `"$local`""
  if ($pull.Code -ne 0) { throw "couldn't pull $PhonePath to check its size: $($pull.Err)" }
  $expected = Get-PngSize $local
  $actual = Get-ClipboardImageSize
  if ($actual -ne $expected) { throw "clipboard holds '$actual', expected an image of $expected" }
  Write-Host ("  clipboard image {0} matches; latency {1} ms" -f $actual, $latency)
  $latency
}

$latencies = New-Object System.Collections.Generic.List[double]
$failures = 0
try {
  for ($i = 1; $i -le $Iterations; $i++) {
    Write-Host "Run $i of $Iterations"
    try {
      Clear-ClipboardImage
      $watcher = Start-Watcher "run$i"
      $phonePath = "$phoneFolder/$phonePrefix$([DateTime]::UtcNow.ToString('yyyyMMdd_HHmmss_fff')).png"
      $shot = Invoke-Adb "-s $Serial shell screencap -p $phonePath"
      if ($shot.Code -ne 0) { throw "screencap failed: $($shot.Err)" }
      $latencies.Add((Wait-Watcher $watcher $phonePath))
    } catch {
      $failures++
      Write-Host "  FAILED: $_"
    }
  }

  if ($Reconnect) {
    Write-Host 'Disconnect test (adb reconnect)'
    try {
      Clear-ClipboardImage
      $watcher = Start-Watcher 'reconnect'
      $phonePath = "$phoneFolder/${phonePrefix}gap_$([DateTime]::UtcNow.ToString('yyyyMMdd_HHmmss_fff')).png"
      # Take the screenshot 2 s from now, on the phone, while USB is dropped.
      $schedule = Invoke-Adb "-s $Serial shell `"nohup sh -c 'sleep 2; screencap -p $phonePath' >/dev/null 2>&1 &`""
      if ($schedule.Code -ne 0) { throw "couldn't schedule the screenshot: $($schedule.Err)" }
      $drop = Invoke-Adb "-s $Serial reconnect"
      Write-Host "  adb reconnect: $(($drop.Out + $drop.Err).Trim())"
      $null = Wait-Watcher $watcher $phonePath
      Write-Host '  the screenshot taken while disconnected was copied after reconnecting'
    } catch {
      $failures++
      Write-Host "  FAILED: $_"
    }
  }
} finally {
  # Clean up the phone and this PC.
  try {
    # After the disconnect test the phone may still be coming back.
    Invoke-Adb "-s $Serial wait-for-device" -TimeoutSeconds 30 | Out-Null
    $rm = Invoke-Adb "-s $Serial shell `"rm -f $phoneFolder/$phonePrefix*`""
    if ($rm.Code -ne 0) { Write-Host "Couldn't delete the test screenshots on the phone: $($rm.Err)" }
  } catch {
    Write-Host "Couldn't clean up the phone (delete $phoneFolder/$phonePrefix* by hand): $_"
  }
  Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
  if ($startedServer) { Invoke-Adb 'kill-server' | Out-Null }
}

if ($latencies.Count -gt 0) {
  $median = Get-Median $latencies.ToArray()
  $max = ($latencies | Measure-Object -Maximum).Maximum
  Write-Host ("Latency over {0} runs: median {1} ms, max {2} ms (detection to clipboard)" -f $latencies.Count, $median, $max)
}
if ($failures -gt 0) {
  Write-Host "$failures check(s) failed"
  exit 1
}
Write-Host 'All device checks passed'
exit 0
