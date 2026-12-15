#!/bin/bash
# KgdDesk macOS 一键打包脚本
#
# 版本号规则（三段式 MAJOR.MINOR.PATCH）：
#   首次编译            1.0.0   -> 对外显示 1.0
#   小版本修复（默认）   1.1.1 / 1.1.2 / 1.1.3 ...  每次 +1 patch
#   大版本更新 --major   1.1.x -> 2.0.0（显示 2.0），之后 2.0.1 / 2.0.2 ...
#   中版本更新 --minor   1.1.x -> 1.2.0（显示 1.2）
#
# 当前版本记录在仓库根目录的 VERSION 文件里，编译号记录在 BUILD_NUMBER 里。
#
# 用法:
#   ./build_kgddesk.sh            编译并把 patch 号 +1
#   ./build_kgddesk.sh --minor    编译并把 minor 号 +1
#   ./build_kgddesk.sh --major    编译并把 major 号 +1
#   ./build_kgddesk.sh --no-bump  编译但沿用当前版本号（调试用）
set -euo pipefail

ROOT="/Volumes/Mac Data/编译/rustdesk"
APP_NAME="KgdDesk"
DIST="$ROOT/dist"
VERSION_FILE="$ROOT/VERSION"
BUILD_NUMBER_FILE="$ROOT/BUILD_NUMBER"
SIGN_IDENTITY="KgdDesk Self Signed"

BUMP="patch"
PACK_ONLY=0
case "${1:-}" in
  --no-bump) BUMP="none" ;;
  --minor)   BUMP="minor" ;;
  --major)   BUMP="major" ;;
  # 只重新打包（Rust 已经编译过、版本文件也已经是目标版本时用），
  # 跳过改写版本号和 cargo build，省掉十几分钟。
  --pack-only) BUMP="none"; PACK_ONLY=1 ;;
  "")        BUMP="patch" ;;
  *)
    echo "未知参数: $1" >&2
    exit 2
    ;;
esac

# ---------- 版本号 ----------
CURRENT="0.0.0"
if [ -f "$VERSION_FILE" ]; then
  CURRENT=$(tr -d '[:space:]' < "$VERSION_FILE")
fi
# 兼容旧的两位版本（1.1 -> 1.1.0）
MAJOR="${CURRENT%%.*}"
REST="${CURRENT#*.}"
if [ "$REST" = "$CURRENT" ]; then REST="0"; fi
MINOR="${REST%%.*}"
if [ "$REST" = "$MINOR" ]; then PATCH="0"; else PATCH="${REST#*.}"; fi
MAJOR=${MAJOR:-0}; MINOR=${MINOR:-0}; PATCH=${PATCH:-0}

case "$BUMP" in
  patch) PATCH=$((PATCH + 1)) ;;
  minor) MINOR=$((MINOR + 1)); PATCH=0 ;;
  major) MAJOR=$((MAJOR + 1)); MINOR=0; PATCH=0 ;;
  none)  ;;
esac

SEMVER="${MAJOR}.${MINOR}.${PATCH}"
# 对外展示：1.1.0 -> 1.1，1.1.1 -> 1.1.1
if [ "$PATCH" = "0" ]; then VERSION="${MAJOR}.${MINOR}"; else VERSION="$SEMVER"; fi

if [ -f "$BUILD_NUMBER_FILE" ]; then
  BUILD_NUMBER=$(( $(tr -d '[:space:]' < "$BUILD_NUMBER_FILE") + 1 ))
else
  BUILD_NUMBER=1
fi

echo "==> 版本: ${VERSION}（Cargo ${SEMVER}，编译号 ${BUILD_NUMBER}）"

export PATH="/Users/wujiaquan/.cargo/bin:/Users/wujiaquan/tools/flutter/bin:$HOME/tools/ruby/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export HOME="${HOME:-/Users/wujiaquan}"
export TMPDIR=/tmp/kgdtmp
export VCPKG_ROOT="$ROOT/vcpkg"
export VCPKG_DEFAULT_TRIPLET=x64-osx
export SODIUM_LIB_DIR="$HOME/kgd-deps/sodium/lib"
export MACOSX_DEPLOYMENT_TARGET=10.14
export DYLD_FALLBACK_LIBRARY_PATH="/Applications/Xcode.app/Contents/Developer/Toolchains/XcodeDefault.xctoolchain/usr/lib"

mkdir -p "$TMPDIR" "$DIST"
cd "$ROOT"

echo "==> 0/5 应用版本号"
if [ "$PACK_ONLY" = "1" ] && [ "$SEMVER" != "0.0.0" ]; then
  echo "    (--pack-only：沿用已编译进去的版本 ${SEMVER}，跳过改写版本文件)"
