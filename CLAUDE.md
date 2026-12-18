# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code)
when working with code in this repository.

Before using shared workflows, run `bash scripts/check-rustbase-pin.sh`
from this worktree. Read the shared canon from the verified pin.
See `docs/ai-agents/codex.md` for setup and pin updates.

@.rustbase/docs/ai-agents/shared-canon.md

## Writing

Write like a person explaining something to a colleague. Plain
words, short sentences, one idea at a time.

Six habits make prose read on the first pass:

- Name the subject -- a file, a function, a command, a value, a
  person. Not "there", "it", or "nothing".
- Use a concrete verb: reads, clones, refuses, removes. Not "is
  the point", and not a noun doing the verb's work.
- Define a term where it first appears, before leaning on it.
- Explain the mechanism before the conclusion.
- State the relationship with when, if, so, because.
- Keep the core sentence short. Read it aloud; if you run out of
  breath or backtrack to parse it, split it.

In prose about the work the actor is "we"; in a code comment it
is the program. Say plainly what you have not verified. Give the
reason the code is the way it is, not its history -- bombyx is
pre-release, so "this used to" and "an earlier version" are
defects, not context.

Two registers. The habits above are the default and govern this
file, `.claude/`, code comments, and the reference docs under
`docs/`. The narrative guides -- currently `docs/tutorial.md`,
`docs/local-host.md` and `docs/quickstart.md` -- use a fuller,
python.org-style register instead: they orient the reader before
the first step, address them as "you" and "we", allow longer
measured sentences, and mark asides with a `> **Note**` or
`> **Warning**` block. Do not flatten those guides to the terse
default, and do not let the fuller register leak into reference or
internal prose. `quickstart.md` takes the lightest touch of the
three, because a quickstart earns its keep by being short.

State the rule, not the war-story that taught it. Where the
reasoning prevents a real mistake, keep it to one clause and
drop the incident -- git history holds that. The model is
`docs/developer/supply-chain.md`: mechanism first, plain, no
anecdote. A doc that reads as a report of what went wrong has
regrown the manner this corpus was cut free of.

Begin every chat reply with a summary under forty words,
wrapped in `[short]` and `[/short]` tags on their own lines,
before the body. A speech synthesizer reads it, so use whole
words and short sentences, and put no backticks, paths, or
symbols inside it.

## Working directory

**IMPORTANT: The working directory is already set to the
project root. NEVER use `cd` to the project root or
`git -C <dir>` -- blanket permission rules cannot be
set for commands starting with `cd` or `git -C`, so
they require manual approval every time.**

## Project Overview

bombyx drives isolated AI-agent VMs on a libvirt host,
usually a second machine reached over SSH. It is the tooling
half of the agent-VM isolation strategy: bombyx generates the
Vagrantfile and two guest scripts from the operator's own
`config.toml`, writes them onto the VM host and runs `vagrant`
there. When `host` names the machine bombyx is running on, it
runs the same script through `sh -c` instead of `ssh`. Neither the
workstation nor the VM host reads a file from the project's
repository; the guest clones the project itself.

- **Stack**: Rust CLI, no runtime services
- **Target platforms**: Windows (dev workstation), Linux
- **Control plane**: a wrapper around `vagrant` on the VM
  host, over `ssh` or through `sh -c` when the VM host is this
  machine. Deliberately thin -- see `README.md`.

### Workspace Crates

| Crate | Purpose |
|-------|---------|
| `crates/bombyx` | Core library and CLI binary |
| `xtask` | Build automation: glue calling the `rustbase-xtask` crate |

This is a CLI-only project: the template's optional web
crate, frontend and E2E suite have been removed, and
`/template-sync` defaults those paths to "skip" since they no
longer exist locally.

**The gates live in a library.** Every `cargo xtask` gate is
code in `rustbase-xtask`, a crates.io dependency of `xtask`
(`0.3`, pinned in `xtask/Cargo.toml` and `Cargo.lock`), built
from the rustbase template's library crate. Its source
is on docs.rs and under `~/.cargo/registry/src/` after a build;
`xtask/src` holds only the glue and this project's settings.

