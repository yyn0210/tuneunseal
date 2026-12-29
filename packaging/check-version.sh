#!/usr/bin/env bash
# Verify that every packaged version source matches the workspace Cargo.toml version.
# Usage: packaging/check-version.sh [--root DIR] [--binary PATH] [--print-version-only]
set -euo pipefail

ROOT=""
BINARY=""
PRINT_ONLY=0

die() {
    echo "错误：$*" >&2
    exit 1
}

usage() {
    cat <<'EOF'
用法：packaging/check-version.sh [选项]

选项：
  --root DIR            仓库根目录（默认：本脚本所在目录的上一级）
  --binary PATH         同时校验该二进制的 `--version` 输出
  --print-version-only  校验通过后只输出版本号（供其他脚本解析）
  -h, --help            显示本帮助
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
        --root)
            [ $# -ge 2 ] || die "--root 需要一个目录参数"
            ROOT="$2"
            shift 2
            ;;
        --root=*)
            ROOT="${1#--root=}"
            shift
            ;;
        --binary)
            [ $# -ge 2 ] || die "--binary 需要一个文件路径"
            BINARY="$2"
            shift 2
            ;;
        --binary=*)
            BINARY="${1#--binary=}"
            shift
            ;;
        --print-version-only)
            PRINT_ONLY=1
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

if [ -z "$ROOT" ]; then
    SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
    ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
fi
[ -d "$ROOT" ] || die "仓库根目录不存在：$ROOT"
ROOT="$(cd "$ROOT" && pwd)"

CARGO_TOML="$ROOT/Cargo.toml"
CARGO_LOCK="$ROOT/Cargo.lock"
MODEL_RS="$ROOT/crates/tuneunseal-core/src/model.rs"
CLI_RS="$ROOT/crates/tuneunseal-app/src/cli.rs"
CLI_TESTS_RS="$ROOT/crates/tuneunseal-app/tests/cli_tests.rs"

for f in "$CARGO_TOML" "$CARGO_LOCK" "$MODEL_RS" "$CLI_RS" "$CLI_TESTS_RS"; do
    [ -f "$f" ] || die "缺少版本校验所需文件：$f"
done

VERSION="$(sed -n '/^\[workspace\.package\]/,/^\[/p' "$CARGO_TOML" \
    | sed -n 's/^[[:space:]]*version[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' \
    | head -n 1)"
[ -n "$VERSION" ] || die "无法从 $CARGO_TOML 的 [workspace.package] 读取 version"
if ! printf '%s\n' "$VERSION" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$'; then
    die "workspace 版本号 \"$VERSION\" 不是受支持的 semver 版本格式（x.y.z 或 x.y.z-<prerelease>）"
fi

# Packaging builds with --locked, so workspace member versions in Cargo.lock
# must match the manifest version too (sync with `cargo update --workspace --offline`).
for pkg in tuneunseal-app tuneunseal-core tuneunseal-player; do
    # Strip CR so Windows checkouts (core.autocrlf) parse Cargo.lock the same way as CI.
    locked_version="$(awk -v pkg="$pkg" '
        {
            sub(/\r$/, "")
        }
        $0 == "name = \"" pkg "\"" {
            if (getline > 0) {
                sub(/\r$/, "", $0)
                if ($0 ~ /^version = "/) {
                    sub(/^version = "/, "", $0)
                    sub(/"$/, "", $0)
                    print
                    exit
                }
            }
        }
    ' "$CARGO_LOCK")"
    if [ -z "$locked_version" ]; then
        die "无法在 Cargo.lock 中找到 workspace 包 $pkg 的版本"
    fi
    if [ "$locked_version" != "$VERSION" ]; then
        die "版本不一致：Cargo.toml 为 ${VERSION}，但 Cargo.lock 中 $pkg 为 ${locked_version}（请运行 cargo update --workspace --offline 同步锁定文件）"
    fi
done

if ! grep -Fq "pub const APP_VERSION: &str = \"$VERSION\";" "$MODEL_RS"; then
    actual="$(grep -E 'pub const APP_VERSION' "$MODEL_RS" | head -n 1 || true)"
    die "版本不一致：Cargo.toml 为 ${VERSION}，但 crates/tuneunseal-core/src/model.rs 中为 ${actual:-（未找到 APP_VERSION）}"
fi
if ! grep -Fq "pub const APP_USER_AGENT: &str = \"TuneUnseal/$VERSION\";" "$MODEL_RS"; then
    actual="$(grep -E 'pub const APP_USER_AGENT' "$MODEL_RS" | head -n 1 || true)"
    die "版本不一致：Cargo.toml 为 ${VERSION}，但 crates/tuneunseal-core/src/model.rs 中为 ${actual:-（未找到 APP_USER_AGENT）}"
fi
if ! grep -Fq "TuneUnseal $VERSION " "$CLI_RS"; then
    die "版本不一致：Cargo.toml 为 ${VERSION}，但 crates/tuneunseal-app/src/cli.rs 的 HELP_TEXT 未包含 \"TuneUnseal $VERSION \""
fi
if ! grep -Fq "\"tuneunseal $VERSION\"" "$CLI_TESTS_RS"; then
    die "版本不一致：Cargo.toml 为 ${VERSION}，但 crates/tuneunseal-app/tests/cli_tests.rs 未断言 \"tuneunseal $VERSION\""
fi

if [ -n "$BINARY" ]; then
    [ -f "$BINARY" ] || die "二进制不存在：$BINARY"
    [ -x "$BINARY" ] || die "二进制没有可执行权限：$BINARY"
    ACTUAL="$("$BINARY" --version 2>&1 | tr -d '\r' | head -n 1)"
    if [ "$ACTUAL" != "tuneunseal $VERSION" ]; then
        die "二进制版本不一致：期望 \"tuneunseal $VERSION\"，实际 \"$ACTUAL\"（${BINARY}）"
    fi
fi

if [ "$PRINT_ONLY" -eq 1 ]; then
    printf '%s\n' "$VERSION"
else
    echo "版本一致性校验通过：$VERSION"
fi
