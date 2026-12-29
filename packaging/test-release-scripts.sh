#!/usr/bin/env bash
# Local tests for packaging/release-preflight.sh and packaging/release.sh.
# Uses a mock `gh` CLI that matches real GitHub behavior for the cases that matter:
#   - REST GET /releases/tags/{tag} returns 404 for draft releases; draft-aware
#     GraphQL-style release lookup returns drafts and published releases.
#   - `gh release upload --clobber` deletes the existing same-name asset BEFORE
#     uploading the replacement, so a failed upload after deletion loses it.
# Never contacts GitHub or creates a real Release.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
PREFLIGHT="$REPO_ROOT/packaging/release-preflight.sh"
RELEASE="$REPO_ROOT/packaging/release.sh"
CHECK_VERSION="$REPO_ROOT/packaging/check-version.sh"
TMP_ROOT="$(mktemp -d)"
trap 'rm -rf "$TMP_ROOT"' EXIT

# Read the repository version dynamically so version bumps do not silently
# break the fixtures or preflight expectations.
CURRENT_VERSION="$("$CHECK_VERSION" --root "$REPO_ROOT" --print-version-only)"
[ -n "$CURRENT_VERSION" ] || { echo "无法从 $REPO_ROOT/packaging/check-version.sh 读取当前版本" >&2; exit 1; }
CURRENT_VERSION_SED="$(printf '%s' "$CURRENT_VERSION" | sed 's/\./\\./g')"
MISMATCH_VERSION="9.9.9"
if [ "$MISMATCH_VERSION" = "$CURRENT_VERSION" ]; then
    MISMATCH_VERSION="9.9.8"
fi

PASS=0
FAIL=0
pass() { PASS=$((PASS + 1)); echo "PASS: $*"; }
fail_test() { FAIL=$((FAIL + 1)); echo "FAIL: $*" >&2; }
assert_eq() {
    local expected="$1" actual="$2" label="$3"
    if [ "$expected" = "$actual" ]; then
        pass "$label"
    else
        fail_test "${label}（期望 \"$expected\"，实际 \"$actual\"）"
    fi
}
assert_contains() {
    local haystack="$1" needle="$2" label="$3"
    case "$haystack" in
        *"$needle"*) pass "$label" ;;
        *) fail_test "${label}（未找到 \"$needle\"）" ;;
    esac
}
assert_not_contains() {
    local haystack="$1" needle="$2" label="$3"
    case "$haystack" in
        *"$needle"*) fail_test "${label}（不应找到 \"$needle\"）" ;;
        *) pass "$label" ;;
    esac
}
assert_file_equals() {
    local expected_file="$1" actual_file="$2" label="$3"
    if cmp -s "$expected_file" "$actual_file"; then
        pass "$label"
    else
        fail_test "${label}（文件内容不一致：$expected_file vs ${actual_file}）"
    fi
}

hash_of() {
    sha256sum "$1" | awk '{print $1}'
}

# ---------------------------------------------------------------------------
# Mock gh CLI
# ---------------------------------------------------------------------------
MOCK_BIN="$TMP_ROOT/bin"
mkdir -p "$MOCK_BIN"
cat > "$MOCK_BIN/gh" <<'MOCK_GH'
#!/usr/bin/env bash
set -euo pipefail
STATE="${MOCK_GH_STATE:?}"
REL="$STATE/release"
LOG="$STATE/gh.log"
echo "$*" >> "$LOG"

asset_id_for_name() {
    awk -F '\t' -v n="$1" '$2 == n { print $1; exit }' "$REL/asset_ids.tsv" 2>/dev/null || true
}
asset_name_for_id() {
    awk -F '\t' -v id="$1" '$1 == id { print $2; exit }' "$REL/asset_ids.tsv" 2>/dev/null || true
}
remove_asset_meta_name() {
    local name="$1" tmp="$REL/asset_ids.tmp.$$"
    awk -F '\t' -v n="$name" '$2 != n' "$REL/asset_ids.tsv" > "$tmp" && mv "$tmp" "$REL/asset_ids.tsv"
}
remove_asset_meta_id() {
    local id="$1" tmp="$REL/asset_ids.tmp.$$"
    awk -F '\t' -v id="$id" '$1 != id' "$REL/asset_ids.tsv" > "$tmp" && mv "$tmp" "$REL/asset_ids.tsv"
}
delete_asset_by_id() {
    local id="$1" name
    [ -n "$id" ] || return 1
    name="$(asset_name_for_id "$id")"
    [ -n "$name" ] || return 1
    rm -f "$REL/assets/$name"
    remove_asset_meta_id "$id"
}
add_uploaded_asset() {
    local src="$1" name="$2" next_id
    next_id=$(( $(cat "$REL/next_asset_id" 2>/dev/null || echo 5000) + 1 ))
    echo "$next_id" > "$REL/next_asset_id"
    cp "$src" "$REL/assets/$name"
    printf '%s\t%s\n' "$next_id" "$name" >> "$REL/asset_ids.tsv"
}

if [ "$1" = "api" ]; then
    shift
    method="GET"
    endpoint=""
    jq_expr=""
    fields=()
    while [ $# -gt 0 ]; do
        case "$1" in
            --method|-X) method="$2"; shift 2 ;;
            --jq|-q) jq_expr="$2"; shift 2 ;;
            -f|-F) fields+=("$2"); shift 2 ;;
            --paginate|--slurp) shift ;;
            -*) shift ;;
            *) endpoint="$1"; shift ;;
        esac
    done

    # Draft-aware GraphQL release lookup (repository.release(tagName:)).
    if [ "$endpoint" = "graphql" ]; then
        case "$jq_expr" in
            *'.data.repository.release'*'join("\u001f")'*) ;;
            *) echo "mock: unexpected graphql jq expression: $jq_expr" >&2; exit 1 ;;
        esac
        has_query=0; has_owner=0; has_name=0; has_tag=0
        for f in "${fields[@]}"; do
            case "$f" in
                query=*'release(tagName:'*) has_query=1 ;;
                owner=*) has_owner=1 ;;
                name=*) has_name=1 ;;
                tag=*) has_tag=1 ;;
            esac
        done
        if [ "$has_query" -ne 1 ] || [ "$has_owner" -ne 1 ] || [ "$has_name" -ne 1 ] || [ "$has_tag" -ne 1 ]; then
            echo "mock: graphql query/variables incomplete: ${fields[*]}" >&2
            exit 1
        fi
        if [ "${MOCK_FAIL_GRAPHQL:-0}" = "1" ]; then
            echo "HTTP 500: mock graphql failure" >&2
            exit 1
        fi
        if [ -f "$REL/exists" ]; then
            sep=$'\x1f'
            printf '%s\x1f%s\x1f%s\x1f%s\x1f%s\x1f%s\n' \
                "$(cat "$REL/id")" "$(cat "$REL/draft")" "$(cat "$REL/prerelease")" \
                "$(cat "$REL/title")" "$(cat "$REL/url")" "$(cat "$REL/tag")"
        else
            printf 'NONE\n'
        fi
        exit 0
    fi

    if printf '%s' "$endpoint" | grep -q 'releases/generate-notes'; then
        if [ "${MOCK_FAIL_GENERATE_NOTES:-0}" = "1" ]; then
            if [ "${MOCK_LEAK_TOKEN:-0}" = "1" ]; then
                echo "mock generate-notes failure with leaked token ${GH_TOKEN:-<unset>}" >&2
            else
                echo "mock generate-notes failure" >&2
            fi
            exit 1
        fi
        printf '%s\n' "### What's Changed" "- feat: mock change"
        exit 0
    fi

    # Real REST semantics: GET /releases/tags/{tag} only returns a PUBLISHED release.
    if printf '%s' "$endpoint" | grep -q 'releases/tags/'; then
        [ -f "$REL/exists" ] || { echo "HTTP 404: Not Found" >&2; exit 1; }
        if [ "$(cat "$REL/draft")" = "true" ]; then
            echo "HTTP 404: Not Found (draft is not visible via REST releases/tags)" >&2
            exit 1
        fi
        case "$jq_expr" in
            .id) cat "$REL/id" ;;
            .draft) cat "$REL/draft" ;;
            .prerelease) cat "$REL/prerelease" ;;
            .name) cat "$REL/title" ;;
            .html_url) cat "$REL/url" ;;
            *) echo "mock: unsupported jq $jq_expr" >&2; exit 1 ;;
        esac
        exit 0
    fi

    # Release asset operations: /repos/{owner}/{repo}/releases/assets/{asset_id}
    if printf '%s' "$endpoint" | grep -qE 'releases/assets/[0-9]+$'; then
        asset_id="${endpoint##*/}"
        current_name="$(asset_name_for_id "$asset_id")"
        [ -n "$current_name" ] || { echo "HTTP 404: asset not found ($asset_id)" >&2; exit 1; }
        if [ "$method" = "DELETE" ]; then
            if [ "${MOCK_FAIL_DELETE_ASSET:-0}" = "1" ]; then
                echo "mock delete asset failure (id=$asset_id, name=$current_name)" >&2
                exit 1
            fi
            delete_asset_by_id "$asset_id" || { echo "mock: delete failed" >&2; exit 1; }
            if [ -n "${MOCK_LOST_DELETE_PREFIX:-}" ]; then
                case "$current_name" in
                    "$MOCK_LOST_DELETE_PREFIX"*)
                        # Simulate a delete that succeeded server-side but whose response
                        # was lost: state changed, client gets a non-zero exit.
                        echo "mock: lost delete response ($current_name)" >&2
                        exit 1
                        ;;
                esac
            fi
            exit 0
        fi
        if [ "$method" = "PATCH" ]; then
            new_name=""
            for f in "${fields[@]}"; do
                case "$f" in
                    name=*) new_name="${f#name=}" ;;
                    *) echo "mock: unsupported asset field $f" >&2; exit 1 ;;
                esac
            done
            [ -n "$new_name" ] || { echo "mock: asset PATCH missing name" >&2; exit 1; }
            if [ -n "${MOCK_FAIL_RENAME_TO:-}" ] && [ "$new_name" = "$MOCK_FAIL_RENAME_TO" ]; then
                used="$(cat "$STATE/rename_fail_used" 2>/dev/null || echo 0)"
                times="${MOCK_FAIL_RENAME_TIMES:-1}"
                if [ "$used" -lt "$times" ]; then
                    echo $((used + 1)) > "$STATE/rename_fail_used"
                    echo "mock rename failure: $current_name -> $new_name" >&2
                    exit 1
                fi
            fi
            existing_id="$(asset_id_for_name "$new_name")"
            if [ -n "$existing_id" ] && [ "$existing_id" != "$asset_id" ]; then
                echo "HTTP 422: asset name already exists: $new_name" >&2
                exit 1
            fi
            mv "$REL/assets/$current_name" "$REL/assets/$new_name"
            tmp="$REL/asset_ids.tmp.$$"
            awk -F '\t' -v id="$asset_id" -v n="$new_name" 'BEGIN { OFS="\t" } $1 == id { $2 = n } { print }' \
                "$REL/asset_ids.tsv" > "$tmp" && mv "$tmp" "$REL/asset_ids.tsv"
            if [ -n "${MOCK_LOST_RENAME_PREFIX:-}" ]; then
                case "$new_name" in
                    "$MOCK_LOST_RENAME_PREFIX"*)
                        # Simulate a rename that succeeded server-side but whose response
                        # was lost: state changed, client gets a non-zero exit.
                        echo "mock: lost rename response ($current_name -> $new_name)" >&2
                        exit 1
                        ;;
                esac
            fi
            printf '%s\n' "$new_name"
            exit 0
        fi
        echo "mock: unsupported asset method $method" >&2
        exit 1
    fi

    # List release assets by release id.
    if printf '%s' "$endpoint" | grep -qE 'releases/[0-9]+/assets'; then
        [ -f "$REL/exists" ] || { echo "HTTP 404: Not Found" >&2; exit 1; }
        if [ -f "$REL/asset_ids.tsv" ]; then
            while IFS=$'\t' read -r aid aname; do
                [ -n "$aid" ] && [ -f "$REL/assets/$aname" ] && printf '%s\t%s\n' "$aid" "$aname"
            done < "$REL/asset_ids.tsv"
        fi
        exit 0
    fi

    # PATCH/GET release by numeric id.
    if printf '%s' "$endpoint" | grep -qE 'releases/[0-9]+$'; then
        [ -f "$REL/exists" ] || { echo "HTTP 404: Not Found" >&2; exit 1; }
        if [ "$method" = "PATCH" ]; then
            for f in "${fields[@]}"; do
                case "$f" in
                    draft=*) echo "${f#draft=}" > "$REL/draft" ;;
                    prerelease=*) echo "${f#prerelease=}" > "$REL/prerelease" ;;
                    make_latest=*) echo "${f#make_latest=}" > "$REL/latest" ;;
                    name=*) echo "${f#name=}" > "$REL/title" ;;
                    title=*) echo "mock: GitHub Release PATCH rejects unknown field 'title' (release title is 'name')" >&2; exit 1 ;;
                    body=@*) cp "${f#body=@}" "$REL/body" ;;
                    *) echo "mock: unsupported release field $f" >&2; exit 1 ;;
                esac
            done
            echo $(( $(cat "$REL/patch_count" 2>/dev/null || echo 0) + 1 )) > "$REL/patch_count"
            cat "$REL/url"
            exit 0
        fi
        case "$jq_expr" in
            .id) cat "$REL/id" ;;
            .draft) cat "$REL/draft" ;;
            .prerelease) cat "$REL/prerelease" ;;
            .name) cat "$REL/title" ;;
            .html_url) cat "$REL/url" ;;
            *) echo "mock: unsupported release jq $jq_expr" >&2; exit 1 ;;
        esac
        exit 0
    fi

    echo "mock: unsupported api endpoint $endpoint" >&2
    exit 1
