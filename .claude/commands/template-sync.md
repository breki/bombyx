---
description: Sync upstream template changes into this project
allowed-tools: Bash(git remote:*), Bash(git fetch:*), Bash(git log:*), Bash(git diff:*), Bash(git show:*), Bash(git rev-parse:*), Bash(git status:*), Bash(cargo xtask validate*), Bash(cargo xtask sync-candidates:*), Read, Edit, Write, Grep, Glob, AskUserQuestion
---

Read `.rustbase/.claude/commands/template-sync.md` in full. Follow the shared
procedure in the Bombyx worktree using its local settings.
If the pin is unavailable, see the setup guide in
`docs/ai-agents/codex.md` before proceeding.

Keep `.rustbase` and the local command and skill entry points outside
the scaffold sync. Select a pin update separately from scaffold changes.
Skip upstream agent instructions, reviewer files, hook setup, and
shared docs that the pin already provides.
Check the template remote URL and require its `tagOpt` to be
`--no-tags`. Create it with `git remote add --no-tags` if needed and
fetch with `git fetch --no-tags template main`.
Keep the published crate dependencies and CLI-only default features.
