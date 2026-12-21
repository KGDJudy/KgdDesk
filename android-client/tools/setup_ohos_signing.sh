#!/bin/bash
# 生成 KgdDesk 的 OpenHarmony 本地签名材料（一次性），并输出 build-profile.json5 需要的配置。
#
# 为什么自签：KaihongOS/OpenHarmony 设备默认只装「有签名」的 HAP。DevEco Studio 的
# 「Automatically generate signature」需要登录华为账号；这里改用 OpenHarmony SDK 自带的
# 根证书（OpenHarmony.p12 / OpenHarmonyProfileRelease.pem）走标准本地签名链路，
# 完全离线、可重复构建。
#
# 产物（默认 ~/kgd-deps/ohos-signing/）：
#   kgddesk.p12   应用私钥 + 证书
#   kgddesk.cer   应用证书
#   kgddesk.p7b   已签名的 profile（绑定 bundleName）
set -euo pipefail

SIGN_DIR="${KGD_OHOS_SIGN_DIR:-$HOME/kgd-deps/ohos-signing}"
BUNDLE="${KGD_BUNDLE_NAME:-com.kgd.kgddesk}"
TOOLS="/Applications/DevEco-Studio.app/Contents/sdk/default/openharmony/toolchains/lib"
SIGN_TOOL="$TOOLS/hap-sign-tool.jar"
ROOT_P12="$TOOLS/OpenHarmony.p12"
PROFILE_PEM="$TOOLS/OpenHarmonyProfileRelease.pem"
PROFILE_TPL="$TOOLS/UnsgnedReleasedProfileTemplate.json"

ALIAS="kgddesk"
STORE_PWD="9f3c1a7d5b2e4806c9d1f3a5b7e9c1d3f5a7b9c1d3e5f7a9b1c3d5e7f9a1b3c5"
# hvigor 要求这两个口令长度 >= 32（DevEco 存的是密文），所以用一个 64 位定值
KEY_PWD="9f3c1a7d5b2e4806c9d1f3a5b7e9c1d3f5a7b9c1d3e5f7a9b1c3d5e7f9a1b3c5"
ROOT_PWD="123456"   # OpenHarmony.p12 的公开口令
ROOT_APP_CA_ALIAS="openharmony application ca"
ROOT_PROFILE_ALIAS="openharmony application profile release"

JAVA_HOME="${JAVA_HOME:-$(/usr/libexec/java_home -v 21 2>/dev/null || /usr/libexec/java_home)}"
JAVA="$JAVA_HOME/bin/java"

for f in "$SIGN_TOOL" "$ROOT_P12" "$PROFILE_PEM" "$PROFILE_TPL"; do
  [ -f "$f" ] || { echo "缺少签名素材: $f"; exit 1; }
done

mkdir -p "$SIGN_DIR"
cd "$SIGN_DIR"

sign() { "$JAVA" -jar "$SIGN_TOOL" "$@" >/dev/null 2>&1; }

if [ ! -f kgddesk.p12 ]; then
  echo "== 生成应用密钥对"
  sign generate-keypair \
    -keyAlias "$ALIAS" -keyAlg ECC -keySize NIST-P-256 \
    -keystoreFile "$SIGN_DIR/kgddesk.p12" \
    -keyPwd "$KEY_PWD" -keystorePwd "$STORE_PWD"
else
  echo "== 复用已有应用密钥对 kgddesk.p12"
fi

if [ ! -f kgddesk.csr ]; then
  echo "== 生成 CSR"
  sign generate-csr \
    -keyAlias "$ALIAS" -keyPwd "$KEY_PWD" \
    -subject "C=CN,O=KgdDesk,OU=KgdDesk,CN=KgdDesk" \
    -signAlg SHA256withECDSA \
    -keystoreFile "$SIGN_DIR/kgddesk.p12" -keystorePwd "$STORE_PWD" \
    -outFile "$SIGN_DIR/kgddesk.csr"
fi

# 从 OpenHarmony.p12 里导出根 CA / 子 CA 证书，generate-app-cert 需要 .cer 文件
if [ ! -f rootCA.cer ] || [ ! -f subCA.cer ]; then
  echo "== 导出 OpenHarmony 根/子 CA 证书"
  "$JAVA_HOME/bin/keytool" -exportcert -rfc -alias "openharmony application root ca" \
    -keystore "$ROOT_P12" -storepass "$ROOT_PWD" -storetype PKCS12 \
    -file "$SIGN_DIR/rootCA.cer" >/dev/null
  "$JAVA_HOME/bin/keytool" -exportcert -rfc -alias "openharmony application ca" \
    -keystore "$ROOT_P12" -storepass "$ROOT_PWD" -storetype PKCS12 \
    -file "$SIGN_DIR/subCA.cer" >/dev/null
