<p align="center">
  <img src="assets/banner-next.svg" alt="TinyDroid-Next: Android 11 apps without the phone. A community fork of Tinydroid by zhinea." width="100%">
</p>

<p align="center">
  <a href="https://github.com/SrwR16/tinydroid-next/releases"><img src="https://img.shields.io/badge/releases-TinyDroid--Next-4f7cff?style=for-the-badge&logo=github&logoColor=white" alt="TinyDroid-Next releases"></a>
  <a href="https://github.com/zhinea/tinydroid"><img src="https://img.shields.io/badge/fork%20of-Tinydroid-8f6bff?style=for-the-badge" alt="Fork of Tinydroid"></a>
  <img src="https://img.shields.io/badge/license-noncommercial-e4ff4c?style=for-the-badge" alt="Noncommercial license">
  <img src="https://img.shields.io/badge/Android-11%20(API%2030)-16c8bc?style=for-the-badge&logo=android&logoColor=white" alt="Android 11, API 30">
  <img src="https://img.shields.io/badge/runs%20on-Windows%20%7C%20Linux%20%7C%20browser-ff5a9e?style=for-the-badge" alt="Runs on Windows, Linux and in the browser">
  <img src="https://img.shields.io/badge/updates-Ed25519%20signed-4f7cff?style=for-the-badge" alt="Ed25519 signed update manifests">
</p>
<p align="center">
  <a href="#what-this-fork-adds">Features</a> ·
  <a href="#platform-support">Platforms</a> ·
  <a href="#get-tinydroid-next">Download</a> ·
  <a href="#using-the-new-hardware-support">Hardware</a> ·
  <a href="#updating-tinydroid-next">Updater</a> ·
  <a href="#under-the-hood">Architecture</a> ·
  <a href="#license-and-commercial-use">License</a>
</p>

<img src="assets/divider-next.svg" alt="" width="100%">

