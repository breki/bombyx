# Invoked with Bash by the Codex Stop hook.
set -euo pipefail

root="$(git rev-parse --show-toplevel)"
cd "$root"
bash scripts/check-rustbase-pin.sh
exec bash .rustbase/scripts/codex-stop-check.sh
