# Run with Bash. Fake Git and Cargo keep the checks offline.
set -euo pipefail

root="$(git rev-parse --show-toplevel)"
fixture="$(mktemp -d)"
trap 'rm -rf -- "$fixture"' EXIT
export TEST_ROOT="$root" TEST_LOG="$fixture/cargo.log" TEST_FAIL=
export TEST_PIN_STATUS=" 9f0e293 .rustbase"
export PATH="$fixture:$PATH"

cat > "$fixture/git" <<'EOF'
#!/usr/bin/env bash
case "$1" in
  rev-parse) printf '%s\n' "$TEST_ROOT" ;;
  submodule) printf '%s\n' "$TEST_PIN_STATUS" ;;
  diff) printf '%s\n' crates/bombyx/src/lib.rs ;;
esac
EOF
cat > "$fixture/cargo" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "$TEST_LOG"
[[ "$*" != "$TEST_FAIL" ]]
EOF
chmod +x "$fixture/git" "$fixture/cargo"

hook="$root/scripts/codex-stop-check.sh"
[[ "$(bash "$hook" <<<'{"stop_hook_active":false}')" == '{}' ]]
[[ "$(wc -l < "$TEST_LOG")" -eq 4 ]]
[[ "$(bash "$hook" <<<'{"stop_hook_active":true}')" == '{}' ]]
[[ "$(wc -l < "$TEST_LOG")" -eq 4 ]]

export TEST_FAIL='xtask clippy'
status=0
bash "$hook" <<<'{}' > "$fixture/out" 2> "$fixture/err" || status=$?
[[ "$status" == 2 && ! -s "$fixture/out" ]]
grep -q 'cargo xtask clippy failed' "$fixture/err"

export TEST_FAIL=
for pin in '-abc .rustbase' '+abc .rustbase'; do
    export TEST_PIN_STATUS="$pin"
    before="$(wc -l < "$TEST_LOG")"
    for hook in "$root/scripts/codex-stop-check.sh" "$root/.claude/hooks/stop-check.sh"; do
        status=0
        bash "$hook" <<<'{}' > "$fixture/out" 2> "$fixture/err" || status=$?
        [[ "$status" == 2 && ! -s "$fixture/out" ]]
        grep -q 'git submodule update --init' "$fixture/err"
    done
    [[ "$(wc -l < "$TEST_LOG")" == "$before" ]]
done
