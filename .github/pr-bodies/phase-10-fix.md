# Phase 10: a mention of `[critical]` no longer marks an update critical

## What was wrong
Verifying the `v1.0.0` draft showed that `latest.json`'s notes contain `[critical]`. They list the commit subjects, and one of them only mentions the marker ("... `[critical]` from the tag message ..."). The app matched it anywhere, so 1.0.0 would have been offered as an update that can't be put off.

## Fix (FR-21)
- The app counts the marker only at the start of a line (after heading, list or quote signs).
- `scripts/package-release.ps1` removes the brackets from commit subjects, so only the tag message marks a release.
- `docs/releasing.md`, `CHANGELOG.md`, decisions.

## Second fix: flaky soak memory check
CI on this PR failed once: the 10,000-shot soak measured +1.47% heap growth (limit 1%, 0 missed, 0 duplicates). Cause: after removals the baseline's `HashSet` keeps its table, and random hashing decides whether it has doubled; one doubling is more than 1% of the heap. The set is now rebuilt after a removal. Three debug runs gave identical results (+0.20%). The test and its limit are unchanged.

## Tests added
- `updater::tests::a_change_that_only_mentions_the_marker_isnt_critical` (failed before the fix).
- `screenshot::pipeline::tests::the_baseline_size_follows_what_it_holds_after_a_deletion` (failed before the fix: capacity 171 for 100 entries).

## Gate results (local)
All B5 gates and the dev-CLI checks pass: app 183, web 53, Rust 298 (1 real-phone test ignored), dev CLI 9, Playwright 28.

After the merge the unpublished `v1.0.0` draft and tag (both created by this run) are replaced.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
