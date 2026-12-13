<#
.SYNOPSIS
  Idle performance check: runs the release build for a while with a
  simulated phone and samples its CPU and memory.

.DESCRIPTION
  Copies the release shothop.exe into a temporary folder next to the
  dev-only fake-adb.exe (renamed adb.exe), which reports one USB phone with
  no new screenshots. The app then runs all its normal loops (device poll
  every 1.5 s, folder check every 1 s, Wi-Fi check, tray, window) without a
  real phone or adb server.

  Three runs:
    - window open:      started normally, window on screen;
    - closed to tray:   started normally, then the window is closed (it goes
                        to the tray, the usual idle state after using it);
                        afterwards the window is opened again by starting
                        ShotHop a second time, and the time until the page has
                        loaded is read from ShotHop's log ("window ready");
    - tray only:        started with --minimized (the start-with-Windows entry).

  Each samples every -Interval seconds for -Seconds seconds after a warm-up.

  CPU is a share of the whole machine (like Task Manager). Memory, in MB:
    - Own WS / Own PrivWS: shothop.exe's working set and private working
      set (Task Manager's "Memory" column is the private working set);
    - Tree WS / Tree PrivWS: the same summed over shothop.exe and every
      process below it (WebView2, the fake adb). Summed working sets count
      shared pages once per process, so Tree WS overstates; Tree PrivWS
      doesn't;
    - Tree Commit: private bytes (commit) summed over the tree.

  The memory target (under 150 MB) applies to the idle state, the window
  closed to the tray: the script exits 1 if, in the two tray runs, the
  tree's private working set or ShotHop's own working set reaches 150 MB, or
  ShotHop's average CPU reaches 2%.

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
$exePath = Join-Path $work 'shothop.exe'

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

function Get-PrivateWorkingSets([int[]]$ids) {
  # Private working set per process id, in bytes (Task Manager's "Memory").
  $map = @{}
  $rows = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate
  foreach ($r in $rows) {
    if ($ids -contains [int]$r.IDProcess) { $map[[int]$r.IDProcess] = [double]$r.WorkingSetPrivate }
  }
  return $map
}

function Wait-LogLine([string]$file, [string]$pattern, [int]$skip, [int]$timeoutMs) {
  # Returns the first line after the first $skip matches, or $null.
  $clock = [Diagnostics.Stopwatch]::StartNew()
  while ($clock.ElapsedMilliseconds -lt $timeoutMs) {
    if (Test-Path $file) {
      $found = @(Get-Content $file -ErrorAction SilentlyContinue | Where-Object { $_ -match $pattern })
      if ($found.Count -gt $skip) { return $found[$skip] }
    }
    Start-Sleep -Milliseconds 100
  }
  return $null
}

function Measure-Run([string]$label, [string]$mode) {
  $out = Join-Path $work "$mode.out.txt"
  $startArgs = @{
    FilePath               = $exePath
    PassThru               = $true
    RedirectStandardOutput = $out
    RedirectStandardError  = (Join-Path $work "$mode.err.txt")
  }
  if ($mode -eq 'minimized') { $startArgs.ArgumentList = @('--minimized') }
  $proc = Start-Process @startArgs
  $reopenMs = $null
  $firstOpenMs = $null
  try {
    if ($mode -ne 'minimized') {
      $line = Wait-LogLine $out 'main window ready in (\d+) ms' 0 30000
      if ($line -match 'ready in (\d+) ms') { $firstOpenMs = [int]$Matches[1] }
    }
    if ($mode -eq 'closed') {
      Start-Sleep -Seconds 3
      # Close the window like the user does: it goes to the tray.
      $proc.Refresh()
      if (-not $proc.CloseMainWindow()) { throw 'could not close the window' }
    }
    Start-Sleep -Seconds $WarmUp
    if ($proc.HasExited) { throw "ShotHop exited during warm-up (code $($proc.ExitCode))" }
    $samples = @()
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $lastMs = 0
    $tree = Get-Tree $proc.Id
    $cpuOf = {
      param($ids)
      $sum = 0.0
      foreach ($id in $ids) {
        $p = Get-Process -Id $id -ErrorAction SilentlyContinue
        if ($p) { $sum += $p.TotalProcessorTime.TotalMilliseconds }
      }
      $sum
    }
    $lastOwn = (Get-Process -Id $proc.Id).TotalProcessorTime.TotalMilliseconds
    $lastAll = & $cpuOf $tree
    $startOwn = $lastOwn
    $cpuAll = 0.0
    while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
      Start-Sleep -Seconds $Interval
      $nowMs = $clock.Elapsed.TotalMilliseconds
      # The tree can change (WebView2 helpers come and go); re-read it.
      $tree = Get-Tree $proc.Id
      $own = Get-Process -Id $proc.Id
      $ownCpu = $own.TotalProcessorTime.TotalMilliseconds
      $allCpu = & $cpuOf $tree
      $priv = Get-PrivateWorkingSets $tree
      $allWs = 0.0
      $allCommit = 0.0
      foreach ($id in $tree) {
        $p = Get-Process -Id $id -ErrorAction SilentlyContinue
        if ($p) {
          $allWs += $p.WorkingSet64
          $allCommit += $p.PrivateMemorySize64
        }
      }
      $allPriv = ($priv.Values | Measure-Object -Sum).Sum
      $wall = ($nowMs - $lastMs) * $cores
      $allDelta = [math]::Max(0, $allCpu - $lastAll)
      $cpuAll += $allDelta
      $samples += [pscustomobject]@{
        Seconds      = [math]::Round($nowMs / 1000)
        Procs        = $tree.Count
        OwnCpuPct    = [math]::Round(100 * ($ownCpu - $lastOwn) / $wall, 2)
        TreeCpuPct   = [math]::Round(100 * $allDelta / $wall, 2)
        OwnWsMB      = [math]::Round($own.WorkingSet64 / 1MB, 1)
        OwnPrivWsMB  = [math]::Round($priv[[int]$proc.Id] / 1MB, 1)
        TreeWsMB     = [math]::Round($allWs / 1MB, 1)
        TreePrivWsMB = [math]::Round($allPriv / 1MB, 1)
        TreeCommitMB = [math]::Round($allCommit / 1MB, 1)
      }
      $lastMs = $nowMs
      $lastOwn = $ownCpu
      $lastAll = $allCpu
    }
    $total = $clock.Elapsed.TotalMilliseconds * $cores

    if ($mode -eq 'closed') {
      # Open the window again the way the user does: start ShotHop again
      # (the running copy shows its window; the second copy exits).
      $second = Start-Process -FilePath $exePath -PassThru
      $line = Wait-LogLine $out 'main window ready in (\d+) ms' 1 30000
      if ($line -match 'ready in (\d+) ms') { $reopenMs = [int]$Matches[1] }
      $second.WaitForExit(10000) | Out-Null
    }

    $result = [pscustomobject]@{
      Run          = $label
      Seconds      = [math]::Round($clock.Elapsed.TotalSeconds)
      OwnCpuAvg    = [math]::Round(100 * ($lastOwn - $startOwn) / $total, 2)
      OwnCpuMax    = ($samples | Measure-Object OwnCpuPct -Maximum).Maximum
      TreeCpuAvg   = [math]::Round(100 * $cpuAll / $total, 2)
      OwnWsMax     = ($samples | Measure-Object OwnWsMB -Maximum).Maximum
      OwnPrivWsMax = ($samples | Measure-Object OwnPrivWsMB -Maximum).Maximum
      TreeWsMax    = ($samples | Measure-Object TreeWsMB -Maximum).Maximum
      TreePrivMax  = ($samples | Measure-Object TreePrivWsMB -Maximum).Maximum
      TreeCommit   = ($samples | Measure-Object TreeCommitMB -Maximum).Maximum
      Procs        = ($samples | Measure-Object Procs -Maximum).Maximum
      OpenMs       = $firstOpenMs
      ReopenMs     = $reopenMs
    }
    Write-Host "`n$label samples:"
    $samples | Format-Table -AutoSize | Out-String -Width 200 | Write-Host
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
  $results += Measure-Run 'window open' 'open'
  Start-Sleep -Seconds 3
  $results += Measure-Run 'closed to tray' 'closed'
  Start-Sleep -Seconds 3
  $results += Measure-Run 'tray only (--minimized)' 'minimized'
  Write-Host 'Summary (CPU in % of the whole machine, memory in MB, times in ms):'
  $results | Format-Table -AutoSize | Out-String -Width 220 | Write-Host
  foreach ($r in $results) {
    Write-Host ("{0}: window ready {1} ms after start; {2} ms after reopening" -f $r.Run, $r.OpenMs, $r.ReopenMs)
  }
  $fail = $false
  foreach ($r in $results) {
    if ($r.OwnCpuAvg -ge 2 -or $r.OwnWsMax -ge 150) { $fail = $true }
    if ($r.Run -ne 'window open' -and $r.TreePrivMax -ge 150) { $fail = $true }
  }
  if ($fail) {
    Write-Host 'FAIL: idle CPU must stay under 2% and memory under 150 MB.'
    exit 1
  }
  Write-Host 'PASS: idle CPU under 2% and memory under 150 MB in the tray.'
} finally {
  for ($i = 0; $i -lt 10 -and (Test-Path $work); $i++) {
    try { Remove-Item -Recurse -Force $work -ErrorAction Stop } catch { Start-Sleep -Milliseconds 500 }
  }
}
