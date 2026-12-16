# Fails when the release tag exists but is lightweight. A lightweight tag has no
# message of its own, so `git tag --format=%(contents)` returns the tagged commit's
# message and the release notes start with a merge commit (this happened to 1.1.0).
# A missing tag is fine: a local build has none.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/assert-annotated-tag.ps1 -Tag v1.2.3 [-Repo path]
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Tag,
    # A git working folder (default: this repository).
    [string]$Repo = (Split-Path -Parent $PSScriptRoot)
)

$ErrorActionPreference = "Stop"

# "tag" for an annotated tag, "commit" for a lightweight one, nothing when it doesn't exist.
$type = (git -C $Repo for-each-ref "refs/tags/$Tag" --format="%(objecttype)") -join ""
if ($type -eq "commit") {
    [Console]::Error.WriteLine("Tag $Tag is lightweight. Use an annotated tag: git tag -a $Tag -m '...'")
    exit 1
}