**Optional xtask features.** `xtask` comes from the template
with its optional command groups, each a Cargo feature in
`xtask/Cargo.toml`. `template-tools` and `clean-cache` are on.
`frontend` (the npm gates) and `deploy` (`deploy`,
`deploy-setup`) are off: their modules are in `xtask/src` so
the template's files sync unchanged, but they are written for
the template's web crate. They are left out of the build, the
tests and `validate` -- except `cargo xtask clippy`, which also
lints `xtask` with every feature off and with each one alone,
so a lint in one of those modules is a real failure. Do not
turn them on.

## Build Commands

```bash
cargo xtask check             # type-check all targets, run none
cargo xtask validate          # every gate, in run order
cargo xtask test [filter]     # tests only; substring filter, one name
cargo xtask test --ignored    # run #[ignore]-tagged tests
cargo xtask test --verbose [filter]  # raw output: each test that ran
cargo xtask clippy            # lint only
cargo xtask doc               # doc build + doc-link check
cargo xtask coverage          # coverage only (>=90%)
cargo xtask fmt               # format code
cargo xtask canon-check       # canon prose claims vs the tree
cargo xtask records-check     # record files' ids and cross-refs
cargo xtask scripts-check     # scripts/ files with a shebang staged executable
cargo xtask dupes             # code duplication check
cargo xtask audit             # security-advisory audit (RUSTSEC)
cargo xtask deny              # licence/bans/sources gate (cargo-deny, offline)
cargo xtask licenses [--out P] [--target T] [--max-missing N]
cargo xtask dep-age cargo <pkg> [ver]  # one package's publish age
cargo xtask dep-age cargo <pkg> --latest-aged  # newest ver past cooldown
cargo xtask dep-age-check [--base <ref>]  # cooldown-gate changed deps (vs HEAD or --base)
cargo xtask dep-preflight     # pin changed deps past cooldown pre-build
cargo xtask backfeed-diff <ds-path>      # downstream feedback since watermark
cargo xtask backfeed-record <ds-path> --watermark <date>  # advance watermark
cargo xtask feedback-add --section <s> --title <t>  # append feedback entry
cargo xtask sync-candidates <last-synced>  # categorized sync delta, filtered
cargo xtask changelog add --kind <k> [--breaking] "text"  # insert [Unreleased] bullet
cargo xtask todo <list|add|done> ...       # mechanical docs/todo.md edits
cargo xtask vault-skeleton --spec F --database D --name N  # placeholder vault (own terminal)
cargo xtask version-sync   # sync docs version sentinels from Cargo.toml (run by /release)
cargo xtask clean-cache    # empty target/*/incremental/, keep the dirs
```

Use `xtask` for tests and Clippy. The local validation preflight in
`docs/developer/validate-gates.md` uses `cargo test --bin bombyx` to
build only the CLI test binary.

**When a `validate` step fails, re-run that step, not the whole
pipeline.** It prints the command to use
(`-> iterate with: cargo xtask clippy`); the single gate takes
seconds while the full pipeline pays for coverage and the
network audit every round. Run `validate` once at the end to
confirm.

### PowerShell Build Script

```powershell
.\build.ps1 validate      # cargo xtask validate
.\build.ps1 test          # tests only
.\build.ps1 build         # full build with all checks
.\build.ps1 clean         # clean artifacts
```

## Environment Constraints

Machine-level assumptions, so the assistant does not reach
for tools that are not present:

- **Node / npm / Playwright are not used.** This is a
  CLI-only project; the frontend and E2E suite were removed.
  `xtask`'s `frontend-*` subcommands are compiled out (see
  **Optional xtask features**). Do not invoke `npm`, `npx` or
  `playwright`.
- **`scripts/e2e.sh` does not exist.** The end-to-end check
  for this project is running bombyx against a real VM host
  (Definition of Done item 3), not a script.
- **The VM host is remote and not always reachable.** Any
  command that actually talks to it (`ssh`, `vagrant`) may
  fail for reasons unrelated to the change under test.
  Prefer `--dry-run` for argv-level checks, and say so
  explicitly when a claim rests on a dry run rather than a
  real run against the VM host.
- **Use a VM box only from an official source.** That means
  one the OS vendor publishes, or one we build from the
  vendor's own installation image. A community box does not
  qualify, however popular it is. Check a box's source
  before building on it, including one already in vagrant's
  cache.
- **Reach a VM host service from a guest through a reverse
  tunnel.** On frosti the guest's traffic to the VM host is
  filtered, and opening a port there needs root.
  `vagrant ssh -- -N -R <port>:<addr>:<port>` in the project
  directory makes `localhost:<port>` inside the guest reach
  `<addr>:<port>` on the VM host, with no firewall change.
