#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -lt 2 ]; then
    echo "Usage: $0 <launch|doctor|exec|cleanup> <run_id> [driver-args...]" >&2
    exit 2
fi

ACTION="$1"
RUN_ID="$2"
shift 2

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../../../.." && pwd)"
RUN_DIR="/tmp/gw2-meta-helper-verify-${RUN_ID}"
STATE_PATH="${RUN_DIR}/state.json"
RUNTIME_PATH="${RUN_DIR}/runtime.json"
PROOF_DIR="/tmp/gw2-meta-helper-proofs/${RUN_ID}"
DRIVER_BIN="${REPO_ROOT}/target/debug/gw2-meta-helper-driver"

case "$ACTION" in
    launch)
        cargo build --offline --manifest-path "${REPO_ROOT}/Cargo.toml" -p gw2-meta-helper-core --bin gw2-meta-helper-driver
        mkdir -p "$RUN_DIR" "$PROOF_DIR"
        printf 'RUN_DIR=%s\nSTATE_PATH=%s\nRUNTIME_PATH=%s\nPROOF_DIR=%s\nDRIVER_BIN=%s\n' \
            "$RUN_DIR" "$STATE_PATH" "$RUNTIME_PATH" "$PROOF_DIR" "$DRIVER_BIN"
        ;;
    doctor)
        if [ ! -d "$RUN_DIR" ]; then
            echo "Run directory missing: $RUN_DIR (run launch first)" >&2
            exit 1
        fi
        if [ ! -x "$DRIVER_BIN" ]; then
            echo "Driver binary missing or not executable: $DRIVER_BIN" >&2
            exit 1
        fi
        "$DRIVER_BIN" doctor --state "$STATE_PATH"
        ;;
    exec)
        if [ "$#" -lt 1 ]; then
            echo "Usage: $0 exec <run_id> <subcommand> [args...]" >&2
            exit 2
        fi
        if [ ! -d "$RUN_DIR" ]; then
            echo "Run directory missing: $RUN_DIR (run launch first)" >&2
            exit 1
        fi
        SUBCMD="$1"
        shift
        case "$SUBCMD" in
            catalog)
                "$DRIVER_BIN" catalog "$@"
                ;;
            tick)
                "$DRIVER_BIN" tick --state "$STATE_PATH" --runtime "$RUNTIME_PATH" "$@"
                ;;
            doctor|watch|unwatch|add-custom|done|undo|status)
                "$DRIVER_BIN" "$SUBCMD" --state "$STATE_PATH" "$@"
                ;;
            *)
                "$DRIVER_BIN" "$SUBCMD" "$@"
                ;;
        esac
        ;;
    cleanup)
        if [ -d "$RUN_DIR" ]; then
            rm -rf "$RUN_DIR"
        fi
        echo "Cleaned up ${RUN_DIR}; proofs preserved in ${PROOF_DIR}"
        ;;
    *)
        echo "Unknown action: $ACTION" >&2
        exit 2
        ;;
esac
