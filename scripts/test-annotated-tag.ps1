# Checks scripts/assert-annotated-tag.ps1 against a throwaway repository:
# an annotated tag and a missing tag pass, a lightweight tag fails with the hint.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/test-annotated-tag.ps1
$ErrorActionPreference = "Stop"
$assert = Join-Path $PSScriptRoot "assert-annotated-tag.ps1"
$repo = Join-Path ([System.IO.Path]::GetTempPath()) ("shothop-tag-test-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $repo | Out-Null
$failures = 0

function Check([string]$Name, [string]$Tag, [bool]$ShouldPass, [string]$Hint = "") {
    # Windows PowerShell 5.1 turns a native command's stderr into an error under "Stop".
    $ErrorActionPreference = "Continue"
    $output = powershell -NoProfile -ExecutionPolicy Bypass -File $assert -Tag $Tag -Repo $repo 2>&1 | Out-String
    $passed = $LASTEXITCODE -eq 0
    $ok = ($passed -eq $ShouldPass) -and ($Hint -eq "" -or $output.Contains($Hint))
    if ($ok) { Write-Host "ok   $Name" } else { Write-Host "FAIL $Name`n$output"; $script:failures++ }
}

try {
    git -C $repo init -q
    git -C $repo -c user.name=t -c user.email=t@example.com commit -q --allow-empty -m "Merge pull request #1"
    git -C $repo tag v1.0.0
    git -C $repo -c user.name=t -c user.email=t@example.com tag -a v1.0.1 -m "What's new in 1.0.1"
    Check "a lightweight tag fails with the hint" "v1.0.0" $false "Use an annotated tag: git tag -a v1.0.0 -m '...'"
    Check "an annotated tag passes" "v1.0.1" $true
    Check "a missing tag (local build) passes" "v9.9.9" $true
} finally {
    Remove-Item $repo -Recurse -Force -ErrorAction SilentlyContinue
}
if ($failures -gt 0) { exit 1 }