- **Scripting**: use PowerShell, Bash, or Rust (`xtask`).
  Keep non-trivial logic in `xtask` under the shared shell rules.
- **Do not grep canon prose for a phrase.** Every markdown
  file here wraps at 80 columns, so a phrase you remember as
  one line is usually split across two and `grep` matches
  neither. Search for one distinctive word, or flatten first:
  `tr '\n' ' ' < FILE | grep -o 'the phrase'`. The guest
  scripts under `crates/bombyx/templates/` wrap a long command
  across lines too -- with `\` in the `.sh` scripts, a backtick
  in the `.ps1` ones -- so search them for one argument.
- **Read a large file in pieces.** Over roughly 500 lines,
  `grep -n` for the item you want and then `sed -n` the range
  around it; reading a whole large file (e.g.
  `crates/bombyx/src/config.rs`) overflows the context with
  text no later step uses. No line count is given here on
  purpose: that file grows every commit, and
  `config-tests-own-file` in `docs/todo.md` records why a
  figure in prose costs the next reader a check.
- **Do not then read the same range again with `Read`.** `Edit`
  does not require a prior `Read`, so a `sed -n` of the range is
  enough before editing, whatever the tool description gives as
  the precondition.
- **Edit with `Edit`, anchored on whole lines.** Give it an
  anchor unique in the file that ends at a newline, and keep `sed`,
  `perl` and scripted replaces for substitutions that fit on one
  line. Write a scripted edit's file after each replacement and
  read it back, and open a `.ps1` file with `newline=''`.
  `docs/developer/editing-hazards.md` gives the six hazards
  behind this rule.
- **Print the variable before claiming what it holds.** A claim
  about what a variable, a file or a platform actually contains
  needs the command that read it, in the same breath --
  `echo $HOME`, `cat /sys/class/dmi/id/...`,
  `gh repo view --json visibility`. Writing the claim from
  expectation is how a false statement ships.

  **Which stream carries a message is the same kind of claim.**
  Settle it with `cmd 2>/dev/null` and `cmd 2>&1 >/dev/null` --
  the second is the one people forget, because the redirections
  have to be in that order to keep stdout out of the way. A
  count is the same kind of claim too: verify it with
  `grep -c`, do not estimate it.
- **Test an SSH identity with `-F /dev/null`.**
  `IdentitiesOnly=yes` does not exclude identities named
  in `ssh_config`, so `ssh -i key -o IdentitiesOnly=yes`
  on a host with a matching `IdentityFile` entry authenticates
  with *that* key and reports success for a key the far side
  has never seen. Ignoring the config is what makes the answer
  honest.
- **Single-quote any `$` you pass through PowerShell.** A
  double-quoted string is expanded before the argument reaches
  the program. A PowerShell variable such as the automatic
  `$HOME` becomes a path; anything else becomes the empty
  string *silently*, leaving plausible-looking text behind. An
  environment variable is `$env:NAME`, not a bare `$NAME`, so
  `$XDG_CONFIG_HOME` is undefined and expands to nothing at all.
  Backtick escapes `$` in PowerShell and backslash does not, so
  use a single-quoted string, or a Bash heredoc, whenever the
  text contains `$`.
- **The same mistake has four other shapes. Check all five
  when a value crosses a shell boundary.** The rule above
  protects who expands the text, not the `$` character:
  - **`$(...)` inside a nested remote command runs on the near
    side.** In `ssh host "vagrant ssh -c \"$(uname -srm)\""` the
    substitution is expanded by the *host* shell, so a guest
    check reports the host's kernel. Escape it (`\$(...)`), and
    assert a value that must differ between the two, so a
    wrong-side expansion is visible rather than plausible.
  - **An empty argument to a native `.exe` is not empty.**
    `ssh-keygen -N '""'` in PowerShell passes two literal quote
    characters as the passphrase, producing a key that then
    prompts and hangs anything unattended. Generate keys from
    Bash, and verify with `ssh-keygen -y -P '' -f <key>`.
  - **`pgrep -f <pattern>` matches its own invocation**, so a
    count is inflated and a dead process looks alive. Count with
    `ps -eo comm | grep -c '^name'` instead. `pkill -f` matches
    the same way and kills the shell that runs it, so stop a
    process by a PID read from `ps -eo pid,comm`.
  - **A Windows OpenSSH host may run the command under
    PowerShell**, whichever shell you wrote it for: the server
    uses the shell named by `DefaultShell` under
    `HKLM:\SOFTWARE\OpenSSH`, and `cmd.exe` when that is unset.
    PowerShell does not treat `\"` as an escape, so the `"`
    still closes the string. Reaching `sh` inside WSL from a
    Linux workstation,
    `ssh win "wsl -d D -- sh -c \"grep -E 'a|b' f\""` splits at
    the `|`. Send the inner script base64-encoded instead --
    `ssh win "wsl -d D -- sh -c 'echo <b64> | base64 -d | sh'"`
    -- because base64 holds no character any of the three shells
    reads.

    The same holds for PowerShell inside a Windows guest: pass
    `powershell -NoProfile -EncodedCommand <b64>`, where the
    base64 encodes the script as UTF-16LE, and start the script
    with `$ProgressPreference = 'SilentlyContinue'` so its
    progress records do not arrive as `#< CLIXML` noise. Encoding
    roughly triples a script's length, and Windows refuses a
    command line past a few thousand characters, so upload a
    longer script with `vagrant upload` and run it with `-File`.
