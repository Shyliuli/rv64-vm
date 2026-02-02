#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export RV64_VM_QUIET=1
exec "$ROOT_DIR/target/release/rv64-vm" "$ROOT_DIR/micropython/micropython-standard" "$@"
