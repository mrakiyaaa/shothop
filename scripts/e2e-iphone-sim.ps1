<#
.SYNOPSIS
  End-to-end test of receiving from an iPhone, with no iPhone: sends a PNG
  exactly as the ShotHop shortcut does and checks it lands on the clipboard.

.DESCRIPTION
  1. builds `shothop-dev` (dev-cli feature) unless -SkipBuild,
  2. makes a throwaway pairing token and a test PNG (iPhone 14 Pro size),
  3. starts `shothop-dev iphone` (the real receiver and the real clipboard)
     on a test port, so the installed ShotHop and its settings are untouched,
  4. checks a wrong token gets 401 `pair_again` and the right one a ping,
  5. POSTs the PNG with Invoke-WebRequest (Content-Type image/png, Bearer
     token, X-ShotHop-Device), the way the shortcut's Get Contents of URL does,
  6. checks the answer is { ok: true, ms }, the Windows clipboard holds an
     image of the PNG's width and height, and prints the latency,
  7. cleans up: stops shothop-dev, deletes the temp files, empties the clipboard.

  Sends to this PC's private IPv4 address when it has one (the path a phone
  takes), else to 127.0.0.1. Exits 0 when every run passes, 1 on any failure.

.EXAMPLE
  powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e-iphone-sim.ps1
.EXAMPLE
  powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e-iphone-sim.ps1 -Iterations 10 -Release
