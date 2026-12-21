#!/usr/bin/env python3
"""把本地自签名配置写进鸿蒙工程的 build-profile.json5。

用法: patch_ohos_build_profile.py <ohos工程目录> <签名材料目录>

KaihongOS / OpenHarmony 只安装带签名的 HAP。这里写入的是 tools/setup_ohos_signing.sh
用 OpenHarmony SDK 自带根证书生成的本地签名材料，离线、可重复。
"""

import json
import pathlib
import re
import sys

root = pathlib.Path(sys.argv[1])
sign = pathlib.Path(sys.argv[2])
profile = root / "build-profile.json5"

text = profile.read_text()

signing = {
    "name": "default",
    "type": "OpenHarmony",
    "material": {
        "certpath": f"{sign}/kgddesk.cer",
        "storePassword": "9f3c1a7d5b2e4806c9d1f3a5b7e9c1d3f5a7b9c1d3e5f7a9b1c3d5e7f9a1b3c5",
        "keyAlias": "kgddesk",
        "keyPassword": "9f3c1a7d5b2e4806c9d1f3a5b7e9c1d3f5a7b9c1d3e5f7a9b1c3d5e7f9a1b3c5",
        "profile": f"{sign}/kgddesk.p7b",
        "signAlg": "SHA256withECDSA",
        "storeFile": f"{sign}/kgddesk.p12",
    },
}

cfg = json.dumps([signing], ensure_ascii=False, indent=6)
# 与文件的 2 空格缩进对齐
cfg = cfg.replace("\n", "\n  ")

# 注意：这里只声明 signingConfigs，**不**在 product 上引用它。
# 原因：hvigor 的 SignHap 任务会用 DevEco 私有方案解密口令（需要工程里的
# `material/fd|ac|ce` 密钥材料），命令行无法复现。所以让 hvigor 产出未签名 HAP，
# 构建脚本末尾再用 hap-sign-tool 自己签名。
# 而 flutter 工具只检查 signingConfigs 非空，这一步能过就够了。
text, n = re.subn(
    r'"signingConfigs":\s*\[[\s\S]*?\n  \],',
    f'"signingConfigs": {cfg},',
    text,
    count=1,
)
if n == 0:
    text, n = re.subn(
        r'"signingConfigs":\s*\[\s*\],',
        f'"signingConfigs": {cfg},',
        text,
        count=1,
    )
if n == 0:
    sys.exit("未找到 signingConfigs 字段，无法写入签名配置")

profile.write_text(text)
print(f"  签名配置已写入 {profile}")
