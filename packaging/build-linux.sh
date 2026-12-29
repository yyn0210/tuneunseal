#!/usr/bin/env bash
# Build TuneUnseal Linux x86_64 packages: .deb and .tar.gz into dist/.
# Usage: packaging/build-linux.sh [--skip-build] [--binary PATH]
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
DIST_DIR="$REPO_ROOT/dist"
WORK_DIR="$REPO_ROOT/target/package/linux"
# Package metadata uses the public GitHub project page; no unverified domain
# mailbox is published as a package contact address.
MAINTAINER="TuneUnseal Maintainers"
HOMEPAGE="https://github.com/yyn0210/tuneunseal"

SKIP_BUILD=0
BINARY=""

die() {
    echo "错误：$*" >&2
    exit 1
}

usage() {
    cat <<'EOF'
用法：packaging/build-linux.sh [选项]

选项：
  --skip-build      复用已构建的 target/release/tuneunseal
  --binary PATH     使用指定的 release 二进制（自动跳过编译，便于测试/复用产物）
  -h, --help        显示本帮助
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
        -h|--help)
            usage
            exit 0
            ;;
        *)
            die "未知参数：${1}（使用 --help 查看用法）"
            ;;
    esac
done

[ "$(uname -s)" = "Linux" ] || die "packaging/build-linux.sh 只能在 Linux 上运行（当前系统：$(uname -s)）"
[ "$(uname -m)" = "x86_64" ] || die "Linux 打包仅支持 x86_64（amd64），当前架构：$(uname -m)"

command -v dpkg-deb >/dev/null 2>&1 || die "缺少 dpkg-deb（Debian/Ubuntu 请安装 dpkg 软件包）"
command -v tar >/dev/null 2>&1 || die "缺少 tar 命令"
command -v sha256sum >/dev/null 2>&1 || die "缺少 sha256sum 命令（coreutils）"

# 1. Version consistency across Cargo.toml / model.rs / cli.rs / cli_tests.rs.
"$SCRIPT_DIR/check-version.sh" --root "$REPO_ROOT"
VERSION="$("$SCRIPT_DIR/check-version.sh" --root "$REPO_ROOT" --print-version-only)"
[ -n "$VERSION" ] || die "无法读取 workspace 版本号"
# Debian treats '-' as the revision separator; map semver prereleases to the
# Debian-native '~' form so 0.2.0-beta.1 sorts before 0.2.0.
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

# 1b. Required legal/compliance files must exist before packaging.
LEGAL_FILES="LICENSE NOTICE THIRD_PARTY_NOTICES.md PRIVACY.md TERMS.md COPYRIGHT.md TAKEDOWN.md SECURITY.md"
for legal in $LEGAL_FILES; do
    [ -s "$REPO_ROOT/$legal" ] || die "缺少法务/合规文件：${REPO_ROOT}/${legal}（需先补齐 LICENSE、NOTICE、THIRD_PARTY_NOTICES.md、PRIVACY.md、TERMS.md、COPYRIGHT.md、TAKEDOWN.md、SECURITY.md）"
done
PYTHON_BIN=""
if command -v python3 >/dev/null 2>&1; then
    PYTHON_BIN=python3
elif command -v python >/dev/null 2>&1; then
    PYTHON_BIN=python
else
    die "缺少 Python（生成 CycloneDX SBOM 需要 python tools/generate_sbom.py）"
fi

# 2. Build or reuse the release binary.
if [ -z "$BINARY" ]; then
    BINARY="$REPO_ROOT/target/release/tuneunseal"
