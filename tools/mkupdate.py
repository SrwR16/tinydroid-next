#!/usr/bin/env python3
"""Write update.json for a TinyDroid-Next release folder.

The manifest names the program-only assets that the safe updater downloads. It
does not contain storage, image files or user data. Run it after the packages
exist and before SHA256SUMS is written.
"""
import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path

REPO = "SrwR16/tinydroid-next"
ASSETS = {
    "linux-x86_64": "tinydroid-v{version}-linux-x86_64",
    "windows-x86_64": "tinydroid-v{version}.exe",
}


def valid_version(v):
    return bool(re.fullmatch(r"\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?", v))


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("folder", type=Path, help="release folder")
    ap.add_argument("version", help="version without v")
    ap.add_argument("--tag", default=None, help="release tag, default v<version>")
    ap.add_argument("--min-version", default="0.11.0", help="oldest version that may update in place")
    ap.add_argument("--image-version", default="1", help="image contract needed by this release")
    ap.add_argument("--repo", default=REPO)
    ap.add_argument("--out", type=Path, default=None)
    ap.add_argument("--key", default=os.environ.get("TINYDROID_UPDATE_KEY"), help="Ed25519 private key PEM; signs update.json.sig")
    args = ap.parse_args()

    version = args.version.lstrip("v")
    tag = args.tag or f"v{version}"
    if tag != f"v{version}":
        sys.exit(f"tag {tag} does not match version {version}")
    if not valid_version(version):
        sys.exit(f"not a semantic version: {version}")
    if not valid_version(args.min_version.lstrip("v")):
        sys.exit(f"not a semantic version: {args.min_version}")

    assets = {}
    for platform, pattern in ASSETS.items():
        name = pattern.format(version=version)
        path = args.folder / name
        if not path.is_file() or path.stat().st_size == 0:
            sys.exit(f"missing release asset: {path}")
        assets[platform] = {
            "name": name,
            "url": f"https://github.com/{args.repo}/releases/download/{tag}/{name}",
            "size": path.stat().st_size,
            "sha256": digest(path),
        }

    manifest = {
        "version": version,
        "tag": tag,
        "notes_url": f"https://github.com/{args.repo}/releases/tag/{tag}",
        "min_version": args.min_version.lstrip("v"),
        "image_version": str(args.image_version),
        "assets": assets,
    }
    out = args.out or args.folder / "update.json"
    out.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    if not args.key:
        sys.exit("TINYDROID_UPDATE_KEY or --key is required: update manifests must be signed")
    key = Path(args.key)
    if not key.is_file():
        sys.exit(f"signing key not found: {key}")
    root = Path(__file__).resolve().parent.parent
    pub_der = subprocess.check_output(["openssl", "pkey", "-in", str(key), "-pubout", "-outform", "DER"])
    pub_hex = pub_der[-32:].hex()
    expected = set()
    for name in ("update-key.pub", "update-key-next.pub"):
        f = root / "assets" / name
        if f.is_file():
            expected.update(l.strip() for l in f.read_text().splitlines() if l.strip() and not l.strip().startswith("#"))
    if pub_hex not in expected:
        sys.exit(f"signing key does not match any pinned public key in assets/update-key*.pub")
    sig = Path(str(out) + ".sig")
    subprocess.run(["openssl", "pkeyutl", "-sign", "-rawin", "-inkey", str(key), "-in", str(out), "-out", str(sig)], check=True)
    if sig.stat().st_size != 64:
        sys.exit(f"unexpected Ed25519 signature size: {sig.stat().st_size}")
    subprocess.run(["python3", str(root / "tools" / "checkupdate.py"), str(out), str(sig)], check=True, stdout=subprocess.DEVNULL)
    print(sig)
    print(out)


if __name__ == "__main__":
    main()
