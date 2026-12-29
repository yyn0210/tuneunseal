#!/usr/bin/env bash
# Build TuneUnseal macOS .app and .dmg into dist/.
# Usage: packaging/build-macos.sh [--skip-build] [--binary PATH] [--mode universal|dual]
#   universal (default): build arm64 + x86_64, merge with lipo, output TuneUnseal-<version>-macos-universal.dmg
#   dual: output TuneUnseal-<version>-macos-arm64.dmg and TuneUnseal-<version>-macos-x64.dmg
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
DIST_DIR="$REPO_ROOT/dist"
WORK_DIR="$REPO_ROOT/target/package/macos"
ARM_TARGET="aarch64-apple-darwin"
X64_TARGET="x86_64-apple-darwin"
ARM_BIN="$REPO_ROOT/target/$ARM_TARGET/release/tuneunseal"
X64_BIN="$REPO_ROOT/target/$X64_TARGET/release/tuneunseal"

# Keep the binary deployment target aligned with Info.plist LSMinimumSystemVersion.
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-11.0}"

SKIP_BUILD=0
BINARY=""
MODE="${TUNEUNSEAL_MACOS_MODE:-universal}"

die() {
    echo "错误：$*" >&2
    exit 1
}

usage() {
    cat <<'EOF'
用法：packaging/build-macos.sh [选项]

选项：
  --skip-build                 复用 target/<target>/release/tuneunseal
  --binary PATH                使用指定的通用二进制（自动跳过编译；仅适用于 universal 模式）
  --mode universal|dual        架构策略，默认 universal（也可用环境变量 TUNEUNSEAL_MACOS_MODE）
  -h, --help                   显示本帮助
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
        --skip-build)
            SKIP_BUILD=1
            shift
            ;;
        --binary)
            [ $# -ge 2 ] || die "--binary 需要一个文件路径"
            BINARY="$2"
            SKIP_BUILD=1
            shift 2
            ;;
        --binary=*)
            BINARY="${1#--binary=}"
            SKIP_BUILD=1
            shift
            ;;
        --mode)
            [ $# -ge 2 ] || die "--mode 需要 universal 或 dual"
            MODE="$2"
            shift 2
            ;;
        --mode=*)
            MODE="${1#--mode=}"
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            die "未知参数：${1}（使用 --help 查看用法）"
            ;;
    esac
done

[ "$(uname -s)" = "Darwin" ] || die "packaging/build-macos.sh 只能在 macOS 上运行（当前系统：$(uname -s)）"
case "$MODE" in
    universal|dual) ;;
    *) die "不支持的 macOS 架构策略：${MODE}（可选 universal 或 dual）" ;;
