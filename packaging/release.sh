#!/usr/bin/env bash
# Stage TuneUnseal release assets, generate SHA256SUMS.txt, create/update a GitHub
# Release as draft, verify uploads, then publish. Intended to run in the publish job
# of .github/workflows/package.yml, but can be exercised locally with a mock `gh`.
# Usage: packaging/release.sh --version VERSION --tag TAG --assets-dir DIR [--repo REPO]
#
# Safety model:
#   - Draft releases: upload all assets with --clobber (safe because a draft is not
#     published), verify remote names/checksums, then flip draft=false in one PATCH.
#   - Already-published releases: never use --clobber on existing published assets.
#     Changed assets are first uploaded under unique `staging-*` names and verified,
#     then old assets are renamed to `backup-*`, staging assets renamed to the final
#     names, and the result is verified again. Only after that are backup assets
#     deleted. Any failure rolls back by deleting this run's new assets and renaming
#     the original backup assets back to their original names.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
TARGET_REPO="yyn0210/tuneunseal"

VERSION=""
TAG=""
ASSETS_DIR=""
REPO="$TARGET_REPO"

WORK_DIR="$(mktemp -d)"
cleanup() {
    rm -rf "$WORK_DIR"
}
trap cleanup EXIT

die() {
    echo "错误：$*" >&2
    exit 1
}

# Remove a token from any captured stdout/stderr before printing it. The token is
# never written to our own logs; this protects against unexpected gh echo output.
sanitize() {
    local content="$1"
    if [ -n "${GH_TOKEN:-}" ]; then
        local line
        while IFS= read -r line || [ -n "$line" ]; do
            printf '%s\n' "${line//"$GH_TOKEN"/***}"
        done <<< "$content"
    else
        printf '%s\n' "$content"
    fi
}

captured_gh_error() {
    local out="${1:-}" err="${2:-}" text=""
    if [ -n "$out" ] && [ -f "$out" ]; then
        text+="$(cat "$out")"
    fi
    if [ -n "$err" ] && [ -f "$err" ]; then
        if [ -n "$text" ]; then
            text+=$'\n'
        fi
        text+="$(cat "$err")"
    fi
    sanitize "$text"
}

usage() {
    cat <<'EOF'
用法：packaging/release.sh --version VERSION --tag TAG --assets-dir DIR [--repo OWNER/REPO]

选项：
  --version VERSION    workspace 版本（例如 0.2.0 或 0.2.1-beta.1）
  --tag TAG            触发发布的 tag，必须等于 vVERSION
  --assets-dir DIR     已下载的三平台产物目录（可同时包含各平台 SHA256SUMS-*.txt）
  --repo OWNER/REPO    目标 GitHub 仓库，仅允许 yyn0210/tuneunseal
  -h, --help           显示本帮助

环境变量：
  GH_TOKEN             发布用 GitHub Token（GitHub Actions 中为内置 GITHUB_TOKEN；不会打印）
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
        --version)
            [ $# -ge 2 ] || die "--version 需要一个参数"
            VERSION="$2"
            shift 2
            ;;
        --version=*)
            VERSION="${1#--version=}"
            shift
            ;;
        --tag)
            [ $# -ge 2 ] || die "--tag 需要一个参数"
            TAG="$2"
            shift 2
            ;;
        --tag=*)
            TAG="${1#--tag=}"
            shift
            ;;
        --assets-dir)
            [ $# -ge 2 ] || die "--assets-dir 需要一个目录参数"
            ASSETS_DIR="$2"
            shift 2
            ;;
        --assets-dir=*)
            ASSETS_DIR="${1#--assets-dir=}"
            shift
            ;;
        --repo)
            [ $# -ge 2 ] || die "--repo 需要一个参数"
            REPO="$2"
            shift 2
            ;;
        --repo=*)
            REPO="${1#--repo=}"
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

[ -n "$VERSION" ] || die "缺少 --version"
[ -n "$TAG" ] || die "缺少 --tag"
[ -n "$ASSETS_DIR" ] || die "缺少 --assets-dir"

if ! printf '%s\n' "$VERSION" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$'; then
    die "版本号 \"$VERSION\" 不是受支持的 semver 格式（x.y.z 或 x.y.z-<prerelease>）"
fi
EXPECTED_TAG="v$VERSION"
if [ "$TAG" != "$EXPECTED_TAG" ]; then
    die "tag 与版本不一致：tag 为 \"$TAG\"，版本为 \"$VERSION\"，期望 tag 为 \"$EXPECTED_TAG\""
fi
if [ "$REPO" != "$TARGET_REPO" ]; then
    die "仅允许发布到 ${TARGET_REPO}，当前仓库为 $REPO"
fi

# Direct invocation defense: re-check the workspace version consistency even when
# release.sh is run outside the workflow (the workflow also validates in preflight).
[ -x "$SCRIPT_DIR/check-version.sh" ] || die "缺少版本校验脚本：$SCRIPT_DIR/check-version.sh"
if ! REPO_VERSION="$("$SCRIPT_DIR/check-version.sh" --root "$REPO_ROOT" --print-version-only 2>"$WORK_DIR/check-version.err")"; then
    die "版本一致性校验失败：$(captured_gh_error "" "$WORK_DIR/check-version.err")"
fi
if [ "$REPO_VERSION" != "$VERSION" ]; then
    die "--version 与仓库实际版本不一致：参数为 \"$VERSION\"，仓库 workspace 版本为 \"$REPO_VERSION\""
fi

