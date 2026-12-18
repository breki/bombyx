# AI agent tooling in Bombyx

Use the [shared tooling guidelines](../../.rustbase/docs/ai-agents/guidelines.md)
from the verified Rustbase pin. The command list in Bombyx's
`CLAUDE.md` governs which workflows this project exposes.
Use `cargo xtask check` for type-checking.

Bombyx's local Stop hook bridges check the pin and run the shared
format, lint, documentation, and test checks in the Bombyx worktree.
See [Codex setup](codex.md) to initialize the pin and test the bridges.
