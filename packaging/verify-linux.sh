#!/usr/bin/env bash
# Validate TuneUnseal Linux artifacts (.deb / .tar.gz) in dist/.
# Usage: packaging/verify-linux.sh [--install]
#   --install  also install the .deb with apt-get/dpkg on the current host (root/sudo)
#              and remove it again after checking `tuneunseal --version`.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
DIST_DIR="$REPO_ROOT/dist"

INSTALL=0
die() {
    echo "错误：$*" >&2
    exit 1
}

while [ $# -gt 0 ]; do
    case "$1" in
        --install)
            INSTALL=1
            shift
            ;;
        -h|--help)
            echo "用法：packaging/verify-linux.sh [--install]"
            exit 0
            ;;
        *)
            die "未知参数：$1"
            ;;
    esac
done

[ "$(uname -s)" = "Linux" ] || die "packaging/verify-linux.sh 只能在 Linux 上运行（当前系统：$(uname -s)）"
command -v dpkg-deb >/dev/null 2>&1 || die "缺少 dpkg-deb"

VERSION="$("$SCRIPT_DIR/check-version.sh" --root "$REPO_ROOT" --print-version-only)"
[ -n "$VERSION" ] || die "无法读取 workspace 版本号"
case "$VERSION" in
    *-*)
        PRERELEASE_PART="${VERSION#*-}"
        PRERELEASE_PART="${PRERELEASE_PART//-/.}"
        DEB_VERSION="${VERSION%%-*}~$PRERELEASE_PART"
        ;;
    *)
        DEB_VERSION="$VERSION"
        ;;
esac

DEB_NAME="TuneUnseal-$VERSION-linux-x86_64.deb"
TAR_NAME="TuneUnseal-$VERSION-linux-x86_64.tar.gz"
DEB_PATH="$DIST_DIR/$DEB_NAME"
TAR_PATH="$DIST_DIR/$TAR_NAME"
SUMS_PATH="$DIST_DIR/SHA256SUMS-linux.txt"
[ -f "$DEB_PATH" ] || die "未找到 .deb：${DEB_PATH}（请先运行 packaging/build-linux.sh）"
[ -f "$TAR_PATH" ] || die "未找到 .tar.gz：${TAR_PATH}（请先运行 packaging/build-linux.sh）"
[ -f "$SUMS_PATH" ] || die "未找到校验和文件：$SUMS_PATH"

echo "== 版本：$VERSION =="
echo "== 校验 SHA256SUMS-linux.txt =="
(cd "$DIST_DIR" && sha256sum -c "$SUMS_PATH")

echo "== dpkg-deb --info =="
dpkg-deb --info "$DEB_PATH"

field() {
    dpkg-deb --field "$DEB_PATH" "$1"
}
[ "$(field Package)" = "tuneunseal" ] || die ".deb Package 字段错误：$(field Package)"
[ "$(field Version)" = "$DEB_VERSION" ] || die ".deb Version 字段错误：$(field Version)（期望 ${DEB_VERSION}；workspace 版本 ${VERSION}）"
[ "$(field Architecture)" = "amd64" ] || die ".deb Architecture 字段错误：$(field Architecture)"
[ -n "$(field Maintainer)" ] || die ".deb 缺少 Maintainer"
[ -n "$(field Section)" ] || die ".deb 缺少 Section"
[ -n "$(field Description)" ] || die ".deb 缺少 Description"
[ -n "$(field Installed-Size)" ] || die ".deb 缺少 Installed-Size"
DEPENDS="$(field Depends)"
[ -n "$DEPENDS" ] || die ".deb 缺少 Depends"
echo "Depends: $DEPENDS"

