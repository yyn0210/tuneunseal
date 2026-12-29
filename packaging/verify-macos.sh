#!/usr/bin/env bash
# Validate TuneUnseal macOS artifacts (.app inside mounted .dmg) in dist/.
# Usage: packaging/verify-macos.sh [--mode auto|universal|dual]
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
DIST_DIR="$REPO_ROOT/dist"
MODE="${TUNEUNSEAL_MACOS_MODE:-auto}"
MOUNTED=""
TMP_DIR=""

die() {
    echo "错误：$*" >&2
    exit 1
}

cleanup() {
    if [ -n "$MOUNTED" ]; then
        hdiutil detach "$MOUNTED" >/dev/null 2>&1 || true
    fi
    if [ -n "$TMP_DIR" ]; then
        rm -rf "$TMP_DIR"
    fi
}
trap cleanup EXIT

while [ $# -gt 0 ]; do
    case "$1" in
        --mode)
            [ $# -ge 2 ] || die "--mode 需要 auto、universal 或 dual"
            MODE="$2"
            shift 2
            ;;
        --mode=*)
            MODE="${1#--mode=}"
            shift
            ;;
        -h|--help)
            echo "用法：packaging/verify-macos.sh [--mode auto|universal|dual]"
            exit 0
            ;;
        *)
            die "未知参数：$1"
            ;;
    esac
done

[ "$(uname -s)" = "Darwin" ] || die "packaging/verify-macos.sh 只能在 macOS 上运行（当前系统：$(uname -s)）"
for tool in hdiutil plutil lipo codesign; do
    command -v "$tool" >/dev/null 2>&1 || die "缺少 macOS 校验工具：${tool}（请安装 Xcode Command Line Tools）"
done

VERSION="$("$SCRIPT_DIR/check-version.sh" --root "$REPO_ROOT" --print-version-only)"
[ -n "$VERSION" ] || die "无法读取 workspace 版本号"
NUMERIC_VERSION="${VERSION%%-*}"
echo "== 版本：${VERSION}（CFBundleShortVersionString=${NUMERIC_VERSION}，CFBundleVersion=${NUMERIC_VERSION}） =="

echo "== 校验 Info.plist 模板 =="
plutil -lint "$SCRIPT_DIR/macos/Info.plist"

SUMS_FILE="$DIST_DIR/SHA256SUMS-macos.txt"
[ -f "$SUMS_FILE" ] || die "未找到校验和文件：$SUMS_FILE"
if command -v shasum >/dev/null 2>&1; then
    (cd "$DIST_DIR" && shasum -a 256 -c "$SUMS_FILE")
else
    (cd "$DIST_DIR" && sha256sum -c "$SUMS_FILE")
fi

UNIVERSAL_DMG="$DIST_DIR/TuneUnseal-$VERSION-macos-universal.dmg"
ARM_DMG="$DIST_DIR/TuneUnseal-$VERSION-macos-arm64.dmg"
X64_DMG="$DIST_DIR/TuneUnseal-$VERSION-macos-x64.dmg"
if [ "$MODE" = "auto" ]; then
    if [ -f "$UNIVERSAL_DMG" ] && { [ -f "$ARM_DMG" ] || [ -f "$X64_DMG" ]; }; then
        die "dist/ 中同时存在 universal 与 dual 模式产物，无法自动判断；请显式传入 --mode universal 或 --mode dual，并清理残留的旧模式 dmg"
    elif [ -f "$UNIVERSAL_DMG" ]; then
        MODE="universal"
    elif [ -f "$ARM_DMG" ] && [ -f "$X64_DMG" ]; then
        MODE="dual"
    else
        die "未找到 macOS dmg（期望 $UNIVERSAL_DMG 或 $ARM_DMG + ${X64_DMG}；请先运行 packaging/build-macos.sh）"
    fi
fi
echo "== 架构模式：$MODE =="
# Ensure the selected dmg names belong to the current checksum manifest rather than
# being leftovers from a previous build in the other mode.
if [ "$MODE" = "universal" ]; then
    grep -Fq "  TuneUnseal-$VERSION-macos-universal.dmg" "$SUMS_FILE" \
        || die "SHA256SUMS-macos.txt 未包含 universal dmg 条目，dist/ 可能残留旧模式产物"