fi

if [ "$1" = "release" ] && [ "$2" = "create" ]; then
    shift 2
    tag="$1"; shift
    draft="false"; prerelease="false"; title=""; notes_file=""
    while [ $# -gt 0 ]; do
        case "$1" in
            --repo) shift 2 ;;
            --draft) draft="true"; shift ;;
            --prerelease) prerelease="true"; shift ;;
            --title) title="$2"; shift 2 ;;
            --notes-file) notes_file="$2"; shift 2 ;;
            *) echo "mock: unknown create arg $1" >&2; exit 1 ;;
        esac
    done
    if [ -d "$REL" ]; then
        echo "HTTP 422: a release with the same tag already exists" >&2
        exit 1
    fi
    mkdir -p "$REL/assets"
    echo 1 > "$REL/exists"
    echo $(( $(cat "$STATE/next_id" 2>/dev/null || echo 1000) + 1 )) > "$REL/id"
    echo "$tag" > "$REL/tag"
    echo "$draft" > "$REL/draft"
    echo "$prerelease" > "$REL/prerelease"
    echo "" > "$REL/latest"
    echo "$title" > "$REL/title"
    cp "$notes_file" "$REL/body"
    echo "https://github.com/${REL_OWNER:-yyn0210}/tuneunseal/releases/tag/$tag" > "$REL/url"
    : > "$REL/asset_ids.tsv"
    echo 5000 > "$REL/next_asset_id"
    echo $(( $(cat "$STATE/create_count" 2>/dev/null || echo 0) + 1 )) > "$STATE/create_count"
    exit 0
fi

if [ "$1" = "release" ] && [ "$2" = "upload" ]; then
    shift 2
    shift # tag
    files=(); clobber=0
    while [ $# -gt 0 ]; do
        case "$1" in
            --repo) shift 2 ;;
            --clobber) clobber=1; shift ;;
            -*) shift ;;
            *) files+=("$1"); shift ;;
        esac
    done
    [ -f "$REL/exists" ] || { echo "HTTP 404: release not found" >&2; exit 1; }
    uploaded_this=0
    for f in "${files[@]}"; do
        name="$(basename "$f")"
        existing_id="$(asset_id_for_name "$name")"
        if [ -n "$existing_id" ]; then
            if [ "$clobber" != "1" ]; then
                echo "HTTP 422: asset already exists: $name" >&2
                exit 1
            fi
            # Match real gh release upload --clobber: delete old asset before uploading.
            rm -f "$REL/assets/$name"
            remove_asset_meta_name "$name"
            echo "mock: deleted existing asset '$name' before upload (--clobber)" >&2
        fi
        if [ "${MOCK_FAIL_UPLOAD:-0}" = "1" ]; then
            echo "mock upload failure on $name (after clobber deletion if any)" >&2
            exit 1
        fi
        if [ -n "${MOCK_FAIL_UPLOAD_ON:-}" ]; then
            case "$name" in
                *"$MOCK_FAIL_UPLOAD_ON"*)
                    echo "mock upload failure on $name (after clobber deletion if any)" >&2
                    exit 1
                    ;;
            esac
        fi
        if [ -n "${MOCK_FAIL_UPLOAD_AFTER:-}" ] && [ "$uploaded_this" -ge "$MOCK_FAIL_UPLOAD_AFTER" ]; then
            echo "mock upload failure after $uploaded_this successful uploads in this invocation" >&2
            exit 1
        fi
        add_uploaded_asset "$f" "$name"
        uploaded_this=$((uploaded_this + 1))
        echo $(( $(cat "$REL/upload_count" 2>/dev/null || echo 0) + 1 )) > "$REL/upload_count"
    done
    exit 0
fi

if [ "$1" = "release" ] && [ "$2" = "edit" ]; then
    shift 2
    shift # tag
    while [ $# -gt 0 ]; do
        case "$1" in
            --repo) shift 2 ;;
            --title) echo "$2" > "$REL/title"; shift 2 ;;
            --notes-file) cp "$2" "$REL/body"; shift 2 ;;
            *) shift ;;
        esac
    done
    exit 0
fi

if [ "$1" = "release" ] && [ "$2" = "download" ]; then
    shift 2
    shift # tag
    pattern=""; dir=""
    while [ $# -gt 0 ]; do
        case "$1" in
            --repo) shift 2 ;;
            --pattern) pattern="$2"; shift 2 ;;
            --dir) dir="$2"; shift 2 ;;
            --clobber) shift ;;
            *) shift ;;
        esac
    done
    if [ "${MOCK_FAIL_DOWNLOAD:-0}" = "1" ]; then
        echo "mock download failure" >&2
        exit 1
    fi
    if [ -n "${MOCK_FAIL_DOWNLOAD_PATTERN:-}" ] && [ "$pattern" = "$MOCK_FAIL_DOWNLOAD_PATTERN" ]; then
        echo "mock download failure for pattern $pattern" >&2
        exit 1
    fi
    [ -f "$REL/assets/$pattern" ] || { echo "mock: asset not found: $pattern" >&2; exit 1; }
    mkdir -p "$dir"
    if [ -n "${MOCK_CORRUPT_DOWNLOAD_PATTERN:-}" ] && [ "$pattern" = "$MOCK_CORRUPT_DOWNLOAD_PATTERN" ]; then
        printf 'corrupted-download-%s\n' "$pattern" > "$dir/$pattern"
        exit 0
    fi
    if [ -n "${MOCK_CORRUPT_DOWNLOAD_PREFIX:-}" ]; then
        case "$pattern" in
            "$MOCK_CORRUPT_DOWNLOAD_PREFIX"*)
                printf 'corrupted-download-%s\n' "$pattern" > "$dir/$pattern"
                exit 0
                ;;
        esac
    fi
    cp "$REL/assets/$pattern" "$dir/$pattern"
    exit 0
fi

echo "mock: unsupported gh invocation: $*" >&2
exit 1
MOCK_GH
chmod +x "$MOCK_BIN/gh"

# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------
make_root() {
    local dir="$1" version="$2"
    mkdir -p "$dir/crates/tuneunseal-core/src" "$dir/crates/tuneunseal-app/src" \
        "$dir/crates/tuneunseal-app/tests" "$dir/packaging"
    cp "$CHECK_VERSION" "$dir/packaging/check-version.sh"
    cp "$PREFLIGHT" "$dir/packaging/release-preflight.sh"
    chmod +x "$dir/packaging/check-version.sh" "$dir/packaging/release-preflight.sh"
    sed "s/$CURRENT_VERSION_SED/$version/g" "$REPO_ROOT/Cargo.toml" > "$dir/Cargo.toml"
    sed "s/$CURRENT_VERSION_SED/$version/g" "$REPO_ROOT/Cargo.lock" > "$dir/Cargo.lock"
    sed "s/$CURRENT_VERSION_SED/$version/g" "$REPO_ROOT/crates/tuneunseal-core/src/model.rs" > "$dir/crates/tuneunseal-core/src/model.rs"
    sed "s/$CURRENT_VERSION_SED/$version/g" "$REPO_ROOT/crates/tuneunseal-app/src/cli.rs" > "$dir/crates/tuneunseal-app/src/cli.rs"
    sed "s/$CURRENT_VERSION_SED/$version/g" "$REPO_ROOT/crates/tuneunseal-app/tests/cli_tests.rs" > "$dir/crates/tuneunseal-app/tests/cli_tests.rs"
}

make_release_root() {
    local dir="$1" version="$2"
    make_root "$dir" "$version"
    cp "$RELEASE" "$dir/packaging/release.sh"
    chmod +x "$dir/packaging/release.sh"
}

REG_ROOT="$TMP_ROOT/release-root-$CURRENT_VERSION"
make_release_root "$REG_ROOT" "$CURRENT_VERSION"
REGULAR_RELEASE="$REG_ROOT/packaging/release.sh"
PRE_ROOT="$TMP_ROOT/release-root-0.2.0-beta.1"
make_release_root "$PRE_ROOT" "0.2.0-beta.1"
PRE_RELEASE="$PRE_ROOT/packaging/release.sh"

