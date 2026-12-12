<#
.SYNOPSIS
  Downloads the latest Android SDK Platform-Tools for Windows and places adb
  where the Tauri build expects its sidecar.

.DESCRIPTION
  Puts these files in app/src-tauri/binaries/ (never committed):
    adb-x86_64-pc-windows-msvc.exe   the sidecar (Tauri strips the target triple
                                     and copies it next to the app executable)
    AdbWinApi.dll, AdbWinUsbApi.dll  bundled as resources so they land next to
                                     adb.exe both in target/<profile>/ and in
                                     the installed app
  Skips the download when all three files exist, unless -Force is given.

.EXAMPLE
  powershell -NoProfile -ExecutionPolicy Bypass -File scripts/fetch-adb.ps1
#>
[CmdletBinding()]
param(
  [switch]$Force,
  [string]$Url = 'https://dl.google.com/android/repository/platform-tools-latest-windows.zip'
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
# Windows PowerShell 5.1 defaults to old TLS versions.
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

$repoRoot = Split-Path -Parent $PSScriptRoot
$binDir = Join-Path $repoRoot 'app\src-tauri\binaries'
$targets = [ordered]@{
  'adb.exe'          = 'adb-x86_64-pc-windows-msvc.exe'
  'AdbWinApi.dll'    = 'AdbWinApi.dll'
  'AdbWinUsbApi.dll' = 'AdbWinUsbApi.dll'
}

New-Item -ItemType Directory -Force -Path $binDir | Out-Null

$missing = @($targets.Values | Where-Object { -not (Test-Path (Join-Path $binDir $_)) })
if (-not $Force -and $missing.Count -eq 0) {
  Write-Host "adb already present in $binDir (use -Force to download again)."
  & (Join-Path $binDir 'adb-x86_64-pc-windows-msvc.exe') version | Select-Object -First 2 | ForEach-Object { Write-Host "  $_" }
  exit 0
}

$work = Join-Path ([IO.Path]::GetTempPath()) ("shothop-adb-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
try {
  $zip = Join-Path $work 'platform-tools.zip'
  Write-Host "Downloading $Url"
  $attempt = 0
  while ($true) {
    $attempt++
    try {
      $ProgressPreference = 'SilentlyContinue'
      Invoke-WebRequest -Uri $Url -OutFile $zip -UseBasicParsing
      break
    } catch {
      if ($attempt -ge 3) { throw "Download failed after $attempt attempts: $($_.Exception.Message)" }
      Write-Warning "Download attempt $attempt failed: $($_.Exception.Message). Retrying..."
      Start-Sleep -Seconds (2 * $attempt)
    }
  }

  $extract = Join-Path $work 'x'
  Expand-Archive -Path $zip -DestinationPath $extract -Force
  $src = Join-Path $extract 'platform-tools'

  foreach ($name in $targets.Keys) {
    $from = Join-Path $src $name
    if (-not (Test-Path $from)) { throw "The Platform-Tools zip does not contain $name" }
  }

  # Refuse to bundle an adb.exe that isn't signed by Google.
  $sig = Get-AuthenticodeSignature (Join-Path $src 'adb.exe')
  $signer = if ($null -ne $sig.SignerCertificate) { $sig.SignerCertificate.Subject } else { '(none)' }
  if ($sig.Status -ne 'Valid' -or $signer -notmatch 'O=Google LLC') {
    throw "adb.exe signature check failed (status: $($sig.Status), signer: $signer)"
  }

  foreach ($name in $targets.Keys) {
    Copy-Item -Path (Join-Path $src $name) -Destination (Join-Path $binDir $targets[$name]) -Force
  }

  Write-Host "Placed adb in $binDir"
  & (Join-Path $binDir 'adb-x86_64-pc-windows-msvc.exe') version | Select-Object -First 2 | ForEach-Object { Write-Host "  $_" }
} finally {
  Remove-Item -Recurse -Force -Path $work -ErrorAction SilentlyContinue
}
