#!/usr/bin/env bash
# Validate release tag / version consistency and decide whether this workflow run publishes.
# Push events NEVER publish (tag pushes are build/verify only); publishing requires
# workflow_dispatch with publish=true on a matching v* tag (then manual environment approval).
# Usage: packaging/release-preflight.sh [options]
# Defaults for event/ref/repository/output come from GitHub Actions environment variables,
# so the workflow can call it with no arguments.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

EVENT_NAME="${GITHUB_EVENT_NAME:-}"
REF_TYPE="${GITHUB_REF_TYPE:-}"
REF_NAME="${GITHUB_REF_NAME:-}"
PUBLISH_INPUT="${PUBLISH_INPUT:-false}"
REPOSITORY="${GITHUB_REPOSITORY:-}"
OUTPUT_FILE="${GITHUB_OUTPUT:-}"
TARGET_REPO="yyn0210/tuneunseal"

die() {
    echo "错误：$*" >&2
    exit 1
}

usage() {
    cat <<'EOF'
用法：packaging/release-preflight.sh [选项]

选项：
  --root DIR             仓库根目录（默认：本脚本所在目录的上一级）
  --event-name NAME      GitHub 事件名（push 仅构建校验、workflow_dispatch 可显式发布）
  --ref-type TYPE        ref 类型（tag 或 branch）
  --ref-name NAME        ref 名称（tag 名或分支名）
  --publish-input VALUE  workflow_dispatch 的 publish 输入（true/false，默认 false）
  --repository OWNER/REPO  当前 GitHub 仓库
  --output-file PATH     写入 GitHub Actions outputs 的文件（可选）
  -h, --help             显示本帮助
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
        --root)
            [ $# -ge 2 ] || die "--root 需要一个目录参数"
            REPO_ROOT="$2"
            shift 2
            ;;
        --root=*)
            REPO_ROOT="${1#--root=}"
            shift
            ;;
        --event-name)
            [ $# -ge 2 ] || die "--event-name 需要一个参数"
            EVENT_NAME="$2"
            shift 2
            ;;
        --event-name=*)
            EVENT_NAME="${1#--event-name=}"
            shift
            ;;
        --ref-type)
            [ $# -ge 2 ] || die "--ref-type 需要一个参数"
            REF_TYPE="$2"
            shift 2
            ;;
        --ref-type=*)
            REF_TYPE="${1#--ref-type=}"
            shift
            ;;
        --ref-name)
            [ $# -ge 2 ] || die "--ref-name 需要一个参数"
            REF_NAME="$2"
            shift 2
            ;;
        --ref-name=*)
            REF_NAME="${1#--ref-name=}"
            shift
            ;;
        --publish-input)
            [ $# -ge 2 ] || die "--publish-input 需要一个参数"
            PUBLISH_INPUT="$2"
            shift 2
            ;;
        --publish-input=*)
            PUBLISH_INPUT="${1#--publish-input=}"
            shift
            ;;
        --repository)
            [ $# -ge 2 ] || die "--repository 需要一个参数"
            REPOSITORY="$2"
            shift 2
            ;;
        --repository=*)
            REPOSITORY="${1#--repository=}"
            shift
            ;;
        --output-file)
            [ $# -ge 2 ] || die "--output-file 需要一个参数"
            OUTPUT_FILE="$2"
            shift 2
            ;;
        --output-file=*)
            OUTPUT_FILE="${1#--output-file=}"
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

[ -n "$EVENT_NAME" ] || die "缺少事件名（--event-name 或 GITHUB_EVENT_NAME）"
[ -n "$REF_TYPE" ] || die "缺少 ref 类型（--ref-type 或 GITHUB_REF_TYPE）"
[ -n "$REF_NAME" ] || die "缺少 ref 名称（--ref-name 或 GITHUB_REF_NAME）"
[ -n "$REPOSITORY" ] || die "缺少仓库名（--repository 或 GITHUB_REPOSITORY）"

case "$PUBLISH_INPUT" in
    true|false) ;;
    "") PUBLISH_INPUT="false" ;;
    *) die "publish 输入必须是 true 或 false（实际为 \"$PUBLISH_INPUT\"）" ;;
esac

[ -d "$REPO_ROOT" ] || die "仓库根目录不存在：$REPO_ROOT"
REPO_ROOT="$(cd "$REPO_ROOT" && pwd)"

# Validates Cargo.toml [workspace.package].version against APP_VERSION,
# APP_USER_AGENT, HELP_TEXT and the CLI test assertion.
VERSION="$("$SCRIPT_DIR/check-version.sh" --root "$REPO_ROOT" --print-version-only)" \
    || die "版本一致性校验失败，已中止构建与发布"
EXPECTED_TAG="v$VERSION"

case "$VERSION" in
    *-*) PRERELEASE="true" ;;
    *) PRERELEASE="false" ;;
esac

PUBLISH="false"

check_tag_matches_version() {
    if [ "$REF_NAME" != "$EXPECTED_TAG" ]; then
        die "tag 与版本不一致：当前 tag 为 \"$REF_NAME\"，但 Cargo.toml workspace 版本为 \"$VERSION\"，期望 tag 为 \"$EXPECTED_TAG\"。请先同步版本号（Cargo.toml / APP_VERSION / HELP_TEXT / cli_tests.rs）再推送 tag。"
    fi
}

case "$EVENT_NAME" in
    push)
        [ "$REF_TYPE" = "tag" ] || die "push 事件只在推送 v* tag 时允许构建校验（当前 ref_type=\"$REF_TYPE\"，ref=\"$REF_NAME\"）"
        check_tag_matches_version
        # Tag pushes are build/verify only. Publishing requires an explicit
        # workflow_dispatch with publish=true and manual approval of the release environment.
        PUBLISH="false"
        echo "跳过发布：推送 tag 仅执行构建、校验、SBOM 与合规扫描；发布需在匹配 tag 上手动触发 workflow_dispatch 并设置 publish=true，经人工审批后执行。"
        ;;
    workflow_dispatch)
        if [ "$PUBLISH_INPUT" = "true" ]; then
            [ "$REF_TYPE" = "tag" ] || die "手动发布（publish=true）仅允许在匹配的 v* tag 上执行：当前 ref_type=\"$REF_TYPE\"，ref=\"$REF_NAME\"。请从对应 tag 手动运行，或保持 publish=false 仅构建校验。"
            check_tag_matches_version
            [ "$REPOSITORY" = "$TARGET_REPO" ] || die "手动发布仅允许在 $TARGET_REPO 执行，当前仓库为 $REPOSITORY"
            PUBLISH="true"
        else
            # Default workflow_dispatch: build and verify only. If it runs on a tag,
            # still fail fast on a tag/version mismatch instead of building misleading assets.
            if [ "$REF_TYPE" = "tag" ]; then
                check_tag_matches_version
            fi
            PUBLISH="false"
        fi
        ;;
    *)
        die "不支持的事件：\"$EVENT_NAME\"（仅支持 push 与 workflow_dispatch）"
        ;;
esac

write_output() {
    if [ -n "$OUTPUT_FILE" ]; then
        printf '%s\n' "$1" >> "$OUTPUT_FILE"
    fi
}

write_output "version=$VERSION"
write_output "tag=$EXPECTED_TAG"
write_output "prerelease=$PRERELEASE"
write_output "publish=$PUBLISH"

echo "发布前校验通过：version=$VERSION tag=$EXPECTED_TAG prerelease=$PRERELEASE publish=$PUBLISH repo=$REPOSITORY"
