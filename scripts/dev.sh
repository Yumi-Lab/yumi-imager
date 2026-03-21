#!/usr/bin/env bash
set -euo pipefail

echo "==> Building yumi-writer sidecar..."
cargo build -p yumi-writer

echo "==> Starting Tauri dev..."
cargo tauri dev