OUT_FILE="$TMP_ROOT/github-output.txt"
run_preflight() {
    local root="$1" event="$2" ref_type="$3" ref_name="$4" publish_input="$5" repo="$6"
    : > "$OUT_FILE"
    PREFLIGHT_OUTPUT="$("$REPO_ROOT/packaging/release-preflight.sh" \
        --root "$root" --event-name "$event" --ref-type "$ref_type" --ref-name "$ref_name" \
        --publish-input "$publish_input" --repository "$repo" --output-file "$OUT_FILE" 2>&1)"
}

expect_preflight_ok() {
    local label="$1" root="$2" event="$3" ref_type="$4" ref_name="$5" publish_input="$6" repo="$7"
    local expected_publish="$8" expected_prerelease="$9"
    if run_preflight "$root" "$event" "$ref_type" "$ref_name" "$publish_input" "$repo"; then
        pass "$label 成功"
    else
        fail_test "$label 应成功，但失败：$PREFLIGHT_OUTPUT"
        return
    fi
    local line
    line="$(grep '^publish=' "$OUT_FILE" || true)"
    assert_eq "publish=$expected_publish" "$line" "$label publish=$expected_publish"
    line="$(grep '^prerelease=' "$OUT_FILE" || true)"
    assert_eq "prerelease=$expected_prerelease" "$line" "$label prerelease=$expected_prerelease"
}

expect_preflight_fail() {
    local label="$1" needle="$2" root="$3" event="$4" ref_type="$5" ref_name="$6" publish_input="$7" repo="$8"
    if run_preflight "$root" "$event" "$ref_type" "$ref_name" "$publish_input" "$repo"; then
        fail_test "$label 应失败，但退出码为 0：$PREFLIGHT_OUTPUT"
        return
    fi
    assert_contains "$PREFLIGHT_OUTPUT" "$needle" "$label 错误提示"
    if grep -q '^publish=true' "$OUT_FILE"; then
        fail_test "$label 失败路径不应输出 publish=true"
    else
        pass "$label 失败路径不输出 publish=true"
    fi
}

make_assets() {
    local dir="$1" version="$2" layout="${3:-universal}"
    mkdir -p "$dir"
    printf 'windows-%s\n' "$version" > "$dir/TuneUnseal-$version-Setup.exe"
    printf 'deb-%s\n' "$version" > "$dir/TuneUnseal-$version-linux-x86_64.deb"
    printf 'tar-%s\n' "$version" > "$dir/TuneUnseal-$version-linux-x86_64.tar.gz"
    if [ "$layout" = "universal" ]; then
        printf 'dmg-universal-%s\n' "$version" > "$dir/TuneUnseal-$version-macos-universal.dmg"
        (cd "$dir" && sha256sum "TuneUnseal-$version-macos-universal.dmg" > SHA256SUMS-macos.txt)
    elif [ "$layout" = "dual" ]; then
        printf 'dmg-arm64-%s\n' "$version" > "$dir/TuneUnseal-$version-macos-arm64.dmg"
        printf 'dmg-x64-%s\n' "$version" > "$dir/TuneUnseal-$version-macos-x64.dmg"
        (cd "$dir" && sha256sum "TuneUnseal-$version-macos-arm64.dmg" "TuneUnseal-$version-macos-x64.dmg" > SHA256SUMS-macos.txt)
    elif [ "$layout" = "incomplete-dual" ]; then
        printf 'dmg-arm64-%s\n' "$version" > "$dir/TuneUnseal-$version-macos-arm64.dmg"
    elif [ "$layout" = "both" ]; then
        printf 'dmg-universal\n' > "$dir/TuneUnseal-$version-macos-universal.dmg"
        printf 'dmg-arm64\n' > "$dir/TuneUnseal-$version-macos-arm64.dmg"
        printf 'dmg-x64\n' > "$dir/TuneUnseal-$version-macos-x64.dmg"
    fi
    printf '{"bomFormat":"CycloneDX","specVersion":"1.5","metadata":{"component":{"version":"%s"}},"components":[]}\n' "$version" > "$dir/tuneunseal-sbom-$version.cdx.json"
    printf '# Privacy %s\n与各音乐平台无任何关联、未获授权或认可\n' "$version" > "$dir/PRIVACY.md"
    printf '# Terms %s\n与各音乐平台无任何关联、未获授权或认可\n' "$version" > "$dir/TERMS.md"
    printf '# Copyright %s\n与各音乐平台无任何关联、未获授权或认可\nMPL-2.0\n' "$version" > "$dir/COPYRIGHT.md"
    printf '# Takedown %s\n投诉\n' "$version" > "$dir/TAKEDOWN.md"
    printf '# Security %s\n密钥\n' "$version" > "$dir/SECURITY.md"
    printf 'LicenseRef-NCL-1.0\n' > "$dir/LICENSE"
    printf 'NO CLAUDE License 1.0 (NCL-1.0)\n' > "$dir/NOTICE"
    printf 'MPL-2.0\nunlock-music\nkugou-crypto\n' > "$dir/THIRD_PARTY_NOTICES.md"
    (cd "$dir" && sha256sum "TuneUnseal-$version-Setup.exe" > SHA256SUMS-windows.txt)
    (cd "$dir" && sha256sum "TuneUnseal-$version-linux-x86_64.deb" "TuneUnseal-$version-linux-x86_64.tar.gz" > SHA256SUMS-linux.txt)
}

refresh_windows_sums() {
    local dir="$1" version="$2"
    (cd "$dir" && sha256sum "TuneUnseal-$version-Setup.exe" > SHA256SUMS-windows.txt)
}

refresh_linux_sums() {
    local dir="$1" version="$2"
    (cd "$dir" && sha256sum "TuneUnseal-$version-linux-x86_64.deb" "TuneUnseal-$version-linux-x86_64.tar.gz" > SHA256SUMS-linux.txt)
}

new_state() {
    local state="$1"
    rm -rf "$state"
    mkdir -p "$state"
}

clone_state() {
    local src="$1" dest="$2"
    rm -rf "$dest"
    cp -R "$src" "$dest"
}

TOKEN="test-token-should-not-print"
# Fixed fixture values for release.sh's staging token. Never inherit the host
# runner's GitHub Actions run id/attempt (CI sets them); the regression tests
# must produce the same staging names locally and in CI.
FIXTURE_RUN_ID="12345"
FIXTURE_RUN_ATTEMPT="2"
run_release() {
    local bin="$1" state="$2" assets="$3" version="$4" tag="$5" repo="${6:-yyn0210/tuneunseal}"
    env PATH="$MOCK_BIN:$PATH" MOCK_GH_STATE="$state" REL_OWNER="${repo%%/*}" GH_TOKEN="$TOKEN" \
        GITHUB_RUN_ID="$FIXTURE_RUN_ID" GITHUB_RUN_ATTEMPT="$FIXTURE_RUN_ATTEMPT" \
        MOCK_FAIL_GENERATE_NOTES="${MOCK_FAIL_GENERATE_NOTES:-0}" \
        MOCK_LEAK_TOKEN="${MOCK_LEAK_TOKEN:-0}" \
        MOCK_FAIL_UPLOAD="${MOCK_FAIL_UPLOAD:-0}" \
        MOCK_FAIL_UPLOAD_ON="${MOCK_FAIL_UPLOAD_ON:-}" \
        MOCK_FAIL_UPLOAD_AFTER="${MOCK_FAIL_UPLOAD_AFTER:-}" \
        MOCK_FAIL_DOWNLOAD="${MOCK_FAIL_DOWNLOAD:-0}" \
        MOCK_FAIL_DOWNLOAD_PATTERN="${MOCK_FAIL_DOWNLOAD_PATTERN:-}" \
        MOCK_CORRUPT_DOWNLOAD_PATTERN="${MOCK_CORRUPT_DOWNLOAD_PATTERN:-}" \
        MOCK_CORRUPT_DOWNLOAD_PREFIX="${MOCK_CORRUPT_DOWNLOAD_PREFIX:-}" \
        MOCK_FAIL_GRAPHQL="${MOCK_FAIL_GRAPHQL:-0}" \
        MOCK_FAIL_RENAME_TO="${MOCK_FAIL_RENAME_TO:-}" \
        MOCK_FAIL_RENAME_TIMES="${MOCK_FAIL_RENAME_TIMES:-1}" \
        MOCK_LOST_RENAME_PREFIX="${MOCK_LOST_RENAME_PREFIX:-}" \
        MOCK_LOST_DELETE_PREFIX="${MOCK_LOST_DELETE_PREFIX:-}" \
        MOCK_FAIL_DELETE_ASSET="${MOCK_FAIL_DELETE_ASSET:-0}" \
        "$bin" --version "$version" --tag "$tag" --assets-dir "$assets" --repo "$repo"
}

asset_names_in_release() {
    local state="$1"
    if [ -d "$state/release/assets" ]; then
        (cd "$state/release/assets" && ls -1 | sort)
    fi
}

assert_release_hashes_equal_baseline() {
    local baseline="$1" current="$2" label="$3"
    local names name ok=1 count=0
    names="$(asset_names_in_release "$baseline")"
    if [ "$names" != "$(asset_names_in_release "$current")" ]; then
        fail_test "$label 资产名称列表不一致"
        return
    fi
    while IFS= read -r name; do
        [ -n "$name" ] || continue
        count=$((count + 1))
        if ! cmp -s "$baseline/release/assets/$name" "$current/release/assets/$name"; then
            fail_test "$label 资产内容不一致：$name"
            ok=0
        fi
    done <<EOF
$names
EOF
    if [ "$ok" -eq 1 ]; then
        pass "${label}（${count} 个资产文件逐字节一致）"
    fi
}

assert_expected_assets_unchanged() {
    local baseline="$1" current="$2" label="$3"
    local name ok=1 count=0
    while IFS= read -r name; do
        [ -n "$name" ] || continue
        count=$((count + 1))
        if ! cmp -s "$baseline/release/assets/$name" "$current/release/assets/$name"; then
            fail_test "$label 资产内容不一致：$name"
            ok=0
        fi
    done <<EOF
$EXPECTED_UNIVERSAL_NAMES
EOF
    if [ "$ok" -eq 1 ]; then
        pass "${label}（${count} 个预期资产文件逐字节一致）"
    fi
}

assert_no_upload_clobber() {
    local log_text="$1" label="$2"
    local upload_lines
    upload_lines="$(printf '%s\n' "$log_text" | grep '^release upload ' || true)"
    if printf '%s\n' "$upload_lines" | grep -q -- '--clobber'; then
        fail_test "${label}（release upload 日志包含 --clobber）"
    else
        pass "$label"
    fi
}

