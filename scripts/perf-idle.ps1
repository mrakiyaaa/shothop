<#
.SYNOPSIS
  Idle performance check: runs the release build for a while with a
  simulated phone and samples its CPU and memory with Get-Process.

.DESCRIPTION
  Copies the release shothop.exe into a temporary folder next to the
  dev-only fake-adb.exe (renamed adb.exe), which reports one USB phone with
  no new screenshots. The app then runs all its normal loops (device poll
  every 1.5 s, folder check every 1 s, Wi-Fi check, tray, window) without a
  real phone or adb server.

  Two runs: with the window open, then started with --minimized (tray only,
  the usual idle state). Each samples every -Interval seconds for -Seconds
  seconds after a warm-up.

  CPU is a share of the whole machine (like Task Manager), for ShotHop's own
  process and for ShotHop plus its WebView2 processes. Memory is the working
  set and private bytes.

  Exits 1 if ShotHop's own process goes over 2% CPU or 150 MB memory.

.EXAMPLE
  powershell -NoProfile -ExecutionPolicy Bypass -File scripts/perf-idle.ps1
  powershell -NoProfile -ExecutionPolicy Bypass -File scripts/perf-idle.ps1 -Seconds 30 -SkipBuild
#>
param(
  [int]$Seconds = 120,
  [int]$Interval = 5,
  [int]$WarmUp = 15,
  [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$tauri = Join-Path $root 'app\src-tauri'
$release = Join-Path $tauri 'target\release'

if (-not $SkipBuild) {
  Push-Location $root
  try {
    pnpm --filter app tauri build --no-bundle
    if ($LASTEXITCODE -ne 0) { throw 'release build failed' }
  } finally { Pop-Location }
  Push-Location $tauri
  try {
    cargo build --release --features dev-cli --bin fake-adb
    if ($LASTEXITCODE -ne 0) { throw 'fake-adb build failed' }
  } finally { Pop-Location }
}

foreach ($exe in 'shothop.exe', 'fake-adb.exe') {
  if (-not (Test-Path (Join-Path $release $exe))) { throw "missing $release\$exe; run without -SkipBuild" }
}

$work = Join-Path ([IO.Path]::GetTempPath()) ("shothop-perf-" + [Guid]::NewGuid().ToString('N').Substring(0, 8))
New-Item -ItemType Directory -Path $work | Out-Null
Copy-Item (Join-Path $release 'shothop.exe') $work
Copy-Item (Join-Path $release 'fake-adb.exe') (Join-Path $work 'adb.exe')

$cores = [Environment]::ProcessorCount

function Get-Tree([int]$rootId) {
  # ShotHop plus every process below it (WebView2, the fake adb).
  $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId
  $ids = @($rootId)
  $added = $true
  while ($added) {
    $added = $false
    foreach ($p in $all) {
      if ($ids -contains $p.ParentProcessId -and -not ($ids -contains $p.ProcessId)) {
        $ids += [int]$p.ProcessId
        $added = $true
      }
    }
  }
  return $ids
}

function Measure-Run([string]$label, [string[]]$appArgs) {
  $startArgs = @{ FilePath = (Join-Path $work 'shothop.exe'); PassThru = $true }
  if ($appArgs.Count -gt 0) { $startArgs.ArgumentList = $appArgs }
  $proc = Start-Process @startArgs
  try {
    Start-Sleep -Seconds $WarmUp
    if ($proc.HasExited) { throw "ShotHop exited during warm-up (code $($proc.ExitCode))" }
    $tree = Get-Tree $proc.Id
    $before = @{}
    foreach ($id in $tree) {
      $p = Get-Process -Id $id -ErrorAction SilentlyContinue
      if ($p) { $before[$id] = $p.TotalProcessorTime.TotalMilliseconds }
    }
    $samples = @()
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $lastMs = 0
    $lastOwn = (Get-Process -Id $proc.Id).TotalProcessorTime.TotalMilliseconds
    $lastAll = ($before.Values | Measure-Object -Sum).Sum
    $startOwn = $lastOwn
    $startAll = $lastAll
    while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
      Start-Sleep -Seconds $Interval
      $nowMs = $clock.Elapsed.TotalMilliseconds
      $own = Get-Process -Id $proc.Id
      $ownCpu = $own.TotalProcessorTime.TotalMilliseconds
      $allCpu = 0.0
      $allWs = 0
      foreach ($id in $tree) {
        $p = Get-Process -Id $id -ErrorAction SilentlyContinue
        if ($p) {
          $allCpu += $p.TotalProcessorTime.TotalMilliseconds
          $allWs += $p.WorkingSet64
        }
      }
      $wall = ($nowMs - $lastMs) * $cores
      $samples += [pscustomobject]@{
        Seconds   = [math]::Round($nowMs / 1000)
        OwnCpuPct = [math]::Round(100 * ($ownCpu - $lastOwn) / $wall, 2)
        AllCpuPct = [math]::Round(100 * ($allCpu - $lastAll) / $wall, 2)
        OwnWsMB   = [math]::Round($own.WorkingSet64 / 1MB, 1)
        OwnPrivMB = [math]::Round($own.PrivateMemorySize64 / 1MB, 1)
        AllWsMB   = [math]::Round($allWs / 1MB, 1)
      }
      $lastMs = $nowMs
      $lastOwn = $ownCpu
      $lastAll = $allCpu
    }
    $total = $clock.Elapsed.TotalMilliseconds * $cores
    $result = [pscustomobject]@{
      Run          = $label
      Seconds      = [math]::Round($clock.Elapsed.TotalSeconds)
      OwnCpuAvg    = [math]::Round(100 * ($lastOwn - $startOwn) / $total, 2)
      OwnCpuMax    = ($samples | Measure-Object OwnCpuPct -Maximum).Maximum
      AllCpuAvg    = [math]::Round(100 * ($lastAll - $startAll) / $total, 2)
      OwnWsMaxMB   = ($samples | Measure-Object OwnWsMB -Maximum).Maximum
      OwnPrivMaxMB = ($samples | Measure-Object OwnPrivMB -Maximum).Maximum
      AllWsMaxMB   = ($samples | Measure-Object AllWsMB -Maximum).Maximum
      Processes    = $tree.Count
    }
    Write-Host "`n$label samples:"
    $samples | Format-Table -AutoSize | Out-String | Write-Host
    return $result
  } finally {
    # Stop only the process this script started (its WebView2 processes follow).
    if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force }
    $proc.WaitForExit(10000) | Out-Null
  }
}

try {
  Write-Host "Logical processors: $cores. Simulated phone: fake-adb (one USB phone, no new screenshots)."
  $results = @()
  $results += Measure-Run 'window open' @()
  Start-Sleep -Seconds 3
  $results += Measure-Run 'tray only (--minimized)' @('--minimized')
  Write-Host 'Summary (CPU in % of the whole machine, memory in MB):'
  $results | Format-Table -AutoSize | Out-String | Write-Host
  $fail = $false
  foreach ($r in $results) {
    if ($r.OwnCpuAvg -ge 2 -or $r.OwnWsMaxMB -ge 150 -or $r.OwnPrivMaxMB -ge 150) { $fail = $true }
  }
  if ($fail) {
    Write-Host 'FAIL: idle CPU must stay under 2% and memory under 150 MB.'
    exit 1
  }
  Write-Host 'PASS: idle CPU under 2% and memory under 150 MB.'
} finally {
  for ($i = 0; $i -lt 10 -and (Test-Path $work); $i++) {
    try { Remove-Item -Recurse -Force $work -ErrorAction Stop } catch { Start-Sleep -Milliseconds 500 }
  }
}