fi

if [ ! -f kgddesk.cer ]; then
  echo "== 用 OpenHarmony 根证书签发应用证书"
  sign generate-app-cert \
    -keyAlias "$ALIAS" -keyPwd "$KEY_PWD" \
    -subject "C=CN,O=KgdDesk,OU=KgdDesk,CN=KgdDesk" \
    -issuer "C=CN,O=OpenHarmony,OU=OpenHarmony Team,CN=OpenHarmony Application CA" \
    -issuerKeyAlias "$ROOT_APP_CA_ALIAS" -issuerKeyPwd "$ROOT_PWD" \
    -issuerKeystoreFile "$ROOT_P12" -issuerKeystorePwd "$ROOT_PWD" \
    -keystoreFile "$SIGN_DIR/kgddesk.p12" -keystorePwd "$STORE_PWD" \
    -signAlg SHA256withECDSA -validity 3650 \
    -outForm certChain \
    -rootCaCertFile "$SIGN_DIR/rootCA.cer" \
    -subCaCertFile "$SIGN_DIR/subCA.cer" \
    -outFile "$SIGN_DIR/kgddesk.cer"
else
  echo "== 复用已有应用证书 kgddesk.cer"
fi

# 应用等级：system_basic 才能申请 ohos.permission.CONTROL_DEVICE（输入注入）。
# 若目标设备拒绝 system_basic 应用（非系统镜像），可 KGD_OHOS_APL=normal 退回普通等级，
# 此时被控端的键鼠注入不可用，但主控端功能不受影响。
APL="${KGD_OHOS_APL:-system_basic}"
# 需要 ACL 放行的受控权限（system_basic 及以上、且 aclEnabled 的权限）
ALLOWED_ACLS="${KGD_OHOS_ALLOWED_ACLS-ohos.permission.CONTROL_DEVICE}"

echo "== 生成并签名 profile (bundleName=${BUNDLE}, apl=${APL})"
python3 - "$PROFILE_TPL" "$SIGN_DIR/kgddesk-profile.json" "$BUNDLE" \
         "$SIGN_DIR/kgddesk.cer" "$APL" "$ALLOWED_ACLS" <<'PY'
import json, re, sys
tpl, out, bundle, certfile, apl, acls = sys.argv[1:7]
d = json.load(open(tpl))

# bundle-name 在模板根节点与 bundle-info 里各有一份，两处都要改
d["bundle-name"] = bundle
bi = d.setdefault("bundle-info", {})
bi["bundle-name"] = bundle
bi["apl"] = apl

# 模板里的 distribution-certificate 是示例证书（OpenHarmony Application Release），
# 必须换成真实的应用签名证书叶子，否则设备侧会判定「profile 与证书不匹配」。
pem = open(certfile).read()
blocks = re.findall(r"-----BEGIN CERTIFICATE-----.*?-----END CERTIFICATE-----", pem, re.S)
if blocks:
    bi["distribution-certificate"] = blocks[0].strip() + "\n"

# 模板有效期是 2020-07-16 ~ 2023-07-16，早已过期，会导致安装被拒
d["validity"] = {"not-before": 1577808000, "not-after": 2524607999}  # 2020-01-01 ~ 2050-01-01
d["type"] = "release"
d.setdefault("issuer", "KgdDesk")
d.setdefault("subject", "KgdDesk")

# ACL 放行（空串会被密钥库拒绝）
d["acls"] = {"allowed-acls": [a for a in acls.split(",") if a]}
d.setdefault("permissions", {})["restricted-permissions"] = []

json.dump(d, open(out, "w"), ensure_ascii=False, indent=2)
print("  写入", out, "| acl:", d["acls"]["allowed-acls"])
PY

sign sign-profile \
  -mode localSign \
  -keyAlias "$ROOT_PROFILE_ALIAS" -keyPwd "$ROOT_PWD" \
  -profileCertFile "$PROFILE_PEM" \
  -inFile "$SIGN_DIR/kgddesk-profile.json" \
  -keystoreFile "$ROOT_P12" -keystorePwd "$ROOT_PWD" \
  -signAlg SHA256withECDSA \
  -outFile "$SIGN_DIR/kgddesk.p7b"

echo "== 签名材料就绪: $SIGN_DIR"
ls -1 "$SIGN_DIR"