case "$VERSION" in
    *-*) PRERELEASE="true"; MAKE_LATEST="false" ;;
    *) PRERELEASE="false"; MAKE_LATEST="true" ;;
esac

command -v gh >/dev/null 2>&1 || die "缺少 gh CLI"
[ -n "${GH_TOKEN:-}" ] || die "缺少 GH_TOKEN（GitHub Actions 中由内置 GITHUB_TOKEN 提供）"
[ -d "$ASSETS_DIR" ] || die "产物目录不存在：$ASSETS_DIR"
ASSETS_DIR="$(cd "$ASSETS_DIR" && pwd)"

REPO_OWNER="${REPO%%/*}"
REPO_NAME="${REPO##*/}"

if command -v sha256sum >/dev/null 2>&1; then
    SHA256_CMD=(sha256sum)
elif command -v shasum >/dev/null 2>&1; then
    SHA256_CMD=(shasum -a 256)
else
    die "缺少 sha256sum 或 shasum 命令"
fi

hash_file() {
    "${SHA256_CMD[@]}" "$1" | awk '{print $1}'
}

verify_sums_in_dir() {
    local dir="$1"
    local sums="$2"
    (cd "$dir" && "${SHA256_CMD[@]}" -c "$sums")
}

# 1. Verify all three platforms' artifacts are present and non-empty.
ASSETS=()
add_asset() {
    local name="$1"
    local path="$ASSETS_DIR/$name"
    [ -f "$path" ] || die "缺少发布资产：${name}（产物目录：${ASSETS_DIR}）"
    [ -s "$path" ] || die "发布资产为空文件：$name"
    ASSETS+=("$name")
}

add_asset "TuneUnseal-$VERSION-Setup.exe"
add_asset "TuneUnseal-$VERSION-linux-x86_64.deb"
add_asset "TuneUnseal-$VERSION-linux-x86_64.tar.gz"
add_asset "tuneunseal-sbom-$VERSION.cdx.json"
for legal_asset in LICENSE NOTICE THIRD_PARTY_NOTICES.md PRIVACY.md TERMS.md COPYRIGHT.md TAKEDOWN.md SECURITY.md; do
    add_asset "$legal_asset"
done
for signing_status_asset in SIGNING_STATUS-windows.txt SIGNING_STATUS-macos.txt; do
    if [ -f "$ASSETS_DIR/$signing_status_asset" ]; then
        add_asset "$signing_status_asset"
    fi
done

UNIVERSAL_DMG="TuneUnseal-$VERSION-macos-universal.dmg"
ARM64_DMG="TuneUnseal-$VERSION-macos-arm64.dmg"
X64_DMG="TuneUnseal-$VERSION-macos-x64.dmg"
if [ -f "$ASSETS_DIR/$UNIVERSAL_DMG" ]; then
    [ ! -f "$ASSETS_DIR/$ARM64_DMG" ] && [ ! -f "$ASSETS_DIR/$X64_DMG" ] \
        || die "同时存在 macOS universal 与 dual 产物，无法确定发布内容；请清理产物目录后重试"
    add_asset "$UNIVERSAL_DMG"
elif [ -f "$ASSETS_DIR/$ARM64_DMG" ] && [ -f "$ASSETS_DIR/$X64_DMG" ]; then
    add_asset "$ARM64_DMG"
    add_asset "$X64_DMG"
elif [ -f "$ASSETS_DIR/$ARM64_DMG" ] || [ -f "$ASSETS_DIR/$X64_DMG" ]; then
    die "macOS 产物不完整：dual 模式必须同时提供 $ARM64_DMG 与 $X64_DMG"
else
    die "缺少 macOS 安装包：期望 ${UNIVERSAL_DMG}，或同时提供 $ARM64_DMG 与 $X64_DMG"
fi

# If per-platform manifests are present, check them too before trusting the files.
for platform_sums in SHA256SUMS-windows.txt SHA256SUMS-linux.txt SHA256SUMS-macos.txt; do
    if [ -f "$ASSETS_DIR/$platform_sums" ]; then
        verify_sums_in_dir "$ASSETS_DIR" "$platform_sums" >/dev/null \
            || die "平台校验和文件校验失败：$platform_sums"
    fi
done

# 2. Generate unified SHA256SUMS.txt from the actual downloaded artifacts.
SUMS_NAME="SHA256SUMS.txt"
SUMS_PATH="$ASSETS_DIR/$SUMS_NAME"
SUMS_TMP="$WORK_DIR/$SUMS_NAME"
: > "$SUMS_TMP"
for name in "${ASSETS[@]}"; do
    printf '%s  %s\n' "$(hash_file "$ASSETS_DIR/$name")" "$name" >> "$SUMS_TMP"
done
cp "$SUMS_TMP" "$SUMS_PATH"
verify_sums_in_dir "$ASSETS_DIR" "$SUMS_PATH" >/dev/null \
    || die "SHA256SUMS.txt 自检失败"
if grep -Fq "  $SUMS_NAME" "$SUMS_PATH"; then
    die "SHA256SUMS.txt 不应包含自身"
fi
echo "已生成并通过自检：${SUMS_PATH}（覆盖 ${#ASSETS[@]} 个发布资产）"

# 3. Build Chinese release notes, embedding generated commit/merge notes.
CHANGES_FILE="$WORK_DIR/changes.md"
if gh api --method POST "repos/$REPO/releases/generate-notes" -f "tag_name=$TAG" --jq '.body' \
    > "$CHANGES_FILE" 2> "$WORK_DIR/generate-notes.err" && [ -s "$CHANGES_FILE" ]; then
    echo "已获取 GitHub 自动生成的版本变更记录"