> [!IMPORTANT]
> **TinyDroid-Next is a community fork of [Tinydroid](https://github.com/zhinea/tinydroid), originally created by [zhinea](https://github.com/zhinea) and the Tinydroid authors.** The original project deserves the credit for the runtime, the Android 11 integration and the memory design. This fork exists to add useful hardware and media support for users. It is non-commercial and does not sell licenses. The original license, notices and commercial contact stay with the original project.

> [!WARNING]
> Tinydroid and TinyDroid-Next are not affiliated with any token, coin or crypto community. If anyone uses either name for one, it is not us. That includes the token on Solana.

<p align="center">
  <strong>Android 11 apps without the phone.</strong><br>
  One process. No virtual machine. No kernel. About 6 MB at the home screen.
</p>

TinyDroid-Next runs Android apps without running a phone. There is no emulated computer, no kernel to boot and nothing to switch on in the BIOS. Start it, drag an APK into the window, and use the app. It is a compatibility layer, like [Wine](https://www.winehq.org), but for Android apps.

The upstream Tinydroid measurement still sets the scale:

| [Markor](https://f-droid.org/packages/net.gsantner.markor/) open on Android 11 | Android Studio's emulator | Tinydroid |
|---|---|---|
| Memory | 2,962 MB | 6 MB |
| On the disk | 3.2 GB | 120 MB |
| Virtualization | needed to be fast | not needed |

An app that somebody is using takes more than one that waits: 25 MB on average over 84 open-source apps, Android included. [How this was measured](docs/usage.md#measurements)

TinyDroid-Next is experimental. Most open-source apps work, some do not. The hardware additions in this fork are newer than the upstream compatibility runs, so test them with your own apps.

**TinyDroid-Next must not be used for botting, mass account creation, cheating or any other kind of abuse.** That is why it runs [one device per computer](#one-device-per-computer), and no setting changes that.

## What this fork adds

| Addition | Platform | What works now | Still open |
|---|---|---|---|
| **Microphone** | Linux, Windows, Browser | `AudioRecord` through ALSA on Linux, winmm `waveIn` on Windows and `getUserMedia` in the browser, PCM 8/16/float, blocking and non-blocking reads, markers, timestamps, `RECORD_AUDIO` prompt and AppOps | OpenSL ES capture, MediaRecorder audio, multiple capture streams; the Windows and browser paths are compiled but not yet run on those targets |
| **Location** | Linux, Windows, Browser | `LocationManager` with `gps`, `network`, `passive` and `fused`, permission prompt, last/current/periodic updates, `TINYDROID_LOCATION` and `adb shell location set`; browser geolocation in the page | Real GPS or network geolocation, Geocoder; browser permission and user-gesture timing |
| **Camera** | Linux, Windows, Browser | Camera1 preview into a `Surface` or `SurfaceTexture`, `takePicture` JPEG and shutter callbacks through V4L2 on Linux, Media Foundation on Windows and `getUserMedia` frames in the browser, `CAMERA` prompt and AppOps | Camera2, CameraX, preview callbacks, video recording; the Windows and browser paths are compiled but not yet run on those targets |
| **Safe updates** | Linux, Windows | In-app Settings → Updates and CLI commands, Ed25519-signed `update.json`, exact size and SHA256 checks, helper swap, first-start health marker, rollback, and `MoveFileExW` on Windows | The Windows updater path is type-checked but not yet run on a real Windows machine; the browser cannot self-update |

The fork keeps the upstream core intact. The new APIs live at the host boundary and in the Android service layer, so the one-process design and the memory limits still apply.

## Platform support

| Capability | Linux | Windows | Browser (WebAssembly) |
|---|---|---|---|
| Window or screen | X11 window or `--serve` page | Native window | Page |
| Android apps, ARM64 translation | Yes | Yes | Yes, interpreter only |
| `adb`, shell, `am instrument` | Yes | Yes | No |
| Sound playback | ALSA | winmm | Web Audio |
| Microphone capture | ALSA, `AudioRecord` | winmm `waveIn` (type-checked, not yet run on Windows) | `getUserMedia` (compiled, not yet run interactively) |
| Location | Configurable fix | Configurable fix | Browser geolocation after permission |
| Camera | Camera1 preview and JPEG, V4L2 | Media Foundation Camera1 (type-checked, not yet run on Windows) | Camera1 preview and JPEG, `getUserMedia` (compiled, not yet run interactively) |
| WebView pages | Chrome or Chromium | Chrome, Chromium or WebView2 | No |
| OpenGL ES | Software or graphics card | Software or graphics card | Software |
| Safe updater | Signed check, download, apply, rollback | Wired with WinINet and helper, type-checked but not yet run on Windows | Cannot self-update |
| In-app updater | Home screen → Settings → Updates | Home screen → Settings → Updates | Not available |
| Network | Yes | Yes | No |

## Get TinyDroid-Next

Releases are published at [SrwR16/tinydroid-next releases](https://github.com/SrwR16/tinydroid-next/releases). Release notes for this version are in [docs/releases/v0.12.0.md](docs/releases/v0.12.0.md).

The update manifest is Ed25519 signed and verified by the updater before it is parsed. The program binaries are not Authenticode signed, so Windows may show "Windows protected your PC"; choose "More info", then "Run anyway". Verify the download against `SHA256SUMS` before running. [Why, and how to check](docs/usage.md#a-virus-warning).

    # Windows PowerShell
    Get-FileHash .\tinydroid-v0.12.0.zip -Algorithm SHA256

    # Windows certutil
    certutil -hashfile tinydroid-v0.12.0.zip SHA256

    # Linux
    sha256sum -c SHA256SUMS

**Windows** (64-bit, Windows 10 1803 or newer): download the ZIP, unpack it into one folder, run the program and drag an APK into the window. The program is not signed, so Windows may warn that the publisher is unknown. [Why, and how to check](docs/usage.md#a-virus-warning).

**Linux** (x86-64): unpack the `.tar.xz` from the same place or [build it](docs/building.md), then run:

    ./tinydroid --serve 8080 --net

Open http://localhost:8080. To use the native window instead, run `./tinydroid`.

**Browser**: the same runtime as WebAssembly, slower and without a JIT. See [building.md](docs/building.md).

The fork keeps the upstream statistics behaviour and opt-out. [What is sent, and how to turn it off](docs/privacy.md)

## Using the new hardware support

### Microphone

Linux hosts record from the computer's default ALSA capture device, Windows hosts use the default winmm `waveIn` input, and the browser uses `getUserMedia` with Web Audio. This is the native path behind Android's `AudioRecord`:

```java
AudioRecord record = new AudioRecord(
        MediaRecorder.AudioSource.MIC,
        48000,
        AudioFormat.CHANNEL_IN_MONO,
        AudioFormat.ENCODING_PCM_16BIT,
        AudioRecord.getMinBufferSize(48000,
                AudioFormat.CHANNEL_IN_MONO,
                AudioFormat.ENCODING_PCM_16BIT));

if (record.getState() == AudioRecord.STATE_INITIALIZED) {
    record.startRecording();
    short[] pcm = new short[960];
    int n = record.read(pcm, 0, pcm.length); // READ_NON_BLOCKING is supported too
    record.stop();
    record.release();
}
```

An app that declares `RECORD_AUDIO` gets the normal permission question. The app's settings page lists the microphone group, and `AppOpsManager` allow, ignore and deny states are respected. Without permission, `AudioRecord` stays uninitialized.

The default capture device must exist and be readable by the user running TinyDroid-Next. On Linux that is the default ALSA capture device; on Windows it is the default `waveIn` input device. In the browser, the page asks for microphone permission; browsers usually require HTTPS or localhost, and some wait for a click or tap before asking. If the computer has no capture device or permission is refused, `AudioRecord` initializes but `startRecording()` fails cleanly and reads return no data.

### Location

Location comes from a configured fix. TinyDroid-Next does not invent a GPS position when none is configured.

Set a fix for a run:

    TINYDROID_LOCATION=-6.2,106.8,25 ./tinydroid --serve 8080 --net

Or set and clear it while the device runs:

    adb shell location set -6.2 106.8 25
    adb shell location get
    adb shell location clear

Apps get the normal `gps`, `network`, `passive` and `fused` providers, the location permission question, and last, current and periodic updates. The fix lives in `/data/system/location` when set with the shell command, with the host environment variable as fallback. In the browser version, the page uses the browser's `navigator.geolocation` after its own permission prompt; some browsers require a click or tap before they ask.

### Camera

Camera1 apps can open `/dev/video0` on Linux, the default Media Foundation camera on Windows, or the browser camera, preview into a `Surface` or `SurfaceTexture`, and take a JPEG picture:

- `Camera.open`, `getCameraInfo`, `getParameters`, `setParameters`, `setPreviewDisplay`, `setPreviewTexture`, `startPreview`, `stopPreview`, `takePicture`, `autoFocus` and `release` are wired.
- Preview frames are read through V4L2 memory-mapped streaming, converted from YUYV to NV21, and queued into the preview surface as RGBA.
- `takePicture` turns the last frame into JPEG with the runtime's own encoder and posts shutter and compressed-image callbacks.
- An app that declares `CAMERA` gets the normal permission question on a computer with a camera. A computer without a camera does not ask.
- On Windows, Media Foundation Source Reader streams NV12, YUY2 or RGB32 frames, converts them to NV21 and feeds the same Camera1 path. The `CAMERA` permission question follows the shared Android path; the Windows camera code is type-checked against the Windows target but not yet run on a real Windows camera.
- In the browser, `getUserMedia` frames are drawn to a canvas, converted to NV21 and fed to the same Camera1 path. The browser asks for camera permission; HTTPS or localhost is required, and some browsers wait for a click or tap before asking.

Camera2, CameraX, preview frame callbacks and video recording are not implemented yet. The Windows and browser camera paths are compiled but still need live hardware/browser verification.

### Developer commands

    ./tinydroid --serve 8080 --net --adb
    adb shell pm grant <package> android.permission.RECORD_AUDIO
    adb shell pm grant <package> android.permission.CAMERA
    adb shell pm grant <package> android.permission.ACCESS_FINE_LOCATION
    adb shell appops set <package> RECORD_AUDIO allow
    adb shell appops set <package> CAMERA allow
    adb shell location set -6.2 106.8 25

The headless development build can run an APK and inspect it without a window:

    target/quick/tinydroid app-debug.apk --data /tmp/try --net \
        --script "until MainActivity 20000; idle 5000; shot /tmp/a.png; mem"

[Testing](docs/testing.md) lists the scripts and test switches. `make unit` runs the Rust tests. `make test` needs the system image.

<img src="assets/divider-next.svg" alt="" width="100%">

## Updating TinyDroid-Next

<img src="assets/updater-flow.svg" alt="Signed update flow: check manifest, verify Ed25519 signature, verify asset SHA256, apply through a helper, start healthy or roll back." width="100%">

The manual update is the same contract as upstream Tinydroid: download the new program from the [fork releases](https://github.com/SrwR16/tinydroid-next/releases), close the running program, copy the new program into the same folder, and start it. The new program repairs the embedded Java files through `host/src/own.rs`, and `storage/` keeps apps, accounts and settings.

The safe updater is implemented for Linux and wired for Windows. Open the home screen, then Settings, then Updates:

- **Check for updates** asks GitHub for the newest signed release and shows the result.
- **Install update** checks, downloads, verifies, starts the helper, closes the app and restarts into the new version.
- **Roll back** restores the previous program kept by the last update.

The same actions are available on the command line:

    ./tinydroid --check-update
    ./tinydroid --download-update
    ./tinydroid --apply-update
    ./tinydroid --rollback

- Checks `update.json` and `update.json.sig` from the fork's latest GitHub release. Only GitHub HTTPS URLs are accepted, and redirects must stay on GitHub hosts.
- Verifies the Ed25519 signature of `update.json` against the public key compiled into the program before reading any manifest field.
- Rejects unsigned or tampered manifests, malformed manifests, wrong tag/version pairs, unsafe asset names and versions older than the running program.
- Downloads the program-only asset and verifies its exact size and SHA256. It writes `storage/update/asset.bin` and `storage/update/pending` only after both checks pass.
- `--apply-update` starts a helper copy of the old program (`helper` on Linux, `helper.exe` on Windows) and exits. The helper waits for it to close, verifies the file again, moves the old program to `<program>.previous`, puts the new program in place and starts it with the same arguments. On Windows the exchange uses `MoveFileExW` with retries; on Linux it uses `rename`. If the new program does not reach its healthy marker, the old program is restored and started again.
- `--rollback` restores `<program>.previous` through the same helper and health check, so a bad update can be undone without touching `storage/data`.
- It never touches `storage/data`, apps, accounts or the image. The new program still repairs its own embedded Java files through `own::mend`.

The update public key is `assets/update-key.pub`, with `assets/update-key.pem` for verification tools. `assets/update-key-next.pub` and `assets/update-key-next.pem` are the second key slot for overlap rotation. The release workflow builds from `host/Cargo.toml` on `main` when that version has no release yet, verifies the signed manifest and `SHA256SUMS`, tests the Windows package on a Windows runner, then creates the tag and publishes. A failed build removes its draft release and auto-created tag. The full design is in [docs/updater.md](docs/updater.md).

Still open: running the Windows updater on a real Windows machine, and the browser cannot self-update. Do not run `--apply-update` or `--rollback` while the device is open; close it first. The helper is the layer that keeps the folder safe, and the previous program stays beside the new one for recovery.

## Under the hood

TinyDroid-Next keeps the upstream design: one process, one app at a time, and a host boundary around everything the core cannot do alone.

- **A real Android 11 framework.** AOSP framework classes, system services and core libraries run on a virtual machine written for Tinydroid, with a JIT for DEX code.
- **ARM64 native apps.** Native libraries are translated to x86-64 while they run. There is no guest kernel, and their system calls are answered by the runtime.
- **A small graphics and media stack.** OpenGL ES 3, software rendering, H.264 and H.265 decoding, sound playback and decoding, camera and microphone capture, and a compact Java UI toolkit.
- **A host boundary that stays honest.** The core knows nothing about the operating system. Linux, Windows and browser hosts provide time, files, windows, sound and, where available, capture.
- **Memory that is paid for only when used.** Untouched pages are packed, cold photos release their pixels, and the home screen stays around 5 to 6 MB.
- **A signed update boundary.** Manifest signatures, asset size and SHA256 verification, helper replacement, health checks and rollback protect the program without touching apps, accounts or shared storage.

The full design is in [docs/architecture.md](docs/architecture.md). The update design is in [docs/updater.md](docs/updater.md).

## What works and what does not

Apps made with Android's own views, Jetpack Compose, Flutter, React Native, web pages inside, or C and C++. OpenGL ES 3, video in H.264 and H.265, sound, microphone capture on Linux, Windows and in the browser, configured or browser location, Linux, Windows and browser Camera1 preview and JPEG, signed in-app and CLI updates, files, the clipboard, split APKs, and the network.

Upstream Tinydroid tried 368 free apps from F-Droid: 169 do what they are for (152 outright and 17 with limits), 179 start but mostly want an account, a server or a second device before they show more, and 20 do not work. [The upstream list](docs/apps.md)

Not there: Camera2 and CameraX, video recording, sensors, Bluetooth, NFC, USB, telephone, Google Play and everything that needs it, and 32-bit libraries. Microphone capture is on Linux, Windows and in the browser. Camera capture is Linux Camera1 and wired for Windows Media Foundation and browser Camera1; Windows and browser runtime camera verification is still pending. Location uses a configured fix on Linux and Windows, or the browser's geolocation in the page. Heavy 3D games stutter without a graphics card. Web pages inside apps need Chrome or Chromium on the computer. [All limitations](docs/usage.md#limitations)

## One device per computer

TinyDroid-Next keeps the upstream limit. A computer runs one device at a time, and no option changes that.

- A computer runs one TinyDroid-Next. Starting it again shows the window that is already open.
- It runs on the computer itself. In a virtual machine, an emulator or a container such as Docker it does not start.
- `adb` and scripts can tap, type and read the views only in apps that you are developing, which means debuggable apps.
- It has no replacement for Google's services, no root, and says honestly that it is Tinydroid-based. Apps that insist on a certified phone will not run.

## Direction and ideas

[docs/directions.md](docs/directions.md) reviews every implemented area and lists the next useful work:

1. Real Windows and browser hardware verification, plus deterministic fake backends.
2. Camera2 and CameraX, then MediaRecorder audio and video.
3. Permission indicators and recent-access history.
4. Lower-copy capture paths that respect the memory budget.

The upstream roadmap is still useful for the core runtime: [docs/roadmap.md](docs/roadmap.md).

## Contributing

An app that does not work is the most useful report. Include its name, where to get it, what you did, and the log. [CONTRIBUTING.md](CONTRIBUTING.md) explains how to build, test and send a change. The project speaks English, Indonesian and Simplified Chinese so far. [Another language is one text file](CONTRIBUTING.md#translating).

This fork follows the upstream rules: small verified commits, no new crate or thread without a strong reason, no commercial app names or APKs, and no changes to the one-device, no-root and no-disguise limits.

## Credits and original project

TinyDroid-Next is built on [Tinydroid](https://github.com/zhinea/tinydroid) by [zhinea](https://github.com/zhinea) and the Tinydroid authors. The original project created the runtime, the Android 11 compatibility layer, the memory design and the documentation this fork builds on.

- Original project: <https://github.com/zhinea/tinydroid>
- Original license and notices: [LICENSE](LICENSE), [NOTICE](NOTICE)
- Fork repository: <https://github.com/SrwR16/tinydroid-next>

## License and commercial use

TinyDroid-Next is a non-commercial fork. It does not sell licenses and does not grant commercial rights. The original [PolyForm Noncommercial License 1.0.0](LICENSE) and the original [NOTICE](NOTICE) remain in force, and the original project and its authors keep their copyright.

The upstream terms are:

**Free:**

- Personal and other noncommercial use.
- Individual developers who work alone may use Tinydroid to develop and test their own apps, also if those apps cost money or earn some. The license itself does not say this, so it is given in [NOTICE](NOTICE) in addition.
- Charities, schools, universities, public research and the other organizations that the [license](LICENSE) names under "Noncommercial Organizations".

**A paid license is needed from the original project** if:

- a company uses Tinydroid or this fork, whether the app is free or paid, or
- Tinydroid or this fork becomes a part or a feature of another product.

For commercial licensing, or if you are not sure what applies to you, contact the original project owner at [fadla@biome.id](mailto:fadla@biome.id). Do not ask this fork to sell you a commercial license.

If you want to support the original development, use [GitHub Sponsors for zhinea](https://github.com/sponsors/zhinea). A report about an app that fails, or a repair, helps just as much.

Android's system files and some libraries belong to others and have their own licenses, listed in [NOTICE](NOTICE).

Android is a trademark of Google LLC. Tinydroid and TinyDroid-Next are independent projects and have no connection with Google.
