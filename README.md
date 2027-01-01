<p align="center">
  <picture><source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="assets/readme-2027/hero-mobile-dark.svg"><source media="(max-width: 600px)" srcset="assets/readme-2027/hero-mobile.svg"><source media="(prefers-color-scheme: dark)" srcset="assets/readme-2027/hero-dark.svg"><img src="assets/readme-2027/hero.svg" alt="Tinydroid Next mascot and logo. Android 11 apps without the phone. With Markor open, the Android Studio emulator uses 2,962 MB and Tinydroid uses 6 MB." width="100%"></picture>
</p>

<p align="center">
  <a href="#get-it"><picture><source media="(prefers-color-scheme: dark)" srcset="assets/readme-2027/btn-get-dark.svg"><img src="assets/readme-2027/btn-get.svg" alt="Get it" height="44"></picture></a>
  <a href="#your-hardware-inside-android"><picture><source media="(prefers-color-scheme: dark)" srcset="assets/readme-2027/btn-hardware-dark.svg"><img src="assets/readme-2027/btn-hardware.svg" alt="New hardware" height="44"></picture></a>
  <a href="#will-my-app-run"><picture><source media="(prefers-color-scheme: dark)" srcset="assets/readme-2027/btn-apps-dark.svg"><img src="assets/readme-2027/btn-apps.svg" alt="Will my app run?" height="44"></picture></a>
  <a href="docs/"><picture><source media="(prefers-color-scheme: dark)" srcset="assets/readme-2027/btn-docs-dark.svg"><img src="assets/readme-2027/btn-docs.svg" alt="Docs" height="44"></picture></a>
</p>

<p align="center">
  <strong>Drag an APK into a window and use the app.</strong><br>
  Nothing to boot, no virtualization to switch on. A compatibility layer, like <a href="https://www.winehq.org">Wine</a>, for Android apps.
</p>