else
    echo "提示：GitHub generate-notes 不可用：$(captured_gh_error "" "$WORK_DIR/generate-notes.err")；回退到本地 git 历史生成版本变更记录" >&2
    : > "$CHANGES_FILE"
    if command -v git >/dev/null 2>&1 && git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
        PREV_TAG="$(git describe --tags --abbrev=0 --match 'v*' "${TAG}^" 2>/dev/null || true)"
        if [ -n "$PREV_TAG" ]; then
            git log --pretty=format:'- %h %s' "$PREV_TAG..$TAG" >> "$CHANGES_FILE" 2>/dev/null || true
        else
            git log --pretty=format:'- %h %s' -n 50 "$TAG" >> "$CHANGES_FILE" 2>/dev/null || true
        fi
    fi
    if [ ! -s "$CHANGES_FILE" ]; then
        printf '%s\n' "- 无法自动获取变更记录，请查看仓库提交历史。" > "$CHANGES_FILE"
    fi
fi

TITLE="TuneUnseal v$VERSION"
NOTES_FILE="$WORK_DIR/release-notes.md"
{
    if [ "$PRERELEASE" = "true" ]; then
        printf '%s\n' '> **预发布版本（prerelease）**：此版本不会设为 latest，请优先选择正式版本。' ''
    fi
    printf '%s\n' '## 本版本变更' ''
    cat "$CHANGES_FILE"
    printf '\n\n%s\n\n' '## 安装包'
    printf '%s\n' '| 平台 | 文件 | 架构 | 最低系统要求 |' '| --- | --- | --- | --- |'
    for name in "${ASSETS[@]}"; do
        case "$name" in
            *-Setup.exe)
                printf '| Windows | `%s` | x64 | Windows 10（x64） |\n' "$name"
                ;;
            *.deb)
                printf '| Linux | `%s` | x86_64 | Ubuntu 22.04+ 等现代 x86_64 桌面发行版 |\n' "$name"
                ;;
            *.tar.gz)
                printf '| Linux | `%s` | x86_64 | 现代 x86_64 桌面发行版（解压即用） |\n' "$name"
                ;;
            *-macos-universal.dmg)
                printf '| macOS | `%s` | universal（arm64 + x86_64） | macOS 11.0+ |\n' "$name"
                ;;
            *-macos-arm64.dmg)
                printf '| macOS | `%s` | arm64（Apple Silicon） | macOS 11.0+ |\n' "$name"
                ;;
            *-macos-x64.dmg)
                printf '| macOS | `%s` | x86_64（Intel） | macOS 11.0+ |\n' "$name"
                ;;
        esac
    done
    printf '\n%s\n\n' '## 合规文件与 SBOM'
    printf '%s\n' '本 Release 同时附带以下合规文件与软件物料清单（也随各平台安装包分发）：' ''
    for name in "${ASSETS[@]}"; do
        case "$name" in
            LICENSE|NOTICE|THIRD_PARTY_NOTICES.md|PRIVACY.md|TERMS.md|COPYRIGHT.md|TAKEDOWN.md|SECURITY.md|tuneunseal-sbom-*.cdx.json)
                printf -- '- `%s`\n' "$name"
                ;;
        esac
    done
    printf '\n%s\n\n' '## 安装与首次打开'
    printf '%s\n' \
        "- **Windows**：运行 \`TuneUnseal-$VERSION-Setup.exe\`，按向导完成按用户安装（默认安装到 \`%LOCALAPPDATA%\\Programs\\TuneUnseal\`，无需管理员权限），安装后可执行 \`tuneunseal --version\` 确认版本为 \`$VERSION\`。" \
        "- **Linux**：\`sudo apt-get install -y ./TuneUnseal-$VERSION-linux-x86_64.deb\`，或解压 \`TuneUnseal-$VERSION-linux-x86_64.tar.gz\` 后运行 \`./TuneUnseal-$VERSION/tuneunseal\`。若为精简桌面环境，请按 README 补充 Wayland/Vulkan/fontconfig 等运行库。" \
        '- **macOS**：打开 dmg，将 `TuneUnseal.app` 拖入“应用程序”。首次打开若被 Gatekeeper 拦截，可在 Finder 中右键应用选择“打开”并再次确认，或到“系统设置 → 隐私与安全性”点击“仍要打开”。'
    printf '\n%s\n\n' '## 校验下载文件'
    printf '%s\n' '请将本 Release 的全部资产与 `SHA256SUMS.txt` 下载到同一目录后执行：' ''
    printf '%s\n' '```bash' 'sha256sum -c SHA256SUMS.txt        # Linux' 'shasum -a 256 -c SHA256SUMS.txt    # macOS' '```' ''
    printf '%s\n' "Windows PowerShell 可执行 \`Get-FileHash .\\TuneUnseal-$VERSION-Setup.exe -Algorithm SHA256\`（或 \`certutil -hashfile TuneUnseal-$VERSION-Setup.exe SHA256\`），与 \`SHA256SUMS.txt\` 中对应摘要比对。"
    WINDOWS_SIGN_STATUS="blocked"
    MACOS_SIGN_STATUS="blocked"
    if [ -f "$ASSETS_DIR/SIGNING_STATUS-windows.txt" ] && grep -Fq 'SIGNING_STATUS: signed' "$ASSETS_DIR/SIGNING_STATUS-windows.txt"; then
        WINDOWS_SIGN_STATUS="signed"
    fi
    if [ -f "$ASSETS_DIR/SIGNING_STATUS-macos.txt" ] && grep -Fq 'SIGNING_STATUS: signed' "$ASSETS_DIR/SIGNING_STATUS-macos.txt"; then
        MACOS_SIGN_STATUS="signed"
    fi
    printf '\n%s\n\n' '## 代码签名、公证与过渡策略'
    if [ "$WINDOWS_SIGN_STATUS" = "signed" ]; then
        printf '%s\n' '- Windows 安装包已通过 Authenticode 签名校验。'
    else
        printf '%s\n' \
            '- 本版本 Windows 安装包**未做代码签名与公证**（未配置 Authenticode 证书，`SIGNING_STATUS: blocked`）。' \
            '- Windows 首次运行安装包时可能出现 SmartScreen“未知发布者”提示，请核对上方 SHA-256 后选择“仍要运行”。'
    fi
    if [ "$MACOS_SIGN_STATUS" = "signed" ]; then
        printf '%s\n' '- macOS 应用已完成 Apple Developer ID 签名与公证，并通过 `stapler` 装订。'
    else
        printf '%s\n' \
            '- 本版本 macOS 应用**未做 Apple Developer ID 签名与 notarization（公证）**（凭证未配置，仅 ad-hoc 签名，`SIGNING_STATUS: blocked`）。' \
            '- macOS 首次打开时可能提示“无法验证开发者”，请按上文 Gatekeeper 说明在“隐私与安全性”中允许打开，或对已安装应用执行 `xattr -dr com.apple.quarantine /Applications/TuneUnseal.app`。' \
            '- 上述提示属未签名/未公证的预期行为，不代表安装包已被签名或公证。'
    fi
    if [ "$WINDOWS_SIGN_STATUS" != "signed" ] || [ "$MACOS_SIGN_STATUS" != "signed" ]; then
        printf '%s\n' '- **过渡策略**：签名/公证凭证未全部就绪期间，应用内自动安装更新关闭（`AUTO_INSTALL_ENABLED = false`）；更新确认弹层仅提供“打开下载目录”，请按本页 SHA-256 与平台签名校验说明手动安装。'
    fi
    printf '\n%s\n\n' '## 更多说明'
    printf '%s\n' \
        "- 完整安装、打包与发版说明见 [README](https://github.com/$TARGET_REPO/blob/$TAG/README.md) 与 [docs/packaging.md](https://github.com/$TARGET_REPO/blob/$TAG/docs/packaging.md)。" \
        "- 本次发布未包含自动更新清单（\`tuneunseal.update.v2\`，Ed25519 签名）的部署或上传；应用无默认更新地址，需自行部署 HTTPS 清单与签名安装包。"
} > "$NOTES_FILE"

