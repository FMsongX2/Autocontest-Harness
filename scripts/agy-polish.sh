#!/usr/bin/env bash
# Approved Google-model auxiliary; contest/session launchers remain omp.
set -euo pipefail
ACH_POLISH_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export PYTHONPATH="$ACH_POLISH_ROOT${PYTHONPATH:+:$PYTHONPATH}"
exec python3 -B -m controllers.agy_polish "$@"
