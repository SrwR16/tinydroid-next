<p align="center">
  <img src="assets/banner-next.svg" alt="TinyDroid-Next. Android 11 apps without the phone. A community fork of Tinydroid by zhinea." width="100%">
</p>

<p align="center">
  <a href="https://github.com/SrwR16/tinydroid-next/releases"><img src="https://img.shields.io/badge/releases-TinyDroid--Next-4f7cff?style=flat-square" alt="TinyDroid-Next releases"></a>
  <a href="https://github.com/zhinea/tinydroid"><img src="https://img.shields.io/badge/fork%20of-Tinydroid-8f6bff?style=flat-square" alt="Fork of Tinydroid"></a>
  <img src="https://img.shields.io/badge/license-PolyForm%20Noncommercial-dfff4a?style=flat-square" alt="PolyForm Noncommercial License 1.0.0">
  <img src="https://img.shields.io/badge/platforms-Windows%20%7C%20Linux%20%7C%20WebAssembly-15cfc2?style=flat-square" alt="Windows, Linux and WebAssembly">
  <img src="https://img.shields.io/badge/updates-Ed25519%20signed-ff5a9e?style=flat-square" alt="Ed25519 signed update manifests">
</p>

<p align="center">
  <a href="#download-and-verify">Download</a> · <a href="#platform-support">Platforms</a> · <a href="#hardware-support">Hardware</a> · <a href="#in-app-updates">Updater</a> · <a href="#build-and-test">Build</a> · <a href="#credits-and-license">License</a>
</p>

<img src="assets/divider-next.svg" alt="" width="100%">

