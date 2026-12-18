---
description: Run all quality checks with stepwise progress
allowed-tools: Bash(cargo xtask:*)
---

Read `.rustbase/.claude/commands/validate.md` in full. Follow the shared
procedure in the Bombyx worktree using its local settings.
If the pin is unavailable, see the setup guide in
`docs/ai-agents/codex.md` before proceeding.

Bombyx's validation entry point supports `--check` for read-only
formatting. Run the full CLI gate sequence in the Bombyx workspace.
