---
description: Cut a SemVer release from accumulated [Unreleased] CHANGELOG entries
allowed-tools: Bash(git status:*), Bash(git diff:*), Bash(git log:*), Bash(git add:*), Bash(git commit:*), Bash(git tag:*), Bash(git describe:*), Bash(cargo xtask validate*), Bash(cargo xtask audit*), Bash(cargo xtask version-sync*), Bash(cargo xtask verify-release-tag:*), Bash(cargo clippy:*), Bash(cargo update:*), Read, Edit, AskUserQuestion
---

Cut a SemVer release: bump the version, promote the
`[Unreleased]` block in `CHANGELOG.md` to a dated release
section, validate, commit, and tag.

A release here is the tag and nothing more. bombyx is a
CLI installed with `cargo install`, so there is no deploy
step for a release to gate.

## Usage

```
/release                # infer bump from CHANGELOG, then ask
/release patch          # force patch bump
/release minor          # force minor bump
/release major          # force major bump
```

## Instructions

1. **Check working tree is clean** -- Run `git status`.
   Refuse if there are unstaged or uncommitted changes
   other than ones this skill is about to introduce
   (`Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`). Reason:
   a release commit should contain only the release
   bookkeeping; mixing it with substantive code makes
   the tag dishonest about what was reviewed.
   Confirm the repository has an enrolled release signer and the
   operator has configured that SSH signing key before editing versions.

2. **Check `[Unreleased]` has content** -- Read
   `CHANGELOG.md`. If the `[Unreleased]` section is empty
   or contains only empty subheadings, abort with
   "nothing to release". Reason: a version number is a
   description of what changed, and bumping it when
   nothing did makes it bookkeeping instead. The existing
   tag already names this code.

3. **Determine the bump:**
   - If the user passed `major` / `minor` / `patch`, use
     that. Skip to step 4.
   - Otherwise infer from the `[Unreleased]` headings:
     - Any bullet starting with `**BREAKING:**` -> **major**
     - Any non-empty `### Removed` section -> **major**
     - Any non-empty `### Added` section -> **minor**
     - Otherwise -> **patch**
   - Show the user the inference (with the bullets that
     drove it) and ask via `AskUserQuestion` whether to
     accept the inferred bump or override it. Options:
     the inferred bump (recommended), the other two
     levels, and "Abort".

4. **Compute the new version:**
   - Read the current version from
     `crates/bombyx/Cargo.toml`.
   - Apply the bump (major: `X+1.0.0`; minor: `X.Y+1.0`;
     patch: `X.Y.Z+1`).
   - Today's date in ISO format (`YYYY-MM-DD`) -- use
     the date the system provides; do not hardcode.

5. **Edit `crates/bombyx/Cargo.toml`** -- update the
   `version = "X.Y.Z"` line, then run
   `cargo xtask version-sync` to rewrite the docs' version
   sentinels (the `docs/quickstart.md` install snippet) from it.
   It prints the file it changed, if any; stage that file with the
   bookkeeping commit below.