# ---------------------------------------------------------------------------
# GitHub helpers
# ---------------------------------------------------------------------------

# GraphQL `repository.release(tagName:)` is draft-aware: unlike the REST
# `/releases/tags/{tag}` endpoint (which returns 404 for drafts), it returns a
# draft release for tokens with repository push access (GITHUB_TOKEN contents: write).
RELEASE_QUERY='query($owner: String!, $name: String!, $tag: String!) {
  repository(owner: $owner, name: $name) {
    release(tagName: $tag) {
      databaseId
      isDraft
      isPrerelease
      name
      url
      tagName
    }
  }
}'
# Use the ASCII unit separator (a non-whitespace IFS character) instead of TSV:
# bash `read` collapses empty tab-separated fields, which would shift columns when a
# Release has no name (name null/empty).
RELEASE_JQ='.data.repository.release | if . == null then "NONE" else [.databaseId, .isDraft, .isPrerelease, (.name // ""), .url, .tagName] | map(tostring) | join("\u001f") end'

RELEASE_ID=""
IS_DRAFT=""
IS_PRERELEASE=""
RELEASE_NAME=""
RELEASE_URL=""
RELEASE_TAG=""

fetch_release() {
    local out="$WORK_DIR/release-info.tsv" err="$WORK_DIR/release-query.err"
    if ! gh api graphql \
        -f query="$RELEASE_QUERY" \
        -f owner="$REPO_OWNER" \
        -f name="$REPO_NAME" \
        -f tag="$TAG" \
        --jq "$RELEASE_JQ" >"$out" 2>"$err"; then
        die "查询 Release 失败（GraphQL）：$(captured_gh_error "$out" "$err")"
    fi
    local line
    line="$(cat "$out")"
    if [ -z "$line" ] || [ "$line" = "NONE" ]; then
        RELEASE_ID=""; IS_DRAFT=""; IS_PRERELEASE=""; RELEASE_NAME=""; RELEASE_URL=""; RELEASE_TAG=""
        return 1
    fi
    IFS=$'\x1f' read -r RELEASE_ID IS_DRAFT IS_PRERELEASE RELEASE_NAME RELEASE_URL RELEASE_TAG <<< "$line"
    [ -n "$RELEASE_ID" ] || die "无法解析 Release 查询结果：$line"
    if [ "$RELEASE_TAG" != "$TAG" ]; then
        die "查询到的 Release tag 不一致：期望 ${TAG}，实际 $RELEASE_TAG"
    fi
    return 0
}

list_release_assets() {
    local out="$1" err="$WORK_DIR/assets-list.err"
    if ! gh api --paginate "repos/$REPO/releases/$RELEASE_ID/assets?per_page=100" \
        --jq '.[] | [.id, .name] | @tsv' >"$out" 2>"$err"; then
        die "查询 Release 远端资产失败：$(captured_gh_error "" "$err")"
    fi
}

asset_id_by_name() {
    local name="$1" list="$2"
    awk -F '\t' -v n="$name" '$2 == n { print $1; exit }' "$list" 2>/dev/null || true
}