elif [ "$MODE" = "dual" ]; then
    grep -Fq "  TuneUnseal-$VERSION-macos-arm64.dmg" "$SUMS_FILE" \
        || die "SHA256SUMS-macos.txt 未包含 arm64 dmg 条目，dist/ 可能残留旧模式产物"
    grep -Fq "  TuneUnseal-$VERSION-macos-x64.dmg" "$SUMS_FILE" \
        || die "SHA256SUMS-macos.txt 未包含 x64 dmg 条目，dist/ 可能残留旧模式产物"
fi

check_plist_value() {
    local plist="$1" key="$2" expected="$3"
    local actual
    actual="$(plutil -extract "$key" raw -o - "$plist" 2>/dev/null || true)"
    # Older plutil releases print booleans as 1/0 in raw mode.
    if [ "$key" = "NSHighResolutionCapable" ] && [ "$actual" = "1" ]; then
        actual="true"
    fi
    [ "$actual" = "$expected" ] || die "Info.plist 字段 $key 期望 \"$expected\"，实际 \"$actual\""
}

verify_app() {
    local app="$1" label="$2"
    local exe="$app/Contents/MacOS/tuneunseal"
    local plist="$app/Contents/Info.plist"
    local icon="$app/Contents/Resources/AppIcon.icns"
    [ -x "$exe" ] || die "$label 缺少可执行文件：$exe"
    [ -f "$plist" ] || die "$label 缺少 Info.plist"
    [ -s "$icon" ] || die "$label 缺少 AppIcon.icns"
    local license="$app/Contents/Resources/LICENSE"
    local notice="$app/Contents/Resources/NOTICE"
    local notices="$app/Contents/Resources/THIRD_PARTY_NOTICES.md"
    local sbom="$app/Contents/Resources/tuneunseal-sbom-$VERSION.cdx.json"
    for legal in LICENSE NOTICE THIRD_PARTY_NOTICES.md PRIVACY.md TERMS.md COPYRIGHT.md TAKEDOWN.md SECURITY.md; do
        [ -s "$app/Contents/Resources/$legal" ] || die "$label 缺少 Resources/$legal"
    done
    [ -s "$sbom" ] || die "$label 缺少 Resources/tuneunseal-sbom-$VERSION.cdx.json"
    grep -Fq 'LicenseRef-NCL-1.0' "$license" || die "$label 的 LICENSE 缺少 LicenseRef-NCL-1.0 标识"
    grep -Fq 'NO CLAUDE License 1.0 (NCL-1.0)' "$notice" || die "$label 的 NOTICE 缺少 NCL-1.0 声明"
    grep -Fq 'MPL-2.0' "$notices" || die "$label 的 THIRD_PARTY_NOTICES.md 缺少 MPL-2.0 声明"
    for legal in PRIVACY.md TERMS.md COPYRIGHT.md; do
        grep -Fq '与各音乐平台无任何关联、未获授权或认可' "$app/Contents/Resources/$legal" \
            || die "$label 的 Resources/$legal 缺少平台免责声明"
    done
    grep -Fq '投诉' "$app/Contents/Resources/TAKEDOWN.md" || die "$label 的 TAKEDOWN.md 缺少投诉指引"
    grep -Fq '密钥' "$app/Contents/Resources/SECURITY.md" || die "$label 的 SECURITY.md 缺少密钥管理说明"
    grep -Fq '"bomFormat": "CycloneDX"' "$sbom" || die "$label 的 SBOM 不是 CycloneDX 格式"
    plutil -lint "$plist"

    check_plist_value "$plist" CFBundleName "TuneUnseal"
    check_plist_value "$plist" CFBundleDisplayName "TuneUnseal"
    check_plist_value "$plist" CFBundleExecutable "tuneunseal"
    check_plist_value "$plist" CFBundleIdentifier "com.janeluo.tuneunseal"
    check_plist_value "$plist" CFBundleShortVersionString "$NUMERIC_VERSION"
    check_plist_value "$plist" CFBundleVersion "$NUMERIC_VERSION"
    check_plist_value "$plist" CFBundleIconFile "AppIcon"
    check_plist_value "$plist" LSMinimumSystemVersion "11.0"
    check_plist_value "$plist" LSApplicationCategoryType "public.app-category.music"
    check_plist_value "$plist" NSHighResolutionCapable "true"

    local archs
    archs="$(lipo -archs "$exe")"
    echo "$label lipo -archs: $archs"
    case "$label" in
        *universal*)
            case "$archs" in *arm64*) ;; *) die "universal 二进制缺少 arm64：$archs" ;; esac
            case "$archs" in *x86_64*) ;; *) die "universal 二进制缺少 x86_64：$archs" ;; esac
            ;;
        *arm64*)
            case "$archs" in *x86_64*) die "arm64 dmg 不应包含 x86_64：$archs" ;; esac
            case "$archs" in *arm64*) ;; *) die "arm64 dmg 缺少 arm64：$archs" ;; esac
            ;;
        *x64*)
            case "$archs" in *arm64*) die "x64 dmg 不应包含 arm64：$archs" ;; esac
            case "$archs" in *x86_64*) ;; *) die "x64 dmg 缺少 x86_64：$archs" ;; esac
            ;;
    esac

    codesign --verify --deep --strict --verbose=2 "$app"
    local sign_info require_signed
    sign_info="$(codesign -d --verbose=4 "$app" 2>&1 || true)"
    require_signed="${TUNEUNSEAL_REQUIRE_SIGNING:-0}"
    if printf '%s\n' "$sign_info" | grep -q 'Signature=adhoc'; then
        if [ "$require_signed" = "1" ]; then
            die "$label 仅为 ad-hoc 签名，但已要求必须签名（TUNEUNSEAL_REQUIRE_SIGNING=1）"
        fi
        echo 'SIGNING_STATUS: blocked（macOS 仅 ad-hoc 签名，未配置 Developer ID / 公证凭证；过渡版本关闭自动安装更新）'
    else
        printf '%s\n' "$sign_info" | grep -q 'Authority=Developer ID Application' \
            || die "$label 使用非 ad-hoc 签名但不是 Developer ID Application：$sign_info"
        printf '%s\n' "$sign_info" | grep -q 'TeamIdentifier=' || die "$label 缺少 TeamIdentifier"
        printf '%s\n' "$sign_info" | grep -q 'flags=.*runtime' || die "$label 未启用 hardened runtime"
        spctl --assess --type execute --verbose "$app" || die "$label 未通过 Gatekeeper（spctl）公证评估"
        echo "macOS 签名与公证校验通过：$label"
    fi

    local host_arch
    host_arch="$(uname -m)"
    local can_run=0
    case "$label" in
        *universal*) can_run=1 ;;
        *arm64*) [ "$host_arch" = "arm64" ] && can_run=1 ;;
        *x64*) [ "$host_arch" = "x86_64" ] && can_run=1 ;;
    esac
    if [ "$can_run" -eq 1 ]; then
        local out
        out="$("$exe" --version | tr -d '\r')"
        [ "$out" = "tuneunseal $VERSION" ] || die "$label 二进制 --version 输出错误：$out"
        echo "$label tuneunseal --version -> $out"
    else
        echo "$label 架构与当前主机（${host_arch}）不同，跳过运行校验"
    fi
}

