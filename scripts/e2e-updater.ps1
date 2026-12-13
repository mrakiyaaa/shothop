# Updater integration test (runbook Phase 7.1): serves a test latest.json and
# a signed test bundle from a local HTTP server, points a debug build of
# ShotHop at it, and checks that the app finds the update, downloads it and
# verifies its signature when "Update now" is clicked, and that bundles with a
# bad signature are refused. Nothing is ever installed: the test stops at
# "Restart to finish updating".
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e-updater.ps1 [-Port 18765]
#
# Uses a throwaway key pair made for this run (no password, deleted at the
# end), never the real updater key. The debug build gets a test-only config
# (version 0.0.1, the throwaway public key, http://127.0.0.1:<port>, insecure
# transport allowed) through `tauri build --config`; the repo's
# tauri.conf.json is not changed. The UI is driven through UI Automation.
# ShotHop's store files (settings, Wi-Fi, updates) are put back as they were.
[CmdletBinding()]
param(
    [int]$Port = 18765
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$root = Split-Path -Parent $PSScriptRoot
$app = Join-Path $root "app"
$exe = Join-Path $app "src-tauri/target/debug/shothop.exe"
$adb = Join-Path $app "src-tauri/target/debug/adb.exe"
$testVersion = "9.9.0"
$identifier = "com.lakshitha.shothop"
$storeDir = Join-Path $env:APPDATA $identifier
$logFile = Join-Path $env:LOCALAPPDATA "$identifier\logs\shothop.log"
$storeFiles = @("settings.json", "wifi.json", "updates.json")

function Write-Utf8([string]$Path, [string]$Text) {
    [System.IO.File]::WriteAllText($Path, $Text, (New-Object System.Text.UTF8Encoding $false))
}

function Invoke-Tauri([string[]]$TauriArgs) {
    Push-Location $app
    try {
        # Output can include the private key: never print it. The CLI writes
        # progress to stderr, which mustn't count as an error here.
        $ErrorActionPreference = "Continue"
        $null = & pnpm exec tauri @TauriArgs 2>&1
        $code = $LASTEXITCODE
        $ErrorActionPreference = "Stop"
        if ($code -ne 0) { throw "tauri $($TauriArgs[0]) $($TauriArgs[1]) failed" }
    } finally {
        Pop-Location
    }
}

function New-TestKey([string]$Path) {
    # --ci: no prompts and no password (a throwaway key).
    Invoke-Tauri @("signer", "generate", "--ci", "-w", $Path)
    if (-not (Test-Path "$Path.pub")) { throw "no public key written" }
}

function New-Signature([string]$Key, [string]$File) {
    Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -ErrorAction SilentlyContinue
    Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY -ErrorAction SilentlyContinue
    Invoke-Tauri @("signer", "sign", "-f", $Key, "--app-version", $testVersion, $File)
    return (Get-Content "$File.sig" -Raw).Trim()
}

# --- UI Automation -----------------------------------------------------------
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$AE = [System.Windows.Automation.AutomationElement]

function Find-Element([int]$ProcessId, [string]$Name, $ControlType) {
    $byPid = New-Object System.Windows.Automation.PropertyCondition($AE::ProcessIdProperty, $ProcessId)
    $windows = $AE::RootElement.FindAll([System.Windows.Automation.TreeScope]::Children, $byPid)
    $conditions = @(New-Object System.Windows.Automation.PropertyCondition($AE::NameProperty, $Name))
    if ($ControlType) {
        $conditions += New-Object System.Windows.Automation.PropertyCondition($AE::ControlTypeProperty, $ControlType)
    }
    $cond = if ($conditions.Count -eq 1) { $conditions[0] } else { New-Object System.Windows.Automation.AndCondition($conditions) }
    foreach ($w in $windows) {
        $found = $w.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
        if ($found) { return $found }
    }
    return $null
}

function Wait-Element([int]$ProcessId, [string]$Name, $ControlType, [int]$Seconds = 20) {
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $deadline) {
        $el = Find-Element $ProcessId $Name $ControlType
        if ($el) { return $el }
        Start-Sleep -Milliseconds 500
    }
    return $null
}

function Invoke-Button($Element) {
    $pattern = $Element.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
    $pattern.Invoke()
}

# --- Log reading ---------------------------------------------------------------
function Get-LogLength {
    if (Test-Path $logFile) { return (Get-Item $logFile).Length } else { return 0 }
}

function Get-LogSince([long]$Offset) {
    if (-not (Test-Path $logFile)) { return "" }
    $stream = [System.IO.File]::Open($logFile, "Open", "Read", "ReadWrite")
    try {
        # A rotated log starts again from 0.
        if ($stream.Length -lt $Offset) { $Offset = 0 }
        $null = $stream.Seek($Offset, "Begin")
        $reader = New-Object System.IO.StreamReader($stream)
        return $reader.ReadToEnd()
    } finally {
        $stream.Dispose()
    }
}

