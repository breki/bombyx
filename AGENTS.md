# Working on bombyx

Bombyx is a Rust CLI that drives Vagrant on a libvirt host over SSH or
through a local shell. `crates/bombyx` holds the CLI, library, guest
templates and integration tests. `xtask` holds repository automation.
Read `docs/architecture.md` for the execution flow and
`docs/trust-boundary.md` before changing how credentials cross machines.

## Develop and verify

- Use the Rust channel and components in `rust-toolchain.toml`. Run
  `cargo xtask check` to type-check all targets and `cargo xtask test`
  or `cargo xtask test <filter>` to run tests. Use `cargo xtask clippy`
  for lints. The wrappers match the repository's CI commands.
- Run `cargo xtask validate --check` for the full gate with read-only
  formatting. In a scratch worktree or sandbox, start with the local
  preflight in `docs/developer/validate-gates.md`. If a gate fails,
  rerun the individual command it prints. See the tool setup in
  `.github/workflows/release.yml` for coverage and supply-chain tools.
- Use `--dry-run` and CLI tests to verify generated arguments locally.
  Changes to emitted VM commands also need verification against a real
  VM host. Report whether that check ran.
- Keep public Rust items documented, use `thiserror` in the library and
  `anyhow` in the CLI, and add regression tests for behavior changes.
  `CLAUDE.md` documents the shared coding, testing, commit and release
  conventions. Read the relevant sections for the task at hand.
- When you ask the operator a question, stop and wait for their answer.
  Silence leaves the decision open. Resume the dependent work only
  after they answer.

## Pinned Rustbase instructions

Run `bash scripts/check-rustbase-pin.sh` before using shared tooling.
If it fails, stop and follow the setup instructions in
`docs/ai-agents/codex.md`. Then read
`.rustbase/docs/ai-agents/shared-canon.md` and
`.rustbase/docs/ai-agents/shared-codex.md`. Run the shared workflows
from the Bombyx worktree using the local project rules.

## Codex workflows

Use the skills in `.agents/skills`. Use `$architect` for the architecture
guide, `$review` for the repo's staged review, or `$test doctor` for a
filtered test run. Use `$claude-to-codex` when adapting another Claude
Code repository for Codex.

Skills shared with Claude keep the same names and link to the canonical
local entry points in `.claude/commands/` and `.claude/skills/`.
Shared procedures are resolved through the pin. For those workflows:

- Use the prompt for `$ARGUMENTS` and the current toolset for file,
  shell, browser and question operations. Claude tool names and
  frontmatter describe that harness. Codex permissions still apply.
- Resolve references such as `/review` or `Skill(review)` to the Codex
  skill that links to the same workflow. Load it at the step that calls
  for it and carry over its arguments and scope.
- Use a writable temporary directory for the Claude scratchpad. Deliver
  requested artifacts at their intended paths and report if opening a
  local file in a browser was unavailable.
- Use `Codex` with the actual model and date in the shared commit footer
  when Codex prepares the commit.

Codex reviewer roles in `.codex/agents/` read the shared briefs in
`.claude/agents/`. The Codex Stop hook calls the shared Claude check
script. Review and trust it with `/hooks` before relying on it. Run
`bash .claude/hooks/stop-check.test.sh` to test the bridge offline.

When adding, renaming or removing a Claude command or project skill,
update the matching Codex skill directory in the same change. Put
shared workflow changes in the canonical source and keep the Codex
entry point focused on discovery and tool differences.
