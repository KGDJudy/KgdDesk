#!/usr/bin/env bash
# 为 iPadOS 交叉编译准备 Rust 依赖：
#   1) 把 cargo 缓存中的 libc-0.2.191 复制到 vendor/libc
#   2) 给 Cargo.toml 与 libc 打 iOS 常量补丁（sockaddr_ctl / SYSPROTO_* / RTM_IFINFO2）
# 幂等：重复执行不会报错。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

LIBC_VER="0.2.191"
CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
PATCH_FILE="patches/0001-ios-libc-constants.patch"

find_libc() {
    find "$CARGO_HOME/registry/src" -maxdepth 2 -type d -name "libc-$LIBC_VER" 2>/dev/null | head -1
}

if [ -f "vendor/libc/Cargo.toml" ]; then
    echo "[1/2] vendor/libc 已存在，跳过复制"
else
    src="$(find_libc)"
    if [ -z "$src" ]; then
        echo "[1/2] cargo 缓存中没有 libc-$LIBC_VER，先执行 cargo fetch"
        cargo fetch
        src="$(find_libc)"
    fi
    [ -n "$src" ] || { echo "错误：仍找不到 libc-$LIBC_VER 源码，请检查网络与 CARGO_HOME" >&2; exit 1; }
    echo "[1/2] 复制 $src -> vendor/libc"
    mkdir -p vendor
    rm -rf vendor/libc
    cp -R "$src" vendor/libc
fi

if grep -q 'path = "vendor/libc"' Cargo.toml; then
    echo "[2/2] Cargo.toml 已指向 vendor/libc，跳过打补丁"
else
    echo "[2/2] 应用 $PATCH_FILE"
    patch -p1 --forward < "$PATCH_FILE"
fi

echo
echo "依赖就绪，接下来："
echo "  export VCPKG_ROOT=\"$ROOT/vcpkg\"          # vcpkg 需自行 clone 到此并 ./bootstrap-vcpkg.sh"
echo "  \"\$VCPKG_ROOT/vcpkg\" install --triplet arm64-ios --x-install-root=\"\$VCPKG_ROOT/installed\""
echo "  cargo build --features flutter,hwcodec --release --target aarch64-apple-ios --lib"
