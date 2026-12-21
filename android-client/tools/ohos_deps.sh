#!/bin/bash
# KgdDesk / OpenHarmony（KaihongOS x86_64）依赖交叉编译
#
# 一次性把 scrap 需要的 C/C++ 依赖编到 $KGD_OHOS_DEPS（默认 ~/kgd-deps）：
#   sodium-ohos  libsodium（加密）
#   openssl-ohos openssl 1.1.1w（TLS）
#   vpx-ohos     libvpx 1.14.1（VP8/VP9 编解码）
#   aom-ohos     libaom 3.x（AV1 编解码）
#   opus-ohos    libopus 1.5.2（音频）
# libyuv 由 libs/scrap/build.rs 用仓库内置源码现场编译，不在这里处理。
#
# 用法：
#   ./tools/ohos_deps.sh            # 全部
#   ./tools/ohos_deps.sh vpx aom    # 只编指定项
#
# 依赖源码默认放在 /tmp/kgd-src，可用 KGD_SRC 覆盖。源码缺失时会给出下载命令。
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"
# shellcheck source=/dev/null
source "$HERE/ohos_env.sh"

export KGD_OHOS_DEPS="${KGD_OHOS_DEPS:-$HOME/kgd-deps}"
SRC="${KGD_SRC:-/tmp/kgd-src}"
JOBS="${JOBS:-8}"
mkdir -p "$KGD_OHOS_DEPS" "$SRC"

ALL=${*:-all}

need_src() {
    local dir="$1" hint="$2"
    if [ ! -d "$SRC/$dir" ]; then
        echo "缺少源码 $SRC/$dir"
        echo "  $hint"
        exit 1
    fi
}

build_sodium() {
    need_src libsodium-1.0.18 \
        "curl -sL -o $SRC/libsodium.tgz https://ghproxy.net/https://github.com/jedisct1/libsodium/releases/download/1.0.18-RELEASE/libsodium-1.0.18.tar.gz && tar xzf $SRC/libsodium.tgz -C $SRC"
    cd "$SRC/libsodium-1.0.18"
    # config.sub 不认识 ohos，用 musl 等价替换
    CC="$OHOS_CC" CXX="$OHOS_CXX" ./configure --host=x86_64-linux-musl --prefix="$KGD_OHOS_DEPS/sodium-ohos" \
        --disable-shared --enable-static >/tmp/kgd_sodium_conf.log 2>&1
    make -j"$JOBS" >/tmp/kgd_sodium_make.log 2>&1
    make install >>/tmp/kgd_sodium_make.log 2>&1
    echo "sodium-ohos ok"
}

build_openssl() {
    need_src openssl-OpenSSL_1_1_1w "$(cat <<'EOF'
curl -sL -o /tmp/kgd-src/openssl.tgz https://ghproxy.net/https://github.com/openssl/openssl/archive/refs/tags/OpenSSL_1_1_1w.tar.gz
tar xzf /tmp/kgd-src/openssl.tgz -C /tmp/kgd-src
EOF
)"
    cd "$SRC/openssl-OpenSSL_1_1_1w"
    CC="$OHOS_CC" CXX="$OHOS_CXX" ./Configure linux-x86_64 --prefix="$KGD_OHOS_DEPS/openssl-ohos" \
        no-shared no-async no-tests >/tmp/kgd_ossl_conf.log 2>&1
    make -j"$JOBS" >/tmp/kgd_ossl_make.log 2>&1
    make install_sw >>/tmp/kgd_ossl_make.log 2>&1
    echo "openssl-ohos ok"
}