asset_name_by_id() {
    local id="$1" list="$2"
    awk -F '\t' -v id="$id" '$1 == id { print $2; exit }' "$list" 2>/dev/null || true
}

is_expected_asset_name() {
    local candidate="$1" n
    for n in "${ASSETS[@]}" "$SUMS_NAME"; do
        [ "$n" = "$candidate" ] && return 0
    done
    return 1
}

# Refuse Releases that carry assets this script does not manage (leftover
# staging-*/backup-* from an interrupted run, or an old macOS dmg after switching
# between universal and dual), so a publish never silently leaves stale assets.
assert_expected_assets_only() {
    local list="$1" context="$2" id name
    while IFS=$'\t' read -r id name; do
        [ -n "$name" ] || continue
        if ! is_expected_asset_name "$name"; then
            die "${context}：Release 包含非预期资产：${name}；为避免误删或遗留旧资产，请手动清理该资产后重跑"
        fi
    done < "$list"
}

# Download a named asset into dir. Caller handles failures (needed for rollback paths).
try_download_asset() {
    local name="$1" dir="$2"
    mkdir -p "$dir"
    if ! gh release download "$TAG" --repo "$REPO" --pattern "$name" --dir "$dir" --clobber \
        >"$WORK_DIR/download.out" 2>"$WORK_DIR/download.err"; then
        GH_LAST_ERROR="$(captured_gh_error "$WORK_DIR/download.out" "$WORK_DIR/download.err")"
        return 1
    fi
    if [ ! -f "$dir/$name" ]; then
        GH_LAST_ERROR="下载后未找到文件：$name"
        return 1
    fi
    return 0
}

VERIFY_ERROR=""
# verify_remote_assets [allow_backup]
# When allow_backup=1, backup-$RUN_TOKEN-* assets are temporarily allowed while the
# published-release swap is still mid-flight (they are deleted before success).
verify_remote_assets() {
    local allow_backup="${1:-0}"
    local verify_dir="$WORK_DIR/verify" remote_list="$WORK_DIR/remote-assets.tsv"
    local name id
    rm -rf "$verify_dir"
    mkdir -p "$verify_dir"
    if ! gh api --paginate "repos/$REPO/releases/$RELEASE_ID/assets?per_page=100" \
        --jq '.[] | [.id, .name] | @tsv' >"$remote_list" 2>"$WORK_DIR/verify-list.err"; then
        VERIFY_ERROR="查询 Release 远端资产失败：$(captured_gh_error "" "$WORK_DIR/verify-list.err")"
        return 1
    fi
    for name in "${ASSETS[@]}" "$SUMS_NAME"; do
        id="$(asset_id_by_name "$name" "$remote_list")"
        if [ -z "$id" ]; then
            VERIFY_ERROR="Release 远端资产缺失：$name"
            return 1
        fi
    done
    while IFS=$'\t' read -r id name; do
        [ -n "$name" ] || continue
        is_expected_asset_name "$name" && continue
        if [ "$allow_backup" = "1" ]; then
            case "$name" in
                backup-"$RUN_TOKEN"-*) continue ;;
            esac
        fi
        VERIFY_ERROR="Release 包含非预期资产：${name}；请手动清理后重跑"
        return 1
    done < "$remote_list"
    for name in "${ASSETS[@]}" "$SUMS_NAME"; do
        if ! try_download_asset "$name" "$verify_dir"; then
            VERIFY_ERROR="下载远端资产复核失败：${name}：$GH_LAST_ERROR"
            return 1
        fi
    done
    if ! verify_sums_in_dir "$verify_dir" "$SUMS_PATH" >"$WORK_DIR/verify-sums.out" 2>&1; then
        VERIFY_ERROR="远端下载资产与本地 SHA256SUMS.txt 校验不一致：$(captured_gh_error "$WORK_DIR/verify-sums.out" "")"
        return 1
    fi
    # The downloaded manifest itself must match the locally generated file byte-for-byte.
    if ! cmp -s "$verify_dir/$SUMS_NAME" "$SUMS_PATH"; then
        VERIFY_ERROR="远端下载的 SHA256SUMS.txt 与本地生成内容不一致"
        return 1
    fi
    return 0
}

remote_asset_name_by_id() {
    local id="$1" list="$WORK_DIR/rename-check.tsv"
    if ! gh api --paginate "repos/$REPO/releases/$RELEASE_ID/assets?per_page=100" \
        --jq '.[] | [.id, .name] | @tsv' >"$list" 2>/dev/null; then
        return 1
    fi
    asset_name_by_id "$id" "$list"
}

rename_asset_once() {
    local id="$1" new_name="$2" out="$WORK_DIR/rename.out" err="$WORK_DIR/rename.err"
    local actual remote_actual
    if ! gh api --method PATCH "repos/$REPO/releases/assets/$id" \
        -f "name=$new_name" --jq '.name' >"$out" 2>"$err"; then
        GH_LAST_ERROR="$(captured_gh_error "$out" "$err")"
        # The rename may have succeeded server-side even though the response was lost;
        # confirm against the remote asset list before treating it as a failure.
        remote_actual="$(remote_asset_name_by_id "$id" || true)"
        if [ "$remote_actual" = "$new_name" ]; then
            echo "提示：重命名响应异常，但远端资产 id=$id 已确认改名为 ${new_name}，按成功处理" >&2
            return 0
        fi
        return 1
    fi
    actual="$(cat "$out")"
    if [ "$actual" != "$new_name" ]; then
        remote_actual="$(remote_asset_name_by_id "$id" || true)"
        if [ "$remote_actual" = "$new_name" ]; then
            echo "提示：重命名返回名称不符，但远端资产 id=$id 已确认改名为 ${new_name}，按成功处理" >&2
            return 0
        fi
        GH_LAST_ERROR="重命名返回名称不符：期望 ${new_name}，实际 $actual"
        return 1
    fi
    return 0
}

