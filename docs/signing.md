# Signing TinyDroid-Next

There are two separate signatures:

| What | Algorithm | What it proves | Current state |
|---|---|---|---|
| Update manifest `update.json` | Ed25519, detached `update.json.sig` | The release metadata and asset hashes came from the fork's updater key | Implemented and required by the updater |
| Windows executable `tinydroid-v<version>.exe` | Authenticode, with an X.509 code-signing certificate | Windows trusts the publisher identity and SmartScreen can build reputation | Optional; inactive until secrets are added |

The Linux program is not an Authenticode target. Its integrity comes from `SHA256SUMS` and the signed update manifest.

## Authenticode signing with a PFX certificate

Buy a code-signing certificate from a publicly trusted CA. Options include OV and EV certificates from Sectigo, DigiCert, GlobalSign, Certum and similar CAs. A non-commercial open-source fork can still buy a certificate, but check the CA's identity requirements for your situation. EV certificates usually establish SmartScreen reputation faster. OV certificates also work but reputation builds over time. A self-signed certificate is not trusted and does not remove the SmartScreen warning.

Export the certificate and private key as a password-protected `.pfx` or `.p12` file. Keep it out of the repository. Add two GitHub repository secrets:

```bash
base64 -w0 tinydroid-code-signing.pfx > /tmp/tinydroid-codesign.b64
gh secret set WINDOWS_CERT_PFX_BASE64 --repo SrwR16/tinydroid-next < /tmp/tinydroid-codesign.b64
gh secret set WINDOWS_CERT_PASSWORD --repo SrwR16/tinydroid-next
rm -f /tmp/tinydroid-codesign.b64
```

The release workflow installs `osslsigncode` when the certificate secret exists. `tools/release.sh` runs `tools/signwin.py` after extracting the Windows program:

1. Sign `tinydroid-v<version>.exe` with SHA-256 and an RFC 3161 timestamp.
2. Verify the signature.
3. Replace the executable inside `tinydroid-v<version>.zip` with the signed file.
4. Generate `update.json`, `update.json.sig` and `SHA256SUMS` after signing.

That order matters. Signing changes the executable bytes, so `update.json` and `SHA256SUMS` must be generated afterward.

Locally, the same signing can be tested with:

```bash
WINDOWS_CERT_PFX=/path/outside/repo/cert.pfx \
WINDOWS_CERT_PASSWORD='...' \
python3 tools/signwin.py tinydroid-v0.12.0.exe tinydroid-v0.12.0.zip
```

Verify on Windows:

```powershell
signtool verify /pa /v tinydroid-v0.12.0.exe
```

Or on Linux with `osslsigncode verify -in tinydroid-v0.12.0.exe`.

## Azure Trusted Signing and cloud keys

Microsoft Azure Trusted Signing is another option and avoids exporting a PFX. It uses a cloud signing account and a certificate profile, and signs through the Trusted Signing client or GitHub Action. The current `tools/signwin.py` uses `osslsigncode` with a PFX. To use Azure Trusted Signing instead, replace the signing command in the release workflow with the Microsoft signing action while keeping the same order: sign the Windows executable, repack the ZIP, then generate `update.json` and `SHA256SUMS`.

## SmartScreen expectations

- An unknown certificate, or a self-signed certificate, still produces warnings.
- A new trusted certificate can still take time to build SmartScreen reputation. EV certificates are generally faster.
- Timestamping keeps signatures valid after the certificate expires.
- The Ed25519 updater key and the Authenticode certificate are independent. Losing one does not replace the other.
