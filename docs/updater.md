# Safe updates for TinyDroid-Next

TinyDroid-Next is a fork of [Tinydroid](https://github.com/zhinea/tinydroid). This document designs the updater before any code can replace a running program. The goal is simple: a failed check, download, replacement or first start must leave the device usable and must never touch apps, accounts, settings or the shared storage.

The check, signed manifest, verified download, apply-helper and rollback slice is implemented for Linux and wired for Windows. The Windows path is type-checked but has not yet run on a real Windows machine.

## What exists now

- `host/Cargo.toml` holds the version. `tools/release.sh` builds the packages. `.github/workflows/release.yml` publishes a GitHub release for a `v*` tag and writes `SHA256SUMS`.
- `tools/dist.sh` and `tools/dist-win.sh` embed `system/framework/tinydroid.dex`, `system/app/home.apk` and `apex/com.android.i18n/etc/icu/translit66l.dat` into the program as `own.zip`.
- At startup, `host/src/own.rs` compares `image/system/etc/tinydroid.version` with a hash of the embedded files. If the image is from another version, it writes the embedded files through `.new` files and renames them into place, then writes the stamp. This is what lets a user copy only a new program into an old folder.
- `storage/` holds installed apps, app data, accounts and settings. The image holds Android, the framework and the home screen.
- `host/src/one.rs`, `host/src/unix/one.rs` and `host/src/win/one.rs` enforce one device per computer. The claim is tied to the running process.
- On Windows a running executable cannot be overwritten. On Linux a new file can replace the executable with `rename` while the old process keeps its open inode.

Today the update instruction is manual: download the new program from the fork's releases, close TinyDroid-Next, copy the new program into the same folder, and start it. The embedded Java files are repaired on the next start. A naive in-app updater would break that contract if it overwrote `storage`, replaced an image file halfway, or tried to overwrite the running executable.

## Goals and non-goals

Goals:

- Check the public release feed of `SrwR16/tinydroid-next` only when the user asks or when the user has opted in.
- Show the version, release notes, asset name, size and hash before downloading.
- Verify the release before it can run.
- Replace only the program and the embedded Java files that `own::mend` already owns.
- Keep `storage/`, the current app, the one-device claim and the image contract intact.
- Survive a crash at every step, and leave a clear rollback path.
- Work on Linux and Windows without root. The browser version cannot update itself; a new deployment is the update.

Non-goals:

- No silent background update. No update check on a device that has not opted in or when the user runs `--offline`.
- No app, APK, account or user-data migration inside the updater. Apps update through their own stores or APKs.
- No second device, no side-by-side version, no update in a virtual machine, emulator or container.
- No commercial licensing logic in the fork. Licensing stays with the original project as described in the README and `LICENSE`.

## The release contract

The updater needs a stable contract from the release workflow. Names may differ from the current files, but once a release is published the fields and asset names must not change.

A release should contain:

| Item | Purpose |
|---|---|
| `update.json` | Small manifest with `version`, `tag`, `published_at`, `notes_url`, `min_version`, `image_version`, and one entry per platform asset with `name`, `url`, `size` and `sha256`. |
| `update.json.sig` | Detached signature over `update.json` with a key pinned in the program. |
| `tinydroid-v<version>-linux-x86_64.tar.xz` | Full Linux package for a first install or a clean recovery. |
| `tinydroid-v<version>.zip` | Full Windows package for a first install or a clean recovery. |
| `tinydroid-v<version>.exe` | Program-only Windows asset for an in-place update. |
| `tinydroid-v<version>-linux-x86_64` | Program-only Linux asset for an in-place update. |
| `SHA256SUMS` | Hashes for every asset, also checked by the client. |
| `LICENSE.txt`, `NOTICE.txt` | Notices that travel with every binary. |

The program-only asset is the important one. It contains the new program and its embedded `own.zip`. It does not contain `storage/` and does not require replacing the image. `image_version` lets the client refuse an update that needs a newer image instead of letting `own::mend` fail after replacement.

The release workflow must fail before publishing when any of these are true:

- The tag does not equal the version in `host/Cargo.toml`.
- A required asset is missing or empty.
- A hash in `SHA256SUMS` does not match the file.
- `update.json` is not signed by the release key.
- The manifest names a different repository or a non-GitHub download URL.

The signing key stays in a GitHub Actions secret. The public key is compiled into TinyDroid-Next. HTTPS and GitHub alone are not enough for an automatic replacement: a compromised account or a mirror must not be able to install an arbitrary executable.

## What is implemented in this slice

- `host/src/update.rs` fetches a manifest over HTTPS on Linux through `libcurl.so.4` loaded with `dlopen`, and on Windows through `wininet.dll` loaded at runtime. Redirects are followed only to GitHub hosts, and responses are capped. The browser cannot update itself.
- Every manifest must have a detached `update.json.sig` next to it. The program verifies the Ed25519 signature with the public key in `assets/update-key.pub`; `host/src/ed25519.rs` verifies signatures in Rust with no new crate. A missing or invalid signature is rejected before the manifest is parsed.
- `tools/mkupdate.py --key KEY` signs `update.json`, checks that the signing key matches the pinned public key, and writes the 64-byte signature. `tools/release.sh` requires `TINYDROID_UPDATE_KEY` (a private key path) or `TINYDROID_UPDATE_KEY_PEM` (the private key text from a GitHub secret), and `.github/workflows/release.yml` passes the `TINYDROID_UPDATE_KEY` secret to it.
- `--check-update` validates the manifest, compares versions and prints the latest version, asset name, size, SHA256 and notes link. It writes only `storage/update/check.txt`.
- `--download-update` does the same, downloads the program-only asset into memory, checks its exact size and SHA256, then writes `storage/update/asset.part`, flushes it, renames it to `storage/update/asset.bin` and writes `storage/update/pending`. A mismatch leaves no `asset.bin`.
- Manifest fields `version`, `tag`, `notes_url`, `min_version`, `image_version` and per-platform `assets` are parsed strictly. Asset names with paths, unknown platforms, wrong tag/version pairs, non-GitHub URLs and redirects away from GitHub are rejected. `min_version` stops an in-place update and points to the full package instead.
- `tools/mkupdate.py` builds `update.json` from the program-only release assets. `tools/release.sh` now creates the Linux program-only asset, the Windows program-only asset, `update.json` and `SHA256SUMS`.
- `TINYDROID_UPDATE_TEST` and `TINYDROID_UPDATE_URL` exist only for local fixture tests of the HTTP and download path. With the test flag, only loopback HTTP URLs are additionally allowed.
- `--apply-update` copies the current program to `storage/update/helper` (or `helper.exe` on Windows), starts it with the parent process id, and exits. The helper waits for the old process to end (through `/proc` on Linux or `OpenProcess`/`WaitForSingleObject` on Windows), verifies the asset SHA256 again, writes `<program>.next`, flushes it, moves the old program to `<program>.previous`, moves the new program into place and starts it with the same user arguments. On Windows `MoveFileExW` replaces files atomically with retries for antivirus locks; on Linux `rename` does.
- Before starting the new program the helper writes `storage/update/boot`. The new program writes `storage/update/healthy` through `update::booted` only after it has repaired the image through `own::mend`, created the machine and opened the app or home screen. If the new program exits or does not become healthy within 20 seconds, the helper restores `<program>.previous`, starts the old program again and writes `storage/update/error.txt`. On success it clears `boot`, `pending` and `asset.bin` and keeps `<program>.previous`.
- The helper never runs `own::mend` itself and never touches `storage/data`, apps, accounts or the image. Unit tests cover a successful swap and a failing new program that is rolled back.
- `--rollback` starts the same helper in rollback mode on Linux and Windows. It moves the current program to `<program>.rolled-back`, restores `<program>.previous`, starts it with the same arguments and waits for the healthy marker. If the previous program does not start, it puts the current program back and writes `error.txt`. A successful rollback removes `<program>.rolled-back` and keeps the restored program in place.
- The Windows updater path is type-checked against `x86_64-pc-windows-gnu`, but the full Windows program and updater have not been built or run on a real Windows machine here.
- Key rotation uses two slots: `assets/update-key.pub` / `assets/update-key.pem` and `assets/update-key-next.pub` / `assets/update-key-next.pem`. `update.rs` accepts a signature from any non-empty key line in the `.pub` files, and `tools/mkupdate.py` accepts a signing key matching any of them. To rotate: put the new public key in the `next` files and ship a release still signed with the old key; then sign the following release with the new key and promote the new key to the primary slot after it is verified.

## Two implementations of the network boundary

The core does not link a TLS library. The host already has non-blocking sockets for the Android network, but the updater runs before or beside the VM and should not reuse app sockets.

Two options fit the current code:

1. **Use the operating system HTTP stack.** Windows loads `wininet.dll` at runtime. Linux loads `libcurl` with `dlopen` when it is present. Both handle TLS, redirects and proxies without adding a crate or a large amount of code to the binary. When `libcurl` is missing, the client falls back to opening the release page and showing the asset hash. This keeps the binary small and matches how the host already loads ALSA, EGL and `libasound`.
2. **Add a small TLS client crate.** This is more predictable on Linux and gives one code path on both systems. It adds binary size and a new dependency, which this project avoids unless the first option proves unreliable.

The first option is the recommendation. The updater boundary must reject:

- Redirects away from `github.com` and `objects.githubusercontent.com`.
- Responses larger than the manifest or asset limit.
- Wrong `Content-Length`, short reads, or a hash that does not match the manifest and `SHA256SUMS`.
- Manifest versions that are not newer than the running version, or versions below `min_version`.
- Prereleases unless the user has selected the beta channel.
- Unknown platforms, unknown asset names and path components in asset names.

## State machine and files

All update state lives under `storage/update/`. No file in `storage/data` is touched. The state is derived from the files that exist, so a crash at any point can be reconciled on the next start.

| State | Files | What happens next |
|---|---|---|
| `idle` | none | User asks to check, or the opt-in timer fires. |
| `checked` | `manifest.json`, `manifest.sig` | Verify the signature and compare versions. |
| `downloading` | `asset.part` | Append bytes, show progress, allow cancel. On restart, verify the partial file or start again. |
| `verified` | `asset.part`, `asset.sha256` | Check size and SHA256. Rename to `asset.bin` only after both pass. |
| `ready` | `asset.bin`, `pending` | Ask the user to restart, or apply on the next start. |
| `applying` | `helper` process | The old process exits, the helper swaps the program, starts the new program, and watches the first start. |
| `done` | `previous` | Keep the old program until the new program has stayed healthy for one session. |
| `failed` | `asset.bin`, `pending`, error text | Leave the old program running. The user can retry or delete the downloaded file. |

Rules for every step:

- Write temporary files under `storage/update/`, never beside `storage/` files, and never replace a target file directly.
- Flush and close a file before renaming it.
- Verify the hash again after the rename if the filesystem allows it cheaply. A rename does not change bytes, so the pre-rename check is the authority.
- If the user cancels, remove only files that this run created. A pending file from an earlier run remains valid only if its hash and manifest still match.
- Never run two updates at once. A lock file under `storage/update/` is advisory; the single-device claim remains the authority for running the program.

## Applying the program without breaking the folder

The updater must not replace `image/`, `storage/`, `LICENSE` or `NOTICE`. The new program's embedded `own.zip` repairs the Java files it owns through the existing `own::mend` path. Before applying, the updater checks `image_version` from the manifest against the current image. If the image is too old, it stops and links to the full package instead of leaving a half-updated image.

### Linux

1. Download the program-only asset to `storage/update/asset.bin`.
2. Verify the hash and signature.
3. Ask the user to close the current app, or wait until the user is on the home screen.
4. The current program starts a copy of itself as `storage/update/helper` with `--apply-update <pid> <target> <asset> <previous>`. The helper does not create a VM and does not claim the device.
5. The current process exits normally, releasing the one-device claim. The helper waits for the parent process to disappear.
6. The helper copies the asset to `<target>.next` in the same directory as the current program, flushes it, sets executable permissions, renames the current program to `<target>.previous`, and renames `<target>.next` to `<target>`.
7. The helper starts the new program with the same user arguments, waits up to a short startup window, and checks that it stays alive. If the new program exits with a failure during that window, the helper restores `<target>.previous` and starts the old program again.

The helper is a copy of the current program, not the downloaded asset. That matters if the new program cannot start at all.

### Windows

Windows cannot overwrite the running executable. The helper flow is the same, with two differences:

1. The helper is a copy of the current `.exe` in `storage/update/helper.exe`.
2. The helper waits for the parent process to end, then moves the current `.exe` to `<target>.previous` and moves the verified new `.exe` into `<target>`. A short retry loop handles antivirus scanners that hold the file for a moment.

If the rename still fails, the helper leaves the current program untouched, writes the error to `storage/update/error.txt`, and exits. The user can close other programs or run the downloaded program manually.

### First-start health check

The helper must not depend on a GUI. A new program gets a short startup marker in `storage/update/boot`. The new program writes `storage/update/healthy` only after it has opened its data folder, repaired the image through `own::mend`, and reached its normal event loop. If the helper sees an exit before `healthy`, it restores the previous program. The marker is idempotent: a second start after a successful update simply overwrites it.

## User experience

- Add **Check for updates** to Settings and a `--check-update` command. The check shows current version, newest version, release notes link, asset size and channel.
- Keep download and install as separate actions. A check must work offline or through a rate-limited GitHub API and must not block startup.
- Add `--update` for a scripted install of an already verified pending asset. `--rollback` restores `<target>.previous` and asks the old program to repair the image.
- Never show a modal dialog over an app. If an app is in front, tell the user that the update will install after returning to the home screen or on the next start.
- Show the current channel (`stable` or `beta`). Beta is opt-in and uses prereleases; stable ignores drafts and prereleases.
- Keep the last check time and result in `storage/update/check.txt`. The check request sends only the program version and the platform name. It sends no device identifier, app list or usage data.

## Rollback and recovery

- Keep `<target>.previous` until the new program has completed one healthy session and the next update starts. The file is small compared with `image/` and `storage/`.
- `--rollback` swaps the files back and starts the previous program. The previous program's `own::mend` restores its own embedded Java files. The old image stamp is replaced automatically because the stamp includes the embedded files' hash.
- If `own::mend` fails, the current startup already prints the recovery instruction: extract the full package into a new folder and move only `storage/`. The updater must show the same instruction and link to the full package, never delete `storage/`.
- If `storage/update/` is on a different filesystem from the program, the helper copies into the target directory first and renames inside that directory. Cross-filesystem rename is never assumed.
- If the install folder is read-only, the check still works and the install explains the folder and suggests a user-writable location. It never escalates privileges.

## Verification plan

Each unit is verifiable before the next one is built.

1. **Manifest and release contract.** Unit tests parse a manifest, reject a bad signature, reject a hash mismatch, reject an older version, reject an unknown platform and reject a path in an asset name. A release dry run checks `SHA256SUMS`.
2. **Check only.** `--check-update` against a local fixture server returns the version and never writes outside `storage/update/check.txt`. Test offline, rate limit, malformed JSON and an HTTPS redirect.
3. **Download and verify.** Interrupted download leaves `.part`; restart verifies or restarts. A wrong byte is rejected before `asset.bin` exists.
4. **Apply helper.** A Linux integration test uses a temporary program folder and a fake executable that exits at chosen points. Assert that the old program survives every crash point, the new one runs after a good swap, and `storage/data` is byte-for-byte unchanged.
5. **Windows helper.** Run the same cases under Wine and on a real Windows machine. Confirm antivirus-style file locks produce an error, not a lost program.
6. **Rollback.** Force the new program to fail before `healthy`, check that the old program returns and that a second update attempt converges to the same state.

## Open decisions

- The signing key owner and rotation process. The current key is in `assets/update-key.pub`; the private key has to be kept in the GitHub `TINYDROID_UPDATE_KEY` secret and never committed. A rotated key needs an overlap release that trusts both keys.
- Whether a periodic check is opt-in only, and where its setting lives.
- Whether full-image updates are ever supported in place, or whether `image_version` always requires a full package migration.
- Running the Windows helper and WinINet path on a real Windows machine.
