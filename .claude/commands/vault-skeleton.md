---
description: Work out which secrets a project's VM needs, then have the operator build a placeholder KeePassXC vault for them and print the project's bombyx config block
argument-hint: "<project-name> [path to the project's source]"
allowed-tools: Read, Grep, Glob, Write, AskUserQuestion, Bash(ls:*), Bash(mkdir -p target/vault-skeleton), Bash(chmod +x target/vault-skeleton/*), Bash(bash -n target/vault-skeleton/*), Bash(target/vault-skeleton/*)
---

Prepare a new project's secrets for bombyx. The command finds out
which secrets the project's VM needs, writes them to a spec file,
and hands the operator one `cargo xtask vault-skeleton` line to run
in their own terminal. That line builds a KeePassXC vault holding
one empty entry per secret, under a random passphrase that must be
changed on first use. The command ends by printing the project's
whole `[projects.<name>]` block for `config.toml`.

Arguments: `$ARGUMENTS` -- the project name, then optionally the
path to its source. Without a name, ask for one and stop.

## What this command never does

- **It never sees a secret.** Do not ask the operator for a value,
  do not read the vault, and do not open the operator's `.env`
  files -- only example and template files, which hold names.
- **It never runs `cargo xtask vault-skeleton` itself.** The xtask
  writes the passphrase to the terminal device so that it never
  enters a captured stream, this session included. Run from here,
  or through `!`, it finds no terminal and refuses.
- **It never edits `config.toml`.** It prints the block; the
  operator pastes it.

## Steps

1. **Check the name is free.** Read
   `~/.config/bombyx/config.toml`. If it already has a
   `[projects.<name>]` table, say so and stop. Note the vault path
   `~/.secrets/<name>.kdbx`; if a file is there (`ls`), say so and
   stop, because the xtask refuses to overwrite one.

2. **Learn the operator's conventions** from the same file:
   - Entry paths group by *service*, not by project:
     `Atlassian/JIRA_TOKEN`, `AWS/test/maps-S3/access-key`,
     `GitHub/fine-grained-token`. Follow whatever the existing
     `vault.entries` lines do.
   - The top-level `host`, the boxes in use, and the usual `cpus`
     and `memory`, for step 7.

3. **Find the secrets.** With a source path, read what names the
   project's variables. Look for:
   - `.env.example`, `.env.sample`, `.env.template`, `*.env.dist`;
   - `${VAR}` and `environment:` in compose files;
   - `secrets.X` in `.github/workflows/`, `$VAR` in
     `bitbucket-pipelines.yml` and `.gitlab-ci.yml`;
   - the provisioning script under `.bombyx/`, if any, and setup
     sections of `README` files;
   - code that reads the environment (`process.env.`,
     `os.environ`, `std::env::var`, `GetEnvironmentVariable`).

   Keep a variable when its value is a credential: a key, token,
   password, or a URL with credentials in it. A variable whose value
   is plain configuration (a region, a port, a feature flag) goes to
   `[projects.<name>.env]` in step 7 instead. Read the repository URL
   from `<source>/.git/config`.

   When the source is a repository URL rather than a path, look for
   a local clone (`~/work/src/<name>` first) and check that its
   `origin` in `.git/config` names the same repository. Without
   one, clone it into the scratchpad with `gh repo clone`. Say which
   commit you read, because a local clone may be behind.

   Ask what the VM will do besides writing code: cut releases, sign
   commits or tags, publish packages, deploy. Each duty brings its
   own credential. Read the repository's signing setup (its release
   docs, any allowed-signers file, `commit.gpgsign` and
   `user.signingkey`) before ruling a key out. If the duty needs a
   key that is also the operator's account login, propose a
   separate key for the VM instead of copying that one.

   Without a source path, ask the operator what the project talks
   to -- an LLM API, a cloud account, a git host, a database, mail --
   and build the list from the answers.

4. **Confirm the list.** Show it as a table: variable, entry path,
   a one-line note (what it is and where to get it), and where you
   found it. Use the project's own variable names unchanged, because
   the project reads them. Ask the operator to confirm or edit, and
   wait. A variable must be letters, digits and `_`, not starting
   with a digit. An entry path may not hold `"`, `\` or `|`, nor an
   empty, `.` or `..` segment, nor a segment starting with `-`.

5. **Ask about repository access**, with `AskUserQuestion`, two
   questions:
   - **Deploy key.** Generate an ed25519 key pair into the vault,
     leave an empty entry for one, or none. Recommend generating
     when the repository URL is ssh.
   - **Access token.** For an `https` repository, add an entry for
     a token and the `repo_token` / `repo_user` pair. Recommend it
     when the URL is `https` and no deploy key was chosen.

   The deploy key's entry follows the service convention, such as
   `GitHub/<name> deploy key`. A token is an ordinary line in the
   spec.

6. **Write the spec and hand over the command.** Run
   `mkdir -p target/vault-skeleton` and write
   `target/vault-skeleton/<name>.spec`, one secret per line:

   ```
   # <name> -- secrets for the bombyx VM
   ANTHROPIC_API_KEY = Anthropic/API key | console.anthropic.com, Settings > API keys
   GH_TOKEN = GitHub/<name> fine-grained token | read/write on <repo> only
   ```

   Then write `target/vault-skeleton/<name>.sh` beside it and make
   it executable, so the operator runs one short path rather than
   copying a long command line. The script changes to the bombyx
   checkout by its absolute path, runs the xtask, and ends with a
   `RESULT:` line:

   ```bash
   #!/usr/bin/env bash
   set -uo pipefail
   cd <absolute path of the bombyx checkout> || exit 1
   cargo xtask vault-skeleton \
       --spec target/vault-skeleton/<name>.spec \
       --database "$HOME/.secrets/<name>.kdbx" \
       --name <name> \
       [--deploy-key "<entry>" [--generate-deploy-key]]
   status=$?
   if [ "$status" -eq 0 ]; then
       echo "RESULT: vault created at $HOME/.secrets/<name>.kdbx"
   else
       echo "RESULT: failed with exit status $status; nothing was kept"
   fi
   exit "$status"
   ```

   Check it with `bash -n`, then run it here once with
   `< /dev/null`. It must stop at the "cannot open /dev/tty"
   refusal, which proves the spec parsed and nothing was created.
   Give the operator the script's absolute path, to run **in their
   own terminal, not through `!`**.

   Say what it prints: the entries, a generated key's public half
   to add to the repository, the passphrase (on the terminal only),
   and the `keepassxc-cli db-edit -p` line that changes it. The
   vault asks for a change on first open, but KeePassXC may not act
   on that, so the operator runs the change line straight away.
   Then wait for the operator to say it ran.

7. **Print the project block.** Build the whole `[projects.<name>]`
   table in the shape of `config.toml.sample`, in a `toml` code
   block:
   - `[projects.<name>.vm]`: a box already in use in the operator's
     config, with its `cpus` and `memory`. Do not propose a box from
     an unofficial source (`CLAUDE.md`, Environment Constraints).
   - `[projects.<name>.source]`: `repo`, `ref`, `script`, then
     `vault.database`, one `vault.entries.<VAR> = "<path>"` per spec
     line, and `vault.deploy_key.entry` with
     `vault.deploy_key.attachment = "id_ed25519"` when a key entry
     was made. Add `repo_token` and `repo_user` for a token, taking
     the username from the table in `config.toml.sample`.
   - `[projects.<name>.env]` for the plain configuration from
     step 3, and `[projects.<name>.hooks]` only when the source has
     a script that copies secrets into place.

   Mark every value you guessed with a `# TODO:` comment that says
   what to check. Tell the operator to paste the block, then run
   `bombyx list --offline` to confirm it parses.

8. **List what is left**, as a checklist: fill each entry's
   password in KeePassXC, add the public key to the repository,
   create a token if one was planned, and fill the `# TODO:` values.
   An empty entry reaches the guest as `NAME=` without any warning,
   so a VM started before the entries are filled has broken secrets.
