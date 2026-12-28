#!/usr/bin/env bash
# Unit tests for scripts/cc-mold.sh and scripts/rustc-sccache.sh.
set -euo pipefail
unset CC_LOG
unset VE_NO_MOLD VE_MOLD_DIR VE_NO_SCCACHE

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MOLD_SHIM="$SCRIPT_DIR/cc-mold.sh"
SCCACHE_SHIM="$SCRIPT_DIR/rustc-sccache.sh"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
export XDG_CACHE_HOME="$TMP/initial-cache"

make_stub_cc() {
    local dir="$1"
    local accept_mold="$2"
    mkdir -p "$dir"
    cat > "$dir/cc" <<EOF
#!/usr/bin/env bash
if [[ -n "\${CC_LOG:-}" ]]; then printf '%s\\n' "\$*" >> "\$CC_LOG"; fi
for a in "\$@"; do
    if [ "\$a" = "-fuse-ld=mold" ] && [ "$accept_mold" = "0" ]; then
        exit 1
    fi
done
printf '%s\n' "\$*"
EOF
    chmod +x "$dir/cc"
}

# 1. Standalone mold binary without ld.mold -> falls back to plain cc.
mkdir -p "$TMP/mold-only"
printf '#!/bin/sh\nexit 0\n' > "$TMP/mold-only/mold"
chmod +x "$TMP/mold-only/mold"
make_stub_cc "$TMP/cc-ok" 1
out="$(PATH="$TMP/cc-ok:/usr/bin:/bin" VE_MOLD_DIR="$TMP/mold-only" bash "$MOLD_SHIM" foo.o)"
if [[ "$out" == *"-fuse-ld=mold"* ]]; then
    echo "FAIL case 1: expected fallback without ld.mold, got: $out" >&2
    exit 1
fi

# 2. ld.mold present, but cc rejects -fuse-ld=mold (GCC < 12.1) -> falls back.
mkdir -p "$TMP/mold-full"
printf '#!/bin/sh\nexit 0\n' > "$TMP/mold-full/ld.mold"
chmod +x "$TMP/mold-full/ld.mold"
make_stub_cc "$TMP/cc-old" 0
out="$(PATH="$TMP/cc-old:/usr/bin:/bin" VE_MOLD_DIR="$TMP/mold-full" bash "$MOLD_SHIM" foo.o)"
if [[ "$out" == *"-fuse-ld=mold"* ]]; then
    echo "FAIL case 2: expected fallback for unsupported cc, got: $out" >&2
    exit 1
fi

# 3. Unset HOME + VE_NO_MOLD=1 -> exits 0 and forwards args to cc.
out="$(env -u HOME PATH="$TMP/cc-ok:/usr/bin:/bin" VE_NO_MOLD=1 bash "$MOLD_SHIM" --version)"
if [ "$out" != "--version" ]; then
    echo "FAIL case 3: expected '--version', got: $out" >&2
    exit 1
fi

# 4. ld.mold present + capable cc -> forwards -fuse-ld=mold -Wl,--threads=4.
out="$(PATH="$TMP/cc-ok:/usr/bin:/bin" VE_MOLD_DIR="$TMP/mold-full" bash "$MOLD_SHIM" foo.o)"
if [ "$out" != "foo.o -fuse-ld=mold -Wl,--threads=4" ]; then
    echo "FAIL case 4: expected mold flags, got: $out" >&2
    exit 1
fi

# 5. rustc-sccache.sh falls back cleanly when sccache is absent on PATH.
BASH_BIN="$(command -v bash)"
mkdir -p "$TMP/no-sccache-bin"
printf '#!/bin/sh\nprintf "%%s" "$*"\n' > "$TMP/no-sccache-bin/fake-rustc"
chmod +x "$TMP/no-sccache-bin/fake-rustc"
out="$(PATH="$TMP/no-sccache-bin" "$BASH_BIN" "$SCCACHE_SHIM" fake-rustc direct-rustc)"
if [ "$out" != "direct-rustc" ]; then
    echo "FAIL case 5: expected direct fallback, got: $out" >&2
    exit 1
fi

# 6. rustc-sccache.sh honors VE_NO_SCCACHE=1 even when sccache is on PATH.
mkdir -p "$TMP/fake-sccache"
printf '#!/bin/sh\nprintf sccache-used\n' > "$TMP/fake-sccache/sccache"
chmod +x "$TMP/fake-sccache/sccache"
out="$(PATH="$TMP/fake-sccache:/usr/bin:/bin" VE_NO_SCCACHE=1 bash "$SCCACHE_SHIM" printf '%s' opt-out)"
if [ "$out" != "opt-out" ]; then
    echo "FAIL case 6: expected opt-out fallback, got: $out" >&2
    exit 1
fi

