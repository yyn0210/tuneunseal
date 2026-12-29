#!/usr/bin/env python3
"""Generate THIRD_PARTY_NOTICES.md for TuneUnseal.

The inventory is derived from the locked Cargo metadata (Cargo.lock) and the
license/notice files shipped in each crate's source directory. Standard
license texts come from https://spdx.org/licenses/ (cached locally).

Usage (from the repository root, Python 3.11+):

    python tools/generate_third_party_notices.py
    python tools/generate_third_party_notices.py --check

Options:
    --root PATH        Repository root (default: parent of this script's tools/ dir)
    --output PATH      Output markdown path (default: <root>/THIRD_PARTY_NOTICES.md)
    --spdx-cache PATH  Directory holding SPDX license JSON texts
                       (default: <root>/tools/spdx-licenses, committed in-repo so
                       --check works offline in CI)
    --check            Do not write; exit 1 if the existing output is out of date

Cargo registry sources must be available locally (`cargo fetch --locked` if the
source directory has not been unpacked yet). SPDX texts are read from the
bundled cache; a missing identifier needs network access to spdx.org once.
"""

from __future__ import annotations

import argparse
import glob
import hashlib
import json
import re
import subprocess
import sys
import tomllib
import urllib.request
from collections import OrderedDict
from pathlib import Path

# SPDX identifiers that appear in third-party license expressions (plus the
# LLVM exception, handled separately). Keep this list explicit so a new
# identifier in Cargo.lock fails loudly instead of being silently omitted.
KNOWN_IDS = {
    "0BSD",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "BSL-1.0",
    "CC0-1.0",
    "CDLA-Permissive-2.0",
    "GPL-2.0-only",
    "ISC",
    "LGPL-2.1-or-later",
    "MIT",
    "MIT-0",
    "MPL-2.0",
    "NCSA",
    "Unicode-3.0",
    "Unlicense",
    "Zlib",
}
EXCEPTION_ID = "LLVM-exception"

LICENSE_ORDER = [
    "MIT",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "MPL-2.0",
    "Unicode-3.0",
    "CDLA-Permissive-2.0",
    "Zlib",
    "BSL-1.0",
    "CC0-1.0",
    "Unlicense",
    "NCSA",
    "0BSD",
    "MIT-0",
    "LGPL-2.1-or-later",
    "GPL-2.0-only",
]

LICENSE_FAMILY_NOTES = {
    "MIT": "保留版权与许可声明；允许使用、复制、修改、合并、发布、分发、再许可及销售。",
    "Apache-2.0": "保留版权、许可与 NOTICE 文本；修改文件需注明修改；附许可证副本。",
    "BSD-2-Clause": "保留版权声明与免责声明（源代码与二进制形式）。",
    "BSD-3-Clause": "保留版权声明与免责声明，且不得用权利人名义为衍生品背书。",
    "ISC": "保留版权与许可声明。",
    "MPL-2.0": "文件级 copyleft：未修改文件可随作品分发；需附许可证并提供 MPL 源码获取方式；修改 MPL 文件须公开该文件源码。",
    "Unicode-3.0": "保留 Unicode, Inc. 版权与许可声明。",
    "CDLA-Permissive-2.0": "数据许可：保留声明，按许可条款使用、修改与共享。",
    "Zlib": "保留版权与许可声明；不得歪曲源码来源；修改版需注明。",
    "BSL-1.0": "保留版权与许可声明；附带许可副本。",
    "CC0-1.0": "公共领域贡献，无署名等强制义务；仍保留来源记录。",
    "Unlicense": "放弃著作权，无强制署名义务；仍保留来源记录。",
    "NCSA": "保留版权声明、许可条件与免责声明；不得使用机构名义背书。",
    "0BSD": "零条款 BSD，无强制署名义务；仍保留来源记录。",
    "MIT-0": "MIT 零署名变体，无强制署名义务；仍保留来源记录。",
    "LGPL-2.1-or-later": "仅作为可选分支出现在 r-efi 的表达式中；本项目不选择该分支。",
    "GPL-2.0-only": "仅作为可选分支出现在 self_cell 的表达式中；本项目不选择该分支。",
}

# Exact text of the LLVM exception as shipped in linux-raw-sys 0.12.1's
# LICENSE-Apache-2.0_WITH_LLVM-exception (and the other LLVM-exception crates).
LLVM_EXCEPTION_TEXT = """--- LLVM Exceptions to the Apache 2.0 License ----

As an exception, if, as a result of your compiling your source code, portions
of this Software are embedded into an Object form of such source code, you
may redistribute such embedded portions in such Object form without complying
with the conditions of Sections 4(a), 4(b) and 4(d) of the License.

In addition, if you combine or link compiled forms of this Software with
software that is licensed under the GPLv2 ("Combined Software") and if a
court of competent jurisdiction determines that the patent provision (Section
3), the indemnity provision (Section 9) or other Section of the License
conflicts with the conditions of the GPLv2, you may retroactively and
prospectively choose to deem waived or otherwise exclude such Section(s) of
the License, but only in their entirety and only with respect to the Combined
Software."""