check_dmg() {
    local dmg="$1" label="$2"
    [ -f "$dmg" ] || die "未找到 dmg：$dmg"
    echo "== 校验 $dmg =="
    hdiutil verify "$dmg" >/dev/null
    echo "hdiutil verify 通过"
    if [ -z "$TMP_DIR" ]; then
        TMP_DIR="$(mktemp -d)"
    fi
    local mnt="$TMP_DIR/mnt-$label"
    mkdir -p "$mnt"
    hdiutil attach -nobrowse -readonly -mountpoint "$mnt" "$dmg" >/dev/null \
        || die "hdiutil attach 失败：$dmg"
    MOUNTED="$mnt"
    [ -d "$mnt/TuneUnseal.app" ] || die "dmg 内缺少 TuneUnseal.app"
    [ -L "$mnt/Applications" ] || die "dmg 内缺少 /Applications 符号链接"
    [ "$(readlink "$mnt/Applications")" = "/Applications" ] || die "dmg 内 Applications 符号链接目标不是 /Applications"
    verify_app "$mnt/TuneUnseal.app" "$label"
    hdiutil detach "$mnt" >/dev/null || die "hdiutil detach 失败：$mnt"
    MOUNTED=""
    echo "$label dmg 校验通过"
}

if [ "$MODE" = "universal" ]; then
    check_dmg "$UNIVERSAL_DMG" "universal"
elif [ "$MODE" = "dual" ]; then
    check_dmg "$ARM_DMG" "arm64"
    check_dmg "$X64_DMG" "x64"
else
    die "不支持的 --mode：${MODE}（可选 auto、universal 或 dual）"
fi

echo "macOS 安装包校验通过（${VERSION}，${MODE}）"
