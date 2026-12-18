# Invoked with Bash by the Codex Stop hook.
set -euo pipefail

root="$(git rev-parse --show-toplevel)"
cd "$root"
bash "$root/.claude/hooks/stop-check.sh"
printf '{}\n'