# 7. rustc-sccache.sh delegates to sccache when installed and enabled.
out="$(PATH="$TMP/fake-sccache:/usr/bin:/bin" bash "$SCCACHE_SHIM" printf '%s' direct)"
if [ "$out" != "sccache-used" ]; then
    echo "FAIL case 7: expected sccache delegation, got: $out" >&2
    exit 1
fi

GATE_CFG="$SCRIPT_DIR/ops/gate-config.sh"

# 8. gate-config.sh leaves RUSTC_WRAPPER unset by default (even from /tmp).
out="$(cd /tmp && env -u RUSTC_WRAPPER -u VE_USE_SCCACHE bash -c 'source "$1"; printf "%s" "${RUSTC_WRAPPER-UNSET}"' _ "$GATE_CFG")"
if [ "$out" != "UNSET" ]; then
    echo "FAIL case 8: expected RUSTC_WRAPPER unset by default, got: $out" >&2
    exit 1
fi

# 9. gate-config.sh exports RUSTC_WRAPPER when VE_USE_SCCACHE=1 (even from /tmp).
out="$(cd /tmp && env -u RUSTC_WRAPPER VE_USE_SCCACHE=1 bash -c 'source "$1"; printf "%s" "${RUSTC_WRAPPER-UNSET}"' _ "$GATE_CFG")"
if [ "$out" != "$SCRIPT_DIR/rustc-sccache.sh" ]; then
    echo "FAIL case 9: expected RUSTC_WRAPPER=$SCRIPT_DIR/rustc-sccache.sh, got: $out" >&2
    exit 1
fi

# 10. gate-config.sh respects explicit RUSTC_WRAPPER="" bypass even with VE_USE_SCCACHE=1.
out="$(cd /tmp && env RUSTC_WRAPPER="" VE_USE_SCCACHE=1 bash -c 'source "$1"; printf "%s" "${RUSTC_WRAPPER-UNSET}"' _ "$GATE_CFG")"
if [ -n "$out" ]; then
    echo "FAIL case 10: expected empty RUSTC_WRAPPER bypass, got: $out" >&2
    exit 1
fi

# 11. gate_full_extra_legs respects the want selector predicate.
out="$(bash -c 'source "$1"; want_rust() { [ "$1" = "rust" ]; }; run_leg() { echo "$@"; }; gate_full_extra_legs want_rust' _ "$GATE_CFG")"
if [ -n "$out" ]; then
    echo "FAIL case 11a: expected tooling-shims skipped when only rust selected, got: $out" >&2
    exit 1
fi
out="$(bash -c 'source "$1"; want_shims() { [ "$1" = "tooling-shims" ]; }; run_leg() { echo "$1"; }; gate_full_extra_legs want_shims' _ "$GATE_CFG")"
if [ "$out" != "tooling-shims" ]; then
    echo "FAIL case 11b: expected tooling-shims selected, got: $out" >&2
    exit 1
fi


# A warm cache must skip the extra C link and still execute each real link.
(
    export PATH="$TMP/cc-ok:/usr/bin:/bin" VE_MOLD_DIR="$TMP/mold-full"
    export XDG_CACHE_HOME="$TMP/cache" CC_LOG="$TMP/log"
    : > "$CC_LOG"
    for arg in 'a b.o' 'next.o'; do
        out=$(bash "$MOLD_SHIM" "$arg")
        [[ "$out" == "$arg -fuse-ld=mold -Wl,--threads=4" ]]
    done
    [[ $(grep -c ' -x c ' "$CC_LOG") == 1 && $(wc -l < "$CC_LOG") == 3 ]]
    printf '\n' >> "$VE_MOLD_DIR/ld.mold"
    bash "$MOLD_SHIM" changed-linker.o >/dev/null
    printf '\n' >> "$TMP/cc-ok/cc"
    bash "$MOLD_SHIM" changed-cc.o >/dev/null
    [[ $(grep -c ' -x c ' "$CC_LOG") == 3 ]]
    [[ $(VE_NO_MOLD=1 bash "$MOLD_SHIM" -fuse-ld=lld) == '-fuse-ld=lld -Wl,--threads=4' ]]
    [[ $(PATH="$TMP/cc-old:/usr/bin:/bin" bash "$MOLD_SHIM" old.o) == old.o ]]
    LIBRARY_PATH="$TMP" bash "$MOLD_SHIM" different-path.o >/dev/null
    [[ $(grep -c ' -x c ' "$CC_LOG") == 5 ]]
    XDG_CACHE_HOME="$TMP/rejected" PATH="$TMP/cc-old:/usr/bin:/bin" bash "$MOLD_SHIM" failed.o >/dev/null
    [[ ! -e "$TMP/rejected/sun-rust-linker/mold-v1" ]]
    [[ $(XDG_CACHE_HOME=/dev/null bash "$MOLD_SHIM" readonly.o) == 'readonly.o -fuse-ld=mold -Wl,--threads=4' ]]
)

echo "PASS: linker cache and fallback checks succeeded"