# ---------------------------------------------------------------------------
# 1. Preflight / tag-version validation
# ---------------------------------------------------------------------------
echo "== preflight 校验 =="
expect_preflight_ok "推送匹配 tag（仅构建校验，禁止自动发布）" "$REPO_ROOT" push tag "v$CURRENT_VERSION" false yyn0210/tuneunseal false false
expect_preflight_fail "推送 tag 与版本不一致" "tag 与版本不一致" "$REPO_ROOT" push tag "v$MISMATCH_VERSION" false yyn0210/tuneunseal
expect_preflight_fail "非 tag ref 推送" "push 事件只在推送" "$REPO_ROOT" push branch main false yyn0210/tuneunseal
expect_preflight_ok "workflow_dispatch 默认不发布（分支）" "$REPO_ROOT" workflow_dispatch branch main false yyn0210/tuneunseal false false
expect_preflight_fail "workflow_dispatch 手动发布（分支）" "手动发布" "$REPO_ROOT" workflow_dispatch branch main true yyn0210/tuneunseal
expect_preflight_ok "workflow_dispatch 手动发布（匹配 tag）" "$REPO_ROOT" workflow_dispatch tag "v$CURRENT_VERSION" true yyn0210/tuneunseal true false
expect_preflight_fail "workflow_dispatch 手动发布（tag 不一致）" "tag 与版本不一致" "$REPO_ROOT" workflow_dispatch tag "v$MISMATCH_VERSION" true yyn0210/tuneunseal
expect_preflight_ok "fork tag 推送不发布" "$REPO_ROOT" push tag "v$CURRENT_VERSION" false other/tuneunseal false false
expect_preflight_fail "fork 手动发布" "仅允许在 yyn0210/tuneunseal" "$REPO_ROOT" workflow_dispatch tag "v$CURRENT_VERSION" true other/tuneunseal
expect_preflight_ok "仓库为 yyn0210/tuneunseal 的推送 tag 也不发布" "$REPO_ROOT" push tag "v$CURRENT_VERSION" false yyn0210/tuneunseal false false

PREFLIGHT_PRE_ROOT="$TMP_ROOT/prerelease-root"
make_root "$PREFLIGHT_PRE_ROOT" "0.2.0-beta.1"
expect_preflight_ok "预发布 tag 匹配（仅构建校验）" "$PREFLIGHT_PRE_ROOT" push tag v0.2.0-beta.1 false yyn0210/tuneunseal false true
expect_preflight_fail "预发布 tag 不一致" "tag 与版本不一致" "$PREFLIGHT_PRE_ROOT" push tag v0.2.0 false yyn0210/tuneunseal

BAD_ROOT="$TMP_ROOT/bad-version-root"
make_root "$BAD_ROOT" "0.2"
if "$BAD_ROOT/packaging/check-version.sh" --root "$BAD_ROOT" >/dev/null 2>&1; then
    fail_test "非法 semver 版本应被 check-version 拒绝"
else
    pass "非法 semver 版本被 check-version 拒绝"
fi

LOCK_ROOT="$TMP_ROOT/lock-mismatch-root"
make_root "$LOCK_ROOT" "0.2.0-beta.1"
cp "$REPO_ROOT/Cargo.lock" "$LOCK_ROOT/Cargo.lock"
if LOCK_OUT="$("$LOCK_ROOT/packaging/check-version.sh" --root "$LOCK_ROOT" 2>&1)"; then
    fail_test "Cargo.lock 中 workspace 包版本与 Cargo.toml 不一致时应被 check-version 拒绝"
else
    assert_contains "$LOCK_OUT" "Cargo.lock" "Cargo.lock 版本不一致时输出中文错误（提示锁定文件版本与 Cargo.toml 不一致）"
fi

# ---------------------------------------------------------------------------
# 2. release.sh input validation / version defense (no Release touched)
# ---------------------------------------------------------------------------
echo "== release.sh 输入校验 =="
V="$CURRENT_VERSION"
SETUP_NAME="TuneUnseal-$V-Setup.exe"
DEB_NAME="TuneUnseal-$V-linux-x86_64.deb"
TAR_NAME="TuneUnseal-$V-linux-x86_64.tar.gz"
DMG_NAME="TuneUnseal-$V-macos-universal.dmg"
SBOM_NAME="tuneunseal-sbom-$V.cdx.json"
LEGAL_ASSET_NAMES="LICENSE NOTICE THIRD_PARTY_NOTICES.md PRIVACY.md TERMS.md COPYRIGHT.md TAKEDOWN.md SECURITY.md"
EXPECTED_UNIVERSAL_NAMES="$(printf '%s\n' "$SETUP_NAME" "$DEB_NAME" "$TAR_NAME" "$DMG_NAME" "$SBOM_NAME" $LEGAL_ASSET_NAMES "SHA256SUMS.txt" | sort)"
EXPECTED_ASSET_COUNT=13

STATE="$TMP_ROOT/state-missing"
ASSETS="$TMP_ROOT/assets-missing"
new_state "$STATE"
make_assets "$ASSETS" "$V"
rm "$ASSETS/$SETUP_NAME"
if run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" 2> "$TMP_ROOT/missing.err"; then
    fail_test "缺少 Windows 产物应失败"
else
    assert_contains "$(cat "$TMP_ROOT/missing.err")" "缺少发布资产" "缺产物时输出明确错误"
fi
if [ -d "$STATE/release" ]; then fail_test "缺产物不应创建 Release"; else pass "缺产物不触碰 Release"; fi

STATE="$TMP_ROOT/state-bad-layout"
ASSETS="$TMP_ROOT/assets-incomplete-dual"
new_state "$STATE"
make_assets "$ASSETS" "$V" incomplete-dual
if run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" 2> "$TMP_ROOT/layout.err"; then
    fail_test "不完整 dual macOS 产物应失败"
else
    assert_contains "$(cat "$TMP_ROOT/layout.err")" "macOS 产物不完整" "不完整 dual 产物错误提示"
fi
ASSETS="$TMP_ROOT/assets-both"
rm -rf "$ASSETS"
make_assets "$ASSETS" "$V" both
if run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" 2> "$TMP_ROOT/both.err"; then
    fail_test "同时存在 universal 与 dual 产物应失败"
else
    assert_contains "$(cat "$TMP_ROOT/both.err")" "同时存在" "混合 macOS 产物错误提示"
fi

STATE="$TMP_ROOT/state-tag-check"
ASSETS="$TMP_ROOT/assets-tag-check"
new_state "$STATE"
make_assets "$ASSETS" "$V"
if run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v9.9.9" 2> "$TMP_ROOT/release-tag.err"; then
    fail_test "release.sh tag 不一致应失败"
else
    assert_contains "$(cat "$TMP_ROOT/release-tag.err")" "tag 与版本不一致" "release.sh tag 不一致提示"
fi
if run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" "fork/tuneunseal" 2> "$TMP_ROOT/repo.err"; then
    fail_test "release.sh fork 仓库应失败"
else
    assert_contains "$(cat "$TMP_ROOT/repo.err")" "仅允许发布到 yyn0210/tuneunseal" "release.sh 仓库限制提示"
fi
if run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$MISMATCH_VERSION" "v$MISMATCH_VERSION" 2> "$TMP_ROOT/version-defense.err"; then
    fail_test "release.sh 直接调用版本与仓库不一致应失败"
else
    assert_contains "$(cat "$TMP_ROOT/version-defense.err")" "--version 与仓库实际版本不一致" "release.sh 直接调用版本防御提示"
fi
if [ -d "$STATE/release" ]; then fail_test "校验失败不应创建 Release"; else pass "校验失败不创建 Release"; fi

# ---------------------------------------------------------------------------
# 3. First publish: draft visible to GraphQL (not REST tags), upload, verify, publish
# ---------------------------------------------------------------------------
echo "== 首次发布（draft -> 发布） =="
STATE="$TMP_ROOT/state-first-publish"
ASSETS="$TMP_ROOT/assets-first-publish"
new_state "$STATE"
make_assets "$ASSETS" "$V"
run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" > "$TMP_ROOT/first.log" 2>&1 || {
    fail_test "首次发布脚本应成功：$(cat "$TMP_ROOT/first.log")"
}
assert_eq "false" "$(cat "$STATE/release/draft")" "首次发布后 draft=false"
assert_eq "false" "$(cat "$STATE/release/prerelease")" "首次发布 prerelease=false"
assert_eq "true" "$(cat "$STATE/release/latest")" "首次发布 make_latest=true"
assert_eq "TuneUnseal v$V" "$(cat "$STATE/release/title")" "首次发布 Release 标题"
assert_eq "v$V" "$(cat "$STATE/release/tag")" "首次发布 Release tag"
assert_eq "1" "$(cat "$STATE/create_count")" "首次发布只创建 1 个 Release"
assert_eq "1" "$(cat "$STATE/release/patch_count")" "首次发布只执行 1 次发布 PATCH"
assert_eq "$EXPECTED_UNIVERSAL_NAMES" "$(asset_names_in_release "$STATE")" "首次发布资产集合正确（安装包、SBOM、合规文件与 SHA256SUMS.txt）"
if (cd "$STATE/release/assets" && sha256sum -c SHA256SUMS.txt >/dev/null); then
    pass "首次发布 SHA256SUMS.txt 校验通过"
else
    fail_test "首次发布 SHA256SUMS.txt 校验失败"
fi
assert_eq "$EXPECTED_ASSET_COUNT" "$(wc -l < "$STATE/release/assets/SHA256SUMS.txt" | tr -d ' ')" "SHA256SUMS.txt 覆盖全部 ${EXPECTED_ASSET_COUNT} 个发布资产"
assert_contains "$(cat "$STATE/release/assets/SHA256SUMS.txt")" "$SETUP_NAME" "SHA256SUMS.txt 含裸文件名"
assert_not_contains "$(cat "$STATE/release/assets/SHA256SUMS.txt")" "SHA256SUMS.txt" "SHA256SUMS.txt 不包含自身"
BODY="$(cat "$STATE/release/body")"
assert_contains "$BODY" "本版本变更" "首次发布正文含版本变更"
assert_contains "$BODY" "feat: mock change" "首次发布正文含自动生成变更"
assert_contains "$BODY" "SHA256SUMS.txt" "首次发布正文含校验方式"
assert_contains "$BODY" "未做代码签名与公证" "首次发布正文含未签名/未公证提示"
assert_contains "$BODY" "$SETUP_NAME" "首次发布正文含 Windows 资产"
assert_contains "$BODY" "$DEB_NAME" "首次发布正文含 Linux 资产"
assert_contains "$BODY" "$DMG_NAME" "首次发布正文含 macOS 资产"
assert_not_contains "$(cat "$TMP_ROOT/first.log")" "$TOKEN" "首次发布日志不打印 token"
if grep -q 'releases/tags/' "$STATE/gh.log"; then
    fail_test "release.sh 不应调用对 draft 返回 404 的 REST releases/tags 端点"
else
    pass "release.sh 使用 draft-aware GraphQL 查询，不调用 REST releases/tags"
fi
CREATE_LINE="$(grep -n '^release create ' "$STATE/gh.log" | head -n 1 | cut -d: -f1)"
UPLOAD_LINE="$(grep -n '^release upload .*--clobber' "$STATE/gh.log" | head -n 1 | cut -d: -f1)"
PUBLISH_LINE="$(grep -n '^api --method PATCH .*releases/[0-9]* .*draft=false' "$STATE/gh.log" | head -n 1 | cut -d: -f1)"
if [ -n "$CREATE_LINE" ] && [ -n "$UPLOAD_LINE" ] && [ -n "$PUBLISH_LINE" ] && [ "$CREATE_LINE" -lt "$UPLOAD_LINE" ] && [ "$UPLOAD_LINE" -lt "$PUBLISH_LINE" ]; then
    pass "首次发布顺序：创建 draft -> 上传 -> 校验后 publish PATCH（行 $CREATE_LINE < $UPLOAD_LINE < ${PUBLISH_LINE}）"