rename_asset_retry() {
    local id="$1" new_name="$2"
    for _ in 1 2 3; do
        if rename_asset_once "$id" "$new_name"; then
            return 0
        fi
    done
    return 1
}

delete_asset_retry() {
    local id="$1" out="$WORK_DIR/delete-asset.out" err="$WORK_DIR/delete-asset.err" actual
    for _ in 1 2 3; do
        if gh api --method DELETE "repos/$REPO/releases/assets/$id" >"$out" 2>"$err"; then
            return 0
        fi
        # A DELETE whose response was lost may already have removed the asset;
        # confirm against the remote asset list so retries stay idempotent.
        if actual="$(remote_asset_name_by_id "$id")"; then
            if [ -z "$actual" ]; then
                echo "提示：删除资产响应异常，但远端已确认 id=$id 不存在，按成功处理" >&2
                return 0
            fi
        fi
    done
    GH_LAST_ERROR="$(captured_gh_error "$out" "$err")"
    return 1
}

# ---------------------------------------------------------------------------
# 4. Find existing release for this tag (draft-aware), or create a draft.
# ---------------------------------------------------------------------------
if fetch_release; then
    echo "发现已有 Release（id=$RELEASE_ID, draft=$IS_DRAFT, prerelease=${IS_PRERELEASE}），将复用并刷新资产与说明"
else
    echo "未找到同 tag Release，创建 draft Release：${TITLE}（tag=$TAG, prerelease=${PRERELEASE}）"
    create_args=(release create "$TAG" --repo "$REPO" --draft --title "$TITLE" --notes-file "$NOTES_FILE")
    if [ "$PRERELEASE" = "true" ]; then
        create_args+=(--prerelease)
    fi
    if ! gh "${create_args[@]}" >"$WORK_DIR/release-create.out" 2>"$WORK_DIR/release-create.err"; then
        die "创建 draft Release 失败：$(captured_gh_error "$WORK_DIR/release-create.out" "$WORK_DIR/release-create.err")"
    fi
    if ! fetch_release; then
        die "创建 draft Release 后未能通过 GraphQL 查询到 Release（tag=${TAG}）"
    fi
    [ "$IS_DRAFT" = "true" ] || die "新创建的 Release 状态异常：期望 draft，实际 draft=$IS_DRAFT"
    echo "已创建 draft Release（id=${RELEASE_ID}）"
fi

# ---------------------------------------------------------------------------
# 5. Upload / update assets with failure protection.
# ---------------------------------------------------------------------------
if [ "$IS_DRAFT" = "true" ]; then
    UPLOAD_FILES=()
    for name in "${ASSETS[@]}"; do
        UPLOAD_FILES+=("$ASSETS_DIR/$name")
    done
    UPLOAD_FILES+=("$SUMS_PATH")
    echo "上传 ${#ASSETS[@]} 个发布资产与 $SUMS_NAME 到 draft Release $TAG"
    # Draft releases are not public; --clobber is safe here. A failed rerun leaves
    # the release as draft and the next run re-uploads every asset.
    if ! gh release upload "$TAG" "${UPLOAD_FILES[@]}" --repo "$REPO" --clobber \
        >"$WORK_DIR/upload.out" 2>"$WORK_DIR/upload.err"; then
        die "上传 Release 资产失败：$(captured_gh_error "$WORK_DIR/upload.out" "$WORK_DIR/upload.err")；草稿保持 draft 状态，重跑可恢复"
    fi
    if ! verify_remote_assets; then
        die "${VERIFY_ERROR}；草稿保持 draft 状态，重跑可恢复"
    fi
    echo "远端资产名称与 SHA-256 复核通过"