echo "== dpkg-deb --contents =="
CONTENTS="$(dpkg-deb --contents "$DEB_PATH")"
printf '%s\n' "$CONTENTS"
LEGAL_FILES="LICENSE NOTICE THIRD_PARTY_NOTICES.md PRIVACY.md TERMS.md COPYRIGHT.md TAKEDOWN.md SECURITY.md"
SBOM_NAME="tuneunseal-sbom-$VERSION.cdx.json"
for required in \
    "./usr/bin/tuneunseal" \
    "./usr/share/applications/tuneunseal.desktop" \
    "./usr/share/icons/hicolor/256x256/apps/tuneunseal.png" \
    "./usr/share/doc/tuneunseal/README.md" \
    "./usr/share/doc/tuneunseal/LICENSE" \
    "./usr/share/doc/tuneunseal/NOTICE" \
    "./usr/share/doc/tuneunseal/THIRD_PARTY_NOTICES.md" \
    "./usr/share/doc/tuneunseal/PRIVACY.md" \
    "./usr/share/doc/tuneunseal/TERMS.md" \
    "./usr/share/doc/tuneunseal/COPYRIGHT.md" \
    "./usr/share/doc/tuneunseal/TAKEDOWN.md" \
    "./usr/share/doc/tuneunseal/SECURITY.md" \
    "./usr/share/doc/tuneunseal/${SBOM_NAME}" \
    "./usr/share/doc/tuneunseal/copyright"; do
    printf '%s\n' "$CONTENTS" | grep -Fq " $required" || die ".deb 缺少条目：$required"
done
printf '%s\n' "$CONTENTS" | grep -E '^-rwxr-xr-x .* \./usr/bin/tuneunseal$' >/dev/null \
    || die ".deb 中 /usr/bin/tuneunseal 缺少可执行权限"

TMP_DIR="$(mktemp -d)"
cleanup() {
    rm -rf "$TMP_DIR"
}
trap cleanup EXIT

echo "== 解包 .deb 并校验 =="
dpkg-deb -x "$DEB_PATH" "$TMP_DIR/deb"
BIN="$TMP_DIR/deb/usr/bin/tuneunseal"
[ -x "$BIN" ] || die ".deb 解包后的二进制不可执行：$BIN"
VERSION_OUT="$("$BIN" --version | tr -d '\r')"
[ "$VERSION_OUT" = "tuneunseal $VERSION" ] || die ".deb 二进制 --version 输出错误：$VERSION_OUT"
echo "deb tuneunseal --version -> $VERSION_OUT"

DOC_DIR="$TMP_DIR/deb/usr/share/doc/tuneunseal"
for legal in $LEGAL_FILES copyright "$SBOM_NAME"; do
    [ -s "$DOC_DIR/$legal" ] || die ".deb 解包后缺少或空文件：/usr/share/doc/tuneunseal/${legal}"
done
grep -Fq 'LicenseRef-NCL-1.0' "$DOC_DIR/LICENSE" || die ".deb 的 LICENSE 缺少 LicenseRef-NCL-1.0 标识"
grep -Fq 'NO CLAUDE License 1.0 (NCL-1.0)' "$DOC_DIR/NOTICE" || die ".deb 的 NOTICE 缺少 NCL-1.0 声明"
grep -Fq 'MPL-2.0' "$DOC_DIR/THIRD_PARTY_NOTICES.md" || die ".deb 的 THIRD_PARTY_NOTICES.md 缺少 MPL-2.0 声明"
for legal in PRIVACY.md TERMS.md COPYRIGHT.md; do
    grep -Fq '与各音乐平台无任何关联、未获授权或认可' "$DOC_DIR/$legal" || die ".deb 的 ${legal} 缺少平台免责声明"
done
grep -Fq '投诉' "$DOC_DIR/TAKEDOWN.md" || die ".deb 的 TAKEDOWN.md 缺少投诉指引"
grep -Fq '密钥' "$DOC_DIR/SECURITY.md" || die ".deb 的 SECURITY.md 缺少密钥管理说明"
grep -Fq '"bomFormat": "CycloneDX"' "$DOC_DIR/$SBOM_NAME" || die ".deb 的 SBOM 不是 CycloneDX 格式"
grep -Fq 'THIRD_PARTY_NOTICES.md' "$DOC_DIR/copyright" || die ".deb 的 copyright 未指向 THIRD_PARTY_NOTICES.md"
grep -Fq 'LicenseRef-NCL-1.0' "$DOC_DIR/copyright" || die ".deb 的 copyright 未标注 LicenseRef-NCL-1.0"

