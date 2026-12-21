#!/bin/bash
# KgdDesk / OpenHarmony（KaihongOS x86_64）交叉编译环境
# 用法：source tools/ohos_env.sh
#
# 注意：这里**只**导出目标三元组限定的 CC/CXX/AR（cc-rs 交叉编译时读的键名），
# 不要导出裸的 CC/CXX —— 那会把宿主（macOS）的构建脚本也带偏，zstd/ring 之类
# 的 host 构建会拿 ohos clang 去编 --target=x86_64-apple-macosx，直接失败。
# configure 类项目（libsodium/openssl/libvpx）按需显式传 CC="$OHOS_CC"。
NDK=${OHOS_NDK:-"/Applications/DevEco-Studio.app/Contents/sdk/default/openharmony/native"}
LLVM="$NDK/llvm/bin"
T=x86_64-unknown-linux-ohos

export OHOS_NDK="$NDK"
export OHOS_SYSROOT="$NDK/sysroot"
export OHOS_CC="$LLVM/$T-clang"
export OHOS_CXX="$LLVM/$T-clang++"

export CC_x86_64_unknown_linux_ohos="$OHOS_CC"
export CXX_x86_64_unknown_linux_ohos="$OHOS_CXX"
export AR_x86_64_unknown_linux_ohos="$LLVM/llvm-ar"
export RANLIB_x86_64_unknown_linux_ohos="$LLVM/llvm-ranlib"
export NM_x86_64_unknown_linux_ohos="$LLVM/llvm-nm"
export STRIP_x86_64_unknown_linux_ohos="$LLVM/llvm-strip"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_OHOS_LINKER="$OHOS_CC"

# 供 configure 类脚本显式引用；不设置全局 CC（见上）
export CFLAGS_x86_64_unknown_linux_ohos="--sysroot=$NDK/sysroot"
export CXXFLAGS_x86_64_unknown_linux_ohos="--sysroot=$NDK/sysroot"

# bindgen 不会自己带上 sysroot，kcp-sys 之类依赖它的 crate 会报 'stdlib.h' file not found
export BINDGEN_EXTRA_CLANG_ARGS_x86_64_unknown_linux_ohos="--target=x86_64-linux-ohos --sysroot=$NDK/sysroot -I$NDK/sysroot/usr/include -I$NDK/sysroot/usr/include/x86_64-linux-ohos"

# ---- 预编译第三方静态库（tools/ohos_deps.sh 产出，装在 ~/kgd-deps）----
# 注意一律用「目标三元组前缀」的环境变量，避免宿主（macOS）构建脚本误用 musl 产物。
DEPS=${KGD_DEPS:-"$HOME/kgd-deps"}
if [ -d "$DEPS/openssl-ohos" ]; then
  export X86_64_UNKNOWN_LINUX_OHOS_OPENSSL_DIR="$DEPS/openssl-ohos"
  export X86_64_UNKNOWN_LINUX_OHOS_OPENSSL_STATIC=1
fi
if [ -d "$DEPS/sodium-ohos" ]; then
  # 0.2.7 的 build.rs 只认 SODIUM_LIB_DIR + 默认静态链接（SODIUM_SHARED 才动态）
  export SODIUM_LIB_DIR="$DEPS/sodium-ohos/lib"
fi
# magnum-opus 的 build.rs 只认 vcpkg 目录布局（installed/<arch>-<os>/{lib,include}），
# 它按 CARGO_CFG_TARGET_OS 拼目录名，ohos 的 target_os 是 linux → 目录必须是 x64-linux。
# 这里把 opus-ohos 摆成 vcpkg 的样子，避免再 patch 一个 git 依赖。
if [ -d "$DEPS/vcpkg-ohos/installed/x64-linux/lib" ]; then
  export VCPKG_ROOT="$DEPS/vcpkg-ohos"
fi

export PKG_CONFIG_ALLOW_CROSS_x86_64_unknown_linux_ohos=1
export PKG_CONFIG_SYSROOT_DIR_x86_64_unknown_linux_ohos=""
PKG_CONFIG_PATH_x86_64_unknown_linux_ohos="${PKG_CONFIG_PATH_x86_64_unknown_linux_ohos:-}"
for p in "$DEPS"/*-ohos/lib/pkgconfig; do
  [ -d "$p" ] && PKG_CONFIG_PATH_x86_64_unknown_linux_ohos="$p:$PKG_CONFIG_PATH_x86_64_unknown_linux_ohos"
done
export PKG_CONFIG_PATH_x86_64_unknown_linux_ohos
