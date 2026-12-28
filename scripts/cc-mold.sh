#!/usr/bin/env bash
# Cargo linker for x86_64-unknown-linux-gnu builds (.cargo/config.toml): links
# with user-local mold when installed and supported by cc, falling back to plain
# cc otherwise. Applies to all x86_64-unknown-linux-gnu profiles (dev, test, and
# release). Opt out for one run with VE_NO_MOLD=1.
set -u
if [ -z "${VE_NO_MOLD:-}" ]; then
    MOLD_BIN=""
    if [ -n "${VE_MOLD_DIR:-}" ]; then
        MOLD_BIN="$VE_MOLD_DIR"
    elif [ -n "${HOME:-}" ]; then
        MOLD_BIN="$HOME/.local/opt/mold/bin"
    fi
    if [ -n "$MOLD_BIN" ] && [ -x "$MOLD_BIN/ld.mold" ] && \
       PATH="$MOLD_BIN:$PATH" cc -fuse-ld=mold -x c - -o /dev/null <<<'int main(void){return 0;}' >/dev/null 2>&1; then
        PATH="$MOLD_BIN:$PATH" exec cc "$@" -fuse-ld=mold -Wl,--threads=4
    fi
fi
last_ld=""
for arg in "$@"; do
    case "$arg" in
        -fuse-ld=*) last_ld="${arg#-fuse-ld=}" ;;
    esac
done
case "$last_ld" in
    *lld*) exec cc "$@" -Wl,--threads=4 ;;
esac
exec cc "$@"