> [!IMPORTANT]
> TinyDroid-Next is a community fork of [Tinydroid](https://github.com/zhinea/tinydroid) by [zhinea](https://github.com/zhinea) and the Tinydroid authors. The runtime, the Android 11 integration and the memory design are their work. The fork adds hardware support and a signed updater, and sells no licenses.

> [!WARNING]
> Neither Tinydroid nor TinyDroid-Next has a token or coin, including the one on Solana. Anyone who uses either name for one is not us.

<p align="center">
  <img src="website/src/assets/home-screen.webp" alt="Tinydroid home screen showing 3 MB of RAM for the whole system" height="400">
  &nbsp;&nbsp;&nbsp;
  <img src="website/src/assets/hello-app.webp" alt="An Android activity with a button, checkbox, switch, slider and text field" height="400">
</p>
<p align="center"><sub>Real screens from the upstream project. The status bar counts the memory in use.</sub></p>

## Where did the phone go?

<picture><source media="(prefers-color-scheme: dark)" srcset="assets/readme-2027/stack-dark.svg"><img src="assets/readme-2027/stack.svg" alt="An emulator stacks your app on Android system processes, a guest kernel, drivers and virtual hardware. Tinydroid runs everything in one process." width="100%"></picture>

The AOSP 11 framework runs next to your app on a virtual machine written for Tinydroid. ARM64 libraries are translated to x86-64 as they run. Memory that nobody touches is packed until it is needed again.

An app in use takes more than an idle one: **25 MB on average** across 84 open-source apps, with peaks averaging 42 MB. [How it was measured](docs/usage.md#measurements) · [Architecture](docs/architecture.md)

## Your hardware, inside Android

<picture><source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="assets/readme-2027/hardware-mobile-dark.svg"><source media="(max-width: 600px)" srcset="assets/readme-2027/hardware-mobile.svg"><source media="(prefers-color-scheme: dark)" srcset="assets/readme-2027/hardware-dark.svg"><img src="assets/readme-2027/hardware.svg" alt="Microphone, location, and camera are implemented on Linux, Windows, and the browser. Linux hardware is verified; Windows and browser paths are compiled and await live checks." width="100%"></picture>

Apps ask for permission as they do on a phone.

<details>
<summary><b>Microphone</b>: record with <code>AudioRecord</code></summary>
<br>

| Host | Source |
|---|---|
| Linux | Default ALSA capture device |
| Windows | Default winmm `waveIn` input |
| Browser | `getUserMedia` with Web Audio, on HTTPS or localhost |

PCM 8, 16 and float, blocking and non-blocking reads, markers, timestamps and AppOps work. OpenSL ES capture, `MediaRecorder` audio and multiple capture streams do not.

</details>

<details>
<summary><b>Location</b>: set a position, or use the browser's</summary>
<br>

Linux and Windows apps get no position until you set one. TinyDroid-Next never makes one up.

```sh
TINYDROID_LOCATION=23.81,90.41,25 ./tinydroid   # latitude, longitude, accuracy in meters
```

```sh
adb shell location set 23.81 90.41 25
adb shell location get
adb shell location clear
```

The `gps`, `network`, `passive` and `fused` providers give last, current and periodic updates. There is no Geocoder.

</details>

<details>
<summary><b>Camera</b>: preview and take a JPEG with Camera1</summary>
<br>

| Host | Source |
|---|---|
| Linux | `/dev/video0` through V4L2 |
| Windows | Default Media Foundation camera |
| Browser | `getUserMedia`, on HTTPS or localhost |

`open`, parameters, preview into a `Surface` or `SurfaceTexture`, `takePicture` and `autoFocus` are wired. Camera2, CameraX, preview callbacks and video recording are not.

</details>

## Get it

Packages are on the **[Releases page](https://github.com/SrwR16/tinydroid-next/releases)**. If it has none for your system, build from source.

<details open>
<summary><b>Windows</b> · 64-bit, Windows 10 1803 or newer</summary>
<br>

1. Download the ZIP and unpack all of it into one folder.
2. Check the file against `SHA256SUMS`: `Get-FileHash .\<file>.zip -Algorithm SHA256`
3. Run the program and drag an APK into the window.

The program is not signed, so Windows or Defender may warn you. Read [how to check the download](docs/usage.md#a-virus-warning) first.

</details>

<details>
<summary><b>Linux</b> · x86-64, glibc 2.35 or newer</summary>
<br>

Unpack the `.tar.xz`, then run one of these:

```sh
./tinydroid                      # native window
./tinydroid --serve 8080 --net   # then open http://localhost:8080
```

With `--serve`, apps have no network unless you pass `--net`.

</details>

<details>
<summary><b>Build from source</b> · Linux x86-64 and stable Rust</summary>
<br>

The setup script downloads about 570 MB from Google and asks you to accept the Android SDK license.

```sh
sudo apt install clang lld openjdk-17-jdk zip unzip curl python3 e2fsprogs ca-certificates
git clone https://github.com/SrwR16/tinydroid-next
cd tinydroid-next
tools/dev/setup.sh
tools/dev/java.sh
cargo build --profile quick -p tinydroid
target/quick/tinydroid --serve 8080 --net
```

You can build in WSL2, but the program does not start there. Windows and WebAssembly builds are in [building.md](docs/building.md).

</details>

## Update without fear

<picture><source media="(prefers-color-scheme: dark)" srcset="assets/readme-2027/updater-dark.svg"><img src="assets/readme-2027/updater.svg" alt="Check the signed manifest, verify Ed25519, match size and SHA256, swap while keeping the previous program, roll back if the first start fails." width="100%"></picture>

Use **Settings → Updates** on the home screen. Your apps and data are never touched. The Linux path works; the Windows path has not yet run on a real Windows machine.

<details>
<summary>Command line</summary>
<br>

Close the program before you apply or roll back.

```sh
./tinydroid --check-update
./tinydroid --download-update
./tinydroid --apply-update
./tinydroid --rollback
```

The full design is in [updater.md](docs/updater.md).

</details>

## Will my app run?

<picture><source media="(prefers-color-scheme: dark)" srcset="assets/readme-2027/apps-dark.svg"><img src="assets/readme-2027/apps.svg" alt="Of 368 apps: 152 work, 17 work with limits, 179 start but mostly need an account, server or second device, 20 do not work." width="100%"></picture>

Android views, Jetpack Compose, Flutter, React Native, WebView, and C or C++ apps are all in scope. [See every app tried](docs/apps.md).

| You need | Status |
|---|---|
| OpenGL ES 3, H.264, H.265, sound, files, clipboard, split APKs | ✅ Works |
| Network | ✅ Linux and Windows · ❌ Browser |
| WebView pages | ⚠️ Needs Chrome, Chromium, or WebView2 on Windows |
| Heavy 3D games | ⚠️ Need a supported graphics card |
| Google Play services | ❌ Not included |
| Banking apps that demand a certified phone | ❌ Usually refuse to run |
| Sensors, Bluetooth, NFC, USB, telephone | ❌ Not yet |
| Background work, or two apps at once | ❌ One app at a time |
| 32-bit native libraries | ❌ `arm64-v8a` only |

The browser version is also much slower. [All limitations](docs/usage.md#limitations)

## For developers

```sh
adb connect localhost:5555   # on Linux, start Tinydroid with --adb
adb install -r app-debug.apk
adb logcat
```

Android Studio, Gradle, Flutter and React Native can use it as a device. There is no debugger yet, so **Run** works and **Debug** does not.

<details>
<summary>Grant permissions from the shell</summary>
<br>

```sh
adb shell pm grant <package> android.permission.RECORD_AUDIO
adb shell pm grant <package> android.permission.CAMERA
adb shell pm grant <package> android.permission.ACCESS_FINE_LOCATION
adb shell appops set <package> CAMERA allow
```

</details>

<details>
<summary>Run an APK headless</summary>
<br>

```sh
target/quick/tinydroid app-debug.apk --data /tmp/try --net \
    --script "until MainActivity 20000; idle 5000; shot /tmp/a.png; mem"
```

`make unit` runs the Rust tests. `make test` needs the system image. See [testing.md](docs/testing.md).

</details>

## What is next

- [ ] Verify Windows and browser hardware on real devices
- [ ] Camera2 and CameraX
- [ ] `MediaRecorder` audio and video
- [ ] Permission indicators and recent-access history
- [ ] Capture paths with fewer copies

Details are in [directions.md](docs/directions.md) and [roadmap.md](docs/roadmap.md).

## Ground rules

TinyDroid-Next must not be used for bots, mass account creation, cheating or other abuse. The source code enforces these limits:

- One device per computer.
- No start inside a virtual machine, emulator or container.
- `adb` and scripts control the views of debuggable apps only.
- No root and no device disguise.

**Privacy:** release packages built with a statistics key report performance, crashes and basic hardware once a day. Turn it off in Settings or with `--no-stats`. [What is sent](docs/privacy.md)

## Contribute

**An app that does not work is the best report.** Send its name, where to get it, what you did and the log. Check the log for private names and addresses first. Start with [CONTRIBUTING.md](CONTRIBUTING.md). A new language is [one text file](CONTRIBUTING.md#translating).

## Sponsor

If you want to support the original Tinydroid project, you can [sponsor zhinea](https://github.com/sponsors/zhinea). If you like the TinyDroid-Next additions, you can [sponsor SrwR16](https://github.com/sponsors/SrwR16).

## License and credits

Noncommercial, under the original [PolyForm Noncommercial License 1.0.0](LICENSE) and [NOTICE](NOTICE).

| Use | Terms |
|---|---|
| Personal and other noncommercial use | Free |
| A developer working alone on their own apps, paid apps included | Free, under [NOTICE](NOTICE) |
| Charities, schools, public research and others named in the [license](LICENSE) | Free |
| A company, or part of another product | Paid license from the original project: [fadla@biome.id](mailto:fadla@biome.id) |

[Tinydroid](https://github.com/zhinea/tinydroid) is the work of [zhinea](https://github.com/zhinea) and the Tinydroid authors. The TinyDroid-Next additions are maintained by [SrwR16](https://github.com/SrwR16).

Android system files and some libraries have their own licenses, listed in [NOTICE](NOTICE). Android is a trademark of Google LLC. These projects are independent and have no connection with Google.

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="assets/readme-2027/footer-dark.svg"><img src="assets/readme-2027/footer.svg" alt="The Tinydroid mascot. Drag an APK in and use the app." width="100%"></picture>
</p>
