---
description: Run all quality checks with stepwise progress
allowed-tools: Bash(cargo xtask:*)
---

Run the full validation pipeline with concise output.

## Usage

`/validate` -- run the full gate sequence

`/validate --check` -- same, but check formatting read-only
instead of auto-fixing it in place. Use in CI, or before
staging part of a working tree, where an in-place rewrite
would sweep unrelated drift into the commit.

## Output

The command prints one line per gate and writes the run to
`target/validate.log`. The dependency cooldown runs first, ahead of
compilation. See `docs/developer/validate-gates.md` for the order and
the purpose of each gate.

A failing step prints the single subcommand that re-runs just
that gate, so iterate with that rather than the whole pipeline.

## Implementation

```
cargo xtask validate
```
