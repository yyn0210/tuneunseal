#!/usr/bin/env python3
"""Generate a CycloneDX 1.5 JSON SBOM for TuneUnseal from cargo metadata.

Usage (from the repository root, Python 3.11+):
    python tools/generate_sbom.py
    python tools/generate_sbom.py --output dist/tuneunseal-sbom-0.6.0.cdx.json
    python tools/generate_sbom.py --check   # exit 1 if the committed/dist SBOM is stale

The SBOM is derived from `cargo metadata --format-version 1 --offline --locked`
and is deterministic: components are sorted by name/version and contain no
timestamps, so CI can check regeneration.
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
import uuid
from pathlib import Path

# GitHub's Windows runners use a cp1252 console; Chinese progress messages must
# never fail the build with UnicodeEncodeError.
for _stream in (sys.stdout, sys.stderr):
    if hasattr(_stream, "reconfigure"):
        _stream.reconfigure(encoding="utf-8", errors="replace")


def repo_root_default() -> Path:
    return Path(__file__).resolve().parent.parent


def load_metadata(root: Path) -> dict:
    cmd = ["cargo", "metadata", "--format-version", "1", "--offline", "--locked"]
    proc = subprocess.run(cmd, cwd=root, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if proc.returncode != 0:
        sys.stderr.write(proc.stderr)
        raise SystemExit("[sbom] cargo metadata 失败；请先运行 cargo fetch --locked")
    return json.loads(proc.stdout)


def license_entry(expr: str) -> dict:
    # SPDX expressions are emitted as a single expression entry; CycloneDX 1.5
    # supports both `id` and `expression` (only one may be present per object).
    if " " in expr or "/" in expr or "(" in expr or ")" in expr:
        return {"expression": expr}
    return {"license": {"id": expr}}


def build_sbom(root: Path) -> tuple[dict, str]:
    meta = load_metadata(root)
    packages = meta["packages"]
    workspace_ids = set(meta.get("workspace_members", []))
    workspace_pkg = next((p for p in packages if p["id"] in workspace_ids and p["name"] == "tuneunseal-app"), None)
    if workspace_pkg is None:
        workspace_pkg = next(p for p in packages if p["id"] in workspace_ids)
    version = workspace_pkg["version"]
    root_ref = f"pkg:cargo/{workspace_pkg['name']}@{version}"

    components = []
    for p in sorted(packages, key=lambda x: (x["name"].lower(), x["version"], x["id"])):
        if p["id"] in workspace_ids:
            continue
        licenses = []
        expr = (p.get("license") or "").strip()
        if expr:
            licenses.append(license_entry(expr))
        comp = {
            "type": "library",
            "bom-ref": f"pkg:cargo/{p['name']}@{p['version']}",
            "name": p["name"],
            "version": p["version"],
            "purl": f"pkg:cargo/{p['name']}@{p['version']}",
        }
        if licenses:
            comp["licenses"] = licenses
        if p.get("repository"):
            comp["externalReferences"] = [{"type": "vcs", "url": p["repository"]}]
        components.append(comp)

    serial = uuid.uuid5(uuid.NAMESPACE_URL, f"https://tuneunseal.local/sbom/{version}")
    sbom = {
        "bomFormat": "CycloneDX",
        "specVersion": "1.5",
        "serialNumber": f"urn:uuid:{serial}",
        "version": 1,
        "metadata": {
            "tools": [{"vendor": "TuneUnseal", "name": "generate_sbom.py", "version": "1"}],
            "component": {
                "type": "application",
                "bom-ref": root_ref,
                "name": "TuneUnseal",
                "version": version,
                "licenses": [{"expression": "LicenseRef-NCL-1.0"}],
            },
            "properties": [
                {"name": "tuneunseal:lockfile", "value": "Cargo.lock"},
                {"name": "tuneunseal:workspace-version", "value": version},
            ],
        },
        "components": components,
    }
    text = json.dumps(sbom, ensure_ascii=False, indent=2, sort_keys=False) + "\n"
    return sbom, text


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--root", type=Path, default=repo_root_default())
    ap.add_argument("--version", default="", help="expected workspace version (optional assertion)")
    ap.add_argument("--output", type=Path, default=None)
    ap.add_argument("--check", action="store_true", help="do not write; fail if output is missing or stale")
    args = ap.parse_args()
    root = args.root.resolve()
    sbom, text = build_sbom(root)
    if args.version and sbom["metadata"]["component"]["version"] != args.version:
        raise SystemExit(
            f"[sbom] 版本不一致：workspace={sbom['metadata']['component']['version']} 期望={args.version}"
        )
    version = sbom["metadata"]["component"]["version"]
    output = args.output or (root / "dist" / f"tuneunseal-sbom-{version}.cdx.json")
    if args.check:
        if not output.is_file():
            sys.stderr.write(f"[sbom] 缺少 SBOM：{output}\n")
            return 1
        current = output.read_text(encoding="utf-8").replace("\r\n", "\n")
        if current != text:
            sys.stderr.write(f"[sbom] SBOM 已过期，请重新运行 python tools/generate_sbom.py 生成：{output}\n")
            return 1
        print(f"[sbom] 校验通过：{output}")
        return 0
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(text, encoding="utf-8", newline="\n")
    print(f"[sbom] 已生成 CycloneDX SBOM：{output}（{len(sbom['components'])} 个第三方组件，版本 {version}）")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