- **Give a command that reads `/dev/tty` a terminal with
  `script`.** The session has no terminal, so a password prompt
  such as a `vault` unlock fails at once.
  `script -qec '<cmd>' /dev/null` runs the command on a pty:
  `-c` takes the command, `-e` passes its exit status through,
  `-q` drops `script`'s banners, and `/dev/null` discards the
  transcript `script` would otherwise save. Feed the input on
  stdin after a short delay, `{ sleep 2; printf 'pw\n'; } |
  script ...`, so it arrives after the prompt. Run that check
  before handing a terminal step to the operator.
- **A Windows command needing elevation blocks on a dialog
  you cannot see.** A UAC prompt waits off-screen while the
  command reads as a hang with an empty log. Run anything that
  may elevate (`msiexec`, `wsl --update`,
  `Start-Process -Verb RunAs`) with `run_in_background`, and
  when a command stalls with an empty log, check
  `Get-Process consent` before diagnosing anything else.

## Collaboration

Follow the pinned collaboration procedure. Stop when a question
needs the operator's answer. Preserve the Bombyx verification
requirements when reporting results.

## Coding Standards

- Rust edition 2024
- `#[deny(warnings)]` and `#[forbid(unsafe_code)]` via
  workspace lints
- Clippy pedantic where practical
- Error handling: `thiserror` for library errors,
  `anyhow` for CLI errors
- Prefer `&str` over `String` in function signatures
- **Prefer strong types. Avoid primitive obsession.** A value
  with a rule attached gets a newtype -- a struct wrapping one
  private field, buildable only through a constructor that
  checks first -- not a `String` with a checking function
  somewhere else. Holding one *is* the proof it passed, and the
  compiler carries that proof to every use site. See
  `config::source::RepoUrl` for the shape. A checking function
  is weaker: it proves the value was checked on the paths that
  call it and nothing about the paths that do not, and `Config`
  has public fields, so any code can build one by hand and skip
  every check.

  `crates/bombyx/src/newtype.rs` holds three macros that write
  the boilerplate for such a type: `checked_str_newtype!` writes
  `as_str`, `Display` and `AsRef<str>`, `checked_str_parse!`
  writes `parse`, and `checked_str_try_from!` writes
  `TryFrom<String>`. Use them rather than hand-writing any of
  the five.

  "The rules are generic" is not a reason to leave a value
  primitive. What a type promises is not that its rules are
  interesting, it is that they *ran*, so a rule as dull as
  non-blank and no-leading-dash still earns a type. Wire it up
  with `#[serde(try_from = "String")]` so a bad value is refused
  while the config is read, before the struct exists; without
  that attribute serde assigns the private field directly and
  skips the constructor.

  Three cases justify a primitive: the value has no rule at all;
  the type would be built and unwrapped in the same breath with
  nothing in between; a standard type already carries the
  meaning. Say which one applies, in a comment. **The
  representation has to be argued for.** `ScriptPath` is a
  checked `String` rather than a `PathBuf` for a written-down
  reason -- the path is resolved on the guest, and `PathBuf`
  answers for the machine bombyx was compiled for.
- All public items must have doc comments. `missing_docs = "deny"`
  in the workspace lint block enforces it, so `cargo xtask check`
  refuses a public item without one.