LICENSE_FILE_RE = re.compile(r"^(licen[cs]e|copying|unlicense)", re.I)
EXTRA_NOTICE_RE = re.compile(r"(notice|third|copyright|authors|patents)", re.I)
# Only match lines that actually look like a copyright notice (not generic
# license-body phrases such as "copyright notice that is included in ...").
COPYRIGHT_RE = re.compile(
    r"^\s*(?:Copyright|COPYRIGHT)\s*(?:(?:\(c\)|\(C\)|©)\s*)?(?:\d{4}(?:\s*[-–,]\s*\d{4})?|©|[A-Z][A-Za-z])"
    r"|^\s*©\s*(?:\d{4}|[A-Z])"
    r"|^\s*\(c\)\s*\d{4}"
)
GENERIC_COPYRIGHT_RE = re.compile(
    r"^\s*copyright\s+(?:notice|license|holder|owner|law|protection|interest|in\b|of\b|to\b|is\b|as\b|and\b|statement|permission)",
    re.I,
)

COPYRIGHT_OVERRIDES = {}

LICENSE_TITLES = {
    "MIT": "MIT License",
    "Apache-2.0": "Apache License 2.0",
    "BSD-2-Clause": "BSD 2-Clause License",
    "BSD-3-Clause": "BSD 3-Clause License",
    "ISC": "ISC License",
    "MPL-2.0": "Mozilla Public License 2.0",
    "Unicode-3.0": "Unicode License V3",
    "CDLA-Permissive-2.0": "Community Data License Agreement - Permissive - Version 2.0",
    "Zlib": "zlib License",
    "BSL-1.0": "Boost Software License 1.0",
    "CC0-1.0": "Creative Commons Legal Code CC0 1.0 Universal",
    "Unlicense": "The Unlicense",
    "NCSA": "University of Illinois/NCSA Open Source License",
    "0BSD": "BSD Zero Clause License",
    "MIT-0": "MIT No Attribution",
    "LGPL-2.1-or-later": "GNU Lesser General Public License v2.1 or later",
    "GPL-2.0-only": "GNU General Public License v2.0 only",
}


def md_cell(value: str) -> str:
    """Escape a string for use inside a Markdown table cell."""
    value = value.replace("\\", "\\\\")
    value = value.replace("|", "\\|")
    value = value.replace("<", "&lt;").replace(">", "&gt;")
    value = value.replace("\r", " ").replace("\n", " ")
    return value.strip()


def fence_for(text: str) -> str:
    """Return a Markdown code fence longer than any backtick run in text."""
    longest = 0
    for match in re.finditer(r"`+", text):
        longest = max(longest, len(match.group(0)))
    return "`" * max(3, longest + 1)


def fenced(text: str, lang: str = "text") -> str:
    text = text.replace("\r\n", "\n").replace("\r", "\n").strip("\n")
    fence = fence_for(text)
    return f"{fence}{lang}\n{text}\n{fence}"


def license_ids_in(expr: str) -> list[str]:
    tokens = re.findall(r"(?<![A-Za-z0-9.+-])[A-Za-z0-9][A-Za-z0-9.+-]*(?![A-Za-z0-9.+-])", expr)
    found: list[str] = []
    for token in tokens:
        if token in ("OR", "AND", "WITH"):
            continue
        if token == EXCEPTION_ID:
            if EXCEPTION_ID not in found:
                found.append(EXCEPTION_ID)
            continue
        if token not in KNOWN_IDS:
            raise SystemExit(f"Unknown license identifier {token!r} in expression {expr!r}; update the generator")
        if token not in found:
            found.append(token)
    if not found:
        raise SystemExit(f"Could not parse license expression: {expr!r}")
    return found


def spdx_license_text(license_id: str, cache_dir: Path) -> str:
    cache_dir.mkdir(parents=True, exist_ok=True)
    cache_file = cache_dir / f"{license_id}.json"
    if cache_file.exists():
        data = json.loads(cache_file.read_text(encoding="utf-8"))
    else:
        url = f"https://spdx.org/licenses/{license_id}.json"
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "TuneUnseal-notices-generator/1.0"})
            raw = urllib.request.urlopen(req, timeout=30).read()
        except Exception as exc:  # noqa: BLE001
            raise SystemExit(
                f"Cannot download license text {license_id} from {url}: {exc}\n"
                f"Populate {cache_file} manually or run once with network access."
            ) from exc
        data = json.loads(raw.decode("utf-8"))
        cache_file.write_text(json.dumps({"licenseId": data.get("licenseId", license_id), "licenseText": data["licenseText"]}, ensure_ascii=False, indent=1), encoding="utf-8")
    text = data.get("licenseText")
    if not text:
        raise SystemExit(f"SPDX license text missing for {license_id}")
    return text


def load_packages(root: Path) -> tuple[list[dict], str, str]:
    raw = subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--offline", "--locked"],
        cwd=root,
    )
    meta = json.loads(raw)
    workspace = set(meta["workspace_members"])
    packages = [p for p in meta["packages"] if p["id"] not in workspace]
    root_manifest = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
    version = root_manifest.get("workspace", {}).get("package", {}).get("version", "unknown")
    # Hash logical LF content so Windows CRLF checkouts and Linux CI agree.
    lock_bytes = (root / "Cargo.lock").read_bytes().replace(b"\r\n", b"\n")
    lock_hash = hashlib.sha256(lock_bytes).hexdigest()
    return packages, version, lock_hash


