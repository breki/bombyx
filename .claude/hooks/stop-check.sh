#!/usr/bin/env bash
# Claude invokes this bridge from the Bombyx checkout.
set -euo pipefail

root="$(git rev-parse --show-toplevel)"
cd "$root"
bash scripts/check-rustbase-pin.sh
exec bash .rustbase/.claude/hooks/stop-check.sh
