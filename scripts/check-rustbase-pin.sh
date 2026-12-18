# Run with Bash from a Bombyx worktree.
set -euo pipefail

root="$(git rev-parse --show-toplevel)"
cd "$root"

if ! pin_status="$(git submodule status -- .rustbase)" ||
   [[ "$pin_status" != " "* ]]; then
    printf '%s\n' \
        'Rustbase tooling is missing or does not match the recorded pin.' \
        'Run git submodule update --init .rustbase from this worktree.' >&2
    exit 2
fi
