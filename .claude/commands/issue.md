---
description: Work a GitHub issue end to end -- verify it is still real, settle the approach, implement with TDD, review, and open a PR that says what was not verified
argument-hint: "<issue number>"
allowed-tools: Bash(gh issue:*), Bash(gh pr:*), Bash(gh run:*), Bash(git status:*), Bash(git diff:*), Bash(git log:*), Bash(git show:*), Bash(git branch:*), Bash(git checkout:*), Bash(git fetch:*), Bash(git pull:*), Bash(git push:*), Bash(git rm:*), Bash(git merge-base:*), Bash(cargo xtask*), Bash(wc:*), Bash(grep:*), Read, Write, Edit, Glob, Grep, Agent, AskUserQuestion, Skill(commit), Skill(review), Skill(todo)
---

Read `.rustbase/.claude/commands/issue.md` in full. Follow the shared
procedure in the Bombyx worktree using its local settings.
If the pin is unavailable, see the setup guide in
`docs/ai-agents/codex.md` before proceeding.

Use the real-VM verification rules in `CLAUDE.md` for emitted VM
commands. Report when the check was limited to a dry run.