6. **Sync `Cargo.lock`** -- run `cargo update -p bombyx`
   (updates only that package's entry). Do **not** use
   `cargo generate-lockfile` -- it refreshes every
   transitive dependency, folding an unrelated
   workspace-wide bump into the release commit and
   tripping the `dep-age-check` cooldown gate on freshly
   published transitive versions.

7. **Rewrite `CHANGELOG.md`:**
   - Rename the existing `## [Unreleased]` heading to
     `## [X.Y.Z] - YYYY-MM-DD`.
   - Insert a fresh empty `[Unreleased]` skeleton above
     it:
     ```
     ## [Unreleased]

     ### Added

     ### Changed

     ### Fixed

     ### Removed

     ## [X.Y.Z] - YYYY-MM-DD
     ```
     (Subheadings with no bullets can be left in place;
     they signal the categories for future entries.)

8. **Validate** -- run `cargo xtask validate`. This is
   the release gate. If it fails, abort and tell the
   user what failed; do not commit a broken release.

9. **Cross-target check** -- lint every installed target
   other than the host. `rustc -vV` prints the host on its
   `host:` line, and `rustup target list --installed` lists the
   targets. On a Linux host that means
   `x86_64-pc-windows-msvc`; on a Windows host,
   `x86_64-unknown-linux-gnu`. For each one, run

   ```
   cargo clippy --workspace --all-targets \
     --target <target> -- -D warnings
   ```

   Linting the host's own target repeats what `validate` just
   did and checks no other platform. If no target other than
   the host is installed, add one with `rustup target add`
   rather than skip the step. Say in the summary which targets
   ran, and that macOS is left to CI unless a darwin target was
   among them.

   Abort the release if any of them fails.

   `validate` checks one platform: the one you are sitting at.
   This project claims Windows, Linux and macOS, and the gap
   has cost two failed releases. `v0.3.0` was tagged, pushed,
   and failed CI on ubuntu and macos while Windows passed --
   twice before that, `xtask` neither compiled nor linted off
   Windows for the same reason. Each failure cost an
   eight-minute release run and, in the `v0.3.0` case, moving
   a pushed tag.

   Use **clippy**, not `cargo check`. `check --target`
   compiles and runs no lints, so it proves the build and says
   nothing about the lints -- which is exactly how the second
   of those two `xtask` failures slipped through a
   cross-target check that had just been run.

   No linker for the other platform is needed; the cfg
   analysis and the lints are all that run.

10. **Audit, as its own step** -- run
    `cargo xtask audit` after `validate` passes. Abort the
    release if it fails.

    This looks redundant and is not. `validate` runs audit
    too, but *inside* `validate` a missing `cargo-audit` or
    an unreachable advisory DB degrades to a printed
    **warning**, so that an offline laptop is not blocked.
    That trade is right for everyday work and wrong for a
    release: it means `Validate OK` can be reported on a
    machine that never consulted the RUSTSEC database.
    The standalone command **errors** on both, which is
    what makes this a gate.

    Say plainly in the summary that the audit ran and what
    it found. A release whose advisory check was skipped
    must not be described as validated.

    The same check runs in the `gates` job of
    `.github/workflows/release.yml`, so it is enforced
    somewhere nobody can skip as well as here. Both, because
    this one blocks the tag from being created and that one
    blocks the binaries from being published.

11. **Stage and commit:**
    - Stage `crates/bombyx/Cargo.toml`, `Cargo.lock`,
      `CHANGELOG.md`, and any file `version-sync` rewrote
      (`docs/quickstart.md`) -- and nothing else.
    - Commit directly with `git commit` (do **not** route
      through `/commit` -- the underlying changes were
      reviewed at their own commit time, and a release
      commit is a single-purpose bookkeeping commit; this
      is the documented exception to the "all commits go
      through `/commit`" rule).
    - Use this message format (HEREDOC):
      ```bash
      git commit -m "$(cat <<'EOF'
      release: vX.Y.Z

      <one-line summary derived from the [Unreleased]
      bullets being released>

      AI-Generated: Claude Code (<ModelName> <YYYY-MM-DD>)
      EOF
      )"
      ```

12. **Tag** -- create an SSH-signed annotated tag:
    `git tag -s vX.Y.Z -m "Release vX.Y.Z"`. Verify it with
    `cargo xtask verify-release-tag vX.Y.Z` against the project's
    trusted release signers. Do not push; the user pushes when ready.

13. **Tell the user what to do next** -- print:
    - The new version and tag name
    - The CHANGELOG bullets that were released
    - "Push with `git push && git push origin vX.Y.Z`" --
      the tag is the release, so an unpushed one has
      shipped nothing

    This command has no `git push` grant, deliberately: the
    operator pushes.

    **Name the tag in that line; never the all-tags
    form.** Pushing every local tag at once is what this
    warns against, and a local tag is not always one this
    project made: the `template` remote brings rustbase's
    own tags in, and rustbase is at a higher version than
    bombyx. Releasing `v0.5.0` that way published
    `v0.16.0` and `v0.17.0` alongside it.
    `update::version::newest_release` takes the `max()` of
    the remote tag listing, so `bombyx self-update` then
    resolved 0.17.0 as newest and would have gone looking
    for a release that does not exist.

    `git tag --list | tail -3` does not catch this, which
    is how it got past a check. Git sorts tags lexically,
    so `v0.16.0` sorts *above* `v0.2.0` and never appears
    at the tail. Use `git tag --list --sort=-v:refname`
    when you want to see the newest.

## Rules

- One release per commit. Never bundle a release with
  unrelated code changes.
- Never push tags automatically.
- Never edit closed (already-dated) release sections of
  `CHANGELOG.md`; only the `[Unreleased]` block is
  mutable.
- If `cargo xtask validate`, the cross-target clippy **or**
  `cargo xtask audit` fails after the version bump, leave
  `Cargo.toml`, `Cargo.lock` and `CHANGELOG.md` modified on
  disk so the user can see the broken state, and do not
  commit or tag.
- Never describe a release as validated when the audit was
  skipped or degraded to a warning. Say which of the two
  happened.