else
    # Already-published Release: never --clobber existing assets. Only assets whose
    # content changed (or is missing) are staged and swapped with rollback protection.
    BEFORE_LIST="$WORK_DIR/assets-before.tsv"
    list_release_assets "$BEFORE_LIST"
    assert_expected_assets_only "$BEFORE_LIST" "已发布 Release"
    BACKUP_DIR="$WORK_DIR/published-backup"
    rm -rf "$BACKUP_DIR"
    mkdir -p "$BACKUP_DIR"

    CHANGED_NAMES=()
    for name in "${ASSETS[@]}" "$SUMS_NAME"; do
        existing_id="$(asset_id_by_name "$name" "$BEFORE_LIST")"
        if [ -n "$existing_id" ]; then
            if ! try_download_asset "$name" "$BACKUP_DIR"; then
                die "备份已发布 Release 现有资产失败：${name}：$GH_LAST_ERROR"
            fi
            if [ "$(hash_file "$BACKUP_DIR/$name")" != "$(hash_file "$ASSETS_DIR/$name")" ]; then
                CHANGED_NAMES+=("$name")
            fi
        else
            CHANGED_NAMES+=("$name")
        fi
    done

    if [ "${#CHANGED_NAMES[@]}" -eq 0 ]; then
        echo "已发布 Release 的资产内容与本次产物完全一致，跳过资产替换"
        if ! verify_remote_assets; then
            die "${VERIFY_ERROR}；未对已发布 Release 做任何资产改动"
        fi
        echo "远端资产名称与 SHA-256 复核通过"
    else
        echo "已发布 Release 需要更新 ${#CHANGED_NAMES[@]} 个资产：${CHANGED_NAMES[*]}"
        # Include the run attempt and a random suffix so two attempts of the same
        # GitHub run never collide on staging-*/backup-* names if a previous attempt
        # left residual assets behind.
        RUN_TOKEN="${GITHUB_RUN_ID:-local}-${GITHUB_RUN_ATTEMPT:-0}-${RANDOM}${RANDOM}"
        STAGE_FILES_DIR="$WORK_DIR/staging-files"
        rm -rf "$STAGE_FILES_DIR"
        mkdir -p "$STAGE_FILES_DIR"

        STAGE_NAMES=()
        STAGE_IDS=()
        BACKUP_NAMES=()
        OLD_IDS=()
        MOVED_OLD_INDICES=()

        # 5a. Upload every changed asset under a unique staging-* name first. Original
        # published assets are untouched until all new bytes are uploaded and verified.
        cleanup_stage_names_pre_swap() {
            local list="$WORK_DIR/assets-cleanup.tsv" cname cid failed=0
            if ! gh api --paginate "repos/$REPO/releases/$RELEASE_ID/assets?per_page=100" \
                --jq '.[] | [.id, .name] | @tsv' >"$list" 2>/dev/null; then
                return 1
            fi
            while IFS=$'\t' read -r cid cname; do
                case "$cname" in
                    staging-"$RUN_TOKEN"-*)
                        delete_asset_retry "$cid" || failed=1
                        ;;
                esac
            done < "$list"
            return "$failed"
        }

        cleanup_stage_or_die() {
            local message="$1"
            if cleanup_stage_names_pre_swap; then
                die "${message}；已清理本次临时资产，已发布 Release 原有资产未改动"
            else
                die "${message}；清理本次临时资产失败，原有资产未被删除，但远端可能残留 staging-$RUN_TOKEN-* 资产，请手动清理后重跑"
            fi
        }

        for i in "${!CHANGED_NAMES[@]}"; do
            name="${CHANGED_NAMES[$i]}"
            stage_name="staging-$RUN_TOKEN-$i-$name"
            STAGE_NAMES+=("$stage_name")
            BACKUP_NAMES+=("backup-$RUN_TOKEN-$i-$name")
            old_id="$(asset_id_by_name "$name" "$BEFORE_LIST")"
            OLD_IDS+=("$old_id")
            cp "$ASSETS_DIR/$name" "$STAGE_FILES_DIR/$stage_name"
            echo "上传临时资产：$stage_name"
            if ! gh release upload "$TAG" "$STAGE_FILES_DIR/$stage_name" --repo "$REPO" \
                >"$WORK_DIR/stage-upload.out" 2>"$WORK_DIR/stage-upload.err"; then
                err_text="$(captured_gh_error "$WORK_DIR/stage-upload.out" "$WORK_DIR/stage-upload.err")"
                cleanup_stage_or_die "上传临时资产失败（${stage_name}）：$err_text"
            fi
        done

        # Resolve staging asset ids and verify their downloaded bytes before swapping.
        STAGE_LIST="$WORK_DIR/assets-staged.tsv"
        list_release_assets "$STAGE_LIST"
        for i in "${!STAGE_NAMES[@]}"; do
            sid="$(asset_id_by_name "${STAGE_NAMES[$i]}" "$STAGE_LIST")"
            if [ -z "$sid" ]; then
                cleanup_stage_or_die "上传后未找到临时资产：${STAGE_NAMES[$i]}"
            fi
            STAGE_IDS+=("$sid")
        done
        STAGE_VERIFY_DIR="$WORK_DIR/stage-verify"
        rm -rf "$STAGE_VERIFY_DIR"
        mkdir -p "$STAGE_VERIFY_DIR"
        for i in "${!STAGE_NAMES[@]}"; do
            if ! try_download_asset "${STAGE_NAMES[$i]}" "$STAGE_VERIFY_DIR"; then
                cleanup_stage_or_die "下载临时资产复核失败（${STAGE_NAMES[$i]}）：$GH_LAST_ERROR"
            fi
            if ! cmp -s "$STAGE_VERIFY_DIR/${STAGE_NAMES[$i]}" "$ASSETS_DIR/${CHANGED_NAMES[$i]}"; then
                cleanup_stage_or_die "临时资产校验不一致：${STAGE_NAMES[$i]}"
            fi
        done

        # Roll back by reconciling against the remote asset list: delete every new
        # asset by id, then restore every backup-$RUN_TOKEN-* asset from the fresh
        # remote list even if its rename response was lost or the old id mapping is
        # stale. This also makes rollback idempotent when retried.
        rollback_published_swap() {
            local rb_failed=0 j id aid aname orig current_list="$WORK_DIR/rollback-assets.tsv"
            for j in "${!STAGE_IDS[@]}"; do
                id="${STAGE_IDS[$j]}"
                if ! delete_asset_retry "$id"; then
                    echo "错误：回滚删除新资产失败（id=$id, name=${CHANGED_NAMES[$j]}）：$GH_LAST_ERROR" >&2
                    rb_failed=1
                fi
            done
            if ! gh api --paginate "repos/$REPO/releases/$RELEASE_ID/assets?per_page=100" \
                --jq '.[] | [.id, .name] | @tsv' >"$current_list" 2>"$WORK_DIR/rollback-list.err"; then
                echo "错误：回滚查询远端资产失败：$(captured_gh_error "" "$WORK_DIR/rollback-list.err")" >&2
                return 1
            fi
            while IFS=$'\t' read -r aid aname; do
                [ -n "$aname" ] || continue
                case "$aname" in
                    backup-"$RUN_TOKEN"-*)
                        orig="${aname#backup-$RUN_TOKEN-}"
                        orig="${orig#*-}"
                        if ! rename_asset_retry "$aid" "$orig"; then
                            echo "错误：回滚恢复旧资产失败（id=$aid, backup=$aname, 目标=${orig}）：$GH_LAST_ERROR" >&2
                            rb_failed=1
                        fi
                        ;;
                esac
            done < "$current_list"
            return "$rb_failed"
        }

        fail_published_swap() {
            IN_SWAP=0
            local message="$1"
            if rollback_published_swap; then
                die "${message}；已回滚：新上传的替换/临时资产已删除，原有 Release 资产已完整恢复"
            else
                die "${message}；回滚未完全成功：原有资产可能仍在 backup-* 名称或部分新资产仍存在，请按上方错误信息手动恢复后重跑"
            fi
        }

        # 5b. Rename old assets to backup-* names, then staging-* assets to final names.
        # During this critical section a TERM/INT signal triggers the same rollback.
        IN_SWAP=0
        trap 'if [ "${IN_SWAP:-0}" = "1" ]; then IN_SWAP=0; echo "收到中断信号，正在回滚已发布 Release 资产..." >&2; rollback_published_swap || true; fi; exit 143' TERM INT
        IN_SWAP=1
        for i in "${!CHANGED_NAMES[@]}"; do
            old_id="${OLD_IDS[$i]}"
            [ -n "$old_id" ] || continue
            if ! rename_asset_once "$old_id" "${BACKUP_NAMES[$i]}"; then
                fail_published_swap "重命名旧资产为备份失败（id=$old_id, backup=${BACKUP_NAMES[$i]}）：$GH_LAST_ERROR"
            fi
            MOVED_OLD_INDICES+=("$i")
        done

        for i in "${!CHANGED_NAMES[@]}"; do
            if ! rename_asset_once "${STAGE_IDS[$i]}" "${CHANGED_NAMES[$i]}"; then
                fail_published_swap "将临时资产切换为正式名称失败（${STAGE_NAMES[$i]} -> ${CHANGED_NAMES[$i]}）：$GH_LAST_ERROR"
            fi
        done

        # 5c. Final remote verification while old backup assets still exist.
        if ! verify_remote_assets 1; then
            fail_published_swap "$VERIFY_ERROR"
        fi
        IN_SWAP=0

        # 5d. Verification passed; now remove the old backup assets.
        for i in "${MOVED_OLD_INDICES[@]}"; do
            if ! delete_asset_retry "${OLD_IDS[$i]}"; then
                die "新资产已校验通过，但删除旧备份资产失败（id=${OLD_IDS[$i]}, backup=${BACKUP_NAMES[$i]}）：${GH_LAST_ERROR}；请手动删除该备份后重跑"
            fi
        done
        # Confirm no staging-*/backup-* or other unexpected assets remain.
        FINAL_LIST="$WORK_DIR/assets-final.tsv"
        list_release_assets "$FINAL_LIST"
        assert_expected_assets_only "$FINAL_LIST" "资产替换后"
        echo "已发布 Release 的资产安全替换并通过远端复核（无 --clobber）"
    fi