def package_dir(pkg: dict) -> Path:
    return Path(pkg["manifest_path"]).parent


def license_files(crate_dir: Path) -> list[Path]:
    return sorted(
        (f for f in crate_dir.iterdir() if f.is_file() and LICENSE_FILE_RE.match(f.name)),
        key=lambda f: f.name,
    )


def copyright_lines(pkg: dict) -> str:
    if pkg["name"] in COPYRIGHT_OVERRIDES:
        return COPYRIGHT_OVERRIDES[pkg["name"]]
    crate_dir = package_dir(pkg)
    files: list[Path] = []
    for f in crate_dir.iterdir():
        if not f.is_file():
            continue
        if LICENSE_FILE_RE.match(f.name) or f.name.upper() in ("COPYRIGHT", "AUTHORS"):
            files.append(f)
    lines: list[str] = []
    for f in sorted(files, key=lambda p: p.name):
        try:
            text = f.read_text(encoding="utf-8", errors="ignore")
        except OSError:
            continue
        for line in text.splitlines():
            stripped = line.strip()
            if not stripped or len(stripped) > 200:
                continue
            if not COPYRIGHT_RE.match(stripped) or GENERIC_COPYRIGHT_RE.match(stripped):
                continue
            lowered = stripped.lower()
            if "yyyy" in lowered or "[" in stripped or "<" in stripped or "name of copyright owner" in lowered:
                continue
            if re.fullmatch(r"(?i)copyright(\s*\(c\))?", stripped):
                continue
            if stripped not in lines:
                lines.append(stripped)
            if len(lines) >= 4:
                break
        if len(lines) >= 4:
            break
    if lines:
        return "; ".join(lines)
    authors = pkg.get("authors") or []
    if authors:
        return "; ".join(authors) + "（Cargo authors）"
    return "随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS）"


def source_link(pkg: dict) -> str:
    if not pkg.get("source"):
        return "本仓库 `vendor/gpui_platform_windows`（上游仓库：https://github.com/zed-industries/gpui）"
    repo = pkg.get("repository") or ""
    if repo:
        return repo
    return f"https://crates.io/crates/{pkg['name']}/{pkg['version']}"


def extra_notice_sources(pkg: dict) -> list[tuple[str, Path]]:
    """Return (display_path, path) for NOTICE-like files that need full text."""
    crate_dir = package_dir(pkg)
    result: list[tuple[str, Path]] = []
    for f in sorted(crate_dir.iterdir(), key=lambda p: p.name):
        if f.is_file() and EXTRA_NOTICE_RE.search(f.name):
            # Plain AUTHORS files are small author lists; include them too so
            # attribution is not lost (r-efi's AUTHORS also carries its licenses).
            result.append((f.name, f))
    if pkg["name"] == "ring":
        for rel in (
            "LICENSE",
            "LICENSE-BoringSSL",
            "LICENSE-other-bits",
            "third_party/fiat/LICENSE",
            "src/polyfill/once_cell/LICENSE-APACHE",
            "src/polyfill/once_cell/LICENSE-MIT",
        ):
            path = crate_dir / rel
            if path.is_file():
                result.append((rel, path))
    if pkg["name"] == "encoding_rs":
        path = crate_dir / "LICENSE-WHATWG"
        if path.is_file():
            result.append(("LICENSE-WHATWG", path))
    return result


def details_list(items: list[str]) -> str:
    return "<details>\n<summary>展开文件列表</summary>\n\n" + "\n".join(f"- `{i}`" for i in items) + "\n\n</details>"


def validate_project_license_files(root: Path) -> None:
    """Ensure TuneUnseal's own NCL-1.0 legal files stay present and labeled."""
    checks = {
        "LICENSE": (
            "SPDX-License-Identifier: LicenseRef-NCL-1.0",
            "PART A: NO CLAUDE RIDER",
            "PART B: APACHE LICENSE",
            "Copyright ",
        ),
        "NOTICE": (
            "NO CLAUDE License 1.0 (NCL-1.0)",
            "LicenseRef-NCL-1.0",
            "Copyright ",
        ),
    }
    for name, needles in checks.items():
        path = root / name
        if not path.is_file() or path.stat().st_size == 0:
            raise SystemExit(f"[third-party-notices] 缺少或空文件：{path}")
        text = path.read_text(encoding="utf-8", errors="replace")
        for needle in needles:
            if needle not in text:
                raise SystemExit(f"[third-party-notices] {name} 缺少必要内容：{needle}")
    root_manifest = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
    package = root_manifest.get("workspace", {}).get("package", {})
    if package.get("license-file") != "LICENSE" or package.get("license") != "LicenseRef-NCL-1.0":
        raise SystemExit(
            "[third-party-notices] Cargo.toml 的 [workspace.package] 必须使用 license-file = \"LICENSE\" 且声明 license = \"LicenseRef-NCL-1.0\""
        )