else
    fail_test "首次发布顺序异常：create=$CREATE_LINE upload=$UPLOAD_LINE publish=$PUBLISH_LINE"
fi

# ---------------------------------------------------------------------------
# 4. Draft recovery + real REST tags 404 + --clobber deletion timing
# ---------------------------------------------------------------------------
echo "== draft 404 语义、失败保持与重跑恢复 =="
STATE="$TMP_ROOT/state-upload-fail"
ASSETS="$TMP_ROOT/assets-upload-fail"
new_state "$STATE"
make_assets "$ASSETS" "$V"
if MOCK_FAIL_UPLOAD=1 run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" > "$TMP_ROOT/upload-fail.log" 2>&1; then
    fail_test "draft 上传失败应返回非 0"
else
    pass "draft 上传失败返回非 0"
fi
assert_eq "true" "$(cat "$STATE/release/draft")" "上传失败的新 Release 保持 draft"
if [ -f "$STATE/release/patch_count" ]; then
    fail_test "上传失败不应执行发布 PATCH（patch_count=$(cat "$STATE/release/patch_count")）"
else
    pass "上传失败不执行发布 PATCH"
fi
FIRST_ID="$(cat "$STATE/release/id")"
# Prove the mock (and real REST) returns 404 for the draft via /releases/tags/.
if env PATH="$MOCK_BIN:$PATH" MOCK_GH_STATE="$STATE" GH_TOKEN="$TOKEN" \
    gh api "repos/yyn0210/tuneunseal/releases/tags/v$V" --jq '.id' > "$TMP_ROOT/rest-draft.out" 2> "$TMP_ROOT/rest-draft.err"; then
    fail_test "mock REST releases/tags 对 draft 应返回 404"
else
    assert_contains "$(cat "$TMP_ROOT/rest-draft.err")" "HTTP 404" "REST releases/tags 对 draft 返回 404（真实语义）"
fi
# Draft-aware GraphQL query still finds it.
if env PATH="$MOCK_BIN:$PATH" MOCK_GH_STATE="$STATE" GH_TOKEN="$TOKEN" \
    gh api graphql -f query='query($owner: String!, $name: String!, $tag: String!) { repository(owner: $owner, name: $name) { release(tagName: $tag) { databaseId isDraft } } }' \
    -f owner=yyn0210 -f name=tuneunseal -f tag="v$V" --jq '.data.repository.release | [.databaseId, .isDraft] | map(tostring) | join("\u001f")' > "$TMP_ROOT/graphql-draft.out" 2>/dev/null; then
    assert_contains "$(cat "$TMP_ROOT/graphql-draft.out")" "$FIRST_ID" "GraphQL 查询可发现 draft 及同一 release id"
else
    fail_test "GraphQL 查询 draft 失败"
fi
run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" > "$TMP_ROOT/upload-recover.log" 2>&1 || {
    fail_test "draft 上传失败后重跑应恢复：$(cat "$TMP_ROOT/upload-recover.log")"
}
assert_eq "false" "$(cat "$STATE/release/draft")" "draft 重跑后转为已发布"
assert_eq "1" "$(cat "$STATE/create_count")" "draft 重跑不重复创建 Release"
assert_eq "$FIRST_ID" "$(cat "$STATE/release/id")" "draft 重跑复用同一 Release id"
assert_eq "$EXPECTED_UNIVERSAL_NAMES" "$(asset_names_in_release "$STATE")" "draft 恢复后资产齐全"

# --clobber deletion timing: rerun a partial draft; the mock deletes the existing
# target asset BEFORE failing the upload, proving old draft assets are not preserved.
STATE="$TMP_ROOT/state-clobber-timing"
ASSETS="$TMP_ROOT/assets-clobber-timing"
new_state "$STATE"
make_assets "$ASSETS" "$V"
if MOCK_FAIL_UPLOAD_AFTER=2 run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" > "$TMP_ROOT/clobber-first.log" 2>&1; then
    fail_test "部分上传模拟应失败"
else
    pass "部分上传模拟返回非 0（草稿保留已上传的 2 个资产）"
fi
assert_eq "true" "$(cat "$STATE/release/draft")" "部分上传失败后草稿保持 draft"
assert_eq "2" "$(asset_names_in_release "$STATE" | wc -l | tr -d ' ')" "部分上传失败后草稿含 2 个资产"
CLOBBER_ID="$(cat "$STATE/release/id")"
if MOCK_FAIL_UPLOAD_ON="$DEB_NAME" run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" > "$TMP_ROOT/clobber-fail.log" 2>&1; then
    fail_test "模拟 clobber 删除后上传失败应返回非 0"
else
    pass "clobber 删除后上传失败返回非 0"
fi
assert_contains "$(cat "$TMP_ROOT/clobber-fail.log")" "deleted existing asset '$DEB_NAME' before upload" "mock 已验证 --clobber 先删同名旧资产"
assert_eq "true" "$(cat "$STATE/release/draft")" "clobber 失败后草稿仍为 draft"
if [ -f "$STATE/release/assets/$DEB_NAME" ]; then
    fail_test "clobber 删除后上传失败时旧资产应已被删除（真实 gh 语义）"
else
    pass "clobber 删除后上传失败：同名旧资产已按真实 gh 语义丢失（草稿路径可重跑恢复）"
fi
if [ -f "$STATE/release/assets/$SETUP_NAME" ]; then
    pass "clobber 重跑时已成功覆盖更早的同名资产"
else
    fail_test "clobber 重跑应已重新上传 Setup 资产"
fi
run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" > "$TMP_ROOT/clobber-recover.log" 2>&1 || {
    fail_test "clobber 失败后草稿重跑应恢复：$(cat "$TMP_ROOT/clobber-recover.log")"
}
assert_eq "false" "$(cat "$STATE/release/draft")" "clobber 失败后草稿重跑成功发布"
assert_eq "1" "$(cat "$STATE/create_count")" "clobber 恢复不重复创建 Release"
assert_eq "$CLOBBER_ID" "$(cat "$STATE/release/id")" "clobber 恢复复用同一 Release id"
assert_eq "$EXPECTED_UNIVERSAL_NAMES" "$(asset_names_in_release "$STATE")" "clobber 恢复后资产齐全"

# Remote SHA256SUMS.txt downloaded content mismatch must fail before publish.
STATE="$TMP_ROOT/state-remote-sums-mismatch"
ASSETS="$TMP_ROOT/assets-remote-sums-mismatch"
new_state "$STATE"
make_assets "$ASSETS" "$V"
if MOCK_CORRUPT_DOWNLOAD_PATTERN="SHA256SUMS.txt" run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" > "$TMP_ROOT/remote-sums.log" 2>&1; then
    fail_test "远端下载的 SHA256SUMS.txt 与本地不一致应失败"
else
    assert_contains "$(cat "$TMP_ROOT/remote-sums.log")" "SHA256SUMS.txt 与本地生成内容不一致" "远端 SHA256SUMS.txt 比对失败提示"
fi
assert_eq "true" "$(cat "$STATE/release/draft")" "远端校验失败保持 draft"
assert_eq "false" "$([ -f "$STATE/release/patch_count" ] && echo true || echo false)" "远端校验失败不执行发布 PATCH"

# Download verification failure leaves draft.
STATE="$TMP_ROOT/state-verify-fail"
ASSETS="$TMP_ROOT/assets-verify-fail"
new_state "$STATE"
make_assets "$ASSETS" "$V"
if MOCK_FAIL_DOWNLOAD=1 run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" > "$TMP_ROOT/verify-fail.log" 2>&1; then
    fail_test "远端下载复核失败应返回非 0"
else
    pass "远端下载复核失败返回非 0"
fi
assert_eq "true" "$(cat "$STATE/release/draft")" "远端下载复核失败保持 draft"

# ---------------------------------------------------------------------------
# 5. Published Release rerun: safe staging swap, failure protection, idempotency
# ---------------------------------------------------------------------------
echo "== 已发布 Release 重跑安全替换 =="
BASE_STATE="$TMP_ROOT/state-published-baseline"
BASE_ASSETS="$TMP_ROOT/assets-published-baseline"
new_state "$BASE_STATE"
make_assets "$BASE_ASSETS" "$V"
run_release "$REGULAR_RELEASE" "$BASE_STATE" "$BASE_ASSETS" "$V" "v$V" > "$TMP_ROOT/published-baseline.log" 2>&1 || {
    fail_test "已发布 baseline 应成功：$(cat "$TMP_ROOT/published-baseline.log")"
}
assert_eq "false" "$(cat "$BASE_STATE/release/draft")" "baseline 已发布"
BASE_IDS="$(cat "$BASE_STATE/release/asset_ids.tsv")"

# 5a. Rerun with unchanged assets: no upload, notes refreshed, make_latest preserved.
STATE="$TMP_ROOT/state-published-nochange"
clone_state "$BASE_STATE" "$STATE"
echo false > "$STATE/release/latest"
BASE_UPLOAD_COUNT="$(cat "$STATE/release/upload_count")"
BASE_PATCH_COUNT="$(cat "$STATE/release/patch_count")"
LOG_START_LINE="$(wc -l < "$STATE/gh.log" | tr -d ' ')"
run_release "$REGULAR_RELEASE" "$STATE" "$BASE_ASSETS" "$V" "v$V" > "$TMP_ROOT/nochange.log" 2>&1 || {
    fail_test "已发布 Release 无变化重跑应成功：$(cat "$TMP_ROOT/nochange.log")"
}
assert_eq "false" "$(cat "$STATE/release/draft")" "无变化重跑仍为已发布"
assert_eq "false" "$(cat "$STATE/release/latest")" "无变化重跑不强制把旧版本设为 latest"
assert_eq "$BASE_UPLOAD_COUNT" "$(cat "$STATE/release/upload_count")" "无变化重跑不上传任何资产"
assert_eq "$BASE_IDS" "$(cat "$STATE/release/asset_ids.tsv")" "无变化重跑不改变资产 id"
assert_eq "$((BASE_PATCH_COUNT + 1))" "$(cat "$STATE/release/patch_count")" "无变化重跑仍刷新 Release 说明"
NEW_LOG="$(tail -n +$((LOG_START_LINE + 1)) "$STATE/gh.log")"
assert_no_upload_clobber "$NEW_LOG" "无变化重跑的上传日志不含 --clobber"
assert_eq "" "$(printf '%s\n' "$NEW_LOG" | grep '^release upload ' || true)" "无变化重跑未调用 gh release upload"
assert_contains "$(cat "$TMP_ROOT/nochange.log")" "跳过资产替换" "无变化重跑跳过资产替换"

