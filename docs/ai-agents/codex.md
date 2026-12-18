# Pinned Rustbase workflows

Initialize the shared workflow checkout from a fresh clone.

```bash
git submodule update --init .rustbase
bash scripts/check-rustbase-pin.sh
```

Open the Bombyx root in Claude Code or Codex. The local entry points
keep their existing names and load shared procedures from the pin.
Use `$bombyx-onboard` for VM and vault setup and `$architect` for the
Bombyx architecture guide. `cargo xtask check` is the type-check entry
point. With `before-commit` in `.rustbase-review`, `$commit` reviews
pending changes against `HEAD` before staging them. Use `$review` to
run a review independently.

The Claude and Codex Stop hooks use local bridges to the same pinned
script. Review and trust the Codex hook through `/hooks` before using it.
The hooks run against the Bombyx worktree. Test the bridges offline with:

```bash
bash .claude/hooks/stop-check.test.sh
```

Update the gitlink separately from template scaffold sync. Select a
reviewed upstream revision, check what the shared workflows change,
and verify the consuming checkout. To roll back, restore the previous
gitlink and run the initialization command again.

For a pilot in a scratch worktree or sandbox, follow the
[local validation preflight](../developer/validate-gates.md#preflight-a-local-run)
before running the full gates.

Bombyx owns its VM verification, vault and registry behavior, reviewer
findings, and signed release rules. Shared procedural changes belong
in Rustbase. Review timing and the local command list belong here.
