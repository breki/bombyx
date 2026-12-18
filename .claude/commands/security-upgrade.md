---
description: Update Rust dependencies flagged by the advisory audit within Bombyx cooldown policy
---

Run `cargo xtask audit` and identify each affected dependency, its advisory,
and the first fixed version. Use `cargo tree -i <crate>` to find the direct
dependency when the finding is transitive. If the advisory database is
unavailable, report the failure before claiming the workspace was audited.

Check proposed versions with `cargo xtask dep-age cargo <crate> <version>`.
Apply the smallest compatible change with
`cargo update -p <crate> --precise <version>`. If no eligible fixed version
has cleared the cooldown, use the repository's security-fix exception.
Name each advisory and set `BOMBYX_DEP_AGE_ALLOW` to the exact fixed
versions for local validation. The maintainer controls any matching
repository-level waiver for CI.

Recheck the lockfile diff for unrelated changes. Run the affected tests,
`cargo xtask validate --check`, and `cargo xtask audit`. Report which
advisories cleared, any residual findings, and what verification ran.
Use `/commit` when the operator asks to commit the result.
