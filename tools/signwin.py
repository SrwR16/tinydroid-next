#!/usr/bin/env python3
"""Optionally Authenticode-sign the Windows executable and the ZIP that contains it.

Secrets are read from the environment:
  WINDOWS_CERT_PFX_BASE64  base64 of a .pfx/.p12 code-signing certificate
  or WINDOWS_CERT_PFX      path to a .pfx/.p12 file
  WINDOWS_CERT_PASSWORD    password for the certificate

With no certificate configured the build stays unsigned and prints a notice.
Signing happens before update.json and SHA256SUMS are made, so both hashes cover
the signed executable.
"""
import base64
import os
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

TIMESTAMP = "http://timestamp.digicert.com"
NAME = "TinyDroid-Next"
URL = "https://github.com/SrwR16/tinydroid-next"


def fail(msg):
    print(f"signwin: {msg}", file=sys.stderr)
    raise SystemExit(1)


def main():
    if len(sys.argv) < 2:
        fail("usage: signwin.py <program.exe> [package.zip]")
    exe = Path(sys.argv[1])
    package = Path(sys.argv[2]) if len(sys.argv) > 2 else None
    if not exe.is_file():
        fail(f"missing executable: {exe}")
    b64 = os.environ.get("WINDOWS_CERT_PFX_BASE64", "").strip()
    pfx_path = os.environ.get("WINDOWS_CERT_PFX", "").strip()
    if not b64 and not pfx_path:
        print("signwin: no Windows signing certificate configured; leaving the executable unsigned")
        return
    password = os.environ.get("WINDOWS_CERT_PASSWORD")
    if password is None:
        fail("WINDOWS_CERT_PASSWORD is required when a signing certificate is configured")
    if shutil.which("osslsigncode") is None:
        fail("osslsigncode is required for Windows Authenticode signing")
    with tempfile.TemporaryDirectory() as td:
        t = Path(td)
        pfx = t / "cert.pfx"
        if b64:
            try:
                pfx.write_bytes(base64.b64decode(b64))
            except Exception as e:
                fail(f"invalid WINDOWS_CERT_PFX_BASE64: {e}")
        else:
            src = Path(pfx_path)
            if not src.is_file():
                fail(f"missing certificate file: {src}")
            shutil.copyfile(src, pfx)
        os.chmod(pfx, 0o600)
        signed = t / "signed.exe"
        run = subprocess.run([
            "osslsigncode", "sign",
            "-pkcs12", str(pfx),
            "-pass", password,
            "-n", NAME,
            "-i", URL,
            "-h", "sha256",
            "-ts", TIMESTAMP,
            "-in", str(exe),
            "-out", str(signed),
        ])
        if run.returncode != 0 or not signed.is_file():
            fail("osslsigncode could not sign the executable")
        subprocess.run(["osslsigncode", "verify", "-in", str(signed)], check=True)
        shutil.copyfile(signed, exe)
    if package is not None:
        if not package.is_file():
            fail(f"missing package zip: {package}")
        tmp = package.with_suffix(package.suffix + ".signed.tmp")
        found = False
        with zipfile.ZipFile(package, "r") as zin, zipfile.ZipFile(tmp, "w") as zout:
            for info in zin.infolist():
                data = zin.read(info.filename)
                if info.filename == exe.name or info.filename.endswith("/" + exe.name):
                    data = exe.read_bytes()
                    found = True
                zout.writestr(info, data, compress_type=info.compress_type)
        if not found:
            tmp.unlink(missing_ok=True)
            fail(f"{package} does not contain {exe.name}")
        os.replace(tmp, package)
    print("signwin: signed and verified the Windows executable")


if __name__ == "__main__":
    main()
