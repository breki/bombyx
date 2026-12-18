---
description: Run all quality checks with stepwise progress
allowed-tools: Bash(cargo xtask:*), Bash(cargo test:*), Bash(df:*)
---

Read `.rustbase/.claude/commands/validate.md` in full.
If the pin is unavailable, see the setup guide in
`docs/ai-agents/codex.md` before proceeding.

For a full local run in a scratch worktree or sandbox, complete
**Preflight a local run** in `docs/developer/validate-gates.md`
before executing the shared validation command. Run the full CLI gate
sequence in the Bombyx workspace. Use `--check` for read-only
formatting.
