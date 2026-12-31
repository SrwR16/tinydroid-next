#!/usr/bin/env python3
"""Verify update.json.sig against any pinned Ed25519 public key PEM."""
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_KEYS = [ROOT / "assets" / "update-key.pem", ROOT / "assets" / "update-key-next.pem"]

def blocks(path):
    if not path.is_file():
        return []
    out, cur = [], []
    inside = False
    for line in path.read_text().splitlines():
        if line.startswith("-----BEGIN PUBLIC KEY-----"):
            cur, inside = [line], True
        elif inside:
            cur.append(line)
            if line.startswith("-----END PUBLIC KEY-----"):
                out.append("\n".join(cur) + "\n")
                inside = False
    return out

def main():
    if len(sys.argv) < 3:
        sys.exit("usage: checkupdate.py update.json update.json.sig [key.pem ...]")
    manifest, sig = Path(sys.argv[1]), Path(sys.argv[2])
    keys = [Path(x) for x in sys.argv[3:]] or DEFAULT_KEYS
    total = 0
    for key in keys:
        for pem in blocks(key):
            total += 1
            with tempfile.NamedTemporaryFile("w", suffix=".pem", delete=False) as f:
                f.write(pem); name = f.name
            r = subprocess.run(["openssl", "pkeyutl", "-verify", "-rawin", "-pubin", "-inkey", name, "-in", str(manifest), "-sigfile", str(sig)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            Path(name).unlink(missing_ok=True)
            if r.returncode == 0:
                print("Signature Verified Successfully")
                return
    sys.exit(f"no pinned key verified {sig} ({total} key(s) tried)")

if __name__ == "__main__":
    main()