function Wait-Log([long]$Offset, [string]$Pattern, [int]$Seconds) {
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $deadline) {
        if ((Get-LogSince $Offset) -match $Pattern) { return $true }
        Start-Sleep -Milliseconds 500
    }
    return $false
}

# --- Test ----------------------------------------------------------------------
$work = Join-Path ([System.IO.Path]::GetTempPath()) ("shothop-e2e-updater-" + [guid]::NewGuid())
$serve = Join-Path $work "serve"
$backup = Join-Path $work "store-backup"
New-Item -ItemType Directory -Path $serve, $backup | Out-Null
$server = $null
$adbWasRunning = [bool](Get-Process -Name adb -ErrorAction SilentlyContinue)
$storeDirExisted = Test-Path $storeDir
$failures = @()
$results = @()

foreach ($f in $storeFiles) {
    $p = Join-Path $storeDir $f
    if (Test-Path $p) { Copy-Item $p (Join-Path $backup $f) }
}

try {
    if (Get-Process -Name shothop -ErrorAction SilentlyContinue) {
        throw "ShotHop is running. Quit it first (the test build would hand over to it as a second instance)."
    }

    # 1. Keys: the one the test build trusts, and a stranger's.
    $key = Join-Path $work "test.key"
    $otherKey = Join-Path $work "other.key"
    New-TestKey $key
    New-TestKey $otherKey
    $pubkey = (Get-Content "$key.pub" -Raw).Trim()

    # 2. The test bundle: the real installer if one was built, else any bytes
    #    (it's never run).
    $bundleName = "ShotHop_${testVersion}_x64-setup.exe"
    $built = Get-ChildItem (Join-Path $app "src-tauri/target/release/bundle/nsis") -Filter "*-setup.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
    $bundle = Join-Path $work $bundleName
    if ($built) {
        Copy-Item $built.FullName $bundle
    } else {
        $bytes = New-Object byte[] (3MB)
        (New-Object System.Random 7).NextBytes($bytes)
        [System.IO.File]::WriteAllBytes($bundle, $bytes)
    }
    $goodSig = New-Signature $key $bundle
    Remove-Item "$bundle.sig"
    $strangerSig = New-Signature $otherKey $bundle
    Remove-Item "$bundle.sig"

    # 3. The test build: older version, the test key, the local server.
    $override = Join-Path $work "override.json"
    $config = [ordered]@{
        version = "0.0.1"
        plugins = [ordered]@{
            updater = [ordered]@{
                pubkey                              = $pubkey
                endpoints                           = @("http://127.0.0.1:$Port/latest.json")
                dangerousInsecureTransportProtocol = $true
            }
        }
    }
    Write-Utf8 $override ($config | ConvertTo-Json -Depth 5)
    # Built every run: the throwaway public key is compiled in.
    Write-Host "Building the test app (debug, version 0.0.1)..."
    Push-Location $app
    try {
        $ErrorActionPreference = "Continue"
        & pnpm tauri build --debug --no-bundle --config $override 2>&1 | Out-Null
        $code = $LASTEXITCODE
        $ErrorActionPreference = "Stop"
        if ($code -ne 0) { throw "test build failed" }
    } finally {
        Pop-Location
    }
    if (-not (Test-Path $exe)) { throw "missing $exe" }

    # 4. A static file server on 127.0.0.1 only.
    $serverJs = Join-Path $work "server.mjs"
    Write-Utf8 $serverJs @'
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { join, basename } from "node:path";
const [dir, port] = process.argv.slice(2);
createServer(async (req, res) => {
  const name = basename(decodeURIComponent(new URL(req.url, "http://x").pathname));
  try {
    const body = await readFile(join(dir, name));
    res.writeHead(200, { "Content-Length": body.length });
    res.end(body);
  } catch {
    res.writeHead(404);
    res.end();
  }
}).listen(Number(port), "127.0.0.1");
'@
    $server = Start-Process node -ArgumentList @("`"$serverJs`"", "`"$serve`"", $Port) -PassThru -WindowStyle Hidden
    Start-Sleep -Seconds 1

    $cases = @(
        @{ Name = "good signature"; Signature = $goodSig; Tamper = $false; Expect = "ok" },
        @{ Name = "signed by another key"; Signature = $strangerSig; Tamper = $false; Expect = "refused" },
        @{ Name = "bundle changed after signing"; Signature = $goodSig; Tamper = $true; Expect = "refused" }
    )

    foreach ($case in $cases) {
        Write-Host "Case: $($case.Name)"
        Copy-Item $bundle (Join-Path $serve $bundleName) -Force
        if ($case.Tamper) {
            $fs = [System.IO.File]::Open((Join-Path $serve $bundleName), "Open", "ReadWrite")
            try { $null = $fs.Seek(1000, "Begin"); $b = $fs.ReadByte(); $null = $fs.Seek(1000, "Begin"); $fs.WriteByte(($b + 1) % 256) } finally { $fs.Dispose() }
        }
        $latest = [ordered]@{
            version   = $testVersion
            notes     = "Changes:`n- Test update for the updater integration test"
            pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
            platforms = [ordered]@{
                "windows-x86_64" = [ordered]@{
                    signature = $case.Signature
                    url       = "http://127.0.0.1:$Port/$bundleName"
                }
            }
        }
        Write-Utf8 (Join-Path $serve "latest.json") ($latest | ConvertTo-Json -Depth 5)
        # Each case starts with no remembered update choices.
        Remove-Item (Join-Path $storeDir "updates.json") -ErrorAction SilentlyContinue

        $offset = Get-LogLength
        $proc = Start-Process $exe -PassThru
        $outcome = "unknown"
        try {
            # Attach UI Automation as soon as the window is up, well before the
            # update appears (about 10 s after start). WebView2 builds its
            # accessibility tree on the first query, and a button invoked while
            # it is still being built can lose the click.
            if (-not (Wait-Log $offset "main window ready" 30)) { throw "the window didn't load" }
            $deadline = (Get-Date).AddSeconds(15)
            while (-not (Find-Element $proc.Id "Skip setup" $null) -and -not (Find-Element $proc.Id "Settings" $null)) {
                if ((Get-Date) -gt $deadline) { throw "the window's controls didn't appear" }
                Start-Sleep -Milliseconds 500
            }
            if (-not (Wait-Log $offset "ShotHop $([regex]::Escape($testVersion)) is available" 45)) {
                throw "the app didn't find the update"
            }
            $update = Wait-Element $proc.Id "Update now" ([System.Windows.Automation.ControlType]::Button) 5
            if (-not $update) {
                # First run on this PC: the setup wizard is in front of the banner.
                $skip = Wait-Element $proc.Id "Skip setup" ([System.Windows.Automation.ControlType]::Button) 5
                if ($skip) { Invoke-Button $skip }
                $update = Wait-Element $proc.Id "Update now" ([System.Windows.Automation.ControlType]::Button) 15
            }
            if (-not $update) { throw "no Update now button in the window" }
            Invoke-Button $update
            $done = Wait-Log $offset "downloaded and its signature checked|couldn't download the update" 60
            if (-not $done) { throw "the download didn't finish" }
            $log = Get-LogSince $offset
            if ($log -match "downloaded and its signature checked") {
                $outcome = "ok"
                if (-not (Wait-Element $proc.Id "Restart now" ([System.Windows.Automation.ControlType]::Button) 10)) {
                    throw "verified, but the banner shows no Restart now"
                }
            } elseif ($log -match "couldn't download the update: signature") {
                $outcome = "refused"
                if (-not (Wait-Element $proc.Id "Try again" ([System.Windows.Automation.ControlType]::Button) 10)) {
                    throw "refused, but the banner shows no Try again"
                }
            } else {
                $outcome = "failed for another reason"
            }
            if ($log -match "installing ShotHop") { throw "the app started installing without Restart now" }
        } catch {
            $failures += "$($case.Name): $($_.Exception.Message)"
        } finally {
            Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
            $proc.WaitForExit(10000) | Out-Null
        }
        $pass = $outcome -eq $case.Expect
        if (-not $pass -and -not ($failures -match [regex]::Escape($case.Name))) {
            $failures += "$($case.Name): expected $($case.Expect), got $outcome"
        }
        $results += "{0,-30} expected {1,-8} got {2,-8} {3}" -f $case.Name, $case.Expect, $outcome, $(if ($pass) { "PASS" } else { "FAIL" })
    }
} finally {
    if ($server) { Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue }
    # The test app was stopped without its normal clean-up: stop the adb
    # server it started (only if none ran before the test).
    if (-not $adbWasRunning -and (Test-Path $adb) -and (Get-Process -Name adb -ErrorAction SilentlyContinue)) {
        $ErrorActionPreference = "Continue"
        & $adb kill-server 2>&1 | Out-Null
        $ErrorActionPreference = "Stop"
    }
    foreach ($f in $storeFiles) {
        $p = Join-Path $storeDir $f
        $saved = Join-Path $backup $f
        if (Test-Path $saved) { Copy-Item $saved $p -Force } else { Remove-Item $p -ErrorAction SilentlyContinue }
    }
    if (-not $storeDirExisted -and (Test-Path $storeDir) -and -not (Get-ChildItem $storeDir)) {
        Remove-Item $storeDir -ErrorAction SilentlyContinue
    }
    Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Host ""
$results | ForEach-Object { Write-Host $_ }
if ($failures.Count -gt 0) {
    $failures | ForEach-Object { Write-Host "FAIL: $_" }
    Write-Host "The test build (version 0.0.1) is still in target/debug: rebuild before other tests."
    exit 1
}
Write-Host "Updater integration test passed. The test build (version 0.0.1) is in target/debug: rebuild before other tests."
exit 0