# 5b. Changed asset, staging upload failure: original published assets untouched.
STATE="$TMP_ROOT/state-published-stage-fail"
ASSETS="$TMP_ROOT/assets-published-stage-fail"
clone_state "$BASE_STATE" "$STATE"
rm -rf "$ASSETS"
cp -R "$BASE_ASSETS" "$ASSETS"
printf 'windows-%s-new-stage-fail\n' "$V" > "$ASSETS/$SETUP_NAME"
refresh_windows_sums "$ASSETS" "$V"
echo false > "$STATE/release/latest"
BASE_PATCH_COUNT="$(cat "$STATE/release/patch_count")"
if MOCK_FAIL_UPLOAD=1 run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" > "$TMP_ROOT/stage-fail.log" 2>&1; then
    fail_test "已发布 Release 临时资产上传失败应返回非 0"
else
    assert_contains "$(cat "$TMP_ROOT/stage-fail.log")" "原有资产未改动" "临时上传失败提示原有资产未改动"
    pass "临时资产上传失败返回非 0"
fi
assert_eq "false" "$(cat "$STATE/release/draft")" "临时上传失败不改变已发布状态"
assert_release_hashes_equal_baseline "$BASE_STATE" "$STATE" "临时上传失败后原有资产逐字节完整"
assert_eq "$BASE_IDS" "$(cat "$STATE/release/asset_ids.tsv")" "临时上传失败后原有资产 id 不变"
assert_eq "$BASE_PATCH_COUNT" "$(cat "$STATE/release/patch_count")" "临时上传失败不执行 PATCH"
if asset_names_in_release "$STATE" | grep -qE '^(staging|backup)-'; then
    fail_test "临时上传失败后不应残留 staging/backup 资产"
else
    pass "临时上传失败后无 staging/backup 残留资产"
fi
assert_not_contains "$(cat "$TMP_ROOT/stage-fail.log")" "$TOKEN" "失败日志不打印 token"

# 5c. Changed asset, swap rename failure: rollback restores original assets exactly.
STATE="$TMP_ROOT/state-published-rename-fail"
ASSETS="$TMP_ROOT/assets-published-rename-fail"
clone_state "$BASE_STATE" "$STATE"
rm -rf "$ASSETS"
cp -R "$BASE_ASSETS" "$ASSETS"
printf 'windows-%s-rename-fail\n' "$V" > "$ASSETS/$SETUP_NAME"
refresh_windows_sums "$ASSETS" "$V"
BASE_PATCH_COUNT="$(cat "$STATE/release/patch_count")"
if MOCK_FAIL_RENAME_TO="$SETUP_NAME" MOCK_FAIL_RENAME_TIMES=1 \
    run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" > "$TMP_ROOT/rename-fail.log" 2>&1; then
    fail_test "切换正式名称失败应触发回滚并返回非 0"
else
    assert_contains "$(cat "$TMP_ROOT/rename-fail.log")" "已回滚" "切换失败执行回滚提示"
    assert_contains "$(cat "$TMP_ROOT/rename-fail.log")" "原有 Release 资产已完整恢复" "切换失败回滚恢复原有资产"
    pass "切换失败返回非 0"
fi
assert_eq "false" "$(cat "$STATE/release/draft")" "切换失败不改变已发布状态"
assert_release_hashes_equal_baseline "$BASE_STATE" "$STATE" "切换失败回滚后原有资产逐字节完整"
assert_eq "$BASE_IDS" "$(cat "$STATE/release/asset_ids.tsv")" "切换失败回滚后原有资产 id 不变"
assert_eq "$EXPECTED_UNIVERSAL_NAMES" "$(asset_names_in_release "$STATE")" "切换失败回滚后资产集合无残留"
assert_eq "$BASE_PATCH_COUNT" "$(cat "$STATE/release/patch_count")" "切换失败不执行 PATCH"

# 5d. Changed asset, final remote verification failure: rollback restores originals.
STATE="$TMP_ROOT/state-published-verify-fail"
ASSETS="$TMP_ROOT/assets-published-verify-fail"
clone_state "$BASE_STATE" "$STATE"
rm -rf "$ASSETS"
cp -R "$BASE_ASSETS" "$ASSETS"
printf 'windows-%s-verify-fail\n' "$V" > "$ASSETS/$SETUP_NAME"
refresh_windows_sums "$ASSETS" "$V"
BASE_PATCH_COUNT="$(cat "$STATE/release/patch_count")"
if MOCK_CORRUPT_DOWNLOAD_PATTERN="SHA256SUMS.txt" \
    run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" > "$TMP_ROOT/published-verify-fail.log" 2>&1; then
    fail_test "已发布 Release 最终远端校验失败应返回非 0"
else
    assert_contains "$(cat "$TMP_ROOT/published-verify-fail.log")" "已回滚" "最终校验失败执行回滚"
    pass "最终远端校验失败返回非 0"
fi
assert_eq "false" "$(cat "$STATE/release/draft")" "最终校验失败不改变已发布状态"
assert_release_hashes_equal_baseline "$BASE_STATE" "$STATE" "最终校验失败回滚后原有资产逐字节完整"
assert_eq "$BASE_IDS" "$(cat "$STATE/release/asset_ids.tsv")" "最终校验失败回滚后原有资产 id 不变"
assert_eq "$EXPECTED_UNIVERSAL_NAMES" "$(asset_names_in_release "$STATE")" "最终校验失败回滚后资产集合无残留"
assert_eq "$BASE_PATCH_COUNT" "$(cat "$STATE/release/patch_count")" "最终校验失败不执行 PATCH"

# 5e. Changed asset, successful safe replacement; latest pointer untouched.
STATE="$TMP_ROOT/state-published-update"
ASSETS="$TMP_ROOT/assets-published-update"
clone_state "$BASE_STATE" "$STATE"
rm -rf "$ASSETS"
cp -R "$BASE_ASSETS" "$ASSETS"
printf 'windows-%s-updated-safe\n' "$V" > "$ASSETS/$SETUP_NAME"
refresh_windows_sums "$ASSETS" "$V"
echo false > "$STATE/release/latest"
DEB_ID_BEFORE="$(awk -F '\t' -v n="$DEB_NAME" '$2 == n { print $1 }' "$BASE_STATE/release/asset_ids.tsv")"
SETUP_ID_BEFORE="$(awk -F '\t' -v n="$SETUP_NAME" '$2 == n { print $1 }' "$BASE_STATE/release/asset_ids.tsv")"
LOG_START_LINE="$(wc -l < "$STATE/gh.log" | tr -d ' ')"
run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" > "$TMP_ROOT/published-update.log" 2>&1 || {
    fail_test "已发布 Release 安全替换应成功：$(cat "$TMP_ROOT/published-update.log")"
}
assert_eq "false" "$(cat "$STATE/release/draft")" "安全替换后仍为已发布"
assert_eq "false" "$(cat "$STATE/release/latest")" "安全替换重跑不强制把旧版本设为 latest"
assert_eq "1" "$(cat "$STATE/create_count")" "安全替换不重复创建 Release"
assert_eq "$EXPECTED_UNIVERSAL_NAMES" "$(asset_names_in_release "$STATE")" "安全替换后资产集合正确且无 staging/backup 残留"
if (cd "$STATE/release/assets" && sha256sum -c SHA256SUMS.txt >/dev/null); then
    pass "安全替换后 SHA256SUMS.txt 校验通过"
else
    fail_test "安全替换后 SHA256SUMS.txt 校验失败"
fi
assert_file_equals "$ASSETS/$SETUP_NAME" "$STATE/release/assets/$SETUP_NAME" "安全替换后 Setup 资产为本次新内容"
assert_file_equals "$ASSETS/SHA256SUMS.txt" "$STATE/release/assets/SHA256SUMS.txt" "安全替换后远端 SHA256SUMS.txt 与本地一致"
assert_eq "$DEB_ID_BEFORE" "$(awk -F '\t' -v n="$DEB_NAME" '$2 == n { print $1 }' "$STATE/release/asset_ids.tsv")" "未变化资产保持原 id（不重传）"
if [ "$SETUP_ID_BEFORE" != "$(awk -F '\t' -v n="$SETUP_NAME" '$2 == n { print $1 }' "$STATE/release/asset_ids.tsv")" ]; then
    pass "变化资产使用新资产 id 替换（旧备份已删除）"
else
    fail_test "变化资产应替换为新资产 id"
fi
NEW_LOG="$(tail -n +$((LOG_START_LINE + 1)) "$STATE/gh.log")"
assert_no_upload_clobber "$NEW_LOG" "已发布 Release 替换的 release upload 日志不含 --clobber"
if [ -n "$(printf '%s\n' "$NEW_LOG" | grep '^release upload ' || true)" ]; then
    pass "已发布 Release 替换先通过普通上传 staging-* 资产"
else
    fail_test "已发布 Release 替换应通过普通上传 staging-* 资产"
fi
assert_contains "$NEW_LOG" "releases/assets/" "已发布 Release 替换通过资产 rename/delete API 完成"
assert_contains "$NEW_LOG" "--paginate" "资产列表查询使用 --paginate 分页"
if printf '%s\n' "$NEW_LOG" | grep -Eq "^release upload .*staging-${FIXTURE_RUN_ID}-${FIXTURE_RUN_ATTEMPT}-[0-9]+-0-"; then
    pass "staging 名称包含 run id、attempt 与随机后缀"
else
    fail_test "staging 名称应包含 run id、attempt 与随机后缀"
fi
assert_contains "$(cat "$TMP_ROOT/published-update.log")" "资产安全替换并通过远端复核" "安全替换成功提示"

# 5f. Existing published Release with a different or empty title: PATCH uses `name`
#     (not the non-existent `title` field) and refreshes the title.
STATE="$TMP_ROOT/state-published-title-refresh"
clone_state "$BASE_STATE" "$STATE"
echo "旧标题" > "$STATE/release/title"
run_release "$REGULAR_RELEASE" "$STATE" "$BASE_ASSETS" "$V" "v$V" > "$TMP_ROOT/title-refresh.log" 2>&1 || {
    fail_test "已发布 Release 标题不同重跑应成功：$(cat "$TMP_ROOT/title-refresh.log")"
}
assert_eq "TuneUnseal v$V" "$(cat "$STATE/release/title")" "已发布 Release 标题不同重跑后刷新为 TuneUnseal v<version>"
assert_contains "$(cat "$STATE/gh.log")" "name=TuneUnseal v$V" "Release PATCH 使用 GitHub API 的 name 字段"
assert_not_contains "$(cat "$STATE/gh.log")" "title=" "Release PATCH 日志不含不存在的 title 字段"

STATE="$TMP_ROOT/state-published-empty-title"
clone_state "$BASE_STATE" "$STATE"
: > "$STATE/release/title"
run_release "$REGULAR_RELEASE" "$STATE" "$BASE_ASSETS" "$V" "v$V" > "$TMP_ROOT/empty-title.log" 2>&1 || {
    fail_test "空标题 Release 重跑应成功：$(cat "$TMP_ROOT/empty-title.log")"
}
assert_eq "TuneUnseal v$V" "$(cat "$STATE/release/title")" "空标题 Release（GraphQL 空字段）重跑后标题刷新"

