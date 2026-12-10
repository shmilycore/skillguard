#!/bin/sh
# Run the full local CI suite — the same checks GitHub Actions performs.
#
# Usage:
#     sh scripts/ci.sh
#
# Exit codes: 0 = all green, 1 = something failed.
#
# This is the project's definition of "CI passes". Run it before every push
# (see .githooks/pre-push, installed via `git config core.hooksPath .githooks`).

set -u

ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 1
FAILED=""

step() { printf '\n=== %s ===\n' "$1"; }
ok()   { printf 'OK   %s\n' "$1"; }
fail() { printf 'FAIL %s\n' "$1"; FAILED="$FAILED $1"; }

# run <label> <expected-exit> <cmd...>
run() {
    label=$1
    expect=$2
    shift 2
    if "$@" >/dev/null 2>&1; then
        got=0
    else
        got=$?
    fi
    if [ "$got" -eq "$expect" ]; then
        ok "$label"
    else
        fail "$label (exit $got, expected $expect)"
    fi
}

echo "skillguard local CI"

step "1/6 formatting (cargo fmt)"
run "cargo fmt --check" 0 cargo fmt --all -- --check

step "2/6 lints (cargo clippy)"
run "cargo clippy" 0 cargo clippy --all-targets -- -D warnings

step "3/6 tests (cargo test)"
run "cargo test" 0 cargo test --quiet

step "4/6 release build"
run "cargo build --release" 0 cargo build --release

BIN=target/release/skillguard
[ -f "$BIN.exe" ] && BIN="$BIN.exe"

step "5/6 CLI smoke — version & rules"
run "skillguard version" 0 "$BIN" version
run "skillguard rules" 0 "$BIN" rules

step "6/6 CLI smoke — gate behaviour"
run "clean-skill passes gate" 0 \
    "$BIN" scan tests/fixtures/clean-skill --no-color --quiet --fail-on medium
run "leaky-skill trips the gate" 1 \
    "$BIN" scan tests/fixtures/leaky-skill --no-color --quiet --fail-on medium
run "self-audit of demo skill" 0 \
    "$BIN" scan examples/vulnerable-demo --no-color --format json --fail-on none

echo
if [ -n "$FAILED" ]; then
    echo "CI FAILED —$FAILED"
    exit 1
fi
echo "CI PASSED — safe to push"
exit 0
