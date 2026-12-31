#!/usr/bin/env python3
"""Write update.json for a TinyDroid-Next release folder.

The manifest names the program-only assets that the safe updater downloads. It
does not contain storage, image files or user data. Run it after the packages
exist and before SHA256SUMS is written.
"""
import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

REPO = "SrwR16/tinydroid-next"
ASSETS = {
    "linux-x86_64": "tinydroid-{version}-linux-x86_64",
    "windows-x86_64": "tinydroid-{version}.exe",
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
    print(out)


if __name__ == "__main__":
    main()
