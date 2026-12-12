# ShotHop decisions log

Decisions made during the autonomous build (runbook Part B1). Decisions fixed in Part B2 are not repeated here.

| Date | Decision | Reason | Alternatives |
|---|---|---|---|
| 2026-12-12 | Keep `master` as the default branch; no rename step | The repo was created with `master` as its default branch | — |
| 2026-12-12 | Run without device tests | No phone attached at the start of the run (`adb devices` empty) | Wait for a phone (rejected: the run must not wait for input) |
| 2026-12-12 | Note that the GitHub repo is already public | Found public at the start of the run; the runbook assumed private. Visibility was not changed; releases stay drafts | Make it private (rejected: changing visibility is outside the agent's limits) |
| 2026-12-12 | Call `gh` by adding `C:\Program Files\GitHub CLI` to PATH in Git Bash | `gh` is installed but not on Git Bash's PATH | — |
