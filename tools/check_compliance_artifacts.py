#!/usr/bin/env python3
"""Verify required legal/compliance files and release artifact compliance.

Usage (from the repository root):
    python tools/check_compliance_artifacts.py --repo-only
    python tools/check_compliance_artifacts.py --release-assets release-assets --version 0.6.0

Repository checks:
  - Required compliance files exist and are non-empty:
    LICENSE, NOTICE, THIRD_PARTY_NOTICES.md, PRIVACY.md, TERMS.md,
    COPYRIGHT.md, TAKEDOWN.md, SECURITY.md.
  - Key required statements are present (NCL-1.0, MPL-2.0, platform disclaimer).
Release checks (additional):
  - All three platform installers exist (or macOS dual dmg pair).
  - Unified/ per-platform SHA256SUMS files verify.
  - CycloneDX SBOM exists and is valid JSON with components.
  - SBOM and the five compliance documents are attached alongside the installers.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

REQUIRED_LEGAL = [
    "LICENSE",
    "NOTICE",
    "THIRD_PARTY_NOTICES.md",
    "PRIVACY.md",
    "TERMS.md",
    "COPYRIGHT.md",
    "TAKEDOWN.md",
    "SECURITY.md",
]
FIVE_COMPLIANCE_DOCS = ["PRIVACY.md", "TERMS.md", "COPYRIGHT.md", "TAKEDOWN.md", "SECURITY.md"]
DISCLAIMER = "与各音乐平台无任何关联、未获授权或认可"


def fail(msg: str) -> None:
    sys.stderr.write(f"[compliance] 错误：{msg}\n")
    raise SystemExit(1)


def check_repo(root: Path) -> None:
    for name in REQUIRED_LEGAL:
        path = root / name
        if not path.is_file() or path.stat().st_size == 0:
            fail(f"缺少必需合规文件或文件为空：{path}")
    checks = {
        "LICENSE": ["LicenseRef-NCL-1.0"],
        "NOTICE": ["NO CLAUDE License 1.0 (NCL-1.0)"],
        "THIRD_PARTY_NOTICES.md": ["MPL-2.0", "unlock-music", "kugou-crypto"],
        "PRIVACY.md": [DISCLAIMER, "运营主体"],
        "TERMS.md": [DISCLAIMER],
        "COPYRIGHT.md": [DISCLAIMER, "MPL-2.0"],
        "TAKEDOWN.md": ["投诉"],
        "SECURITY.md": ["密钥", "漏洞"],
    }
    for name, needles in checks.items():
        text = (root / name).read_text(encoding="utf-8", errors="replace")
        for needle in needles:
            if needle not in text:
                fail(f"{name} 缺少必要内容：{needle}")
    print(f"[compliance] 仓库合规文件校验通过（{len(REQUIRED_LEGAL)} 个必需文件）")


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def verify_sums(sums_file: Path) -> int:
    if not sums_file.is_file():
        fail(f"缺少校验和文件：{sums_file}")
    count = 0
    for line in sums_file.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        parts = line.split(None, 1)
        if len(parts) != 2:
            fail(f"校验和格式错误：{sums_file}: {line}")
        digest, name = parts[0].lower(), parts[1].lstrip("*")
        target = sums_file.parent / name
        if not target.is_file():
            fail(f"校验和引用的文件不存在：{target}")
        actual = sha256(target)
        if actual != digest:
            fail(f"SHA-256 不匹配：{name} 期望 {digest} 实际 {actual}")
        count += 1
    return count


def check_release_assets(assets_dir: Path, version: str) -> None:
    if not assets_dir.is_dir():
        fail(f"产物目录不存在：{assets_dir}")
    expected_installers = [
        f"TuneUnseal-{version}-Setup.exe",
        f"TuneUnseal-{version}-linux-x86_64.deb",
        f"TuneUnseal-{version}-linux-x86_64.tar.gz",
    ]
    for name in expected_installers:
        p = assets_dir / name
        if not p.is_file() or p.stat().st_size == 0:
            fail(f"缺少发布安装包：{name}")
    universal = assets_dir / f"TuneUnseal-{version}-macos-universal.dmg"
    arm = assets_dir / f"TuneUnseal-{version}-macos-arm64.dmg"
    x64 = assets_dir / f"TuneUnseal-{version}-macos-x64.dmg"
    if not ((universal.is_file() and universal.stat().st_size > 0) or (arm.is_file() and x64.is_file())):
        fail("缺少 macOS 安装包（universal dmg 或 dual arm64+x64 dmg）")
    for name in FIVE_COMPLIANCE_DOCS + ["LICENSE", "NOTICE", "THIRD_PARTY_NOTICES.md"]:
        p = assets_dir / name
        if not p.is_file() or p.stat().st_size == 0:
            fail(f"发布资产缺少合规文件：{name}")
    for name in FIVE_COMPLIANCE_DOCS:
        text = (assets_dir / name).read_text(encoding="utf-8", errors="replace")
        if "待核实" in text:
            fail(f"发布资产 {name} 仍包含“待核实”占位，须先由法务与运营方确认替换")
    sbom_path = assets_dir / f"tuneunseal-sbom-{version}.cdx.json"
    if not sbom_path.is_file() or sbom_path.stat().st_size == 0:
        fail(f"发布资产缺少 SBOM：{sbom_path.name}")
    try:
        sbom = json.loads(sbom_path.read_text(encoding="utf-8"))
    except Exception as exc:  # noqa: BLE001
        fail(f"SBOM 不是有效 JSON：{exc}")
    if sbom.get("bomFormat") != "CycloneDX" or sbom.get("specVersion") != "1.5":
        fail("SBOM 不是 CycloneDX 1.5 格式")
    comps = sbom.get("components") or []
    if len(comps) < 10:
        fail(f"SBOM 组件数量异常：{len(comps)}")
    meta_ver = ((sbom.get("metadata") or {}).get("component") or {}).get("version")
    if meta_ver != version:
        fail(f"SBOM 版本不一致：{meta_ver} != {version}")
    for comp in comps:
        name = str(comp.get("name", "")).lower()
        if any(bad in name for bad in ("unlock-music", "kugou-crypto", "ncm2mp3")):
            fail(f"SBOM 中出现禁止的已移除依赖：{comp.get('name')}")
    unified = assets_dir / "SHA256SUMS.txt"
    if unified.is_file():
        n = verify_sums(unified)
        print(f"[compliance] 统一校验和文件验证通过（{n} 个文件）")
    for platform in ("windows", "linux", "macos"):
        sums = assets_dir / f"SHA256SUMS-{platform}.txt"
        if sums.is_file():
            verify_sums(sums)
    print(f"[compliance] 发布资产合规校验通过：版本 {version}，SBOM {len(comps)} 个组件")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--root", type=Path, default=Path(__file__).resolve().parent.parent)
    ap.add_argument("--repo-only", action="store_true")
    ap.add_argument("--release-assets", type=Path, default=None)
    ap.add_argument("--version", default="")
    args = ap.parse_args()
    root = args.root.resolve()
    check_repo(root)
    if args.repo_only:
        return 0
    if not args.release_assets:
        fail("需要 --repo-only 或 --release-assets DIR")
    version = args.version
    if not version:
        import tomllib

        manifest = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
        version = manifest["workspace"]["package"]["version"]
    check_release_assets(args.release_assets.resolve(), version)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
