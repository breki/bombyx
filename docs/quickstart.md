# bombyx quickstart

This is the short path: install bombyx, register a project, boot
its VM, and work in it. If you would rather build a sample project
from nothing and see why each piece is shaped as it is,
[tutorial.md](tutorial.md) is the long version. This page assumes
you already have a repository and want a VM for it.

You need a VM host with libvirt, Vagrant and the `vagrant-libvirt`
provider. That can be another machine or the one you are sitting
at. [vm-host-setup.md](vm-host-setup.md) covers preparing one.

## Install

No Rust toolchain needed -- the releases carry prebuilt binaries.

<!-- version: 0.14.0 -->

```bash
VERSION=0.14.0
BASE=https://github.com/breki/bombyx/releases/download/v$VERSION

cd /tmp
curl -LO "$BASE/bombyx-v$VERSION-x86_64-unknown-linux-gnu.tar.gz"
curl -LO "$BASE/SHA256SUMS"
```

Verify before unpacking:

```bash
sha256sum --check --ignore-missing SHA256SUMS
```

One `OK` line is what you want. `--ignore-missing` is needed
because `SHA256SUMS` covers every platform and you downloaded
one of them.

The archive extracts to a directory, not a bare binary:

```bash
tar xzf "bombyx-v$VERSION-x86_64-unknown-linux-gnu.tar.gz"
install -m755 \
    "bombyx-v$VERSION-x86_64-unknown-linux-gnu/bombyx" \
    ~/.local/bin/bombyx
bombyx --version
```

The directory also holds `LICENSE`, `README.md` and
`THIRD-PARTY-LICENSES`.

Other platforms: swap the target in the file name for
`x86_64-apple-darwin`, `aarch64-apple-darwin` or
`x86_64-pc-windows-msvc`. Windows also has a `.zip`.

> **Note.** If the version is wrong, something earlier on your
> `PATH` is winning. A previous `cargo install` leaves one in
> `~/.cargo/bin`, and `cargo uninstall bombyx` removes it.

Official binaries can run `bombyx self-update` for later releases. It
checks the release tag against its embedded SSH signer list and verifies
the archive against `SHA256SUMS`. It needs Git, `ssh-keygen`, `curl`,
and `tar`. For a locally built binary, use the manual install above.

If an update is interrupted, run `bombyx self-update` again to recover
the previous installation. If the normal binary is unavailable, run
`./bombyx-recovery self-update` from its installation directory
(`.\\bombyx-recovery.exe self-update` on Windows). After recovery, you can
request another attempt with `bombyx self-update --retry <tag>`.

## Register a project

bombyx reads one file, and it is yours -- not part of any
repository. Put it at `~/.config/bombyx/config.toml`
(`%APPDATA%\bombyx\config.toml` on Windows):

```toml
host = "vmhost"

[projects.myproject]
remote_root = "~/vms"

[projects.myproject.vm]
provider = "libvirt"
box = "bombyx/ubuntu-24.04"
cpus = 3
memory = 6144

[projects.myproject.source]
repo = "git@github.com:you/myproject.git"
ref = "main"
script = ".bombyx/provision.sh"
```

`bombyx/ubuntu-24.04` is a box you build once on the VM host, from
Canonical's own Ubuntu image, with two commands from a clone of
this repository:

```bash
boxes/ubuntu-24.04/build.sh
vagrant box add --name bombyx/ubuntu-24.04 \
    ~/.cache/bombyx-box/ubuntu-24.04.box
```

`docs/ubuntu-guest-box.md` lists what the build needs on the VM host
and what the box holds.

`host` is the machine the VMs run on, usually an alias from your
`~/.ssh/config`. Name the machine you are sitting at and bombyx
runs `vagrant` directly instead of over `ssh`.

The table key is the project name. Nothing inside repeats it,
and it is what you give each command, as in
`bombyx up myproject`.

> **Warning.** `remote_root` must sit above the two sub-tables.
> TOML binds a bare key to the header above it, so written below
> `[...source]` it becomes `source.remote_root`, and the whole
> file is refused.

Sizing: the VM competes with whatever else runs on the host, and
that may be the machine you are typing on. Start small.

Changing these later is cheap. The libvirt provider compares the
configured values against the running machine when it starts one
and updates them, so `down` then `up` is enough -- the disk and
everything you installed survive. It has to be stopped and
started, though: `up` on a machine that is already running does
not restart it.

Check the file parses:

```bash
bombyx list --offline
```

```
NAME       HOST    BOX                  CPUS   MEM
myproject  vmhost  bombyx/ubuntu-24.04     3  6144
```

`--offline` contacts no machine. An error here names the line to
fix.