#>
[CmdletBinding()]
param(
  # How many screenshots to send.
  [ValidateRange(1, 200)][int]$Iterations = 3,
  # Port for the test receiver (not 47800, so a running ShotHop is left alone).
  [ValidateRange(1024, 65535)][int]$Port = 47850,
  # Address to send to (default: this PC's first private IPv4 address, else 127.0.0.1).
  [string]$Target,
  # Build and run shothop-dev with the release profile (latency closer to the app).
  [switch]$Release,
  # Use the existing shothop-dev build.
  [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repoRoot = Split-Path -Parent $PSScriptRoot
$tauriDir = Join-Path $repoRoot 'app\src-tauri'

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

function New-TestToken {
  <# 32 random bytes as URL-safe base64 without padding, like ShotHop's. #>
  $bytes = New-Object byte[] 32
  $rng = [System.Security.Cryptography.RandomNumberGenerator]::Create()
  try { $rng.GetBytes($bytes) } finally { $rng.Dispose() }
  [Convert]::ToBase64String($bytes).TrimEnd('=').Replace('+', '-').Replace('/', '_')
}

function New-TestPng([string]$Path, [int]$Width, [int]$Height, [int]$Seed) {
  Add-Type -AssemblyName System.Drawing
  $bmp = New-Object System.Drawing.Bitmap($Width, $Height)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  try {
    $g.Clear([System.Drawing.Color]::FromArgb(255, (40 * $Seed) % 256, 120, 200))
    $font = New-Object System.Drawing.Font('Segoe UI', 48)
    $g.DrawString("ShotHop iPhone e2e $Seed", $font, [System.Drawing.Brushes]::White, 40, 200)
    $font.Dispose()
    $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
  } finally { $g.Dispose(); $bmp.Dispose() }
}

function Invoke-Receiver {
  <# One request the way Shortcuts sends it. Returns status and JSON. #>
  param(
    [Parameter(Mandatory)][string]$Method,
    [Parameter(Mandatory)][string]$Uri,
    [hashtable]$Headers = @{},
    [string]$InFile,
    [string]$ContentType
  )
  $params = @{ Method = $Method; Uri = $Uri; Headers = $Headers; UseBasicParsing = $true; TimeoutSec = 30 }
  if ($InFile) { $params.InFile = $InFile; $params.ContentType = $ContentType }
  try {
    $res = Invoke-WebRequest @params
    [pscustomobject]@{ Status = [int]$res.StatusCode; Json = ($res.Content | ConvertFrom-Json) }
  } catch [System.Net.WebException] {
    $response = $_.Exception.Response
    if ($null -eq $response) { throw }
    # Windows PowerShell has already read the error body into ErrorDetails.
    $body = if ($_.ErrorDetails -and $_.ErrorDetails.Message) { $_.ErrorDetails.Message } else {
      $reader = New-Object System.IO.StreamReader($response.GetResponseStream())
      try { $reader.ReadToEnd() } finally { $reader.Dispose() }
    }
    [pscustomobject]@{ Status = [int]$response.StatusCode; Json = ($body | ConvertFrom-Json) }
  }
}

# --- Where to send -------------------------------------------------------------
if (-not $Target) {
  $private = Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue |
    Where-Object { $_.IPAddress -match '^(10\.|192\.168\.|172\.(1[6-9]|2[0-9]|3[01])\.)' -and $_.AddressState -eq 'Preferred' } |
    Sort-Object { if ($_.IPAddress -like '192.168.*') { 0 } else { 1 } } |
    Select-Object -First 1
  $Target = if ($private) { $private.IPAddress } else { '127.0.0.1' }
}
Write-Host "Sending to $Target"

# --- Build shothop-dev -----------------------------------------------------------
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

$work = Join-Path ([System.IO.Path]::GetTempPath()) ("shothop-e2e-iphone-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
$token = New-TestToken
$proc = $null
$failed = $false
$clientMs = @()
$serverMs = @()

try {
  Clear-ClipboardImage
  $out = Join-Path $work 'out.txt'
  $err = Join-Path $work 'err.txt'
  $saveDir = Join-Path $work 'saved'
  # The token is a throwaway made for this run.
  $argList = "iphone --token $token --port $Port --count $Iterations --timeout 120 --save-dir `"$saveDir`""
  $proc = Start-Process -FilePath $devExe -ArgumentList $argList -NoNewWindow -PassThru `
    -RedirectStandardOutput $out -RedirectStandardError $err
  $null = $proc.Handle
  $deadline = (Get-Date).AddSeconds(20)
  while ((Read-Shared $out) -notmatch 'listening: (\d+)') {
    if ($proc.HasExited) { throw "shothop-dev stopped before listening: $(Read-Shared $err)" }
    if ((Get-Date) -gt $deadline) { throw "shothop-dev didn't listen within 20 s: $(Read-Shared $err)" }
    Start-Sleep -Milliseconds 100
  }
  $actualPort = [int]$Matches[1]
  if ($actualPort -ne $Port) { Write-Host "Port $Port was busy; the receiver moved to $actualPort." }
  $base = "http://${Target}:$actualPort"
  $auth = @{ Authorization = "Bearer $token" }

  # Wrong token: the shortcut is told to pair again.
  $bad = Invoke-Receiver -Method Get -Uri "$base/v1/ping" -Headers @{ Authorization = 'Bearer wrong' }
  if ($bad.Status -ne 401 -or $bad.Json.error -ne 'pair_again') {
    throw "a wrong token got $($bad.Status) $($bad.Json | ConvertTo-Json -Compress), not 401 pair_again"
  }
  Write-Host 'PASS wrong token -> 401 pair_again'
  $ping = Invoke-Receiver -Method Get -Uri "$base/v1/ping" -Headers $auth
  if ($ping.Status -ne 200 -or -not $ping.Json.ok -or $ping.Json.app -ne 'ShotHop') {
    throw "ping failed: $($ping.Status) $($ping.Json | ConvertTo-Json -Compress)"
  }
  Write-Host "PASS ping -> $($ping.Json.app) $($ping.Json.version)"

  for ($i = 1; $i -le $Iterations; $i++) {
    $png = Join-Path $work "shot$i.png"
    New-TestPng -Path $png -Width 1179 -Height 2556 -Seed $i
    $headers = @{ Authorization = "Bearer $token"; 'X-ShotHop-Device' = 'e2e iPhone' }
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $reply = Invoke-Receiver -Method Post -Uri "$base/v1/screenshots" -Headers $headers -InFile $png -ContentType 'image/png'
    $sw.Stop()
    if ($reply.Status -ne 200 -or -not $reply.Json.ok) {
      throw "upload $i failed: $($reply.Status) $($reply.Json | ConvertTo-Json -Compress)"
    }
    $size = Get-ClipboardImageSize
    if ($size -ne '1179x2556') { throw "upload ${i}: the clipboard holds '$size', not 1179x2556" }
    $clientMs += $sw.ElapsedMilliseconds
    $serverMs += [double]$reply.Json.ms
    Write-Host ("PASS upload {0}: 1179x2556 on the clipboard, {1} ms round trip ({2} ms in ShotHop)" -f $i, $sw.ElapsedMilliseconds, $reply.Json.ms)
    # The receiver takes at most 2 uploads a second.
    Start-Sleep -Milliseconds 600
  }

  if (-not $proc.WaitForExit(20000)) { throw "shothop-dev didn't finish" }
  if ($proc.ExitCode -ne 0) { throw "shothop-dev failed (exit $($proc.ExitCode)): $(Read-Shared $err)" }
  $copied = ([regex]::Matches((Read-Shared $out), 'copied iPhone_\S+ 1179x2556 latency_ms=\d+')).Count
  if ($copied -ne $Iterations) { throw "shothop-dev reported $copied copies, not $Iterations" }
  $saved = @(Get-ChildItem -Path $saveDir -Filter 'iPhone_*.png' -ErrorAction SilentlyContinue).Count
  if ($saved -ne $Iterations) { throw "$saved saved copies, not $Iterations" }

  Write-Host ''
  Write-Host ("Latency over {0} uploads: round trip median {1} ms, max {2} ms; in ShotHop median {3} ms" -f `
      $Iterations, (Get-Median $clientMs), (($clientMs | Measure-Object -Maximum).Maximum), (Get-Median $serverMs))
} catch {
  $failed = $true
  Write-Host "FAIL $($_.Exception.Message)"
} finally {
  if ($proc -and -not $proc.HasExited) { try { $proc.Kill() } catch { } }
  Clear-ClipboardImage
  Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}

if ($failed) { exit 1 }
Write-Host 'iPhone simulation passed.'
exit 0