if command -v ldd >/dev/null 2>&1; then
    LDD_OUT="$(ldd "$BIN" 2>&1 || true)"
    printf '%s\n' "$LDD_OUT"
    if printf '%s\n' "$LDD_OUT" | grep -q "not found"; then
        die "ldd 报告存在缺失的共享库"
    fi
fi

DESKTOP="$TMP_DIR/deb/usr/share/applications/tuneunseal.desktop"
validate_desktop() {
    local desktop_file="$1"
    grep -Fq 'Type=Application' "$desktop_file" || die ".desktop 缺少 Type=Application"
    grep -Fq 'Name=TuneUnseal' "$desktop_file" || die ".desktop 缺少 Name=TuneUnseal"
    grep -Fq 'Exec=tuneunseal %U' "$desktop_file" || die ".desktop 缺少 Exec=tuneunseal %U"
    grep -Fq 'Icon=tuneunseal' "$desktop_file" || die ".desktop 缺少 Icon=tuneunseal"
    grep -Fq 'Terminal=false' "$desktop_file" || die ".desktop 缺少 Terminal=false"
    grep -Fq 'Categories=AudioVideo;Audio;Player;' "$desktop_file" || die ".desktop Categories 不符合约定"
    grep -Fq 'StartupWMClass=tuneunseal' "$desktop_file" || die ".desktop 缺少 StartupWMClass=tuneunseal"
    grep -Eq '^Comment(\[[^]]+\])?=' "$desktop_file" || die ".desktop 缺少 Comment"
    if command -v desktop-file-validate >/dev/null 2>&1; then
        desktop-file-validate "$desktop_file"
        echo "desktop-file-validate 通过：$desktop_file"
    else
        echo "未安装 desktop-file-validate，已做字段静态检查：$desktop_file"
    fi
}
validate_desktop "$DESKTOP"

echo "== 校验 .tar.gz =="
LISTING="$(tar -tzf "$TAR_PATH")"
printf '%s\n' "$LISTING"
TAR_TOP="TuneUnseal-$VERSION"
printf '%s\n' "$LISTING" | awk -v top="$TAR_TOP" 'index($0, top "/") != 1 && $0 != top && $0 != top "/" { exit 1 }' \
    || die ".tar.gz 顶层目录不是 $TAR_TOP/"
for required in \
    "$TAR_TOP/tuneunseal" \
    "$TAR_TOP/README.md" \
    "$TAR_TOP/LICENSE" \
    "$TAR_TOP/NOTICE" \
    "$TAR_TOP/THIRD_PARTY_NOTICES.md" \
    "$TAR_TOP/PRIVACY.md" \
    "$TAR_TOP/TERMS.md" \
    "$TAR_TOP/COPYRIGHT.md" \
    "$TAR_TOP/TAKEDOWN.md" \
    "$TAR_TOP/SECURITY.md" \
    "$TAR_TOP/${SBOM_NAME}" \
    "$TAR_TOP/tuneunseal.desktop" \
    "$TAR_TOP/icons/256x256/tuneunseal.png"; do
    printf '%s\n' "$LISTING" | grep -Fxq "$required" || die ".tar.gz 缺少条目：$required"