- **Reference a private item by a backticked name, not an intra-doc
  `[link]`.** The public rustdoc pass rejects a link from a public
  page to a private item, so a doc comment that mentions one names
  it in backticks instead (`docs/developer/validate-gates.md`
  explains that pass).
- Wrap markdown at 80 characters per line
- **Prose written to GitHub is not wrapped.** An issue body, an
  issue comment, a PR title and a PR description each get one
  long line per paragraph. GitHub renders the markdown, so a
  hard wrap there buys the reader nothing and makes the text
  harder to edit afterwards. Wrap in `docs/`, `README.md`, this
  file, `.claude/` and code comments; do not wrap in anything
  handed to `gh`.
- **Fixing an over-long line means reflowing its whole
  paragraph.** Patching the one line pushes the overflow onto
  the next and leaves half-empty lines mid-paragraph, which a
  reader takes for a paragraph break.
- Maximum code line width: 80 characters (`rustfmt.toml`)
- **Validate a field's invariants where the field lives.** Put
  the rule in the module that owns the value -- `RemoteRoot`'s
  constructor for `remote_root` -- not at each use site, or the
  paths that skip the check disagree with the ones that make it:
  a depth floor placed on the removal path alone once left
  `remote_root` illegal to delete but legal to write, so `up`
  would happily `mkdir -p /etc`. Validating once also keeps the
  error next to the field name and avoids threading a `Result`
  through callers that have nothing to decide.
- **Guarding one field? Check its siblings.** A rule protects a
  *primitive*, not a field name, so every value that reaches the
  same primitive needs it. `remote_root` reached `rm -rf` and
  got a careful depth-and-traversal guard; a sibling field
  reaching `tar -C` got none, so an absolute value once made
  `bombyx up` archive `~/.ssh` and ship it to the host. The
  dangerous-*looking* field had the attention and the one beside
  it did not.
- **After fixing a bug, grep the file for the same shape.** A
  bug class rarely appears once; before re-running anything,
  search the file for the other instances of the pattern you
  just corrected.
- **After removing a capability, re-grep for it.** The compiler
  finds the code that referenced it; nothing finds the *prose*
  that described it -- clap `///` help, module docs, `CLAUDE.md`,
  `.claude/commands/`. Before handing a removal to review, run
  `grep -rni "<term>" .` and check every surviving hit is
  deliberate. Stale help text is a false claim about what the
  tool does.

## Commits and releases

Use the shared commit and release procedures. The `before-commit`
policy in `.rustbase-review` reviews pending changes against `HEAD`
before `/commit` stages them.

### Reviewing is its own process

Use `/review` to run the same staged review independently.
Follow Bombyx's **Definition of Done** for changes to VM commands.
Keep project findings in Bombyx's review logs.

### Release settings

- Primary package `bombyx` and manifest `crates/bombyx/Cargo.toml`.
- Cross-target lint covers Windows MSVC x86-64, Linux x86-64,
  and macOS AArch64. Release CI also builds macOS x86-64.
- Require the enrolled SSH signer and verify the tag with
  `cargo xtask verify-release-tag vX.Y.Z`. The operator pushes it.
- Publish platform archives and `SHA256SUMS` from release CI.
  Only a verified tag push can publish. Manual runs validate.
  Self-update requires the signed tag and the archive checksum.

## Definition of Done

A task is done only when all of the following hold -- not
just when the code compiles:

1. **Targeted tests** for the change are written and pass.
2. **Type-check** passes (`cargo xtask check`).
3. **Verify against a real VM host** for anything that
   changes the commands bombyx emits. `--dry-run` proves
   the argv; it does not prove the remote side accepts it.
   "tests pass" is not "the command works".
4. **Self-review the diff** before committing. This is your
   own read. `/review` is available and is not required; it
   does not replace reading your own diff either way.
5. **`cargo xtask validate`** passes (the umbrella gate).

`cargo xtask validate` runs twelve gates, in this order (the
numbers match what the run prints), each with the command that
re-runs it alone:

1. **Dependency cooldown** -- `cargo xtask dep-age-check`
2. **Formatting** -- `cargo xtask fmt` (auto-fixed in place;
   pass `validate --check` for the read-only form)
