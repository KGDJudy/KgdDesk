#!/bin/bash
# 给 pub 缓存里的第三方包补 `default:` 分支。
#
# 为什么需要：Flutter-OHOS 的 SDK 给 `TargetPlatform` 增加了 `ohos` 取值，
# 于是若干包里的穷尽 switch 变成「非穷尽」而报编译错误。这里统一补 `default:` 分支
# ——用 `default:` 而不是 `case TargetPlatform.ohos:`，是因为桌面端（macOS）用的是
# 官方 Flutter，没有 ohos 这个枚举值，写具名 case 会让桌面端编不过。
#
# 幂等：可重复执行，已修补过的会被跳过。
set -euo pipefail

PUBC="${PUB_CACHE:-$HOME/.pub-cache}/hosted/pub.dev"

patch_one() {
  local file="$1"
  python3 - "$file" "$2" "$3" <<'PY'
import sys
path, old, new = sys.argv[1], sys.argv[2], sys.argv[3]
try:
    s = open(path).read()
except FileNotFoundError:
    print("  - 跳过（不存在）: " + path)
    sys.exit(0)
if old in s:
    open(path, "w").write(s.replace(old, new, 1))
    print("  + 已修补: " + path.split("/")[-1] + "  <- " + old.strip().splitlines()[-1].strip()[:48])
elif new in s:
    print("  = 已是目标状态: " + path.split("/")[-1])
else:
    print("  ! 未匹配: " + path)
    sys.exit(1)
PY
}

echo "== 修补 pub 缓存的 TargetPlatform.ohos 兼容"
echo "   缓存目录: $PUBC"

# 1) settings_ui: detectPlatform 缺 return
patch_one "$PUBC/settings_ui-2.0.2/lib/src/utils/platform_utils.dart" \
'      case TargetPlatform.windows:
        return DevicePlatform.windows;
    }' \
'      case TargetPlatform.windows:
        return DevicePlatform.windows;
      default:
        // RustDesk: 兼容 Flutter-OHOS 等新增平台
        return DevicePlatform.device;
    }'

# 2) xterm: 默认快捷键
patch_one "$PUBC/xterm-4.0.0/lib/src/ui/shortcut/shortcuts.dart" \
'    case TargetPlatform.iOS:
    case TargetPlatform.macOS:
      return _defaultAppleShortcuts;
  }' \
'    case TargetPlatform.iOS:
    case TargetPlatform.macOS:
      return _defaultAppleShortcuts;
    default:
      // RustDesk: 兼容 Flutter-OHOS 等新增平台
      return _defaultShortcuts;
  }'

# 3) flex_color_picker: 控制键标签
patch_one "$PUBC/flex_color_picker-3.6.0/lib/src/functions/picker_functions.dart" \
'    case TargetPlatform.macOS:
      return '"'"' (CMD-$key)'"'"';
  }' \
'    case TargetPlatform.macOS:
      return '"'"' (CMD-$key)'"'"';
    default:
      // RustDesk: 兼容 Flutter-OHOS 等新增平台
      return '"'"' (CTRL-$key)'"'"';
  }'

# 4) flex_color_picker: isDesktop 判定
patch_one "$PUBC/flex_color_picker-3.6.0/lib/src/functions/picker_functions.dart" \
'    case TargetPlatform.linux:
    case TargetPlatform.windows:
    case TargetPlatform.macOS:
      return true;
  }
}' \
'    case TargetPlatform.linux:
    case TargetPlatform.windows:
    case TargetPlatform.macOS:
      return true;
    default:
      // RustDesk: 兼容 Flutter-OHOS 等新增平台
      return true;
  }
}'
