#!/usr/bin/env python3
"""Build and Ed25519-sign a TuneUnseal update manifest (`tuneunseal.update.v2`).

The signing payload is byte-for-byte identical to
`manifest_signing_payload()` in crates/tuneunseal-core/src/update.rs:

    tuneunseal.update.v2
    version=<version>
    url=<url>
    sha256=<lowercase sha256>
    size=<bytes>
    key_id=<key id>

Usage:
    python tools/sign-update-manifest.py \\
        --version 0.7.0 \\
        --url https://downloads.example.com/tuneunseal/TuneUnseal-0.7.0-Setup.exe \\
        --file dist/TuneUnseal-0.7.0-Setup.exe \\
        --key /secure/path/update-signing-key.pem \\
        --output dist/latest.json

    python tools/sign-update-manifest.py --version 0.7.0 --url https://... \\
        --sha256 <64 hex> --size 52428800 \\
        --key /secure/path/update-signing-key.pem --output docs/examples/update-manifest.example.json

The Ed25519 private key is a PKCS#8 PEM file and must never be committed to
the repository. `--key` defaults to the `TUNEUNSEAL_UPDATE_SIGNING_KEY`
environment variable. See SECURITY.md for custody and rotation rules.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import sys
from pathlib import Path

SCHEMA = "tuneunseal.update.v2"
DEFAULT_KEY_ID = "tuneunseal-release-2026"
MAX_SIZE = 200 * 1024 * 1024
HEX64 = re.compile(r"^[0-9a-fA-F]{64}$")


def fail(message: str) -> "NoReturn":  # type: ignore[name-defined]
    print(f"error: {message}", file=sys.stderr)
    raise SystemExit(1)


def build_payload(version: str, url: str, sha256: str, size: int, key_id: str) -> bytes:
    return (
        f"{SCHEMA}\n"
        f"version={version}\n"
        f"url={url}\n"
        f"sha256={sha256.lower()}\n"
        f"size={size}\n"
        f"key_id={key_id}\n"
    ).encode("utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--version", required=True, help="Release semver without leading v (e.g. 0.7.0)")
    parser.add_argument("--url", required=True, help="HTTPS download URL of the installer/package")
    parser.add_argument("--file", help="Local package file; computes sha256 and size")
    parser.add_argument("--sha256", help="SHA-256 hex digest of the package (when --file is omitted)")
    parser.add_argument("--size", type=int, help="Package size in bytes (when --file is omitted)")
    parser.add_argument("--notes", default="", help="Release notes shown in the app (unsigned, display only)")
    parser.add_argument("--key", default=os.environ.get("TUNEUNSEAL_UPDATE_SIGNING_KEY", ""),
                        help="Path to Ed25519 PKCS#8 PEM private key (or TUNEUNSEAL_UPDATE_SIGNING_KEY)")
    parser.add_argument("--key-id", default=DEFAULT_KEY_ID, help=f"Key identifier (default: {DEFAULT_KEY_ID})")
    parser.add_argument("--output", help="Write manifest JSON to this path (default: stdout)")
    args = parser.parse_args()

    version = args.version.strip()
    if not re.match(r"^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$", version):
        fail(f"version must be plain semver without leading v: {version!r}")
    url = args.url.strip()
    if not url.startswith("https://"):
        fail("url must be HTTPS")
    if args.file:
        path = Path(args.file)
        if not path.is_file():
            fail(f"package file not found: {path}")
        size = path.stat().st_size
        digest = hashlib.sha256()
        with path.open("rb") as handle:
            for chunk in iter(lambda: handle.read(1024 * 1024), b""):
                digest.update(chunk)
        sha256 = digest.hexdigest()
    else:
        if not args.sha256 or args.size is None:
            fail("provide --file or both --sha256 and --size")
        if not HEX64.match(args.sha256.strip()):
            fail("--sha256 must be 64 hex characters")
        sha256 = args.sha256.strip().lower()
        size = args.size
    if size <= 0 or size > MAX_SIZE:
        fail(f"size must be between 1 and {MAX_SIZE} bytes")
    key_path = Path(args.key).expanduser() if args.key else None
    if not key_path or not key_path.is_file():
        fail("signing key not found; pass --key or set TUNEUNSEAL_UPDATE_SIGNING_KEY")
    key_id = args.key_id.strip()
    if not key_id:
        fail("key_id must not be empty")

    try:
        from cryptography.hazmat.primitives import serialization
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
    except ImportError:
        fail("python package 'cryptography' is required: pip install cryptography")

    private_key = serialization.load_pem_private_key(key_path.read_bytes(), password=None)
    if not isinstance(private_key, Ed25519PrivateKey):
        fail("signing key must be an Ed25519 private key in PKCS#8 PEM format")

    payload = build_payload(version, url, sha256, size, key_id)
    signature = private_key.sign(payload).hex()
    public_raw = private_key.public_key().public_bytes(
        encoding=serialization.Encoding.Raw,
        format=serialization.PublicFormat.Raw,
    )
    manifest = {
        "schema": SCHEMA,
        "version": version,
        "notes": args.notes,
        "url": url,
        "sha256": sha256,
        "size": size,
        "key_id": key_id,
        "signature": signature,
    }
    text = json.dumps(manifest, ensure_ascii=False, indent=2) + "\n"
    if args.output:
        out = Path(args.output)
        out.parent.mkdir(parents=True, exist_ok=True)
        tmp = out.with_name(out.name + ".tmp")
        tmp.write_text(text, encoding="utf-8", newline="\n")
        tmp.replace(out)
        print(f"wrote {out}", file=sys.stderr)
    else:
        sys.stdout.write(text)
    print(f"signing public key (hex): {public_raw.hex()}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