esac
if [ -n "$BINARY" ]; then
    case "$BINARY" in
        /*) ;;
        *) BINARY="$(pwd)/$BINARY" ;;
    esac
    [ "$MODE" = "universal" ] || die "--binary 仅适用于 --mode universal（单个二进制无法生成双架构 dmg）"
fi

for tool in lipo codesign hdiutil plutil install file; do
    command -v "$tool" >/dev/null 2>&1 || die "缺少 macOS 打包工具：${tool}（请安装 Xcode Command Line Tools）"
done

HOST_ARCH="$(uname -m)"
case "$HOST_ARCH" in
    arm64|x86_64) ;;
    *) die "不支持的 macOS 主机架构：${HOST_ARCH}（仅支持 arm64 / x86_64）" ;;
esac

# 1. Version consistency.
"$SCRIPT_DIR/check-version.sh" --root "$REPO_ROOT"
VERSION="$("$SCRIPT_DIR/check-version.sh" --root "$REPO_ROOT" --print-version-only)"
[ -n "$VERSION" ] || die "无法读取 workspace 版本号"
# Apple requires both CFBundleShortVersionString and CFBundleVersion to be
# numeric dot-separated versions (digits and periods only). The prerelease
# suffix stays in the dmg filename and the binary's --version output.
NUMERIC_VERSION="${VERSION%%-*}"

# 1b. Required legal/compliance files must exist before packaging.
MACOS_LEGAL_FILES="LICENSE NOTICE THIRD_PARTY_NOTICES.md PRIVACY.md TERMS.md COPYRIGHT.md TAKEDOWN.md SECURITY.md"
for legal in $MACOS_LEGAL_FILES; do
    [ -s "$REPO_ROOT/$legal" ] || die "缺少法务/合规文件：${REPO_ROOT}/${legal}（需先补齐 LICENSE、NOTICE、THIRD_PARTY_NOTICES.md、PRIVACY.md、TERMS.md、COPYRIGHT.md、TAKEDOWN.md、SECURITY.md）"
done
MACOS_PYTHON_BIN=""
if command -v python3 >/dev/null 2>&1; then
    MACOS_PYTHON_BIN=python3
elif command -v python >/dev/null 2>&1; then
    MACOS_PYTHON_BIN=python
else
    die "缺少 Python（生成 CycloneDX SBOM 需要 python3 tools/generate_sbom.py）"
fi
MACOS_SIGN_IDENTITY="${TUNEUNSEAL_MACOS_SIGN_IDENTITY:-}"
MACOS_NOTARY_PROFILE="${TUNEUNSEAL_MACOS_NOTARY_PROFILE:-}"
MACOS_SIGN_KEYCHAIN="${TUNEUNSEAL_MACOS_KEYCHAIN:-}"

# 2. Build per-architecture binaries.
build_target() {
    local target="$1" bin="$2"
    if [ "$SKIP_BUILD" -eq 1 ]; then
        [ -f "$bin" ] || die "已跳过编译，但未找到 $target 的二进制：${bin}（请先执行 cargo build --release --locked -p tuneunseal-app --bin tuneunseal --target ${target}）"
        echo "跳过编译，复用 $target 二进制：$bin"
        return 0
    fi
    command -v cargo >/dev/null 2>&1 || die "缺少 cargo，请安装 Rust stable 工具链并确保 cargo 在 PATH 中"
    if command -v rustup >/dev/null 2>&1; then
        if ! rustup target list --installed | grep -Fxq "$target"; then
            die "Rust target $target 未安装，请先执行：rustup target add $ARM_TARGET $X64_TARGET"
        fi
    fi
    echo "执行 release 构建：cargo build --release --locked -p tuneunseal-app --bin tuneunseal --target $target"
    (cd "$REPO_ROOT" && cargo build --release --locked -p tuneunseal-app --bin tuneunseal --target "$target") \
        || die "cargo release 构建失败（target=${target}）"
    [ -f "$bin" ] || die "release 构建结束但未找到二进制：$bin"
}

check_binary_arch() {
    local bin="$1" expected="$2" label="$3"
    [ -f "$bin" ] || die "$label 不存在：$bin"
    file "$bin" 2>/dev/null | grep -q 'Mach-O' || die "$label 不是 Mach-O 可执行文件：$bin"
    local archs
    archs="$(lipo -archs "$bin" 2>/dev/null || true)"
    [ -n "$archs" ] || die "$label 无法通过 lipo -archs 读取架构：$bin"
    case " $archs " in
        *" $expected "*) ;;
        *) die "$label 架构异常（期望 ${expected}，实际 ${archs}）：$bin" ;;
    esac
}

if [ -n "$BINARY" ]; then
    [ -f "$BINARY" ] || die "指定的二进制不存在：$BINARY"
    "$SCRIPT_DIR/check-version.sh" --root "$REPO_ROOT" --binary "$BINARY"
else
    build_target "$ARM_TARGET" "$ARM_BIN"
    build_target "$X64_TARGET" "$X64_BIN"
    # Validate both slices statically; only execute the host architecture before lipo.
    check_binary_arch "$ARM_BIN" arm64 "arm64 二进制"
    check_binary_arch "$X64_BIN" x86_64 "x86_64 二进制"
    if [ "$HOST_ARCH" = "arm64" ]; then
        "$SCRIPT_DIR/check-version.sh" --root "$REPO_ROOT" --binary "$ARM_BIN"
    else
        "$SCRIPT_DIR/check-version.sh" --root "$REPO_ROOT" --binary "$X64_BIN"
    fi
fi

# 3. Prepare writable dist/.
mkdir -p "$DIST_DIR" 2>/dev/null || die "无法创建输出目录：$DIST_DIR"
PROBE="$DIST_DIR/.write-test-$$"
if ! ( : > "$PROBE" ) 2>/dev/null; then
    die "输出目录不可写：$DIST_DIR"
fi
rm -f "$PROBE"
rm -rf "$WORK_DIR"
mkdir -p "$WORK_DIR"

# 3b. Generate CycloneDX SBOM (shipped in .app Resources and release assets).
MACOS_SBOM_NAME="tuneunseal-sbom-$VERSION.cdx.json"
MACOS_SBOM_PATH="$DIST_DIR/$MACOS_SBOM_NAME"
"$MACOS_PYTHON_BIN" "$REPO_ROOT/tools/generate_sbom.py" --root "$REPO_ROOT" --version "$VERSION" --output "$MACOS_SBOM_PATH" \
    || die "生成 SBOM 失败"
[ -s "$MACOS_SBOM_PATH" ] || die "SBOM 生成后为空：$MACOS_SBOM_PATH"
# 3c. Copy legal/compliance documents into dist/ so release assets and CI artifacts carry them.
for legal in $MACOS_LEGAL_FILES; do
    install -m 644 "$REPO_ROOT/$legal" "$DIST_DIR/$legal"
done

render_plist() {
    local dest="$1"
    sed -e "s/@SHORT_VERSION@/$NUMERIC_VERSION/g" -e "s/@BUILD_VERSION@/$NUMERIC_VERSION/g" \
        "$SCRIPT_DIR/macos/Info.plist" > "$dest" || die "生成 Info.plist 失败：$dest"
    chmod 644 "$dest"
}

make_app() {
    local binary="$1" app="$2"
    rm -rf "$app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    install -m 755 "$binary" "$app/Contents/MacOS/tuneunseal"
    render_plist "$app/Contents/Info.plist"
    install -m 644 "$SCRIPT_DIR/assets/tuneunseal.icns" "$app/Contents/Resources/AppIcon.icns"
    install -m 644 "$REPO_ROOT/README.md" "$app/Contents/Resources/README.md"
    for legal in $MACOS_LEGAL_FILES; do
        install -m 644 "$REPO_ROOT/$legal" "$app/Contents/Resources/$legal"
    done
    install -m 644 "$MACOS_SBOM_PATH" "$app/Contents/Resources/$MACOS_SBOM_NAME"
    printf 'APPL????' > "$app/Contents/PkgInfo"
    plutil -lint "$app/Contents/Info.plist" >/dev/null || die "Info.plist 校验失败：$app"
    if [ -n "$MACOS_SIGN_IDENTITY" ]; then
        MACOS_CODESIGN_ARGS=(--force --deep --options runtime --timestamp --sign "$MACOS_SIGN_IDENTITY")
        if [ -n "$MACOS_SIGN_KEYCHAIN" ]; then
            MACOS_CODESIGN_ARGS+=(--keychain "$MACOS_SIGN_KEYCHAIN")
        fi
        codesign "${MACOS_CODESIGN_ARGS[@]}" "$app" \
            || die "Developer ID 签名失败（identity=${MACOS_SIGN_IDENTITY}）：$app"
        codesign --verify --deep --strict --verbose=2 "$app" || die "Developer ID 签名校验失败：$app"
    else
        codesign --force --deep --sign - "$app" || die "ad-hoc 签名失败：$app"
        codesign --verify --deep --strict "$app" || die "ad-hoc 签名校验失败：$app"
    fi
}

sha256_file() {
    local file="$1"
    if command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$file" | awk '{ print $1 }'
    else
        sha256sum "$file" | awk '{ print $1 }'
    fi
}

make_dmg() {
    local app="$1" dmg="$2" volname="$3" label="$4"
    local stage="$WORK_DIR/dmg-stage-$label"
    local mnt="$WORK_DIR/mnt-$label"
    rm -rf "$stage" "$mnt"
    rm -f "$dmg"
    mkdir -p "$stage" "$mnt"
    cp -R "$app" "$stage/TuneUnseal.app"
    ln -s /Applications "$stage/Applications"
    # Specify HFS+ explicitly: hdiutil's default filesystem estimation can fail
    # with "No space left on device" on recent macOS hosts when the source
    # folder exceeds its heuristic (e.g. large universal binaries).
    hdiutil create -volname "$volname" -fs HFS+ -srcfolder "$stage" -ov -format UDZO "$dmg" >/dev/null \
        || die "hdiutil create 失败：$dmg"
    hdiutil verify "$dmg" >/dev/null || die "hdiutil verify 失败：$dmg"
    if [ -n "$MACOS_SIGN_IDENTITY" ] && [ -n "$MACOS_NOTARY_PROFILE" ]; then
        MACOS_NOTARY_ARGS=(submit "$dmg" --keychain-profile "$MACOS_NOTARY_PROFILE" --wait)
        if [ -n "$MACOS_SIGN_KEYCHAIN" ]; then
            MACOS_NOTARY_ARGS+=(--keychain "$MACOS_SIGN_KEYCHAIN")
        fi
        xcrun notarytool "${MACOS_NOTARY_ARGS[@]}" \
            || die "Apple 公证提交失败：$dmg"
        xcrun stapler staple "$dmg" || die "公证装订（stapler）失败：$dmg"
        xcrun stapler validate "$dmg" || die "公证装订校验失败：$dmg"
    fi
    hdiutil attach -nobrowse -readonly -mountpoint "$mnt" "$dmg" >/dev/null \
        || die "hdiutil attach 失败：$dmg"
    local ok=1
    if [ ! -x "$mnt/TuneUnseal.app/Contents/MacOS/tuneunseal" ]; then
        ok=0
    fi
    if [ ! -f "$mnt/TuneUnseal.app/Contents/Info.plist" ]; then
        ok=0
    fi
    if [ ! -f "$mnt/TuneUnseal.app/Contents/Resources/AppIcon.icns" ]; then
        ok=0
    fi
    if [ ! -L "$mnt/Applications" ]; then
        ok=0
    fi
    hdiutil detach "$mnt" >/dev/null || die "hdiutil detach 失败：$mnt"
    [ "$ok" -eq 1 ] || die "dmg 挂载后内容校验失败：$dmg"
    echo "已生成并通过 hdiutil verify：$dmg"
}

prune_build_targets() {
    # Cargo release intermediates for both macOS targets can exhaust the disk
    # on GitHub-hosted runners before hdiutil creates its temporary image.
    # Once the final universal binary or .app bundles are copied out, the
    # per-target build directories are safe to drop.
    if [ "$SKIP_BUILD" -eq 0 ] && [ -z "$BINARY" ]; then
        rm -rf "$REPO_ROOT/target/$ARM_TARGET" "$REPO_ROOT/target/$X64_TARGET"
        local free_mb
        free_mb="$(df -Pm "$DIST_DIR" | awk 'NR==2 { print $4 }')"
        echo "清理编译中间产物后可用磁盘：${free_mb} MB"
    fi
}

SUMS_FILE="$DIST_DIR/SHA256SUMS-macos.txt"
rm -f "$SUMS_FILE"
# Remove artifacts from any previous run of the opposite mode so verify-macos.sh
# cannot pick a stale dmg or see both universal and dual layouts at once.
if [ "$MODE" = "universal" ]; then
    rm -f "$DIST_DIR/TuneUnseal-$VERSION-macos-arm64.dmg" "$DIST_DIR/TuneUnseal-$VERSION-macos-x64.dmg"
else
    rm -f "$DIST_DIR/TuneUnseal-$VERSION-macos-universal.dmg"
fi

if [ "$MODE" = "universal" ]; then
    APP="$WORK_DIR/universal/TuneUnseal.app"
    mkdir -p "$WORK_DIR/universal"
    if [ -n "$BINARY" ]; then
        UNIVERSAL_BIN="$BINARY"
        "$SCRIPT_DIR/check-version.sh" --root "$REPO_ROOT" --binary "$UNIVERSAL_BIN"
    else
        UNIVERSAL_BIN="$WORK_DIR/universal/tuneunseal"
        lipo -create -output "$UNIVERSAL_BIN" "$ARM_BIN" "$X64_BIN" || die "lipo -create 合并通用二进制失败"
    fi
    ARCHS="$(lipo -archs "$UNIVERSAL_BIN")"
    echo "lipo -archs: $ARCHS"
    case "$ARCHS" in
        *arm64*) ;;
        *) die "通用二进制缺少 arm64 架构：$ARCHS" ;;
    esac
    case "$ARCHS" in
        *x86_64*) ;;
        *) die "通用二进制缺少 x86_64 架构：$ARCHS" ;;
    esac
    UNIVERSAL_VERSION="$("$UNIVERSAL_BIN" --version | tr -d '\r')"
    [ "$UNIVERSAL_VERSION" = "tuneunseal $VERSION" ] || die "通用二进制 --version 输出错误：$UNIVERSAL_VERSION"
    prune_build_targets

    make_app "$UNIVERSAL_BIN" "$APP"
    DMG_NAME="TuneUnseal-$VERSION-macos-universal.dmg"
    DMG_PATH="$DIST_DIR/$DMG_NAME"
    make_dmg "$APP" "$DMG_PATH" "TuneUnseal" "universal"
    {
        printf '%s  %s\n' "$(sha256_file "$DMG_PATH")" "$DMG_NAME"
    } > "$SUMS_FILE"
    echo "macOS 安装包已生成：$DMG_PATH"
    echo "  App：$APP"
else
    ARM_APP="$WORK_DIR/arm64/TuneUnseal.app"
    X64_APP="$WORK_DIR/x64/TuneUnseal.app"
    mkdir -p "$WORK_DIR/arm64" "$WORK_DIR/x64"
    make_app "$ARM_BIN" "$ARM_APP"
    make_app "$X64_BIN" "$X64_APP"
    prune_build_targets
    ARM_DMG_NAME="TuneUnseal-$VERSION-macos-arm64.dmg"
    X64_DMG_NAME="TuneUnseal-$VERSION-macos-x64.dmg"
    ARM_DMG="$DIST_DIR/$ARM_DMG_NAME"
    X64_DMG="$DIST_DIR/$X64_DMG_NAME"
    make_dmg "$ARM_APP" "$ARM_DMG" "TuneUnseal (arm64)" "arm64"
    make_dmg "$X64_APP" "$X64_DMG" "TuneUnseal (x64)" "x64"
    {
        printf '%s  %s\n' "$(sha256_file "$ARM_DMG")" "$ARM_DMG_NAME"
        printf '%s  %s\n' "$(sha256_file "$X64_DMG")" "$X64_DMG_NAME"
    } > "$SUMS_FILE"
    echo "macOS 双架构安装包已生成："
    echo "  $ARM_DMG"
    echo "  $X64_DMG"
    echo "  App：$ARM_APP"
    echo "  App：$X64_APP"
fi
echo "  校验和文件：$SUMS_FILE"
MACOS_SIGN_STATUS_PATH="$DIST_DIR/SIGNING_STATUS-macos.txt"
if [ -n "$MACOS_SIGN_IDENTITY" ] && [ -n "$MACOS_NOTARY_PROFILE" ]; then
    echo 'SIGNING_STATUS: signed (Developer ID + notarization)' | tee "$MACOS_SIGN_STATUS_PATH"
else
    echo 'SIGNING_STATUS: blocked（未配置 TUNEUNSEAL_MACOS_SIGN_IDENTITY / TUNEUNSEAL_MACOS_NOTARY_PROFILE，仅 ad-hoc 签名，未公证；过渡版本自动安装更新已关闭）' | tee "$MACOS_SIGN_STATUS_PATH"
    echo '提示：仅做 ad-hoc 签名，未做 Developer ID 签名与 Apple 公证；首次打开需右键「打开」或在系统设置中允许。'
fi