else
python3 - "$ROOT/Cargo.toml" "$ROOT/flutter/pubspec.yaml" "$ROOT/src/version.rs" \
  "$SEMVER" "$BUILD_NUMBER" <<'PY'
import sys, re, datetime
cargo, pubspec, version_rs, semver, build = sys.argv[1:6]
with open(cargo) as f:
    text = f.read()
text = re.sub(r'(?m)^version\s*=\s*"[^"]*"', 'version = "%s"' % semver, text, count=1)
with open(cargo, 'w') as f:
    f.write(text)
with open(pubspec) as f:
    text = f.read()
text = re.sub(r'(?m)^version:.*$', 'version: %s+%s' % (semver, build), text, count=1)
with open(pubspec, 'w') as f:
    f.write(text)
now = datetime.datetime.now().strftime('%Y-%m-%d %H:%M')
with open(version_rs, 'w') as f:
    f.write('pub const VERSION: &str = "%s";\n' % semver)
    f.write('#[allow(dead_code)]\n')
    f.write('pub const BUILD_DATE: &str = "%s";\n' % now)
PY
fi

echo "==> 1/5 编译 Rust 核心（flutter + hwcodec + screencapturekit，硬件 H264/H265 编解码 / 系统声音回环）"
if [ "$PACK_ONLY" = "1" ]; then
  echo "    (--pack-only：跳过 cargo build，直接使用 target/release 现有产物)"
else
  # screencapturekit：macOS 被控端用 ScreenCaptureKit 抓「系统声音」。
  # 不加这个特性时 cpal 只能拿到默认输入设备 = 麦克风，对端听到的是房间噪音
  # （用户反馈的「声音有杂音」），而且系统提示音/音乐根本传不过去。
  cargo build --release --features flutter,hwcodec,screencapturekit
fi

echo "==> 2/5 打包 Flutter macOS 应用"
cp -f target/release/liblibrustdesk.dylib target/release/librustdesk.dylib
cd flutter
# 上一轮复制进 app 的 service 还没签名就被 Xcode 的 CodeSign 阶段校验到，
# 会直接 BUILD FAILED（code object is not signed at all）。先移除，打包完再放回去。
rm -f "build/macos/Build/Products/Release/$APP_NAME.app/Contents/MacOS/service"
FLUTTER_XCODE_ARCHS=x86_64 FLUTTER_XCODE_ONLY_ACTIVE_ARCH=YES flutter build macos --release
cd "$ROOT"

APP="$ROOT/flutter/build/macos/Build/Products/Release/$APP_NAME.app"
echo "==> 3/5 补齐 service 并签名"
cp -f target/release/service "$APP/Contents/MacOS/"

# 用固定的自签名证书，保证 designated requirement 稳定（identifier + 证书根哈希）。
# 这样系统 TCC 权限（屏幕录制 / 辅助功能 / 输入监控）在覆盖安装后能继承，
# 不会每换一个版本都要重新授权。证书不存在时退回 ad-hoc，但那样权限会丢。
# 注意：证书是本地自签的，`security find-identity -v` 会认为「不受信任」而不列出，
# 所以这里用 find-certificate 判断是否存在。
if security find-certificate -c "$SIGN_IDENTITY" >/dev/null 2>&1; then
  codesign --force --sign "$SIGN_IDENTITY" "$APP/Contents/MacOS/service"
  codesign --force --deep --sign "$SIGN_IDENTITY" "$APP"
  echo "    signed with: $SIGN_IDENTITY (permissions survive upgrades)"
else
  echo "    WARNING: signing identity not found, falling back to ad-hoc (permissions will be lost on upgrade)"
  echo "    run tools/setup_signing.sh once to create it"
  codesign --force --deep --sign - "$APP"
fi
codesign --verify "$APP" && echo "    signature verified"

echo "==> 4/5 生成 DMG 安装包"
STAGE=$(mktemp -d /tmp/kgd_dmg.XXXXXX)
mkdir -p "$STAGE/$APP_NAME"
cp -R "$APP" "$STAGE/$APP_NAME/"
ln -s /Applications "$STAGE/$APP_NAME/Applications"
DMG="$DIST/${APP_NAME}-${VERSION}-macos-x64.dmg"
rm -f "$DMG"
hdiutil create -volname "$APP_NAME" -srcfolder "$STAGE/$APP_NAME" -ov -format UDZO "$DMG" >/dev/null
rm -rf "$STAGE"

echo "==> 5/5 记录版本"
echo "$VERSION" > "$VERSION_FILE"
echo "$BUILD_NUMBER" > "$BUILD_NUMBER_FILE"
printf '%s\t%s\t%s\t%s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$VERSION" "$BUILD_NUMBER" "$(basename "$DMG")" >> "$DIST/build-history.tsv"

echo
echo "完成："
echo "  版本: $VERSION"
echo "  App : $APP"
echo "  DMG : $DMG"
