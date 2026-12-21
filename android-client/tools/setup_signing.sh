#!/bin/bash
# 生成（或复用）KgdDesk 的本地自签名代码签名证书。
#
# 为什么需要：macOS 的 TCC 权限（屏幕录制 / 辅助功能 / 输入监控）是按代码签名
# 身份记住的。ad-hoc 签名（codesign --sign -）没有稳定身份，每次重新编译 CDHash
# 都变，系统就当成「另一个 App」，权限得重新授权。换成固定的自签名证书后，
# designated requirement 变成 `identifier "com.kgd.kgddesk" and certificate root
# = H"..."`，这句话跨版本不变，权限就能继承。
#
# 只需要执行一次；证书和私钥放在 ~/kgd-deps/signing/，重装系统或换机器时再跑。
set -euo pipefail

IDENTITY="KgdDesk Self Signed"
DIR="$HOME/kgd-deps/signing"
KEYCHAIN="$HOME/Library/Keychains/login.keychain-db"

export PATH="/usr/bin:/bin:/usr/sbin:/sbin"

if security find-identity -v -p codesigning 2>/dev/null | grep -q "$IDENTITY"; then
  echo "证书「$IDENTITY」已存在，无需重建。"
  security find-identity -v -p codesigning | grep "$IDENTITY"
  exit 0
fi

mkdir -p "$DIR"
cd "$DIR"

if [ ! -f cert.pem ] || [ ! -f key.pem ]; then
  cat > ext.cnf <<'EOF'
[ req ]
distinguished_name = dn
prompt = no
x509_extensions = v3
[ dn ]
CN = KgdDesk Self Signed
O = KgdDesk
[ v3 ]
basicConstraints = critical,CA:false
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,codeSigning
subjectKeyIdentifier = hash
EOF
  openssl req -x509 -newkey rsa:2048 -keyout key.pem -out cert.pem \
    -days 3650 -nodes -config ext.cnf
  openssl pkcs12 -export -out id.p12 -inkey key.pem -in cert.pem -passout pass:kgddesk
fi

security import id.p12 -k "$KEYCHAIN" -P kgddesk -T /usr/bin/codesign -T /usr/bin/security >/dev/null

echo "已导入证书：$IDENTITY"
echo "私钥/证书备份在：$DIR"
echo "现在 ./build_kgddesk.sh 会自动用这个证书签名。"
