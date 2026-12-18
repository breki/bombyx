---
name: claude-to-codex
description: Add Codex support to an existing Claude Code repository while preserving its Claude workflows. Use when porting project instructions, slash commands, or skills to Codex.
---

# Add Codex support to a Claude Code repository

Work in the repository the user identifies, or the current repository when
they give no path. Preserve the existing Claude experience and use the same
source for behavior that both tools share.

## Inventory the repository

- Check Git status and inspect the target's instructions, README, CI, and
  build wrappers. Identify the shortest useful local verification path and
  note which gates need extra tools, network access, or a live environment.
- Inventory tracked and newly added project instructions, Claude commands
  and skills. Read the workflow bodies and check what they call. Inspect
  project agents, hooks, and settings where a workflow relies on them.
  Leave personal memory, local settings, credentials, and global installs
  outside the migration.
- Check for existing Codex guidance and skills before adding anything.
  Preserve local edits and avoid creating duplicate entry points.

## Decide which names to expose

- Keep the original Claude name by default. For example, expose Claude's
  `/review` as the Codex skill `$review`. Reserve renames for the user's
  preference, an actual skill-name collision, or an incompatible name.
  A Codex built-in slash command is separate from a `$` skill mention.
- If the user requests approval for each name, ask one question at a time.
  Give the original Claude name, the current or proposed Codex name, and a
  short description of what it does. Use a blocking structured question
  when available. Otherwise, state the question in chat and end the turn
  so the user can answer later. Wait for each explicit answer before
  moving on. An expired or empty response leaves the choice pending.
- A thin shortcut may be worth keeping for parity. Remove a shortcut only
  when requested, using the scope the user approved. Preserve the
  underlying build operation unless its removal is also in scope.

## Add the Codex entry points

- Create or extend a concise root `AGENTS.md`. Cover the workspace map,
  normal check and test commands, how to run broader gates without
  rewriting files, and what requires credentials, a remote host, or manual
  verification. Point to existing documentation for detail. Carry over
  repo rules and leave Claude-specific tool instructions in their source.
- For each in-scope Claude command or project skill, add a
  `.agents/skills/<name>/SKILL.md` with matching folder and frontmatter
  names, a concise description, and a relative link to the canonical
  workflow. For a root-level skill, a command link can look like
  `../../../.claude/commands/review.md`. Keep workflow logic in one place
  and put Codex-specific adaptations in the entry point.
- Map command arguments to text supplied in the Codex prompt. Resolve
  cross-command references to the corresponding Codex skills. Read the
  shared workflow when invoked and use the tools and permissions of the
  active Codex environment. Claude frontmatter, hook settings and agent
  declarations have effect in their own harness.
- Translate workflow dependencies explicitly. For example, carry reviewer
  briefs and their required inputs into authorized Codex delegation, or
  run the same review passes directly and report that choice. Preserve
  required user decisions, artifact delivery, and the scope of any writes
  or external actions. Report capabilities that require a separate native
  integration or remain unavailable.
- Update the project's onboarding guidance with the invocation syntax if
  it helps users find the new entry points. Document how future edits to
  the canonical workflows and their Codex entries should stay in sync.

## Verify the migration

- Compare the Claude inventory against the resulting Codex catalog and
  any explicit exceptions. Check names, descriptions, links and internal
  references. Verify that Codex discovers the root instructions and the
  expected skills from the repository root and, where useful, a nested
  working directory. Use the installed client's discovery or prompt
  diagnostics when available.
- Run the repo's relevant read-only checks and a representative local
  workflow. Separate discovery from execution, dry runs from live checks,
  and environment failures from repository failures. If a normal test
  unnecessarily needs the network, consider a local fixture when that fix
  is in scope. Keep product behavior intact unless the user requested a
  change.
- Report the entries added, any approved naming or removal exceptions,
  what was verified, and any workflows that still require specific tools
  or an operator.
