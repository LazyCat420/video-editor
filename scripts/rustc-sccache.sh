#!/usr/bin/env bash
# Cargo rustc-wrapper (.cargo/config.toml): delegates to sccache when installed,
# falling back to invoking rustc directly otherwise. Opt out with VE_NO_SCCACHE=1.
set -u
if [ -z "${VE_NO_SCCACHE:-}" ] && command -v sccache >/dev/null 2>&1; then
    exec sccache "$@"
fi
exec "$@"