done
tar -xzf "$TAR_PATH" -C "$TMP_DIR"
TAR_BIN="$TMP_DIR/$TAR_TOP/tuneunseal"
[ -x "$TAR_BIN" ] || die ".tar.gz 解压后的二进制没有可执行权限"
TAR_VERSION_OUT="$("$TAR_BIN" --version | tr -d '\r')"
[ "$TAR_VERSION_OUT" = "tuneunseal $VERSION" ] || die ".tar.gz 二进制 --version 输出错误：$TAR_VERSION_OUT"
echo "tar tuneunseal --version -> $TAR_VERSION_OUT"
for legal in $LEGAL_FILES "$SBOM_NAME"; do
    [ -s "$TMP_DIR/$TAR_TOP/$legal" ] || die ".tar.gz 解压后缺少或空文件：${legal}"
done
grep -Fq 'LicenseRef-NCL-1.0' "$TMP_DIR/$TAR_TOP/LICENSE" || die ".tar.gz 的 LICENSE 缺少 LicenseRef-NCL-1.0 标识"
grep -Fq 'NO CLAUDE License 1.0 (NCL-1.0)' "$TMP_DIR/$TAR_TOP/NOTICE" || die ".tar.gz 的 NOTICE 缺少 NCL-1.0 声明"
grep -Fq 'MPL-2.0' "$TMP_DIR/$TAR_TOP/THIRD_PARTY_NOTICES.md" || die ".tar.gz 的 THIRD_PARTY_NOTICES.md 缺少 MPL-2.0 声明"
grep -Fq '与各音乐平台无任何关联、未获授权或认可' "$TMP_DIR/$TAR_TOP/PRIVACY.md" || die ".tar.gz 的 PRIVACY.md 缺少平台免责声明"
grep -Fq '"bomFormat": "CycloneDX"' "$TMP_DIR/$TAR_TOP/$SBOM_NAME" || die ".tar.gz 的 SBOM 不是 CycloneDX 格式"
validate_desktop "$TMP_DIR/$TAR_TOP/tuneunseal.desktop"

if [ "$INSTALL" -eq 1 ]; then
    echo "== 实际安装 .deb 并校验 =="
    SUDO=""
    if [ "$(id -u)" -ne 0 ]; then
        command -v sudo >/dev/null 2>&1 || die "非 root 且缺少 sudo，无法执行 --install"
        sudo -n true 2>/dev/null || die "非 root 且 sudo 不可用（需要免密 sudo）"
        SUDO="sudo"
    fi
    if command -v apt-get >/dev/null 2>&1; then
        $SUDO apt-get install -y --no-install-recommends "$DEB_PATH"
        INSTALLED_BIN="/usr/bin/tuneunseal"
        [ -x "$INSTALLED_BIN" ] || INSTALLED_BIN="$(command -v tuneunseal || true)"
        [ -n "$INSTALLED_BIN" ] && [ -x "$INSTALLED_BIN" ] || die "安装后未找到 tuneunseal 可执行文件"
        INSTALLED_VERSION="$("$INSTALLED_BIN" --version | tr -d '\r')"
        [ "$INSTALLED_VERSION" = "tuneunseal $VERSION" ] || die "安装后的 tuneunseal --version 输出错误：$INSTALLED_VERSION"
        echo "installed tuneunseal --version -> $INSTALLED_VERSION"
        [ -f /usr/share/applications/tuneunseal.desktop ] || die "安装后缺少 /usr/share/applications/tuneunseal.desktop"
        [ -f /usr/share/icons/hicolor/256x256/apps/tuneunseal.png ] || die "安装后缺少 hicolor 256x256 图标"
        for legal in $LEGAL_FILES copyright "$SBOM_NAME"; do
            [ -s "/usr/share/doc/tuneunseal/${legal}" ] || die "安装后缺少 /usr/share/doc/tuneunseal/${legal}"
        done
        if command -v desktop-file-validate >/dev/null 2>&1; then
            desktop-file-validate /usr/share/applications/tuneunseal.desktop
        fi
        $SUDO apt-get remove -y tuneunseal
        echo "已移除测试安装的 tuneunseal 软件包"
    else
        die "缺少 apt-get，无法执行 --install"
    fi
fi

echo "Linux 安装包校验通过（${VERSION}）"
