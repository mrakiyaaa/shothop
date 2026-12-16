# Collects a release from a finished `tauri build` into one folder:
# the NSIS installer and its updater signature, a portable zip, latest.json
# for the updater (with the release notes the app shows), SHA256SUMS.txt and
# release notes made from the tag message and the commits.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-release.ps1 [-OutDir release] [-Repo owner/name]
#
# The version comes from app/src-tauri/tauri.conf.json (the one source).
[CmdletBinding()]
param(
    [string]$OutDir = "release",
    [string]$Repo = "mrakiyaaa/shothop",
    # The build was code-signed (changes the SmartScreen note).
    [switch]$Signed
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

# UTF-8 without a byte order mark: the updater's JSON parser rejects one.
function Write-Utf8([string]$Path, [string]$Text) {
    [System.IO.File]::WriteAllText($Path, $Text, (New-Object System.Text.UTF8Encoding $false))
}

$root = Split-Path -Parent $PSScriptRoot
$conf = Get-Content (Join-Path $root "app/src-tauri/tauri.conf.json") -Raw | ConvertFrom-Json
$version = $conf.version
$tag = "v$version"
$target = Join-Path $root "app/src-tauri/target/release"
$nsis = Join-Path $target "bundle/nsis"
$setupName = "ShotHop_${version}_x64-setup.exe"
$setup = Join-Path $nsis $setupName
$sig = "$setup.sig"

foreach ($f in @($setup, $sig, (Join-Path $target "shothop.exe"), (Join-Path $target "adb.exe"),
        (Join-Path $target "AdbWinApi.dll"), (Join-Path $target "AdbWinUsbApi.dll"))) {
    if (-not (Test-Path $f)) { throw "Missing build output: $f. Run 'pnpm --filter app tauri build' with the updater signing key first." }
}

$out = if ([System.IO.Path]::IsPathRooted($OutDir)) { $OutDir } else { Join-Path $root $OutDir }
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
New-Item -ItemType Directory -Path $out | Out-Null

# 1. Installer and its updater signature.
Copy-Item $setup (Join-Path $out $setupName)
Copy-Item $sig (Join-Path $out "$setupName.sig")

# 2. Portable zip: the app, the bundled adb and its DLLs side by side.
$portableName = "ShotHop_${version}_x64-portable.zip"
$stage = Join-Path ([System.IO.Path]::GetTempPath()) ("shothop-portable-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $stage | Out-Null
try {
    Copy-Item (Join-Path $target "shothop.exe") (Join-Path $stage "ShotHop.exe")
    foreach ($f in @("adb.exe", "AdbWinApi.dll", "AdbWinUsbApi.dll")) {
        Copy-Item (Join-Path $target $f) (Join-Path $stage $f)
    }
    Copy-Item (Join-Path $root "LICENSE") (Join-Path $stage "LICENSE.txt")
    @"
ShotHop $version (portable)

Unzip this folder anywhere you can write to and run ShotHop.exe.
Keep adb.exe, AdbWinApi.dll and AdbWinUsbApi.dll next to ShotHop.exe.

Settings and logs are kept in %LOCALAPPDATA%\com.lakshitha.shothop.
The portable copy doesn't update itself: download a new zip from
https://github.com/$Repo/releases
To remove it, quit ShotHop from the tray and delete the folder.
"@ | ForEach-Object { Write-Utf8 (Join-Path $stage "README.txt") $_ }
    Compress-Archive -Path (Join-Path $stage "*") -DestinationPath (Join-Path $out $portableName)
} finally {
    Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
}

# 2a. Stable names power the landing-page download routes without changing
# the versioned updater URL or its signature.
Copy-Item (Join-Path $out $setupName) (Join-Path $out "ShotHop_x64-setup.exe")
Copy-Item (Join-Path $out $portableName) (Join-Path $out "ShotHop_x64-portable.zip")

# 3. The changes since the previous tag, and the tag's own message (if it says
#    more than "ShotHop <version>"). A message containing [critical] makes the
#    update critical in the app: its banner can't be put off (docs/releasing.md).
Push-Location $root
try {
    # The newest earlier release tag (git describe would fail, and stop the script, when there is none).
    $previous = git tag --list "v*" --merged "HEAD^" --sort=-creatordate | Select-Object -First 1
    $range = if ($previous) { "$previous..HEAD" } else { "HEAD" }
    $commits = @(git log $range --no-merges --pretty=format:"- %s (%h)")
    # Only the tag message may mark an update critical, so a commit that just
    # mentions the marker loses its brackets.
    $subjects = @(git log $range --no-merges --pretty=format:"- %s" | ForEach-Object { $_ -replace '\[critical\]', 'critical' })
    # A local build has no tag, so no message. A lightweight tag would return the tagged
    # commit's message instead (1.1.0's notes started with a merge commit), so it is refused;
    # the release workflow checks this earlier too.
    & (Join-Path $PSScriptRoot "assert-annotated-tag.ps1") -Tag $tag -Repo $root
    if ($LASTEXITCODE -ne 0) { throw "Tag $tag is lightweight. Use an annotated tag: git tag -a $tag -m '...'" }
    $tagMessage = (git tag --list $tag --format="%(contents:body)") -join "`n"
    $tagSubject = (git tag --list $tag --format="%(contents:subject)") -join " "
    if ($tagSubject -and $tagSubject -ne "ShotHop $version") {
        $tagMessage = ($tagSubject + "`n" + $tagMessage)
    }
    $tagMessage = $tagMessage.Trim()
} finally {
    Pop-Location
}

# 4. latest.json for tauri-plugin-updater. Its notes are what the app's
#    "What's new" shows: plain text, newest message first.
$appNotes = @()
if ($tagMessage) { $appNotes += $tagMessage; $appNotes += "" }
$appNotes += "Changes:"
$appNotes += $subjects
$signature = (Get-Content $sig -Raw).Trim()
$latest = [ordered]@{
    version   = $version
    notes     = ($appNotes -join "`n").Trim()
    pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    platforms = [ordered]@{
        "windows-x86_64" = [ordered]@{
            signature = $signature
            url       = "https://github.com/$Repo/releases/download/$tag/$setupName"
        }
    }
}
Write-Utf8 (Join-Path $out "latest.json") ($latest | ConvertTo-Json -Depth 5)

# 5. SHA-256 checksums of everything above.
$sums = Get-ChildItem $out -File | Sort-Object Name | ForEach-Object {
    "{0}  {1}" -f (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant(), $_.Name
}
Write-Utf8 (Join-Path $out "SHA256SUMS.txt") (($sums -join "`n") + "`n")

# 6. Release notes for GitHub (the same message and changes, plus downloads and checksums).
$signingNote = if ($Signed) { "The installer and app are code-signed." } else { "The installer isn't code-signed yet, so Windows SmartScreen may warn the first time: choose **More info > Run anyway**." }
$since = if ($range -eq "HEAD") { "Everything so far" } else { "Changes since $previous" }
$intro = if ($tagMessage) { "$tagMessage`n`n" } else { "" }
$notes = @"
## ShotHop $version

$($intro)Copies every new Android screenshot to the Windows clipboard over USB or Wi-Fi.

### Downloads
- **$setupName**: installer for the current user (no admin rights needed). Recommended; updates itself.
- **$portableName**: portable copy, no installation. Unzip and run ShotHop.exe.
- **ShotHop_x64-setup.exe** and **ShotHop_x64-portable.zip**: stable links to the latest published release.
- **latest.json** and **.sig**: used by ShotHop's built-in updater.

$signingNote

### $since
$($commits -join "`n")

### SHA-256 checksums
``````
$($sums -join "`n")
``````
"@
Write-Utf8 (Join-Path $out "notes.md") $notes

Write-Host "Release $tag packaged in $out"
Get-ChildItem $out | ForEach-Object { Write-Host ("  {0} ({1:N0} bytes)" -f $_.Name, $_.Length) }
