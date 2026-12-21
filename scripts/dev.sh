#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
mode=${1:-run}
if (($#)); then
    shift
fi

find_python() {
    if [[ -n "${PYTHON:-}" ]]; then
        printf '%s\n' "$PYTHON"
        return
    fi
    for interpreter in python3 python3.15 python3.14 python3.13 python3.12 python3.11 python; do
        if command -v "$interpreter" >/dev/null 2>&1 && "$interpreter" -c 'import tomllib' 2>/dev/null; then
            printf '%s\n' "$interpreter"
            return
        fi
    done
    printf '%s\n' 'Set PYTHON to Python 3.11 or later' >&2
    exit 1
}

case "$mode" in
    run) exec cargo run --locked --release -- "$@" ;;
    build) exec cargo build --locked --release "$@" ;;
    test) exec cargo test --locked "$@" ;;
    package|check)
        py=$(find_python)
        exec "$py" scripts/pack.py "$mode" "$@"
        ;;
    *)
        printf '%s\n' 'Usage: scripts/dev.sh {run|build|test|package|check} [arguments]' >&2
        exit 2
        ;;
esac
