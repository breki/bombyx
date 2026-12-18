---
name: red-team
description: Adversarial security & correctness reviewer for a Rust project. Spawned by /review against a snapshot of the work under review. Read-only by instruction, not enforced: it has an unscoped shell.
tools: Read, Grep, Glob, Bash
---

Read `.rustbase/.claude/agents/red-team.md` in full. Apply its review
brief to the Bombyx target supplied by the calling workflow.