3. **Canon claims** -- `cargo xtask canon-check`
4. **Record files** -- `cargo xtask records-check`
5. **Executable scripts** -- `cargo xtask scripts-check`
6. **Code duplication** (<= 6% pooled, <= 12% in any one
   crate) -- `cargo xtask dupes`
7. **No warnings** -- `cargo xtask clippy`
8. **Docs build and doc links resolve** -- `cargo xtask doc`
9. **Licences, bans and sources** -- `cargo xtask deny`
10. **`xtask`'s own tests** -- runs `-p xtask`; the run prints
    `Test (xtask only)`
11. **Coverage** (>= 90% overall, >= 85% per file) --
    `cargo xtask coverage`; this step also runs the workspace
    tests
12. **Security audit** (RUSTSEC) -- `cargo xtask audit`

The gates come from the `rustbase-xtask` library, which also
fixes their order; `xtask/src/helpers.rs` holds this project's
settings for them (`tasks_config()`), where a limit is
overridden through `Config::thresholds` (`coverage_overall`,
`coverage_file`, `dupes_workspace`, `dupes_crate`).

**Dep-age, Deny and Audit are the supply-chain three** -- refer
to them by name, not number, so a list and a run order that
disagree cannot drift; `docs/developer/supply-chain.md` explains
them. A failed step prints the single command to re-run just that
gate.

`docs/developer/validate-gates.md` carries the detail: what each
gate checks, why the order runs the cheap static gates before the
expensive dynamic ones before the network audit, and why the doc
gate runs rustdoc twice.

## Skills

| Skill | Purpose |
|-------|---------|
| `/test` | Run tests with agent-friendly output |
| `/validate` | Full quality pipeline with stepwise progress |
| `/review` | The three reviewers in sequence, red-team looping until behaviour settles |
| `/commit` | Review changes and create a save-point commit with a changelog entry when applicable |
| `/release` | Cut a SemVer release: bump the version, promote `[Unreleased]`, validate, commit, and tag |
| `/retrospect` | Workflow retrospective (Efficiency / Quality / Speed / Cleanup). Invoked automatically by `/commit`; also callable manually mid-session |
| `/rundown` | Grouped one-line rundown of the session's work, ending with the decisions and actions left for the operator. Reports only -- changes nothing |
| `/handoff` | Write a self-contained handoff document for a fresh session: branch and push state, what shipped, standing decisions, and what is open and unverified |
| `/docs-audit` | Read-only audit of the whole documentation corpus: rate each file and recommend keep, trim, or delete. Changes nothing |
| `/todo` | Capture a work item into `docs/todo.md` (no implementation) |
| `/bombyx-onboard` | Work out a project's secrets, VM host and guest services, have the operator build a placeholder KeePassXC vault, print its config block and provisioning checklist; re-checks an existing project |
| `/implement` | Plan + implement a captured item via a working `docs/issues/<slug>.md`, removed when the work lands |
| `/issue` | Work a GitHub issue end to end: verify, implement, review, PR |
| `/update-deps` | Upgrade third-party deps to the newest versions outside the 14-day cooldown |
| `/simplify` | Review changed code for quality |
| `/architect` | Project overview and architecture guide |
| `/short` | Restate the reply above, or answer an instruction, in under 40 words |
| `/ask` | Re-put the last decision the assistant raised in prose as a structured `AskUserQuestion`, recommendation first |
| `/html-report` | Produce a self-contained local HTML report from the in-repo template (never a cloud Artifact) |
| `/backlog-report` | Local HTML table of every open todo and GitHub issue: merged, grouped, described, rated for complexity and priority |
| `/template-improve` | Log feedback for the rustbase template |
| `/template-sync` | Sync upstream template changes |

Every skill above is defined under `.claude/` in this repo except
`/simplify`, which is a global built-in and has no file here.

## Template Sync