build_vpx() {
    need_src libvpx-1.14.1 \
        "curl -sL -o $SRC/vpx.tgz https://ghproxy.net/https://github.com/webmproject/libvpx/archive/refs/tags/v1.14.1.tar.gz && tar xzf $SRC/vpx.tgz -C $SRC"
    cd "$SRC/libvpx-1.14.1"
    # generic-gnu：不用 nasm/yasm，纯 C 路径，x86_64 musl 下稳定
    CC="$OHOS_CC" CXX="$OHOS_CXX" ./configure --target=generic-gnu --prefix="$KGD_OHOS_DEPS/vpx-ohos" \
        --disable-shared --enable-static --disable-examples --disable-tools \
        --disable-docs --disable-unit-tests >/tmp/kgd_vpx_conf.log 2>&1
    make -j"$JOBS" >/tmp/kgd_vpx_make.log 2>&1
    make install >>/tmp/kgd_vpx_make.log 2>&1
    echo "vpx-ohos ok"
}

build_aom() {
    local src="${KGD_AOM_SRC:-$SRC/aom}"
    if [ ! -d "$src" ]; then
        echo "缺少 aom 源码：$src（可用 KGD_AOM_SRC 指定）"
        exit 1
    fi
    rm -rf "$SRC/aom_build"
    mkdir -p "$SRC/aom_build" && cd "$SRC/aom_build"
    cmake "$src" \
        -DCMAKE_SYSTEM_NAME=Linux -DCMAKE_SYSTEM_PROCESSOR=x86_64 \
        -DCMAKE_C_COMPILER="$OHOS_CC" -DCMAKE_CXX_COMPILER="$OHOS_CXX" -DCMAKE_AR="$OHOS_NDK/llvm/bin/llvm-ar" \
        -DCMAKE_INSTALL_PREFIX="$KGD_OHOS_DEPS/aom-ohos" \
        -DCMAKE_BUILD_TYPE=Release -DCONFIG_PIC=1 \
        -DENABLE_TESTS=0 -DENABLE_EXAMPLES=0 -DENABLE_TOOLS=0 -DENABLE_DOCS=0 \
        -DAOM_TARGET_CPU=x86_64 -DENABLE_NASM=1 >/tmp/kgd_aom_conf.log 2>&1
    make -j"$JOBS" >/tmp/kgd_aom_make.log 2>&1
    make install >>/tmp/kgd_aom_make.log 2>&1
    echo "aom-ohos ok"
}

build_opus() {
    local src="${KGD_OPUS_SRC:-$SRC/opus}"
    if [ ! -d "$src" ]; then
        echo "缺少 opus 源码：$src（可用 KGD_OPUS_SRC 指定）"
        exit 1
    fi
    rm -rf "$SRC/opus_build"
    mkdir -p "$SRC/opus_build" && cd "$SRC/opus_build"
    cmake "$src" \
        -DCMAKE_SYSTEM_NAME=Linux -DCMAKE_SYSTEM_PROCESSOR=x86_64 \
        -DCMAKE_C_COMPILER="$OHOS_CC" -DCMAKE_AR="$OHOS_NDK/llvm/bin/llvm-ar" \
        -DCMAKE_C_FLAGS="--target=x86_64-linux-ohos --sysroot=$OHOS_SYSROOT" \
        -DCMAKE_INSTALL_PREFIX="$KGD_OHOS_DEPS/opus-ohos" \
        -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF \
        -DOPUS_BUILD_TESTING=OFF -DOPUS_BUILD_PROGRAMS=OFF -DOPUS_DISABLE_HARDENING=ON \
        -DCMAKE_POSITION_INDEPENDENT_CODE=ON >/tmp/kgd_opus_conf.log 2>&1
    make -j"$JOBS" >/tmp/kgd_opus_make.log 2>&1
    make install >>/tmp/kgd_opus_make.log 2>&1
    echo "opus-ohos ok"
}

for item in sodium openssl vpx aom opus; do
    if [ "$ALL" != "all" ]; then
        case " $ALL " in
            *" $item "*) ;;
            *) continue ;;
        esac
    fi
    case "$item" in
        sodium) build_sodium ;;
        openssl) build_openssl ;;
        vpx) build_vpx ;;
        aom) build_aom ;;
        opus) build_opus ;;
    esac
done

echo "依赖目录：$KGD_OHOS_DEPS"
ls -1 "$KGD_OHOS_DEPS"