def build(root: Path, spdx_cache: Path) -> str:
    validate_project_license_files(root)
    # Fail closed if a previously removed high-risk dependency re-enters the lockfile.
    lock_text = (root / "Cargo.lock").read_text(encoding="utf-8", errors="replace").lower()
    for removed in ("unlock-music", "kugou-crypto", "jixun", "ncm2mp3"):
        if removed in lock_text:
            raise SystemExit(
                f"[third-party-notices] 禁止的已移除依赖重新出现在 Cargo.lock：{removed}"
            )
    packages, workspace_version, lock_hash = load_packages(root)
    packages.sort(key=lambda p: (p["name"].lower(), p["version"]))

    # Parse license identifiers and validate every package has a license field.
    package_ids: dict[str, list[str]] = {}
    for pkg in packages:
        expr = pkg.get("license") or ""
        if not expr:
            raise SystemExit(f"Package without license field: {pkg['name']} {pkg['version']}")
        package_ids[pkg["id"]] = license_ids_in(expr)

    license_counts: OrderedDict[str, int] = OrderedDict()
    for lid in LICENSE_ORDER + [EXCEPTION_ID]:
        count = sum(1 for p in packages if lid in package_ids[p["id"]])
        if count:
            license_counts[lid] = count

    mpl_packages = [p for p in packages if "MPL-2.0" in package_ids[p["id"]]]
    option_packages = [
        p
        for p in packages
        if "LGPL-2.1-or-later" in package_ids[p["id"]] or "GPL-2.0-only" in package_ids[p["id"]]
    ]
    llvm_packages = [p for p in packages if EXCEPTION_ID in package_ids[p["id"]]]
    unicode_packages = [p for p in packages if "Unicode-3.0" in package_ids[p["id"]]]
    notice_packages = [p for p in packages if extra_notice_sources(p)]

    # Collect extra notice texts, deduplicated by content.
    notice_groups: "OrderedDict[str, dict]" = OrderedDict()
    for pkg in packages:
        for rel, path in extra_notice_sources(pkg):
            text = path.read_text(encoding="utf-8", errors="ignore").replace("\r\n", "\n").replace("\r", "\n").strip("\n")
            digest = hashlib.sha256(text.encode("utf-8")).hexdigest()
            if digest not in notice_groups:
                notice_groups[digest] = {"text": text, "refs": []}
            notice_groups[digest]["refs"].append((pkg["name"], pkg["version"], rel))

    # Dynamic asset/fixture inventory (so the draft stays in sync with the tree).
    icon_files = sorted(glob.glob(str(root / "crates/tuneunseal-app/assets/icons/*.svg")))
    icons = [Path(p).name for p in icon_files]
    screenshot_files = sorted(glob.glob(str(root / "docs/design/*.png"))) + sorted(
        glob.glob(str(root / "docs/design/screenshots/*.png"))
    )
    screenshots = [str(Path(p).relative_to(root)).replace("\\", "/") for p in screenshot_files]
    audio_fixtures = [Path(p).name for p in sorted(glob.glob(str(root / "crates/tuneunseal-player/tests/fixtures/audio/*")))]
    vendor_pkg = next(p for p in packages if not p.get("source"))
    vendor_copyright = copyright_lines(vendor_pkg)

    out: list[str] = []
    w = out.append

    w("# TuneUnseal 第三方组件与许可声明（THIRD_PARTY_NOTICES）")
    w("")
    w("> 本文件随 TuneUnseal 源码与分发包提供，列出第三方软件、参考/移植代码、图标与测试素材的来源、许可证与版权声明。TuneUnseal 自身以 **NO CLAUDE License 1.0（NCL-1.0，SPDX：`LicenseRef-NCL-1.0`）** 发布：Apache License 2.0 全文加 Part A（NO CLAUDE Rider，排除 Anthropic 及其关联方/系统），见仓库根 `LICENSE` 与 `NOTICE`。NCL-1.0 不是 Apache-2.0 单独许可；本文件所列第三方组件仍分别适用其各自许可证。")
    w(">")
    w("")
    w("## 0. 生成基准")
    w("")
    w(f"- 工作区版本：`{workspace_version}`（根 `Cargo.toml`）")
    w(f"- 锁定文件：`Cargo.lock`（SHA-256：`{lock_hash}`）")
    w(f"- 第三方包总数：**{len(packages)}**（crates.io registry 包 {sum(1 for p in packages if p.get('source'))} 个 + 本仓库 `vendor/gpui_platform_windows` {sum(1 for p in packages if not p.get('source'))} 个）")
    w("- 生成方式：`python tools/generate_third_party_notices.py`（读取 `cargo metadata --format-version 1 --offline --locked`、本地 cargo registry 中的随包 LICENSE/NOTICE 文件，以及 SPDX 标准许可证文本）。请勿手工编辑本文件；依赖变化后重新生成并在 code review 中审阅 diff。")
    w("")
    w("## 1. 许可证家族统计")
    w("")
    w("下表按 `Cargo.toml` 的 SPDX 许可证表达式统计（一个包可能同时计入多个许可家族；“OR”表示可选择，“AND”表示同时适用）。表达式按 `Cargo.toml` 原文逐项列在附录 A。")
    w("")
    w("| 许可证标识 | 涉及包数量 | 主要义务 / 说明 |")
    w("| --- | ---: | --- |")
    for lid, count in license_counts.items():
        note = (
            f"Apache-2.0 的 LLVM 编译例外（{count} 个包声明）；适用 Apache-2.0 及例外条款，见第 5 节。"
            if lid == EXCEPTION_ID
            else LICENSE_FAMILY_NOTES.get(lid, "")
        )
        w(f"| {lid} | {count} | {md_cell(note)} |")
    w("")
    w("说明：`MIT OR Apache-2.0`、`MIT/Apache-2.0`、`Apache-2.0 OR MIT` 等写法等价，第三方包按其各自许可证表达式所列任选其一履行；对同时包含 Apache-2.0 的包，第 5 节附 Apache-2.0 全文。所有第三方包的许可证表达式均来自其 `Cargo.toml` 元数据，未发现缺失 `license` 字段的包。TuneUnseal 自身代码采用 NCL-1.0（见仓库根 `LICENSE`/`NOTICE`），不改变任何第三方组件的许可证。")
    w("")

    # Section 2
    w("## 2. 重点许可证与合规事项")
    w("")
    w("### 2.1 MPL-2.0 组件（文件级 copyleft）")
    w("")
    w(f"以下 **{len(mpl_packages)}** 个包声明 `MPL-2.0`。它们通过 crates.io registry 引入，由 `Cargo.lock` 固定版本与校验和；本仓库未修改其源文件（若未来 vendoring 或打补丁，必须在修改文件中注明修改并按 MPL-2.0 第 3.2 条公开修改文件源码）：")
    w("")
    w("| # | crate | 版本 | 许可证表达式 | 仓库 / 来源 |")
    w("| ---: | --- | --- | --- | --- |")
    for i, p in enumerate(mpl_packages, 1):
        w(f"| {i} | `{p['name']}` | {p['version']} | `{p.get('license', '')}` | {md_cell(source_link(p))} |")
    w("")
    w("**MPL-2.0 源码获取方式**：上述每个包对应版本的完整源码可从 crates.io 包页面（`https://crates.io/crates/<crate>/<version>`）下载 `.crate` 源码包，或在本仓库锁定版本上执行 `cargo vendor` 获取全部第三方源码。MPL-2.0 许可证全文见第 5 节。")
    w("")
    w("### 2.2 含 GPL / LGPL 可选分支的组件（本项目选择宽松分支）")
    w("")
    w("| crate | 版本 | 许可证表达式 | 本项目选择 |")
    w("| --- | --- | --- | --- |")
    for p in option_packages:
        expr = p.get("license", "")
        if "LGPL-2.1-or-later" in package_ids[p["id"]]:
            choice = "选择 **MIT** 分支（亦可选择 Apache-2.0）；不适用 LGPL-2.1-or-later"
        elif "GPL-2.0-only" in package_ids[p["id"]]:
            choice = "选择 **Apache-2.0** 分支；不适用 GPL-2.0-only"
        else:
            choice = "见许可证表达式"
        w(f"| `{p['name']}` | {p['version']} | `{expr}` | {choice} |")
    w("")
    w("说明：第 5 节仍附 LGPL-2.1-or-later 与 GPL-2.0-only 全文，仅因许可证表达式中出现相应标识而备查；本项目不选择、不主张适用该等分支。构建时不得启用将这些包切换到 GPL/LGPL 分支的特性或修改。")
    w("")
    w("### 2.3 已移除的高风险依赖（历史阻断项已关闭）")
    w("")
    w("- `unlock-music/cli` 与 `@jixun/kugou-crypto` 曾作为历史版本解密实现的参考来源（其许可证与再分发条件存在不确定性）。随 v0.6.0 公开版移除全部解密/专有容器处理能力，这两个项目及其衍生标识（含 `ncm2mp3` 等）已不再出现在 `Cargo.toml`、`Cargo.lock`、仓库源码、安装包或 SBOM 中；生成脚本会在 `Cargo.lock` 中检测到这些标识时直接失败（fail closed）。")
    w("- 本仓库只保留公开版本实际使用的第三方组件：`Cargo.lock` 锁定版本、`THIRD_PARTY_NOTICES.md` 随包分发、CycloneDX SBOM（`tuneunseal-sbom-<version>.cdx.json`）随发布资产提供，并由 CI 的 `cargo-deny` 许可证策略与 `--check` 门禁持续校验。")
    w("")

    w("### 2.4 附带 NOTICE / 附加版权声明的组件")
    w("")
    w(f"随包存在 NOTICE、THIRD-PARTY、COPYRIGHT、AUTHORS、PATENTS 或额外许可文件的包共 **{len(notice_packages)}** 个；这些文件的完整文本汇总在附录 B（内容相同的文件合并列出）。涉及 Apache-2.0 §4(d) 的 NOTICE、BSD/ISC 的版权声明、第三方代码归属等，均随本文件一并保留：")
    w("")
    w("| crate | 版本 | 随包附加文件 |")
    w("| --- | --- | --- |")
    for p in notice_packages:
        files = ", ".join(f"`{rel}`" for rel, _ in extra_notice_sources(p))
        w(f"| `{p['name']}` | {p['version']} | {files} |")
    w("")
    w("特殊说明：")
    w("")
    w("- `ring 0.17.14`（`Apache-2.0 AND ISC`）：同时包含 ISC 风格许可（`LICENSE-other-bits`）与 BoringSSL/Chromium 的 Apache-2.0/BSD-3-Clause 代码声明，以及 `third_party/fiat`、`src/polyfill/once_cell` 的附加许可；完整文本见附录 B。")
    w("- `encoding_rs 0.8.44`（`(Apache-2.0 OR MIT) AND BSD-3-Clause`）：编码表部分适用 WHATWG BSD-3-Clause 许可，版权声明为 `Copyright © WHATWG (Apple, Google, Mozilla, Microsoft).`，完整文本见附录 B 的 `LICENSE-WHATWG`；`encoding_rs` 自身代码适用 Apache-2.0 或 MIT。")
    w("- `webpki-root-certs 1.0.12`（`CDLA-Permissive-2.0`）：根证书数据适用 CDLA-Permissive-2.0，全文见第 5 节。")
    w("- `libfuzzer-sys 0.4.13`（`(MIT OR Apache-2.0) AND NCSA`）：随包仅附 Rust 包装层 LICENSE-APACHE/LICENSE-MIT；随包 `README.md` 声明 `libfuzzer/` 目录全部文件适用 NCSA（LLVM libFuzzer 运行时），NCSA 标准全文见第 5 节，版权人清单随包未附，以随包 README 与上游仓库为准。")
    w("- `Apache-2.0 WITH LLVM-exception`（5 个包：" + "、".join(f"`{p['name']} {p['version']}`" for p in llvm_packages) + "）：适用 Apache-2.0 并附加 LLVM 编译例外，例外条款见第 5 节末。")
    w("- `Unicode-3.0`（" + str(len(unicode_packages)) + " 个包）：保留 Unicode, Inc. 的版权与许可声明，全文见第 5 节。")
    w("")

    # Section 3
    w("## 3. 移植、改写与参考的上游代码")
    w("")
    w("以下上游项目并非全部以 crates.io 依赖形式引入，但本仓库源码对其示例或架构进行了参考、移植或改写。核实日期：**2026-12-29**。")
    w("")
    w("| 上游项目 | 许可证及核实结论 | 涉及本仓库文件 | 使用方式与修改说明 |")
    w("| --- | --- | --- | --- |")
    w(f"| [GPUI](https://github.com/zed-industries/gpui) / gpui_platform_windows 0.3.0（Zed Industries） | **Apache-2.0**（已核实：`vendor/gpui_platform_windows/LICENSE-APACHE`，{vendor_copyright}） | 本仓库 `vendor/gpui_platform_windows`（修改副本，源文件 `src/events.rs`、`src/window.rs` 等）；`crates/tuneunseal-app/src/widgets/text_input.rs`、`text_area.rs` | `vendor/gpui_platform_windows` 是上游 0.3.0 的修改副本：修补 Windows IME 候选框定位与字符位置查询（`ime_position_dirty`、`update_ime_position`、`character_index_for_point` 等），通过根 `Cargo.toml` 的 `[patch.crates-io]` 使用；修改记录见 `docs/windows11-ime-acceptance.md`。`text_input.rs` 改编自 GPUI 官方 `input` 示例（单行输入、选区、剪贴板、IME）；`text_area.rs` 在其基础上扩展为多行文本域并修复边界/布局问题。Apache-2.0 全文见第 5 节。 |")
    w("")
    w("**待办（LCR-09）**：`vendor/gpui_platform_windows` 中被修改的源文件顶部尚无显著修改声明，建议按 Apache-2.0 §4(b) 在 `src/events.rs`、`src/window.rs` 等修改文件头补充“Modified by TuneUnseal on <date>: …”注释。")
    w("")
    w("上述 Apache-2.0 项目的许可证全文见第 5 节；上游项目自己的版权声明（若有）应由上游 LICENSE 或源码头保留，本仓库未删除文件头署名注释。")
    w("")

    # Section 4
    w("## 4. 图标、应用图标、截图与测试夹具（AI 生成与脚本合成）")
    w("")
    w("根据项目所有者确认，以下图标与素材均由 AI 生成，或由仓库内脚本合成/虚构生成，不含第三方受版权保护的素材、真实曲库数据或真实歌曲音频；因此不声明任何第三方许可证，也不纳入第三方许可清单。")
    w("")
    w("| 类别 | 位置与数量 | 来源 / 现状 | 维护方式 |")
    w("| --- | --- | --- | --- |")
    w(f"| 界面 SVG 图标 | `crates/tuneunseal-app/assets/icons/*.svg`（{len(icons)} 个） | **AI 生成**（项目所有者确认）；不源自 Feather Icons、Lucide 或其他第三方图标库，无第三方归属 | 新增图标同样需为原创或 AI 生成，并在提交说明中记录；如未来引入第三方图标，须在此列明来源、作者、许可证并补充全文。 |")
    w("| 托盘与应用图标 | `crates/tuneunseal-app/assets/tray.ico`、`packaging/assets/tuneunseal.ico`、`tuneunseal.icns`、`packaging/assets/icons/<N>x<N>/tuneunseal.png` | **AI 生成**（项目所有者确认），由 `packaging/assets/generate-icons.py` 从项目自有图形派生，不产生新的第三方素材 | 派生脚本与源图随仓库维护。 |")
    w(f"| 界面截图 | `docs/design/*.png` 与 `docs/design/screenshots/*.png`（共 {len(screenshots)} 张） | **脚本合成的合成占位图**：由 `tools/generate_synthetic_assets.py` 生成，使用虚构界面元素与合成色块/波形，不含真实曲库、专辑封面、歌词或第三方内容 | 需要更新时重新运行生成脚本；合成图仅用于说明布局，不随三平台安装包分发。 |")
    w(f"| 测试音频 | `crates/tuneunseal-player/tests/fixtures/audio/*`（{len(audio_fixtures)} 个：`beep.wav`、`beep3.ogg`、`music.flac`、`music.m4a`、`music.mp3`） | **脚本合成的合成音频**：由 `tools/generate_synthetic_assets.py` 生成正弦波/合成音色，标签为 `TuneUnseal`/虚构曲名，不含 Rodio 仓库音频或真实演奏录音 | 重新生成即可；不依赖外部网络或第三方音频授权。 |")
    w("")
    w("**图标文件清单（AI 生成）**：")
    w("")
    w("<details>\n<summary>展开 " + str(len(icons)) + " 个 SVG 文件</summary>\n\n" + ", ".join(f"`{i}`" for i in icons) + "\n\n</details>")
    w("")
    w("**截图文件清单（脚本合成占位图）**：")
    w("")
    w("<details>\n<summary>展开 " + str(len(screenshots)) + " 个 PNG 文件</summary>\n\n" + "\n".join(f"- `{s}`" for s in screenshots) + "\n\n</details>")
    w("")
    w("说明：上述测试夹具与截图仅用于仓库内测试/文档记录，不被 `packaging/` 的 Windows、macOS、Linux 安装包脚本打入分发包；但仍随 Git 仓库公开，因此均使用合成/虚构内容。")
    w("")

    # Section 5
    w("## 5. 许可证全文")
    w("")
    w("以下为第 1 节所列各许可证的标准全文（来源：SPDX License List，`https://spdx.org/licenses/`）。标准文本中的 `<year>`、`<copyright holders>`、`<owner>` 等占位符由各组件随包 LICENSE/COPYRIGHT 文件及附录 A/B 中保留的具体声明替代；具体组件适用哪一许可证以附录 A 的表达式为准。")
    w("")
    for index, lid in enumerate(LICENSE_ORDER, 1):
        count = license_counts.get(lid, 0)
        text = spdx_license_text(lid, spdx_cache)
        w(f"### 5.{index} {LICENSE_TITLES.get(lid, lid)}（`{lid}`；{count} 个包）")
        w("")
        if lid in ("LGPL-2.1-or-later", "GPL-2.0-only"):
            w("> 备注：该许可仅因 `r-efi` / `self_cell` 的许可证表达式含可选分支而列示；本项目在第 2.2 节已选择宽松分支，不适用本许可。")
            w("")
        w(fenced(text))
        w("")
    exception_index = len(LICENSE_ORDER) + 1
    w(f"### 5.{exception_index} LLVM Exceptions to the Apache 2.0 License（`Apache-2.0 WITH LLVM-exception`；{len(llvm_packages)} 个包）")
    w("")
    w("适用包：" + "、".join(f"`{p['name']} {p['version']}`" for p in llvm_packages) + "。全文为 Apache-2.0（见 5.2）加上以下 LLVM 例外条款（取自随包 `LICENSE-Apache-2.0_WITH_LLVM-exception`）：")
    w("")
    w(fenced(LLVM_EXCEPTION_TEXT))
    w("")
    w("### 5." + str(exception_index + 1) + " ring / BoringSSL / once_cell / fiat 附加许可")
    w("")
    w("`ring 0.17.14` 声明 `Apache-2.0 AND ISC`。除 Apache-2.0 与 ISC 标准文本（5.2、5.5）外，其随包 `LICENSE`、`LICENSE-other-bits`、`LICENSE-BoringSSL`、`third_party/fiat/LICENSE`、`src/polyfill/once_cell/LICENSE-APACHE`、`src/polyfill/once_cell/LICENSE-MIT` 的完整文本见附录 B。")
    w("")

    # Section 6
    w("## 6. 重新生成与 CI 检查")
    w("")
    w("1. **重新生成**：在仓库根执行 `python tools/generate_third_party_notices.py`。脚本依赖 Python 3.11+、Cargo 与本地已解包的 registry 源码（必要时先执行 `cargo fetch --locked`）；SPDX 标准许可证文本读取仓库内 `tools/spdx-licenses/`（离线可用），新增许可证标识时才需要从 `https://spdx.org/licenses/` 下载并提交缓存。`--check` 模式只校验现有文件是否与锁定依赖一致，不写文件。")
    w("2. **CI 过时检查**：在依赖变更（`Cargo.lock` 变化）的 PR 与 `package` workflow 的 preflight job 中运行 `python tools/generate_third_party_notices.py --check`；若退出码非 0，提示运行生成脚本并提交更新后的 `THIRD_PARTY_NOTICES.md` 与 `Cargo.lock`。")
    w("3. **许可证策略检查**：在 CI 增加只读门禁，解析 `cargo metadata --locked` 的许可证表达式：")
    w("   - 允许清单：`MIT`、`Apache-2.0`、`BSD-2-Clause`、`BSD-3-Clause`、`ISC`、`Zlib`、`Unicode-3.0`、`CC0-1.0`、`Unlicense`、`BSL-1.0`、`0BSD`、`MIT-0`、`NCSA`、`CDLA-Permissive-2.0`，以及表达式中的 `Apache-2.0 WITH LLVM-exception`；")
    w("   - 需人工复核：`MPL-2.0`（确认未修改源文件并保留源码获取说明）；任何新的 `GPL*`/`LGPL*`/`AGPL*`/`SSPL*`/`Commons-Clause` 或未知标识默认失败（fail closed）；`r-efi`、`self_cell` 仅允许当前选择的宽松分支表达式，并在变更时审阅。")
    w("4. **打包门禁**：三平台打包脚本与 `verify-*` 脚本必须断言 `LICENSE`、`NOTICE` 与 `THIRD_PARTY_NOTICES.md` 随包存在且非空；`LICENSE` 与 `NOTICE` 必须保留 `LicenseRef-NCL-1.0` 标识，不得包含占位符。")
    w("5. **变更流程**：新增/升级依赖后重新生成本文件；新增移植代码或素材时同步更新第 3、4 节。")
    w("")

    # Appendix A
    w(f"## 附录 A：第三方 Rust 依赖完整清单（{len(packages)} 项）")
    w("")
    w("排序：按 crate 名称（不区分大小写）、版本升序。许可证表达式保持 `Cargo.toml` 原文（包括历史 `/` 写法）；“版权声明 / 作者”列优先取随包 LICENSE/COPYRIGHT/AUTHORS 中的版权行，其次取 Cargo.toml `authors`（以“Cargo authors”标注），均无时标注“随包未附明确版权行（参见上游仓库 LICENSE/AUTHORS）”。版本以 `Cargo.lock` 锁定为准。")
    w("")
    w("| # | crate | 版本 | 许可证表达式 | 版权声明 / 作者 | 仓库 / 来源 |")
    w("| ---: | --- | --- | --- | --- | --- |")
    for i, p in enumerate(packages, 1):
        w(
            "| {} | `{}` | {} | `{}` | {} | {} |".format(
                i,
                p["name"],
                p["version"],
                p.get("license", ""),
                md_cell(copyright_lines(p)),
                md_cell(source_link(p)),
            )
        )
    w("")
    w(f"合计：{len(packages)} 项（其中 `vendor/gpui_platform_windows 0.3.0` 为本仓库修改副本，其余 {sum(1 for p in packages if p.get('source'))} 项来自 crates.io registry）。")
    w("")

    # Appendix B
    w("## 附录 B：NOTICE / 附加版权声明全文")
    w("")
    w(f"以下汇总随包 NOTICE、THIRD-PARTY、COPYRIGHT、AUTHORS、PATENTS 及附加许可文件，按内容去重后共 **{len(notice_groups)}** 份文本；每份列明适用包与文件名。")
    w("")
    for index, group in enumerate(notice_groups.values(), 1):
        refs = group["refs"]
        refs_text = "；".join(f"`{name} {ver}` 的 `{rel}`" for name, ver, rel in refs)
        w(f"### B.{index} 适用：{refs_text}")
        w("")
        w(fenced(group["text"]))
        w("")
    return "\n".join(out).rstrip() + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate THIRD_PARTY_NOTICES.md for TuneUnseal")
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parent.parent)
    parser.add_argument("--output", type=Path, default=None)
    parser.add_argument("--spdx-cache", type=Path, default=None)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()

    root = args.root.resolve()
    output = (args.output or (root / "THIRD_PARTY_NOTICES.md")).resolve()
    spdx_cache = (args.spdx_cache or (root / "tools/spdx-licenses")).resolve()

    content = build(root, spdx_cache)
    if args.check:
        if not output.exists():
            print(f"[third-party-notices] 缺少 {output}", file=sys.stderr)
            return 1
        current = output.read_text(encoding="utf-8")
        if current != content:
            print(
                f"[third-party-notices] {output} 已过期；请运行 python tools/generate_third_party_notices.py 并提交更新。",
                file=sys.stderr,
            )
            return 1
        print(f"[third-party-notices] 校验通过：{output}")
        return 0
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(content, encoding="utf-8", newline="\n")
    print(f"[third-party-notices] 已生成 {output}（{len(content)} 字符）")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