TinyDroid-Next is a community fork of [Tinydroid](https://github.com/zhinea/tinydroid) by [zhinea](https://github.com/zhinea) and the Tinydroid authors. It runs Android 11 apps in one process on Linux, Windows, or a browser tab. There is no phone, no virtual machine, and no kernel to boot.

> Tinydroid and TinyDroid-Next are not affiliated with any token, coin, or crypto community. That includes the token on Solana.

Upstream measured Markor open on Android 11 at 6 MB in Tinydroid and 2,962 MB in Android Studio's emulator. The same app took 120 MB on disk in Tinydroid and 3.2 GB in the emulator. An app in use took 25 MB on average across 84 open-source apps, Android included. [Measurement details](docs/usage.md#measurements)

This fork is non-commercial and does not sell licenses. The original [PolyForm Noncommercial License 1.0.0](LICENSE), [NOTICE](NOTICE), credit, and commercial contact remain in force. Commercial licensing goes to the original owner at [fadla@biome.id](mailto:fadla@biome.id).

TinyDroid-Next must not be used for botting, mass account creation, cheating, or similar abuse. It runs [one device per computer](#one-device-per-computer) and no setting changes that.

## Features

<img src="assets/features-next.svg" alt="Microphone, location, camera and safe updates across Linux, Windows and the browser." width="100%">

The fork keeps the upstream Android 11 runtime and adds hardware support at the host boundary:

| Area | Linux | Windows | Browser |
|---|---|---|---|
| Microphone | ALSA `AudioRecord` | winmm `waveIn`, compiled and type-checked | `getUserMedia` and Web Audio, compiled |
| Location | Configured fix from environment or adb | Configured fix from environment or adb | `navigator.geolocation` |
| Camera | Camera1 preview and JPEG over V4L2 | Media Foundation Camera1, compiled and type-checked | Camera1 preview and JPEG from `getUserMedia` frames |
| Safe updater | Signed check, download, apply, rollback | WinINet and `MoveFileExW` helper, compiled and type-checked | Cannot self-update |
| In-app controls | Home screen → Settings → Updates | Home screen → Settings → Updates | Not available |

Linux microphone, location, Camera1, and the signed updater have the most testing. Windows microphone, camera, and updater code is compiled and type-checked, but still needs live Windows hardware checks. Browser camera, microphone, and location are compiled and syntax-checked, but still need interactive browser checks.

## Platform support

| Capability | Linux | Windows | Browser |
|---|---|---|---|
| Window or screen | X11 window or `--serve` page | Native window | Page |
| Android apps, ARM64 translation | Yes | Yes | Interpreter only |
| `adb`, shell, `am instrument` | Yes | Yes | No |
| Sound playback | ALSA | winmm | Web Audio |
| Microphone capture | ALSA | winmm `waveIn` | `getUserMedia` |
| Location | Configured fix | Configured fix | Browser geolocation |
| Camera | Camera1 over V4L2 | Media Foundation Camera1 | Camera1 over `getUserMedia` |
| WebView pages | Chrome or Chromium | Chrome, Chromium, or WebView2 | No |
| OpenGL ES | Software or graphics card | Software or graphics card | Software |
| Safe updater | Signed check, download, apply, rollback | WinINet helper | Cannot self-update |
| Network | Yes | Yes | No |

## Download and verify

Releases are on [SrwR16/tinydroid-next releases](https://github.com/SrwR16/tinydroid-next/releases). Release notes for this version are in [docs/releases/v0.12.0.md](docs/releases/v0.12.0.md).

Windows builds target 64-bit Windows 10 1803 or newer. Unpack the ZIP into one folder and run the executable. Linux builds target x86-64. Unpack the `.tar.xz` or [build from source](docs/building.md), then run:

    ./tinydroid --serve 8080 --net

Open `http://localhost:8080`. Run `./tinydroid` without arguments to use the native window. The browser build runs the same runtime as WebAssembly without a JIT. See [docs/building.md](docs/building.md).

### Unsigned binaries and SmartScreen

The Windows executable is not Authenticode signed. For a small open-source fork distributed through GitHub Releases or package managers, publishing SHA-256 checksums and explaining the SmartScreen prompt is a standard tradeoff. A code-signing certificate costs money and verifies publisher identity, not the quality of the code.

Windows may show "Windows protected your PC" when you run the downloaded executable. This means Windows does not know the publisher. Choose "More info", then "Run anyway". Verify the checksum first if you want to confirm the file matches the release.

On Windows:

    Get-FileHash .\tinydroid-v0.12.0.zip -Algorithm SHA256

Or:

    certutil -hashfile tinydroid-v0.12.0.zip SHA256

On Linux:

    sha256sum -c SHA256SUMS

Compare the hash with `SHA256SUMS` from the same release. Checksums confirm that the downloaded file matches the release. They do not verify who built it. The signed update manifest protects the updater path with Ed25519.

## Hardware support

### Microphone

Linux records from the default ALSA capture device. Windows uses the default `waveIn` input. The browser captures mono 48 kHz audio with `getUserMedia` and resamples it. All three use the shared `AudioRecord` implementation for format conversion, blocking and nonblocking reads, markers, and timestamps.

The first request shows the microphone permission question. The app settings page lists the microphone group, and `AppOpsManager` allow, ignore, and deny states apply. Without permission, `AudioRecord` stays uninitialized.

### Location

On Linux and Windows, location comes from a configured fix. No position is invented when none is configured.

    TINYDROID_LOCATION=-6.2,106.8,25 ./tinydroid --serve 8080 --net

While running:

    adb shell location set -6.2 106.8 25
    adb shell location get
    adb shell location clear

Apps see the `gps`, `network`, `passive`, and `fused` providers, the location permission question, and last, current, and periodic updates. The fix is stored in `/data/system/location` when set with the shell command. The environment variable is the fallback. The browser uses `navigator.geolocation` after its own permission prompt.

### Camera

Camera1 apps can preview into a `Surface` or `SurfaceTexture`, take a JPEG with `takePicture`, and receive shutter and compressed-image callbacks.

Linux streams `/dev/video0` through V4L2 memory-mapped buffers and converts YUYV to NV21. Windows uses a Media Foundation Source Reader loaded at runtime and converts NV12, YUY2, or RGB32 to NV21. The browser draws `getUserMedia` video to a canvas and converts it to NV21. All three feed the same preview queue and JPEG encoder.

The first camera request shows the camera permission question. On a machine without a camera the request is refused without asking. Camera2, CameraX, preview callbacks, and video recording are not implemented.

## In-app updates

<img src="assets/updater-next.svg" alt="Signed update flow: check manifest, verify Ed25519 signature, verify asset SHA256, apply through a helper, start healthy or roll back." width="100%">

Open the home screen, then Settings, then Updates. The page has three actions:

- Check for updates asks GitHub for the newest signed release and shows the result.
- Install update checks, downloads, verifies, starts the helper, closes the app, and restarts into the new version.
- Roll back restores the previous program kept by the last update.

The same actions are available on the command line:

    ./tinydroid --check-update
    ./tinydroid --download-update
    ./tinydroid --apply-update
    ./tinydroid --rollback

The updater reads `update.json` and `update.json.sig` from the fork's GitHub release. It accepts only GitHub HTTPS URLs, rejects redirects away from GitHub, verifies the Ed25519 signature before parsing manifest fields, and checks the asset size and SHA256 before writing `storage/update/asset.bin` and `storage/update/pending`.

The apply helper waits for the running program to close, verifies the file again, keeps the old program as `<program>.previous`, starts the new program, and waits for `storage/update/healthy`. If the new program exits or does not become healthy within 20 seconds, the helper restores the previous program and writes `storage/update/error.txt`. It never touches `storage/data`, apps, accounts, or the image.

The update public key is `assets/update-key.pub`, with `assets/update-key.pem` for verification tools. `assets/update-key-next.pub` and `assets/update-key-next.pem` are the second key slot for overlap rotation.

The release workflow builds from `host/Cargo.toml` on `main` only when that version has no release yet. It verifies the signed manifest, checks `SHA256SUMS`, tests the Windows package on a Windows runner, then creates the tag and publishes. A failed build removes its draft release and auto-created tag. Full design: [docs/updater.md](docs/updater.md).

<img src="assets/divider-next.svg" alt="" width="100%">

## Limits

Most open-source apps work. Some do not. The hardware additions are newer than the upstream compatibility runs.

Upstream tried 368 free F-Droid apps. 169 do what they are for, 179 start but mostly need an account, server, or second device, and 20 do not work. [The upstream list](docs/apps.md)

Missing features include Camera2 and CameraX, video recording, sensors, Bluetooth, NFC, USB, telephone, Google Play services, 32-bit libraries, and MediaRecorder audio. Read [docs/usage.md](docs/usage.md) for the full limits and [docs/directions.md](docs/directions.md) for next steps.

## Build and test

Requirements and build steps are in [docs/building.md](docs/building.md). Tests are in [docs/testing.md](docs/testing.md).

Common checks:

    cargo test --profile quick -p tinydroid
    cargo check --profile quick -p tinydroid --no-default-features
    cargo check --profile quick -p tinydroid-web --target wasm32-unknown-unknown
    python3 tests/lang.py

The release workflow requires the `TINYDROID_UPDATE_KEY` secret. Local release builds can pass the key file through `TINYDROID_UPDATE_KEY` or its text through `TINYDROID_UPDATE_KEY_PEM`. A package without a signing key fails before publishing.

[CONTRIBUTING.md](CONTRIBUTING.md) explains how to send a change. The interface speaks English, Indonesian, and Simplified Chinese. [Another language is one text file](CONTRIBUTING.md#translating).

The fork keeps the upstream rules: small verified commits, no new crate or thread without a strong reason, no commercial app names or APKs, and no changes to the one-device, no-root, and no-disguise limits.

## One device per computer

- A computer runs one TinyDroid-Next. Starting it again shows the existing window.
- It runs on the computer itself. It does not start inside a virtual machine, emulator, or container such as Docker.
- `adb` and scripts can tap, type, and read views only in apps under development, which means debuggable apps.
- There is no root, no replacement for Google services, and no disguise. Apps that require a certified phone will not run.

## Credits and license

TinyDroid-Next is built on [Tinydroid](https://github.com/zhinea/tinydroid) by [zhinea](https://github.com/zhinea) and the Tinydroid authors. The original project created the runtime, the Android 11 compatibility layer, the memory design, and the documentation this fork builds on.

- Original project: <https://github.com/zhinea/tinydroid>
- Original license and notices: [LICENSE](LICENSE), [NOTICE](NOTICE)
- Fork repository: <https://github.com/SrwR16/tinydroid-next>
- Architecture notes: [docs/architecture.md](docs/architecture.md)

The original PolyForm Noncommercial License 1.0.0 and NOTICE remain in force. The original project and its authors keep their copyright.

The upstream terms are:

- Free for personal and other noncommercial use.
- Free for individual developers working alone to develop and test their own apps, including paid apps. The license itself does not say this, so [NOTICE](NOTICE) grants it in addition.
- Free for charities, schools, universities, public research, and the organizations named under "Noncommercial Organizations" in the license.

A paid license from the original project is needed if a company uses Tinydroid or this fork, or if either becomes part of another product. For commercial licensing or questions about those terms, contact [fadla@biome.id](mailto:fadla@biome.id). This fork does not sell commercial licenses.

To support upstream development, use [GitHub Sponsors for zhinea](https://github.com/sponsors/zhinea). Reports about failing apps help too.

Android system files and some libraries have their own licenses, listed in [NOTICE](NOTICE). Android is a trademark of Google LLC. Tinydroid and TinyDroid-Next are independent projects with no connection to Google.