# 5g. Staging verification failure plus cleanup failure must report residual staging-*.
STATE="$TMP_ROOT/state-published-cleanup-fail"
ASSETS="$TMP_ROOT/assets-published-cleanup-fail"
clone_state "$BASE_STATE" "$STATE"
rm -rf "$ASSETS"
cp -R "$BASE_ASSETS" "$ASSETS"
printf 'windows-%s-cleanup-fail\n' "$V" > "$ASSETS/$SETUP_NAME"
refresh_windows_sums "$ASSETS" "$V"
if MOCK_CORRUPT_DOWNLOAD_PREFIX="staging-" MOCK_FAIL_DELETE_ASSET=1 \
    run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" > "$TMP_ROOT/cleanup-fail.log" 2>&1; then
    fail_test "临时资产校验失败且清理失败应返回非 0"
else
    assert_contains "$(cat "$TMP_ROOT/cleanup-fail.log")" "清理本次临时资产失败" "清理失败输出真实失败提示"
    assert_contains "$(cat "$TMP_ROOT/cleanup-fail.log")" "残留 staging-" "清理失败提示残留 staging-* 资产"
    assert_not_contains "$(cat "$TMP_ROOT/cleanup-fail.log")" "已清理本次临时资产" "清理失败不误报已清理"
    pass "清理失败返回非 0"
fi
assert_expected_assets_unchanged "$BASE_STATE" "$STATE" "清理失败后原有资产逐字节完整"

# 5h. Unexpected residual assets (old dmg / stale staging) are rejected before any change.
STATE="$TMP_ROOT/state-published-unexpected"
clone_state "$BASE_STATE" "$STATE"
printf 'old-dmg\n' > "$STATE/release/assets/TuneUnseal-$V-macos-x64.dmg"
printf '6000\tTuneUnseal-%s-macos-x64.dmg\n' "$V" >> "$STATE/release/asset_ids.tsv"
printf 'stale-staging\n' > "$STATE/release/assets/staging-old-0-foo"
printf '6001\tstaging-old-0-foo\n' >> "$STATE/release/asset_ids.tsv"
BASE_PATCH_COUNT="$(cat "$STATE/release/patch_count")"
if run_release "$REGULAR_RELEASE" "$STATE" "$BASE_ASSETS" "$V" "v$V" > "$TMP_ROOT/unexpected.log" 2>&1; then
    fail_test "包含非预期残留资产的已发布 Release 应被拒绝"
else
    assert_contains "$(cat "$TMP_ROOT/unexpected.log")" "非预期资产" "非预期残留资产明确拒绝"
    assert_contains "$(cat "$TMP_ROOT/unexpected.log")" "TuneUnseal-$V-macos-x64.dmg" "拒绝信息列出遗留旧 dmg"
    pass "非预期残留资产被拒绝"
fi
assert_expected_assets_unchanged "$BASE_STATE" "$STATE" "拒绝非预期资产时原有资产逐字节完整"
assert_eq "$BASE_PATCH_COUNT" "$(cat "$STATE/release/patch_count")" "拒绝非预期资产不执行 PATCH"

# 5i. Rename response lost: remote state confirms success; rollback reconciles backup-*.
STATE="$TMP_ROOT/state-published-lost-rename"
ASSETS="$TMP_ROOT/assets-published-lost-rename"
clone_state "$BASE_STATE" "$STATE"
rm -rf "$ASSETS"
cp -R "$BASE_ASSETS" "$ASSETS"
printf 'windows-%s-lost-rename\n' "$V" > "$ASSETS/$SETUP_NAME"
refresh_windows_sums "$ASSETS" "$V"
MOCK_LOST_RENAME_PREFIX="TuneUnseal-" run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" > "$TMP_ROOT/lost-rename.log" 2>&1 || {
    fail_test "改名响应丢失但远端已改名时应按成功处理：$(cat "$TMP_ROOT/lost-rename.log")"
}
assert_contains "$(cat "$TMP_ROOT/lost-rename.log")" "已确认改名为 $SETUP_NAME" "改名响应丢失后查询远端确认成功"
assert_file_equals "$ASSETS/$SETUP_NAME" "$STATE/release/assets/$SETUP_NAME" "改名响应丢失后资产仍为新内容"
assert_eq "$EXPECTED_UNIVERSAL_NAMES" "$(asset_names_in_release "$STATE")" "改名响应丢失后无 staging/backup 残留"

STATE="$TMP_ROOT/state-published-lost-backup-rollback"
ASSETS="$TMP_ROOT/assets-published-lost-backup-rollback"
clone_state "$BASE_STATE" "$STATE"
rm -rf "$ASSETS"
cp -R "$BASE_ASSETS" "$ASSETS"
printf 'windows-%s-lost-backup\n' "$V" > "$ASSETS/$SETUP_NAME"
refresh_windows_sums "$ASSETS" "$V"
if MOCK_LOST_RENAME_PREFIX="backup-" MOCK_CORRUPT_DOWNLOAD_PATTERN="SHA256SUMS.txt" \
    run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" > "$TMP_ROOT/lost-backup-rollback.log" 2>&1; then
    fail_test "备份改名响应丢失且最终校验失败应回滚并返回非 0"
else
    assert_contains "$(cat "$TMP_ROOT/lost-backup-rollback.log")" "已回滚" "备份改名响应丢失后回滚成功"
    pass "备份改名响应丢失后回滚返回非 0"
fi
assert_release_hashes_equal_baseline "$BASE_STATE" "$STATE" "备份改名响应丢失回滚后原有资产逐字节完整"
assert_eq "$BASE_IDS" "$(cat "$STATE/release/asset_ids.tsv")" "备份改名响应丢失回滚后原有资产 id 不变"

# 5j. Delete response lost (asset actually deleted): remote list reconciles and
#     the publish still succeeds without backup-* residue.
STATE="$TMP_ROOT/state-published-lost-delete"
ASSETS="$TMP_ROOT/assets-published-lost-delete"
clone_state "$BASE_STATE" "$STATE"
rm -rf "$ASSETS"
cp -R "$BASE_ASSETS" "$ASSETS"
printf 'windows-%s-lost-delete\n' "$V" > "$ASSETS/$SETUP_NAME"
refresh_windows_sums "$ASSETS" "$V"
MOCK_LOST_DELETE_PREFIX="backup-" run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" > "$TMP_ROOT/lost-delete.log" 2>&1 || {
    fail_test "删除响应丢失但远端已删除时应按成功处理：$(cat "$TMP_ROOT/lost-delete.log")"
}
assert_contains "$(cat "$TMP_ROOT/lost-delete.log")" "已确认 id=" "删除响应丢失后查询远端确认不存在"
assert_file_equals "$ASSETS/$SETUP_NAME" "$STATE/release/assets/$SETUP_NAME" "删除响应丢失后新资产已生效"
assert_eq "$EXPECTED_UNIVERSAL_NAMES" "$(asset_names_in_release "$STATE")" "删除响应丢失后无 staging/backup 残留"

# ---------------------------------------------------------------------------
# 6. Dual macOS, prerelease, generate-notes fallback
# ---------------------------------------------------------------------------
echo "== dual / 预发布 / notes 回退 =="
STATE="$TMP_ROOT/state-dual"
ASSETS="$TMP_ROOT/assets-dual"
new_state "$STATE"
make_assets "$ASSETS" "$V" dual
run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" > "$TMP_ROOT/dual.log" 2>&1 || {
    fail_test "dual macOS 发布应成功：$(cat "$TMP_ROOT/dual.log")"
}
assert_eq "15" "$(asset_names_in_release "$STATE" | wc -l | tr -d ' ')" "dual 模式含 5 安装包 + SBOM + 8 合规文件 + SHA256SUMS.txt"
if (cd "$STATE/release/assets" && sha256sum -c SHA256SUMS.txt >/dev/null); then
    pass "dual 模式校验和自检通过"
else
    fail_test "dual 模式校验和自检失败"
fi

PV="0.2.0-beta.1"
STATE="$TMP_ROOT/state-pre"
ASSETS="$TMP_ROOT/assets-pre"
new_state "$STATE"
make_assets "$ASSETS" "$PV"
run_release "$PRE_RELEASE" "$STATE" "$ASSETS" "$PV" "v$PV" > "$TMP_ROOT/pre.log" 2>&1 || {
    fail_test "预发布发布脚本应成功：$(cat "$TMP_ROOT/pre.log")"
}
assert_eq "false" "$(cat "$STATE/release/draft")" "预发布最终为已发布"
assert_eq "true" "$(cat "$STATE/release/prerelease")" "预发布 prerelease=true"
assert_eq "false" "$(cat "$STATE/release/latest")" "预发布 make_latest=false"
assert_eq "TuneUnseal v$PV" "$(cat "$STATE/release/title")" "预发布标题"
assert_contains "$(cat "$STATE/release/body")" "预发布版本" "预发布正文提示"
assert_contains "$(cat "$TMP_ROOT/pre.log")" "prerelease=true, make_latest=false" "预发布发布 PATCH 标记提示"

STATE="$TMP_ROOT/state-notes-fallback"
ASSETS="$TMP_ROOT/assets-notes-fallback"
new_state "$STATE"
make_assets "$ASSETS" "$V"
if MOCK_FAIL_GENERATE_NOTES=1 run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" > "$TMP_ROOT/notes-fallback.log" 2>&1; then
    assert_contains "$(cat "$STATE/release/body")" "本版本变更" "generate-notes 失败时回退并成功"
    assert_contains "$(cat "$TMP_ROOT/notes-fallback.log")" "mock generate-notes failure" "generate-notes 失败输出 gh stderr"
else
    fail_test "generate-notes 失败时应回退并成功：$(cat "$TMP_ROOT/notes-fallback.log")"
fi

# Token redaction must actually sanitize a leaked token from captured gh stderr.
STATE="$TMP_ROOT/state-token-leak"
ASSETS="$TMP_ROOT/assets-token-leak"
new_state "$STATE"
make_assets "$ASSETS" "$V"
if MOCK_FAIL_GENERATE_NOTES=1 MOCK_LEAK_TOKEN=1 run_release "$REGULAR_RELEASE" "$STATE" "$ASSETS" "$V" "v$V" > "$TMP_ROOT/token-leak.log" 2>&1; then
    assert_contains "$(cat "$TMP_ROOT/token-leak.log")" "***" "mock 泄露 token 时被脱敏为 ***"
    assert_not_contains "$(cat "$TMP_ROOT/token-leak.log")" "$TOKEN" "脱敏后日志不含 token"
else
    fail_test "token 泄露模拟应回退并成功：$(cat "$TMP_ROOT/token-leak.log")"
fi

