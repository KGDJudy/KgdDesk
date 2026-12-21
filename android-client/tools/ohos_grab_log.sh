#!/bin/bash
# 一键抓取 KgdDesk 在 KaihongOS / OpenHarmony 上的启动日志。
#
# 用法：
#   ./tools/ohos_grab_log.sh              # 装当前 dist 包并抓日志
#   ./tools/ohos_grab_log.sh --no-install # 只重启应用并抓日志
#
# 产物：/tmp/kgddesk-ohos-<时间>.txt（已按关键词过滤，同时也存了一份全量）
set -u

REPO="$(cd "$(dirname "$0")/.." && pwd)"
HDC="${HDC:-/Applications/DevEco-Studio.app/Contents/sdk/default/openharmony/toolchains/hdc}"
BUNDLE="com.kgd.kgddesk"
ABILITY="EntryAbility"
HAP="$REPO/dist/KgdDesk-1.0.0-ohos-x64.hap"
STAMP="$(date +%Y%m%d-%H%M%S)"
OUT="/tmp/kgddesk-ohos-$STAMP.txt"
FULL="/tmp/kgddesk-ohos-full-$STAMP.txt"
INSTALL=1
[ "${1:-}" = "--no-install" ] && INSTALL=0

if [ ! -x "$HDC" ]; then
  echo "找不到 hdc: $HDC"
  echo "可以手动指定：HDC=/path/to/hdc $0"
  exit 1
fi

echo "== 当前设备"
"$HDC" list targets
TARGETS="$("$HDC" list targets 2>/dev/null | grep -v '^\[Empty\]' | grep -v '^$')"
if [ -z "$TARGETS" ]; then
  cat <<'TIP'
设备列表为空。请先在设备侧/DevEco 里确认已连接：
  - DevEco Studio 打开该工程后，右下角能看到设备；
  - 或在设备设置里开启「开发者选项 → USB 调试」；
  - 虚拟机场景一般是 hdc 端口转发，确认 VM 已启动。
TIP
  exit 1
fi

if [ "$INSTALL" = "1" ]; then
  echo "== 安装 $HAP"
  "$HDC" install -r "$HAP" || { echo "安装失败，先解决安装问题"; exit 1; }
fi

echo "== 清空日志缓冲区"
"$HDC" shell hilog -r >/dev/null 2>&1

echo "== 重新拉起应用"
"$HDC" shell aa force-stop "$BUNDLE" >/dev/null 2>&1
"$HDC" shell aa start -a "$ABILITY" -b "$BUNDLE"
sleep 10

echo "== 拉取日志"
"$HDC" shell hilog -x > "$FULL" 2>/dev/null

# 关键行：崩溃、加载失败、Flutter 引擎、我们自己的日志
grep -iE "kgddesk|flutter|librustdesk|libc\+\+|dlopen|cannot locate|undefined symbol|Failed to load|CppCrash|appfreeze|SIGSEGV|SIGABRT|Fatal|Error" "$FULL" \
  | grep -viE "hilog.*(debug)" | tail -200 > "$OUT"

echo
echo "== 过滤后的关键日志（也存到 $OUT）"
echo "------------------------------------------------------------"
cat "$OUT"
echo "------------------------------------------------------------"
echo "全量日志: $FULL"
