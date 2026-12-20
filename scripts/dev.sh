#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
mode=${1:-run}
if (($#)); then
    shift
fi

case "$mode" in
    run) exec cargo run --locked --release -- "$@" ;;
    build) exec cargo build --locked --release "$@" ;;
    test) exec cargo test --locked "$@" ;;
    package) exec bash scripts/package.sh "$@" ;;
    *)
        printf '%s\n' 'Usage: scripts/dev.sh {run|build|test|package} [arguments]' >&2
        exit 2
        ;;
esac