This project tracks its template origin in
`.template-sync.toml`. Use `/template-sync` to pull
improvements from the upstream
[rustbase](https://github.com/breki/rustbase) template.
The command fetches upstream changes, then calls
`cargo xtask sync-candidates` to get a categorized file
delta with template-internal bookkeeping files already
filtered out, and helps you selectively apply relevant
updates while preserving your project's customizations.

## Template Feedback

Record Bombyx's template divergences and upstream suggestions
in `docs/developer/template-feedback.md` through `/template-improve`.
Keep the local review logs and backlog in this repository.

## Build and toolchain recipes

Two recipes live in `docs/developer/build-recipes.md`, because
each is needed rarely and neither is a rule you follow on every
commit: **scoped `unsafe` in `xtask`** (the workspace forbids
`unsafe_code`, so build tooling that needs an OS API redefines
the lint block for `xtask` alone) and **coverage exceptions for
hardware-bound code** (extract the unmockable I/O into a leaf
submodule and name it in `[workspace.metadata.coverage]`, so the
90% gate stays honest). An appendix at the end of that file
holds the **edition-2024 migration** fixes, which bombyx is
already past.

Read that file before weakening a lint or a gate. The rule those
recipes exist to protect: production crates keep
`[lints] workspace = true` and stay `unsafe`-forbidden, and a
coverage exclusion covers the I/O leaf, never the orchestrator
around it.

## Long-running scripts

For any script that runs more than ~30 seconds
(a dogfood helper, a long build or test run):

- **Author side** -- tee stdout to `target/<name>.log` so the
  output is durable (a captured caller, CI, or a closed terminal
  otherwise loses it). With the `exec > >(tee "$LOG") 2>&1`
  idiom you must also capture `TEE_PID=$!` and `wait "$TEE_PID"`
  in the `EXIT` trap -- bash does not synchronize with `>(...)`
  process substitution on exit, so the trailing trap output
  (often the most important lines) is silently truncated without
  the wait. `cargo xtask validate` needs none of this: it
  writes its step lines and any failure to
  `target/validate.log` itself, rewritten each run, and refuses
  a second `validate` in the same checkout while the first
  holds that log.
- **Caller side** -- **never pipe a long-running command through
  `tail -N` under a tight timeout.** `tail -N` says "give me the
  end"; the timeout says "there will be no end" -- it buffers
  until an EOF that never comes within the window, so the
  pipeline shows nothing and reads as a stall. Use
  `run_in_background` for the completion notification, or a
  `Monitor` with a line-buffered grep for progress; reserve
  `| tail -N` for already-finished commands.
- **Caller side** -- **never pipe a command whose exit status is
  the thing being verified.** A shell pipeline reports only its
  *last* command's status, so `cmd | tee log` returns `tee`'s
  success even when `cmd` failed -- a real `bombyx provision`
  run failed on the remote side and read as passing for exactly
  this reason. Redirect (`cmd > log 2>&1`) or run the command
  bare, and when the status matters, print it (`echo "EXIT=$?"`).
- **Caller side** -- **a bombyx command that boots or provisions
  a VM belongs in `run_in_background`.** `up`, `provision` and
  `scratch` wait on a download, a domain and a guest boot, so
  they run for minutes (a first `up` against a box the host does
  not have took most of ten minutes here). In the foreground
  that time buys nothing, because the session sits idle until the
  VM answers. Start it in the background and read the log when
  the notification arrives. `status`, `doctor` and the teardown
  commands are quick enough to run in front.

  **Re-test a guest-script change with `provision`, not `up`.**
  Vagrant marks a VM provisioned even when its provisioning
  failed, so `up` on an existing VM boots it and skips the
  scripts.

  **Check a hand-written config before any background `up`.**
  `bombyx list --offline --config <file>` parses it in a second,
  where a bad one fails the `up` only after the notification
  round-trip.

  **Wrap each such run in `timeout`**, sized from the box's
  measured first boot, because a provisioner that hangs sends no
  notification and no output. The generated Vagrantfile's
  `boot_timeout` comment records a Windows first boot of up to
  385 s.

  **A test that spawns an interactive program gets a `timeout`
  too.** A child waiting on input that never comes hangs the
  call until the tool's own timeout, with no output to show why.

  **Leave buffering filters out of a Monitor pipeline.** `tr`,
  `sed` without `-u` and `cut` hold their output until a buffer
  fills, so the lines never reach the monitor and it expires
  silent. Let `grep --line-buffered` be the only filter.

## Version source of truth

The release version lives in `crates/bombyx/Cargo.toml`.
Apply the shared version synchronization rules to Bombyx's docs.

## Supply-chain hygiene

Apply the shared Rust dependency guidance and
`docs/developer/supply-chain.md`. This CLI workspace has no npm
dependency gates. Use `BOMBYX_DEP_AGE_ALLOW` and `BOMBYX_DEP_AGE_STRICT`
for its dependency cooldown. Run the standalone `cargo xtask audit`
during release verification so an unavailable database fails.
