---
description: Upgrade third-party Rust dependencies within the cooldown
allowed-tools: Bash(cargo update:*), Bash(cargo xtask:*), Bash(git status:*), Bash(git diff:*), Read, Edit, AskUserQuestion
---

Read `.rustbase/.claude/commands/update-deps.md` in full. Follow the shared
procedure in the Bombyx worktree using its local settings.
If the pin is unavailable, see the setup guide in
`docs/ai-agents/codex.md` before proceeding.

Apply the Rust dependency path and use `BOMBYX_DEP_AGE_ALLOW`.
Bombyx has no Node packages or frontend checks.
