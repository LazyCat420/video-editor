#!/usr/bin/env bash
# Cargo linker for x86_64-unknown-linux-gnu builds (.cargo/config.toml): links
# with user-local mold when installed and supported by cc, falling back to plain
# cc otherwise. Applies to all x86_64-unknown-linux-gnu profiles (dev, test, and
# release). Opt out for one run with VE_NO_MOLD=1.
set -u

# Each checkout must also work outside the workspace. Keep this check local
# and share only the successful tool identity through the user's cache.
mold_flags=(-fuse-ld=mold -Wl,--threads=4)
mold_compatible() {
    local base="${XDG_CACHE_HOME:-${HOME:+$HOME/.cache}}" cc_path key cached dir tmp
    dir=""
    if [[ "$base" == /* ]] && cc_path=$(PATH="$MOLD_BIN:$PATH" type -P cc) &&
       key=$(stat -Lc '%d:%i:%s:%y:%z' -- "$cc_path" "$MOLD_BIN/ld.mold" 2>/dev/null); then
        dir="$base/sun-rust-linker"
        printf -v key '%q ' "$cc_path" "$MOLD_BIN" "$key" "${mold_flags[@]}" \
            "$PATH" "${COMPILER_PATH:-}" "${GCC_EXEC_PREFIX:-}" "${LIBRARY_PATH:-}"
        if [[ -f "$dir/mold-v1" ]] && IFS= read -r cached < "$dir/mold-v1" && [[ "$cached" == "$key" ]]; then
            return 0
        fi
    fi

    # Never retry a failed real link. A broken toolchain must still report
    # its errors, and a transient probe failure must not poison the cache.
    PATH="$MOLD_BIN:$PATH" cc "${mold_flags[@]}" -x c - -o /dev/null \
        <<<'int main(void){return 0;}' >/dev/null 2>&1 || return 1
    if [[ -n "$dir" ]] && mkdir -p -m 700 -- "$dir" 2>/dev/null &&
       tmp=$(mktemp "$dir/.mold.XXXXXXXX" 2>/dev/null); then
        # Rename a complete record so parallel Cargo links cannot read a partial key.
        { printf '%s\n' "$key" > "$tmp" && mv -fT -- "$tmp" "$dir/mold-v1"; } 2>/dev/null ||
            unlink "$tmp" 2>/dev/null || :
    fi
    return 0
}

MOLD_BIN="${VE_MOLD_DIR:-${HOME:+$HOME/.local/opt/mold/bin}}"
if [[ -z "${VE_NO_MOLD:-}" && -n "$MOLD_BIN" && -x "$MOLD_BIN/ld.mold" ]] &&
   mold_compatible; then
    PATH="$MOLD_BIN:$PATH" exec cc "$@" "${mold_flags[@]}"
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
