---
description: Work out which secrets and guest services a project's VM needs, then have the operator build a placeholder KeePassXC vault for them and print the project's bombyx config block; for an existing project, audit its setup instead
argument-hint: "<project-name> [path or repository URL of the project's source]"
allowed-tools: Read, Grep, Glob, Write, AskUserQuestion, Bash(ls:*), Bash(gh repo clone:*), Bash(gh api repos/:*), Bash(bombyx list --offline:*), Bash(cargo run -q -p bombyx -- list --offline:*), Bash(mkdir -p target/bombyx-onboard), Bash(chmod +x target/bombyx-onboard/*), Bash(bash -n target/bombyx-onboard/*), Bash(target/bombyx-onboard/*)
---

Prepare a new project's secrets for bombyx. The command finds out
which secrets the project's VM needs and which guest services it
runs, writes the secrets to a spec file, and hands the operator a
short script to run in their own terminal. The script builds a
KeePassXC vault holding one empty entry per secret, under a random
passphrase that must be changed on first use. The command ends by
printing the project's whole `[projects.<name>]` block for
`config.toml` and a checklist of what the provisioning script must
do for each chosen service.

Arguments: `$ARGUMENTS` -- the project name, then optionally a path
or repository URL for its source. Without a name, ask for one and
stop.

## What this command never does

- **It never sees a secret.** Do not ask the operator for a value,
  do not read the vault, and do not open the operator's `.env`
  files or credential stores -- only example and template files,
  which hold names.
- **It never runs `cargo xtask vault-skeleton` itself.** The xtask
  writes the passphrase to the terminal device so that it never
  enters a captured stream, this session included. Run from here,
  or through `!`, it finds no terminal and refuses.
- **It never edits `config.toml`.** It prints the block; the
  operator pastes it.

## Service catalog

A guest service is a program the VM runs on the agent's behalf, with
the credential and configuration it needs. Each row says what the
service adds to the vault, to the config, and to the project's
provisioning script. `<name>` is the project name.

**GitHub CLI -- always included.** Every VM gets `gh` with its own
token.
- Vault: `GH_TOKEN = GitHub/<name> gh token`, a fine-grained token
  limited to the project's repository. Its note names the
  permissions the agent's duties need -- contents, pull requests and
  issues for ordinary work; actions read to follow CI.
- Provisioning: install `gh` from GitHub's signed apt repository,
  not Ubuntu's older package.
- Hook: `secrets_refreshed` logs `gh` in from the token,
  `gh auth login --with-token`, reading the value from
  `$BOMBYX_ENV_FILE` without printing it. bombyx's variables reach
  no interactive shell, so the login is how `gh` gets the token.
- With an `https` repository, the same entry can serve as
  `repo_token`; `repo_user` is then the GitHub account name.

**Tailscale client -- optional.** The guest joins the operator's
tailnet as its own device.
- Recommend it when any endpoint from inspection B is a tailnet
  address (`*.ts.net`, or `100.64.0.0/10`).
- Vault: nothing by default, because the operator approves the
  device by hand once. Add
  `TAILSCALE_AUTHKEY = Tailscale/<name> auth key` only when the
  operator wants the VM to join unattended.
- Provisioning: install `tailscale` from Tailscale's signed apt
  repository and enable `tailscaled`. Joining stays an operator
  step, `sudo tailscale up --hostname=<name>-dev`, unless an auth
  key is used. Provisioning never changes the VM host's firewall.

**Silkboard publisher -- optional.** The agent's hooks publish its
progress to a silkboard server.
- Recommend it when inspection A finds a hook that calls
  `silkboard-publish`.
- Vault: `SILKBOARD_PUBLISH_TOKEN = Silkboard/<name> publisher
  token`, the 64-hex token the server issues.
- Config: `SILKBOARD_PUBLISH_ENDPOINT` in `[projects.<name>.env]`,
  the server's origin. Ask the operator for it; it is not a secret,
  but it does not belong in the repository either.
- Provisioning: install `silkboard-publish` to `~/.local/bin` and
  write `~/.config/silkboard-publish/config.json` with `endpoint`,
  `project`, and absolute `token_file` and `state_dir` paths.
- Hook: `secrets_refreshed` writes the token to `token_file` with
  mode 0600.
- The endpoint is usually a tailnet address, which makes Tailscale
  a prerequisite.

**Release signing -- optional.** The VM signs commits and tags.
- Needs a generated deploy key (step 8); the same key signs. Never
  copy a key that is also the operator's account login.
- Vault: nothing beyond the deploy key.
- Provisioning: in git, `gpg.format ssh`,
  `user.signingkey ~/.ssh/bombyx-deploy-key`, `commit.gpgsign` and
  `tag.gpgsign`, plus `user.name` and `user.email` from the
  operator.
- Repository: add the key's public half to every place that pins
  trusted signers -- the allowed-signers file and any copy a
  deployment checks.

**Coding-agent API keys -- optional.** Only for an agent that
should not log in interactively.
- Vault: `ANTHROPIC_API_KEY = Anthropic/<name> API key`,
  `OPENAI_API_KEY = OpenAI/<name> API key`, as chosen.
- Default to none: the agents in the operator's VMs log in
  themselves.

## Re-check mode

For a project the config already holds, the command audits the
existing setup against the catalog and changes nothing: no vault,
no spec, no config edit.

1. **Read what exists.** The `[projects.<name>]` tables, without
   their comments; whether `vault.database` names a file that exists
   (`ls`, never open it); and the source the `repo` names, found as
   in step 4 below.
2. **Make sure the source is current.** Compare the local clone's
   `HEAD` with the remote's head of `ref`. For a GitHub repository,
   `gh api repos/<owner>/<repo>/commits/<ref>` answers without git
   credentials. Say which commit you read, and say so when the clone
   is behind.
3. **Run step 5's inspections** on that source: the secrets it
   names, its duties, inspection A and inspection B.
4. **Compare against the catalog.** For each service -- the GitHub
   CLI and the four optional ones -- decide whether the project uses
   it, then check every part its row names: the vault entry (from
   the `vault.entries` lines), the config setting, what the
   provisioning script installs, and what the hook does. Read the
   scripts themselves; a file name is not evidence. Check the hook
   also against bombyx's limits: the bare environment, absolute
   program paths, and the 60-second stop.
5. **Print the result as a table** -- item, status (✓, ✗, or not
   used), and the evidence: the file and line, or the config key.
   Include the VM host and one row per inspection.
6. **Give the fix for each ✗**, in the order to do it: the
   operator's steps (create the credential with the permissions the
   catalog names; add the vault entry with KeePassXC or
   `keepassxc-cli add -p <vault> "<entry>"`; add the config line,
   printed exactly), then the change the project's repository needs.
   Say which steps are safe before the others land. Offer to write
   the repository change as a handoff,
   `target/bombyx-onboard/<name>-<topic>-handoff.md`, stating the
   facts it rests on, the change, its tests, and what is unverified.

## Steps

1. **Check the name is free.** Read
   `~/.config/bombyx/config.toml`. If it already has a
   `[projects.<name>]` table, the project exists: say so and follow
   **Re-check mode** below instead of these steps. Note the vault
   path `~/.secrets/<name>.kdbx`; if a file is there (`ls`) but the
   config has no table, say so and stop, because the xtask refuses
   to overwrite one.

2. **Learn the operator's conventions** from the same file:
   - Entry paths group by *service*, not by project:
     `Atlassian/JIRA_TOKEN`, `AWS/test/maps-S3/access-key`,
     `GitHub/fine-grained-token`. Follow whatever the existing
     `vault.entries` lines do.
   - Every VM host the file names: the top-level `host` and each
     project's own `host`.
   - The boxes in use, and the usual `cpus`, `memory` and `disk`,
     for step 10.

3. **Choose the VM host**, with `AskUserQuestion`. Offer each host
   from step 2, the top-level one first and labelled as the
   default. The block in step 10 carries a `host` line only when
   the choice differs from the top-level one.

4. **Read the source.** For a path, read it. For a repository URL,
   look for a local clone (`~/work/src/<name>` first) and check that
   its `origin` in `.git/config` names the same repository; without
   one, clone it into the scratchpad with `gh repo clone`. Say which
   commit you read, because a local clone may be behind. Without any
   source, skip to step 6 and ask the operator what the project
   talks to -- an LLM API, a cloud account, a git host, a database,
   mail -- and build the list from the answers.

5. **Find the secrets and run the two inspections.**

   Secrets: read what names the project's variables.
   - `.env.example`, `.env.sample`, `.env.template`, `*.env.dist`;
   - `${VAR}` and `environment:` in compose files;
   - `secrets.X` in `.github/workflows/`, `$VAR` in
     `bitbucket-pipelines.yml` and `.gitlab-ci.yml`;
   - an existing provisioning script under `.bombyx/`, and setup
     sections of `README` files;
   - code that reads the environment (`process.env.`,
     `os.environ`, `std::env::var`, `GetEnvironmentVariable`).

   Keep a variable when its value is a credential: a key, token,
   password, or a URL with credentials in it. A variable whose value
   is plain configuration (a region, a port, a feature flag) goes to
   `[projects.<name>.env]` in step 10 instead. Read the repository
   URL from `.git/config`.

   Duties: read the repository's signing setup -- release docs, any
   allowed-signers file, `commit.gpgsign`, `user.signingkey` -- and
   ask what the VM will do besides writing code: cut releases, sign
   commits or tags, publish packages, deploy. Each duty brings its
   own credential.

   **Inspection A -- programs the agent hooks call.** Read the hook
   configuration the repository tracks: `.codex/hooks.json` and the
   scripts it runs, `.claude/settings.json`, and any hook directory
   they name. List every program they call that a fresh VM would
   not have. A missing program makes a hook fail quietly or do
   nothing, so each one goes into the provisioning checklist.

   **Inspection B -- how the VM reaches each endpoint.** For every
   server the project or a chosen service talks to, classify its
   address: public `https`, a tailnet address (`*.ts.net`,
   `100.64.0.0/10`), or a service on the VM host itself. A tailnet
   address needs the Tailscale client. A VM host service needs the
   reverse tunnel `CLAUDE.md` describes under Environment
   Constraints, because guest traffic to the host is filtered.
   Ask the operator for an address the source does not hold.

6. **Choose the guest services**, with one `AskUserQuestion`
   `multiSelect` question over the four optional rows of the
   catalog. Say first that the GitHub CLI is always included. Mark
   each service that steps 5's inspections point to as
   "(Recommended)" and give the evidence in its description, such as
   "`.codex/hooks/publish-progress.sh` calls `silkboard-publish`".
   When Tailscale is chosen, ask in a second question whether the VM
   joins by hand (the default) or with an auth key.

7. **Confirm the list.** Show one table of every entry the vault
   will hold: the project's own secrets from step 5 and the entries
   the chosen services add. Give the variable, the entry path, a
   one-line note (what it is and where to get it), and where it came
   from -- a file in the source, or a service. Use the project's own
   variable names unchanged, because the project reads them. Ask the
   operator to confirm or edit, and wait. A variable must be
   letters, digits and `_`, not starting with a digit. An entry path
   may not hold `"`, `\` or `|`, nor an empty, `.` or `..` segment,
   nor a segment starting with `-`.

8. **Ask about repository access**, with `AskUserQuestion`:
   - **Deploy key.** Generate an ed25519 key pair into the vault,
     leave an empty entry for one, or none. Recommend generating
     when the repository URL is ssh, and require it when release
     signing was chosen.
   - **Access token**, only for an `https` repository: use the
     `GH_TOKEN` entry as `repo_token` (on GitHub), or add a separate
     entry. Recommend reusing `GH_TOKEN` when no deploy key was
     chosen.

   The deploy key's entry follows the service convention, such as
   `GitHub/<name> deploy key`.

9. **Write the spec and hand over the script.** Run
   `mkdir -p target/bombyx-onboard` and write
   `target/bombyx-onboard/<name>.spec`, one secret per line:

   ```
   # <name> -- secrets for the bombyx VM
   GH_TOKEN = GitHub/<name> gh token | fine-grained, <repo> only: contents, pull requests, issues
   SILKBOARD_PUBLISH_TOKEN = Silkboard/<name> publisher token | 64 hex characters from the silkboard server
   ```

   Then write `target/bombyx-onboard/<name>.sh` beside it and make
   it executable, so the operator runs one short path rather than
   copying a long command line. The script changes to the bombyx
   checkout by its absolute path, runs the xtask, and ends with a
   `RESULT:` line:

   ```bash
   #!/usr/bin/env bash
   set -uo pipefail
   cd <absolute path of the bombyx checkout> || exit 1
   cargo xtask vault-skeleton \
       --spec target/bombyx-onboard/<name>.spec \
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

10. **Print the project block.** Build the whole
    `[projects.<name>]` table in the shape of `config.toml.sample`,
    in a `toml` code block:
    - `host` when step 3 chose a host other than the top-level one.
    - `[projects.<name>.vm]`: a box already in use in the operator's
      config, with its `cpus` and `memory`. Do not propose a box
      from an unofficial source (`CLAUDE.md`, Environment
      Constraints).
    - `[projects.<name>.source]`: `repo`, `ref`, `script`, then
      `vault.database`, one `vault.entries.<VAR> = "<path>"` per
      spec line, and `vault.deploy_key.entry` with
      `vault.deploy_key.attachment = "id_ed25519"` when a key entry
      was made. Add `repo_token` and `repo_user` for an `https`
      repository.
    - `[projects.<name>.env]` for the plain configuration from
      step 5 and each chosen service's settings, such as
      `SILKBOARD_PUBLISH_ENDPOINT`.
    - `[projects.<name>.hooks]` with `secrets_refreshed` -- every
      VM needs it, because the GitHub CLI logs in from it.

    Mark every value you guessed, and every script path that does
    not exist in the source yet, with a `# TODO:` comment that says
    what to check or write. Check the block parses: write it to a
    scratch config holding the top-level `host` line and run
    `bombyx list --offline --config <file>`. Tell the operator to
    paste it, then run `bombyx list --offline`.

11. **List what is left**, as two checklists.

    For the operator: fill each entry's password in KeePassXC, add
    the public key to the repository, create each token with the
    permissions its note names, and fill the `# TODO:` values. An
    empty entry reaches the guest as `NAME=` without any warning, so
    a VM started before the entries are filled has broken secrets.

    For the provisioning script, one item per chosen service from
    the catalog's Provisioning and Hook lines, plus one item per
    program inspection A found missing. Note what the script already
    does when the source has one. Offer to write both lists as a
    handoff, `target/bombyx-onboard/<name>-handoff.md`, for the agent
    that will write the provisioning script; it states the facts
    each item rests on and names the operator's own steps.
