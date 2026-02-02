#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export MICROPY_MICROPYTHON="$ROOT_DIR/mpy-rv64.sh"
cd "$ROOT_DIR/micropython/tests"
exec python run-tests.py -d basics float micropython misc extmod "$@"