# ---------------------------------------------------------------------------
# 7. Windows installer version-resource consistency (static)
# ---------------------------------------------------------------------------
echo "== Windows 版本资源口径静态一致性 =="
WIN_ISS="$REPO_ROOT/packaging/windows/tuneunseal.iss"
WIN_BUILD="$REPO_ROOT/packaging/build-windows.ps1"
WIN_VERIFY="$REPO_ROOT/packaging/verify-windows.ps1"
if grep -Fq 'VersionInfoTextVersion={#NumericVersion}' "$WIN_ISS" && ! grep -Fq 'VersionInfoTextVersion={#AppVersion}' "$WIN_ISS"; then
    pass "Inno Setup VersionInfoTextVersion 使用 NumericVersion（不写入完整预发布串）"
else
    fail_test "Inno Setup VersionInfoTextVersion 应使用 NumericVersion，避免预发布 FileVersion 与校验矛盾"
fi
if grep -Fq 'VersionInfoProductVersion={#NumericVersion}' "$WIN_ISS" \
    && grep -Fq '#define AppVersionQuad NumericVersion + ".0"' "$WIN_ISS" \
    && grep -Fq 'VersionInfoVersion={#AppVersionQuad}' "$WIN_ISS"; then
    pass "Inno Setup 的 ProductVersion/VersionInfoVersion 均来自 NumericVersion"
else
    fail_test "Inno Setup 数值版本资源必须来自 NumericVersion"
fi
if grep -Fq 'AppVersion={#AppVersion}' "$WIN_ISS" \
    && grep -Fq 'AppVerName={#AppName} {#AppVersion}' "$WIN_ISS" \
    && grep -Fq 'OutputBaseFilename=TuneUnseal-{#AppVersion}-Setup' "$WIN_ISS"; then
    pass "Inno Setup 显示版本与安装包文件名保留完整 AppVersion"
else
    fail_test "Inno Setup 显示版本与安装包文件名必须保留完整 AppVersion"
fi
if grep -Fq '"/DNumericVersion=$numericVersion"' "$WIN_BUILD" \
    && grep -Fq "\$numericVersion = (\$version -split '-', 2)[0]" "$WIN_BUILD"; then
    pass "build-windows.ps1 将去掉预发布后缀的 NumericVersion 传入 .iss"
else
    fail_test "build-windows.ps1 必须从完整版本派生并传入 NumericVersion"
fi
if grep -Fq '$productVersion -ne $numericVersion' "$WIN_VERIFY" \
    && grep -Fq '$fileVersion -ne $numericVersion' "$WIN_VERIFY" \
    && grep -Fq '$fileVersion -ne "$numericVersion.0"' "$WIN_VERIFY"; then
    pass "verify-windows.ps1 预发布断言要求 ProductVersion/FileVersion 为数值核心版本"
else
    fail_test "verify-windows.ps1 预发布断言必须与 .iss 的 NumericVersion 口径一致"
fi
if grep -Fq '$productVersion -ne $version' "$WIN_VERIFY" \
    && grep -Fq '$fileVersion -ne $version' "$WIN_VERIFY"; then
    pass "verify-windows.ps1 稳定版仍断言 ProductVersion/FileVersion 等于完整版本"
else
    fail_test "verify-windows.ps1 稳定版版本断言缺失或回归"
fi

# ---------------------------------------------------------------------------
# 8. macOS plist version compliance and CI runner (static)
# ---------------------------------------------------------------------------
echo "== macOS 版本字段与 CI runner 静态一致性 =="
MACOS_PLIST="$REPO_ROOT/packaging/macos/Info.plist"
MACOS_BUILD="$REPO_ROOT/packaging/build-macos.sh"
MACOS_VERIFY="$REPO_ROOT/packaging/verify-macos.sh"
PACKAGE_WORKFLOW="$REPO_ROOT/.github/workflows/package.yml"
LINT_WORKFLOW="$REPO_ROOT/.github/workflows/lint.yml"
if grep -Fq '<key>CFBundleShortVersionString</key>' "$MACOS_PLIST" \
    && grep -Fq '<string>@SHORT_VERSION@</string>' "$MACOS_PLIST" \
    && ! grep -Fq '@VERSION@' "$MACOS_PLIST"; then
    pass "Info.plist 的 CFBundleShortVersionString 使用数值短版本占位符"
else
    fail_test "Info.plist 的 CFBundleShortVersionString 不得直接写入含预发布后缀的完整版本"
fi
if grep -Fq 's/@SHORT_VERSION@/$NUMERIC_VERSION/g' "$MACOS_BUILD" \
    && grep -Fq 's/@BUILD_VERSION@/$NUMERIC_VERSION/g' "$MACOS_BUILD"; then
    pass "build-macos.sh 将数值核心版本同时写入 CFBundleShortVersionString 与 CFBundleVersion"
else
    fail_test "build-macos.sh 必须把数值核心版本写入两个 plist 版本字段"
fi
MACOS_PLIST_RENDERED="$TMP_ROOT/Info.rendered.plist"
sed -e 's/@SHORT_VERSION@/0.2.0/g' -e 's/@BUILD_VERSION@/0.2.0/g' "$MACOS_PLIST" > "$MACOS_PLIST_RENDERED"
if [ "$(grep -Fc '<string>0.2.0</string>' "$MACOS_PLIST_RENDERED")" = "2" ] \
    && ! grep -Fq '@SHORT_VERSION@' "$MACOS_PLIST_RENDERED" \
    && ! grep -Fq '@BUILD_VERSION@' "$MACOS_PLIST_RENDERED"; then
    pass "预发布 0.2.0-beta.1 渲染后的 plist 两个版本字段均为纯数字 0.2.0"
else
    fail_test "预发布渲染后的 plist 版本字段应为纯数字 0.2.0"
fi
if grep -Fq 'CFBundleShortVersionString "$NUMERIC_VERSION"' "$MACOS_VERIFY" \
    && grep -Fq 'CFBundleVersion "$NUMERIC_VERSION"' "$MACOS_VERIFY"; then
    pass "verify-macos.sh 断言 CFBundleShortVersionString/CFBundleVersion 均为数值核心版本"
else
    fail_test "verify-macos.sh 必须按数值核心版本断言两个 plist 版本字段"
fi
if grep -Fq 'runs-on: macos-15-intel' "$PACKAGE_WORKFLOW" \
    && ! grep -Fq 'runs-on: macos-14' "$PACKAGE_WORKFLOW"; then
    pass "package.yml 使用仍受支持的 macos-15-intel runner（避开 arm64 排队与已退役的 macos-14）"
else
    fail_test "package.yml 不得继续使用已退役的 macos-14 runner 或未受支持的 runner"
fi
if [ -f "$LINT_WORKFLOW" ] \
    && grep -Fq 'actionlint' "$LINT_WORKFLOW" \
    && grep -Fq 'shellcheck' "$LINT_WORKFLOW" \
    && grep -Fq 'bash packaging/test-release-scripts.sh' "$LINT_WORKFLOW" \
    && grep -Fq 'cargo-deny' "$LINT_WORKFLOW" \
    && grep -Fq 'cargo deny check licenses bans sources' "$LINT_WORKFLOW" \
    && grep -Fq 'tools/generate_sbom.py' "$LINT_WORKFLOW" \
    && grep -Fq 'tools/check_compliance_artifacts.py --repo-only' "$LINT_WORKFLOW"; then
    pass "lint.yml 包含 actionlint、shellcheck、cargo-deny、SBOM/合规检查与发布脚本回归测试"
else
    fail_test "lint.yml 必须包含 actionlint、shellcheck、cargo-deny、SBOM/合规检查与 bash packaging/test-release-scripts.sh"
fi
if grep -Fq 'environment: release' "$PACKAGE_WORKFLOW" \
    && grep -Fq "github.event_name == 'workflow_dispatch'" "$PACKAGE_WORKFLOW" \
    && grep -Fq 'TuneUnseal-release-bundle' "$PACKAGE_WORKFLOW" \
    && grep -Fq 'tools/check_compliance_artifacts.py --release-assets' "$PACKAGE_WORKFLOW" \
    && grep -Fq 'SIGNING_STATUS' "$REPO_ROOT/packaging/build-windows.ps1" \
    && grep -Fq 'SIGNING_STATUS' "$REPO_ROOT/packaging/build-macos.sh"; then
    pass "package.yml 绑定 release 人工审批环境、禁止 push 自动发布，且打包脚本含明确签名阻塞输出"
else
    fail_test "package.yml 必须绑定 release 人工审批环境、显式 workflow_dispatch 条件与合规/SBOM 校验，构建脚本必须输出签名状态"
fi
if grep -Fq 'tools/generate_third_party_notices.py --check' "$PACKAGE_WORKFLOW" \
    && grep -Fq 'tools/check_compliance_artifacts.py --repo-only' "$PACKAGE_WORKFLOW" \
    && grep -Fq 'tools/generate_sbom.py' "$PACKAGE_WORKFLOW"; then
    pass "package.yml preflight/compliance 包含第三方清单、合规文件与 SBOM 检查"
else
    fail_test "package.yml 必须包含第三方清单、合规文件与 SBOM 检查"
fi
if ! grep -Fq 'merge-multiple: true' "$PACKAGE_WORKFLOW" \
    && grep -Fq 'Assemble release bundle without cross-artifact filename collisions' "$PACKAGE_WORKFLOW" \
    && grep -Fq 'artifacts/TuneUnseal-sbom/' "$PACKAGE_WORKFLOW" \
    && grep -Fq 'cp LICENSE NOTICE THIRD_PARTY_NOTICES.md' "$PACKAGE_WORKFLOW"; then
    pass "package.yml 分目录下载平台产物并从仓库根复制合规文件，避免同名文件并发覆盖/拼接损坏"
else
    fail_test "package.yml compliance 不得使用 merge-multiple 合并同名合规文件，必须分目录校验并从仓库根组装发布资产"
fi
if [ -f "$REPO_ROOT/deny.toml" ] \
    && grep -Fq 'MPL-2.0' "$REPO_ROOT/deny.toml" \
    && grep -Fq 'unlock-music' "$REPO_ROOT/deny.toml" \
    && grep -Fq 'LicenseRef-NCL-1.0' "$REPO_ROOT/deny.toml"; then
    pass "deny.toml 允许 MPL-2.0、声明 NCL-1.0 例外并禁止已移除依赖回流"
else
    fail_test "deny.toml 必须声明许可证策略（含 MPL-2.0、NCL-1.0 例外与已移除依赖禁止项）"
fi
BASH32_BAD_REFS="$(LC_ALL=C grep -nE '\$([A-Za-z_][A-Za-z0-9_]*|[0-9@*#?!-])[^ -~]' "$REPO_ROOT"/packaging/*.sh || true)"
if [ -z "$BASH32_BAD_REFS" ]; then
    pass "packaging/*.sh 变量后紧跟非 ASCII 字符时均使用花括号形式（规避 macOS bash 3.2 set -u 误解析）"
else
    fail_test "存在未加花括号的 \$VAR 紧跟非 ASCII 字符（macOS bash 3.2 会报 unbound variable）：$BASH32_BAD_REFS"
fi

echo
echo "通过 $PASS 项，失败 $FAIL 项"
if [ "$FAIL" -ne 0 ]; then
    exit 1
fi