fi

# ---------------------------------------------------------------------------
# 6. Refresh title/notes and publish a draft (or refresh flags on an existing
#    published release). make_latest is only set when transitioning draft -> published,
#    so re-running an older tag does not move the repository's latest pointer.
# ---------------------------------------------------------------------------
# GitHub REST PATCH /repos/{owner}/{repo}/releases/{id} uses `name` for the
# release title; it has no `title` field (gh release edit --title maps to name).
PATCH_ARGS=(--method PATCH "repos/$REPO/releases/$RELEASE_ID"
    -F "name=$TITLE" -F "body=@$NOTES_FILE" -F "prerelease=$PRERELEASE")
if [ "$IS_DRAFT" = "true" ]; then
    PATCH_ARGS+=(-f "make_latest=$MAKE_LATEST" -F "draft=false")
    echo "将 draft Release 转为发布状态（prerelease=$PRERELEASE, make_latest=${MAKE_LATEST}）"
else
    echo "Release 已是发布状态，刷新标题/说明与预发布标记（prerelease=${PRERELEASE}，不改动 make_latest）"
fi
if ! gh api "${PATCH_ARGS[@]}" --jq '.html_url' \
    >"$WORK_DIR/publish.out" 2>"$WORK_DIR/publish.err"; then
    die "发布/更新 Release 失败：$(captured_gh_error "$WORK_DIR/publish.out" "$WORK_DIR/publish.err")"
fi

# 7. Final confirmation of published state and flags via draft-aware GraphQL.
if ! fetch_release; then
    die "发布后未能查询到 Release（tag=${TAG}）"
fi
[ "$IS_DRAFT" = "false" ] || die "Release 最终状态仍为 draft"
[ "$IS_PRERELEASE" = "$PRERELEASE" ] || die "Release prerelease 标记不符：期望 ${PRERELEASE}，实际 $IS_PRERELEASE"
[ "$RELEASE_NAME" = "$TITLE" ] || die "Release 标题不符：期望 \"$TITLE\"，实际 \"$RELEASE_NAME\""

echo "Release 发布完成：$RELEASE_URL"
echo "标题：$RELEASE_NAME"
echo "资产：${ASSETS[*]} $SUMS_NAME"
