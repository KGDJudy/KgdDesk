#!/usr/bin/env bash
#
# 构建 iPadOS 安装包（TrollStore 侧载用）。
#
#   ./tools/build_ipa.sh                    # 默认 VERSION=1.0 BUILD=1
#   VERSION=1.1 BUILD=3 ./tools/build_ipa.sh
#
# 三步：flutter build ipa --no-codesign  →  逐 framework ad-hoc 签名  →  打 Payload zip。
#
# 为什么必须签名：--no-codesign 产出的 .app 里主二进制和所有 plugin framework 都没有
# 代码签名。iOS 15+ 的 dyld 在加载嵌入 framework 前会向 amfid 校验签名，未签名直接
# SIGKILL —— 表现就是「装了能点，点开就退回桌面」。TrollStore 的 ldid 只覆盖主二进制，
# 不保证递归签 framework，所以这里自己把每一个都签成 ad-hoc。
#
# ad-hoc 签名（codesign -s -）不需要证书，在 TrollStore 的 CoreTrust 环境下有效。
# 注意 macOS 的 codesign 会顺带写入 com.apple.provenance 扩展属性，打包用 -X 排除。

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="${VERSION:-1.0}"
BUILD="${BUILD:-1}"
OUT="${OUT:-$ROOT/dist/KgdDesk-${VERSION}-ipados16-trollstore.ipa}"

echo "==> 1/4 flutter build ipa (VERSION=$VERSION BUILD=$BUILD)"
cd "$ROOT/flutter"
flutter build ipa --release --no-codesign \
  --build-name="$VERSION" --build-number="$BUILD"

APP="$ROOT/flutter/build/ios/archive/Runner.xcarchive/Products/Applications/Runner.app"
[ -d "$APP" ] || { echo "archive 不存在: $APP" >&2; exit 1; }

echo "==> 2/4 组装 Payload"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK/Payload"
cp -R "$APP" "$WORK/Payload/KgdDesk.app"

# Flutter 会把 --build-name=1.0 规整成 1.0.0，这里写回字面值。
cd "$WORK/Payload/KgdDesk.app"
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $VERSION" Info.plist
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $BUILD" Info.plist

echo "==> 3/4 ad-hoc 签名"
cd "$WORK/Payload"
for fw in KgdDesk.app/Frameworks/*.framework; do
  codesign -f -s - "$fw"
done
codesign -f -s - KgdDesk.app
codesign --verify --deep --strict KgdDesk.app

echo "==> 4/4 打包"
cd "$WORK"
zip -qryX out.ipa Payload
mkdir -p "$(dirname "$OUT")"
cp out.ipa "$OUT"

echo
echo "产物: $OUT"
ls -lh "$OUT"
shasum -a 256 "$OUT"