else
    case "$BINARY" in
        /*) ;;
        *) BINARY="$(pwd)/$BINARY" ;;
    esac
fi

if [ "$SKIP_BUILD" -eq 1 ]; then
    [ -f "$BINARY" ] || die "已跳过编译，但未找到二进制：${BINARY}（请先执行 cargo build --release -p tuneunseal-app --bin tuneunseal）"
    echo "跳过编译，复用二进制：$BINARY"
else
    command -v cargo >/dev/null 2>&1 || die "缺少 cargo，请安装 Rust stable 工具链并确保 cargo 在 PATH 中"
    echo "执行 release 构建：cargo build --release --locked -p tuneunseal-app --bin tuneunseal"
    (cd "$REPO_ROOT" && cargo build --release --locked -p tuneunseal-app --bin tuneunseal) || die "cargo release 构建失败"
    [ -f "$BINARY" ] || die "release 构建结束但未找到二进制：$BINARY"
fi
[ -x "$BINARY" ] || die "二进制没有可执行权限：$BINARY"

# 3. Verify built binary version as well.
"$SCRIPT_DIR/check-version.sh" --root "$REPO_ROOT" --binary "$BINARY"

# 4. Prepare writable dist/.
if ! mkdir -p "$DIST_DIR" 2>/dev/null; then
    die "无法创建输出目录：$DIST_DIR"
fi
PROBE="$DIST_DIR/.write-test-$$"
if ! ( : > "$PROBE" ) 2>/dev/null; then
    die "输出目录不可写：$DIST_DIR"
fi
rm -f "$PROBE"

DEB_NAME="TuneUnseal-$VERSION-linux-x86_64.deb"
TAR_NAME="TuneUnseal-$VERSION-linux-x86_64.tar.gz"
SBOM_NAME="tuneunseal-sbom-$VERSION.cdx.json"
DEB_PATH="$DIST_DIR/$DEB_NAME"
TAR_PATH="$DIST_DIR/$TAR_NAME"
SBOM_PATH="$DIST_DIR/$SBOM_NAME"
SUMS_PATH="$DIST_DIR/SHA256SUMS-linux.txt"
rm -f "$DEB_PATH" "$TAR_PATH" "$SUMS_PATH" "$SBOM_PATH"

# 4b. Generate CycloneDX SBOM (shipped in .deb docs, tar.gz and release assets).
"$PYTHON_BIN" "$REPO_ROOT/tools/generate_sbom.py" --root "$REPO_ROOT" --version "$VERSION" --output "$SBOM_PATH" \
    || die "生成 SBOM 失败"
[ -s "$SBOM_PATH" ] || die "SBOM 生成后为空：$SBOM_PATH"
# 4c. Copy legal/compliance documents into dist/ so release assets and CI artifacts carry them.
for legal in $LEGAL_FILES; do
    install -m 644 "$REPO_ROOT/$legal" "$DIST_DIR/$legal"
done

# 5. Stage .deb payload.
rm -rf "$WORK_DIR"
PKG_ROOT="$WORK_DIR/pkgroot"
mkdir -p "$PKG_ROOT/DEBIAN" "$PKG_ROOT/usr/bin" "$PKG_ROOT/usr/share/applications" \
    "$PKG_ROOT/usr/share/icons/hicolor" "$PKG_ROOT/usr/share/doc/tuneunseal"
# dpkg-deb requires the control directory to be 0755..0775 regardless of umask.
chmod 755 "$PKG_ROOT" "$PKG_ROOT/DEBIAN" "$PKG_ROOT/usr" "$PKG_ROOT/usr/bin" \
    "$PKG_ROOT/usr/share" "$PKG_ROOT/usr/share/applications" \
    "$PKG_ROOT/usr/share/icons" "$PKG_ROOT/usr/share/icons/hicolor" \
    "$PKG_ROOT/usr/share/doc" "$PKG_ROOT/usr/share/doc/tuneunseal" \
    || die "无法设置 .deb 目录权限（文件系统是否支持 chmod？）"

install -m 755 "$BINARY" "$PKG_ROOT/usr/bin/tuneunseal"
install -m 644 "$SCRIPT_DIR/linux/tuneunseal.desktop" "$PKG_ROOT/usr/share/applications/tuneunseal.desktop"
install -m 644 "$REPO_ROOT/README.md" "$PKG_ROOT/usr/share/doc/tuneunseal/README.md"
for legal in $LEGAL_FILES; do
    install -m 644 "$REPO_ROOT/$legal" "$PKG_ROOT/usr/share/doc/tuneunseal/$legal"
done
install -m 644 "$SBOM_PATH" "$PKG_ROOT/usr/share/doc/tuneunseal/$SBOM_NAME"

for size in 16 24 32 48 64 128 256; do
    icon_src="$SCRIPT_DIR/assets/icons/${size}x${size}/tuneunseal.png"
    [ -f "$icon_src" ] || die "缺少 Linux 图标资源：$icon_src"
    install -D -m 644 "$icon_src" "$PKG_ROOT/usr/share/icons/hicolor/${size}x${size}/apps/tuneunseal.png"
done

cat > "$PKG_ROOT/usr/share/doc/tuneunseal/copyright" <<EOF
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: TuneUnseal
Upstream-Contact: $MAINTAINER
Source: $HOMEPAGE
Comment: TuneUnseal is licensed under the NO CLAUDE License 1.0 (NCL-1.0,
 SPDX: LicenseRef-NCL-1.0), distributed as LICENSE (Part A + Part B) and
 NOTICE in this directory. NCL-1.0 is Apache-2.0 plus Part A; it is not the
 Apache License, 2.0 alone. This package also contains third-party Rust crates
 under their respective licenses; see THIRD_PARTY_NOTICES.md in this directory
 for the complete component list, copyright notices, full license texts and
 license obligations.
Files: *
Copyright: 2026 janeluo
License: LicenseRef-NCL-1.0
EOF
chmod 644 "$PKG_ROOT/usr/share/doc/tuneunseal/copyright"

# 6. Resolve runtime shared-library dependencies from the actual binary.
compute_depends() {
    local bin="$1" work="$2" version="$3"
    if command -v dpkg-shlibdeps >/dev/null 2>&1; then
        local debian_dir="$work/shlibdeps/debian"
        rm -rf "$work/shlibdeps"
        mkdir -p "$debian_dir"
        cat > "$debian_dir/control" <<EOF
Source: tuneunseal
Section: sound
Priority: optional
Maintainer: $MAINTAINER
Standards-Version: 4.6.0

Package: tuneunseal
Architecture: amd64
Depends: \${shlibs:Depends}
Description: cross-platform desktop music player
 TuneUnseal is a desktop music player built with Rust, GPUI and Rodio.
EOF
        cat > "$debian_dir/changelog" <<EOF
tuneunseal ($version) unstable; urgency=medium

  * Release $version.

 -- $MAINTAINER  $(date -R)
EOF
        local out=""
        if out="$(cd "$work/shlibdeps" && dpkg-shlibdeps -O "$bin" 2>"$work/shlibdeps/stderr.txt")"; then
            local depends
            depends="$(printf '%s\n' "$out" | sed -n 's/^shlibs:Depends=//p' | head -n 1)"
            if [ -n "$depends" ]; then
                printf '%s\n' "$depends"
                return 0
            fi
        fi
        echo "警告：dpkg-shlibdeps 未能生成依赖，回退到 ldd + dpkg-query：$(tr '\n' ' ' < "$work/shlibdeps/stderr.txt")" >&2
    fi

    if ! command -v ldd >/dev/null 2>&1 || ! command -v dpkg-query >/dev/null 2>&1; then
        die "缺少 dpkg-shlibdeps，且 ldd/dpkg-query 不可用，无法计算 .deb 的 Depends（请安装 dpkg-dev 或 libc-bin/dpkg）"
    fi
    local list="$work/deps.list"
    : > "$list"
    local lib pkg line candidate
    while IFS= read -r lib; do
        [ -n "$lib" ] || continue
        pkg=""
        # dpkg-query does not follow symlinks on all releases; try the ldd path,
        # its resolved target, then the first link target before giving up.
        for candidate in "$lib" "$(readlink -f "$lib" 2>/dev/null || true)" "$(readlink "$lib" 2>/dev/null || true)"; do
            [ -n "$candidate" ] || continue
            line="$(dpkg-query -S "$candidate" 2>/dev/null | head -n 1 || true)"
            if [ -n "$line" ]; then
                pkg="${line%%:*}"
                break
            fi
        done
        if [ -n "$pkg" ]; then
            printf '%s\n' "$pkg" >> "$list"
        else
            echo "警告：ldd 库 $lib 未能映射到已安装的 dpkg 软件包，已从回退 Depends 中忽略" >&2
        fi
    done <<EOF
$(ldd "$bin" | awk '/=> \// { print $3 }')
EOF
    local depends
    depends="$(sort -u "$list" | paste -sd, - | sed 's/,/, /g')"
    if [ -z "$depends" ]; then
        die "无法根据 ldd/dpkg-query 推断运行依赖，请安装 dpkg-dev 后重试"
    fi
    printf '%s\n' "$depends"
}

DEPENDS="$(compute_depends "$PKG_ROOT/usr/bin/tuneunseal" "$WORK_DIR" "$DEB_VERSION")"
[ -n "$DEPENDS" ] || die "计算 .deb Depends 失败"
INSTALLED_SIZE="$(du -sk "$PKG_ROOT" | cut -f1)"

cat > "$PKG_ROOT/DEBIAN/control" <<EOF
Package: tuneunseal
Version: $DEB_VERSION
Section: sound
Priority: optional
Architecture: amd64
Maintainer: $MAINTAINER
Installed-Size: $INSTALLED_SIZE
Depends: $DEPENDS
Homepage: $HOMEPAGE
Description: cross-platform desktop music player
 TuneUnseal is a desktop music player built with Rust, GPUI and Rodio.
 It provides local library management, a generic plugin host, metadata
 search through installed plugins, EQ/DSP, spectrum, lyrics and automatic
 update checks.
EOF
chmod 644 "$PKG_ROOT/DEBIAN/control"

# Generate md5sums for all packaged files.
(
    cd "$PKG_ROOT"
    find usr -type f -print0 | LC_ALL=C sort -z | xargs -0 md5sum > DEBIAN/md5sums
)
chmod 644 "$PKG_ROOT/DEBIAN/md5sums"

# 7. Build .deb (root-owned entries without requiring fakeroot on modern dpkg).
ROOT_OWNER_FLAG=""
if dpkg-deb --help 2>&1 | grep -q -- '--root-owner-group'; then
    ROOT_OWNER_FLAG="--root-owner-group"
fi
if [ -n "$ROOT_OWNER_FLAG" ]; then
    dpkg-deb --build $ROOT_OWNER_FLAG "$PKG_ROOT" "$DEB_PATH" >/dev/null || die "dpkg-deb 构建失败"
elif [ "$(id -u)" = "0" ]; then
    dpkg-deb --build "$PKG_ROOT" "$DEB_PATH" >/dev/null || die "dpkg-deb 构建失败"
elif command -v fakeroot >/dev/null 2>&1; then
    fakeroot dpkg-deb --build "$PKG_ROOT" "$DEB_PATH" >/dev/null || die "fakeroot dpkg-deb 构建失败"
else
    die "当前 dpkg-deb 不支持 --root-owner-group，且非 root、无 fakeroot，无法生成属主为 root 的 .deb"
fi

# 8. Build .tar.gz with a top-level TuneUnseal-<version>/ directory.
TAR_ROOT="$WORK_DIR/tarroot"
TAR_TOP="TuneUnseal-$VERSION"
mkdir -p "$TAR_ROOT/$TAR_TOP/icons"
install -m 755 "$BINARY" "$TAR_ROOT/$TAR_TOP/tuneunseal"
install -m 644 "$REPO_ROOT/README.md" "$TAR_ROOT/$TAR_TOP/README.md"
for legal in $LEGAL_FILES; do
    install -m 644 "$REPO_ROOT/$legal" "$TAR_ROOT/$TAR_TOP/$legal"
done
install -m 644 "$SBOM_PATH" "$TAR_ROOT/$TAR_TOP/$SBOM_NAME"
install -m 644 "$SCRIPT_DIR/linux/tuneunseal.desktop" "$TAR_ROOT/$TAR_TOP/tuneunseal.desktop"
for size in 16 24 32 48 64 128 256; do
    install -D -m 644 "$SCRIPT_DIR/assets/icons/${size}x${size}/tuneunseal.png" \
        "$TAR_ROOT/$TAR_TOP/icons/${size}x${size}/tuneunseal.png"
done
tar -czf "$TAR_PATH" -C "$TAR_ROOT" "$TAR_TOP" || die "tar.gz 打包失败"

# 9. Checksums.
(
    cd "$DIST_DIR"
    sha256sum "$DEB_NAME" "$TAR_NAME" > "$SUMS_PATH"
) || die "生成 SHA256SUMS-linux.txt 失败"

DEB_SIZE="$(du -h "$DEB_PATH" | cut -f1)"
TAR_SIZE="$(du -h "$TAR_PATH" | cut -f1)"
echo "Linux 安装包已生成："
echo "  ${DEB_PATH}（${DEB_SIZE}，Depends: ${DEPENDS}）"
echo "  ${TAR_PATH}（${TAR_SIZE}）"
echo "  校验和文件：$SUMS_PATH"
