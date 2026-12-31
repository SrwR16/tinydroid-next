<p align="center">
  <img src="assets/banner.svg" alt="Tinydroid: an entire Android emulator in 50 MB of RAM" width="100%">
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-free%20for%20personal%20use-2747FF" alt="License: free for personal use"></a>
  <img src="https://img.shields.io/badge/runs%20on-Windows%20%C2%B7%20Linux%20%C2%B7%20browser-2747FF" alt="Runs on Windows, Linux and in the browser">
  <img src="https://img.shields.io/badge/Android-11%20(API%2030)-2747FF" alt="Android 11, API 30">
  <img src="https://img.shields.io/badge/microphone-Linux%20ALSA-2747FF" alt="Microphone capture on Linux through ALSA">
</p>

> [!WARNING]
> Tinydroid is not affiliated with any token, coin or crypto community. If anyone uses the name Tinydroid for one, it is not us. That includes the token on Solana.

**The same app on the same Android™ 11: 2,962 MB of RAM in Android Studio's emulator, 6 MB in Tinydroid.**

Tinydroid runs Android apps without running a phone. There is no emulated computer, no kernel to boot and nothing to switch on in the BIOS. Start it, drag an APK into the window, and use the app.

So it is not an emulator. It is a compatibility layer, like [Wine](https://www.winehq.org), but for Android apps.

| [Markor](https://f-droid.org/packages/net.gsantner.markor/) open on Android 11 | Android Studio's emulator | Tinydroid |
|---|---|---|
| Memory | 2,962 MB | 6 MB |
| On the disk | 3.2 GB | 120 MB |
| Virtualization | needed to be fast | not needed |

An app that somebody is using takes more than one that waits: 25 MB on average over 84 open-source apps, Android included. [How this was measured](docs/usage.md#measurements)

It is experimental. Most of the open-source apps we tried work, some do not: see [what works](#what-works).

**Tinydroid must not be used for botting, mass account creation, cheating or any other kind of abuse.** That is why it runs [one device per computer](#one-device-per-computer), and no setting changes that.

## What is inside

Tinydroid is small because it keeps only what one app needs at a time:

- **A real Android 11 framework.** The AOSP framework, system services and core libraries run on a virtual machine written for Tinydroid, with a JIT for DEX code.
- **ARM64 native apps.** Native libraries are translated to x86-64 while they run, with no guest kernel. Their system calls are answered by Tinydroid.
- **A small graphics and media stack.** OpenGL ES 3, software rendering, H.264/H.265 decoding, MP3/Vorbis/Opus/FLAC/WAV/AAC sound, and a compact Java UI toolkit are built in.
- **Audio in both directions.** `AudioTrack`, `MediaPlayer`, `SoundPool`, OpenSL ES and AAudio play sound. On Linux, `AudioRecord` can now capture from the computer's microphone through ALSA.
- **A host boundary that stays honest.** The core knows nothing about the operating system. The Linux, Windows and browser hosts provide time, files, windows, sound and (where available) capture.
- **Memory that is paid for only when used.** Untouched pages are packed, cold photos release their pixels, and the home screen stays around 5 to 6 MB.

The details are in [the architecture document](docs/architecture.md).

## Platform support

| Capability | Linux | Windows | Browser (WebAssembly) |
|---|---|---|---|
| Window / screen | X11 window or `--serve` page | Native window | Page |
| Android apps, ARM64 translation | Yes | Yes | Yes (interpreter only) |
| `adb`, shell, `am instrument` | Yes | Yes | No |
| Sound playback | ALSA | winmm | Web Audio |
| **Microphone capture (`AudioRecord`)** | **Yes, ALSA** | Not yet | Not yet |
| **Location (`LocationManager`)** | **Yes, configurable fix** | **Yes, configurable fix** | Not yet |
| Camera | Not yet | Not yet | Not yet |
| WebView pages | Chrome/Chromium | Chrome/Chromium or WebView2 | No |
| OpenGL ES | Software or graphics card | Software or graphics card | Software |
| Network | Yes | Yes | No |

## Get it

Tinydroid is free for personal use and for developers who work alone, also for apps that they sell. Companies need a [paid license](#license).

**Windows** (64-bit, Windows 10 1803 or newer): download the ZIP from [Releases](https://github.com/SrwR16/tinydroid-next/releases), unpack it, run `tinydroid-v<version>.exe` and drag an APK into the window. The program is not signed, so Windows may warn that the publisher is unknown, and Windows Defender may flag the download. [Why, and how to check](docs/usage.md#a-virus-warning).

**Linux** (x86-64): unpack the `.tar.xz` from the same place or [build it](docs/building.md), then

    ./tinydroid --serve 8080 --net

and open http://localhost:8080. Versions after 0.11.5 also have a window: run `./tinydroid` and drag an APK into it. [More about it](docs/usage.md#linux)

**Browser**: the same runtime as WebAssembly, slower, without a JIT. See [building.md](docs/building.md).

Once a day the packages report how well Tinydroid ran, which apps crashed, and what kind of computer it runs on. The home screen says so before anything is sent. [What is sent, and how to turn it off](docs/privacy.md)

## Microphone capture on Linux

Linux hosts can now record from the computer's default ALSA capture device. This is the native path behind Android's `AudioRecord`:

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
    int n = record.read(pcm, 0, pcm.length); // blocking; READ_NON_BLOCKING is supported too
    record.stop();
    record.release();
}
```

What works:

- **Permission flow.** An app that declares `RECORD_AUDIO` gets the normal permission question, the group appears in the app's settings page, and `AppOpsManager` (`RECORD_AUDIO` allow/ignore/deny) is respected. Without permission, `AudioRecord` stays uninitialized, as on a phone.
- **`AudioRecord` lifecycle and formats.** `native_setup`, start/stop, release/finalize, buffer-size queries, PCM 8-bit / 16-bit / float, byte arrays, short arrays, float arrays and direct `ByteBuffer` reads. Blocking and non-blocking reads are both implemented.
- **Position and metadata.** Marker and periodic position events, `getTimestamp`, routed input device ID, port ID, active-microphone fallback, preferred input device selection and `getMetrics` are wired.
- **Device feature.** The device advertises `android.hardware.microphone`, so apps that check for it can use the capture path.
- **Host boundary.** The core asks the host for `microphone`, `microphone_read`, `microphone_ready` and `microphone_close`. Linux implements them in `host/src/unix/sound.rs` with ALSA; other hosts currently answer that there is no microphone.

Current limits:

- Capture is **Linux only** for now. Windows and browser capture backends are still on the roadmap.
- One ALSA capture stream is active at a time; a second `AudioRecord` that starts with another format reconfigures the host stream.
- `MediaRecorder` audio recording, OpenSL ES / AAudio capture, and the camera are not implemented yet. `AudioRecord` is the supported capture API today.
- The default ALSA capture device must exist and be readable by the user running Tinydroid. On systems where the desktop user is not in the `audio` group, grant access through the desktop's audio stack or run with the right group.

If an app asks for the microphone and the computer has no capture device, `AudioRecord` initializes but `startRecording()` fails cleanly, and reads return no data instead of crashing the app.

## For app developers

    adb connect localhost:5555
    adb install app-debug.apk
    adb logcat

Android Studio, Gradle, Flutter and React Native find the device like any other. On Linux, start it with `--adb` for that. `logcat`, `am instrument`, `run-as`, `forward` and `reverse` work, and your app reaches the computer as `10.0.2.2`, as in the official emulator. Only a debugger (JDWP) is missing so far. [More about adb](docs/usage.md#developing-with-adb)

Useful commands while working on capture, location or media apps:

    ./tinydroid --serve 8080 --net --adb
    adb shell pm grant <package> android.permission.RECORD_AUDIO
    adb shell appops set <package> RECORD_AUDIO allow
    adb shell location set -6.2 106.8 25
    TINYDROID_LOCATION=-6.2,106.8,25 ./tinydroid --serve 8080 --net

Location uses a configured fix: `TINYDROID_LOCATION=lat,lon[,accuracy]` at start, or `adb shell location set LAT LON [ACCURACY]` while running. Apps get the normal `gps`, `network`, `passive` and `fused` providers, the location permission question, and update callbacks. No GPS or network geolocation is invented when nothing is configured.

The headless development build can run an APK and inspect it without a window:

    target/quick/tinydroid app-debug.apk --data /tmp/try --net \
        --script "until MainActivity 20000; idle 5000; shot /tmp/a.png; mem"

[Testing](docs/testing.md) lists the scripts and test switches. `make unit` runs the Rust tests; `make test` needs the system image.

## What works

Apps made with Android's own views, Jetpack Compose, Flutter, React Native, web pages inside, or C and C++. OpenGL ES 3, video in H.264 and H.265, sound playback, microphone capture on Linux, configurable location, files, the clipboard, split APKs, and the network.

368 free apps from F-Droid were tried with it: 169 do what they are for (152 outright and 17 with limits), 179 start but mostly want an account, a server or a second device before they show more, and 20 do not work. [The list](docs/apps.md)

Not there: camera, Bluetooth, Google Play and everything that needs it, 32-bit libraries. Microphone capture is Linux-only for now. Heavy 3D games stutter without a graphics card. Web pages inside apps need Chrome or Chromium on the computer. [All limitations](docs/usage.md#limitations)

## One device per computer

Tinydroid is made for trying and developing apps, so it cannot be used to run a farm of phones. This is part of the source code, not a setting:

- A computer runs one Tinydroid. Starting it again shows the window that is already open.
- It runs on the computer itself. In a virtual machine, an emulator or a container such as Docker it does not start.
- `adb` and scripts can tap, type and read the views only in apps that you are developing (debuggable ones).
- It has no replacement for Google's services, no root, and says honestly that it is Tinydroid. Apps that insist on a certified phone will not run.

## Contributing

An app that does not work is the most useful report there is: its name, where to get it, and the log. [CONTRIBUTING.md](CONTRIBUTING.md) says how to build, test and send a change. Tinydroid speaks English, Indonesian and Simplified Chinese so far, and [another language is one text file](CONTRIBUTING.md#translating). [Documentation](docs/)

For capture work, the next steps on the roadmap are a Windows audio backend, browser `getUserMedia`, `MediaRecorder`/OpenSL ES capture, and a Linux V4L2 camera backend with the Camera2 service. [Roadmap](docs/roadmap.md)

## Support

If you want to support the development of Tinydroid, you can do that through [GitHub Sponsors](https://github.com/sponsors/zhinea).

A report about an app that fails, or a repair, helps just as much.

## License

Tinydroid is under the [PolyForm Noncommercial License 1.0.0](LICENSE), with one more permission for developers who work alone.

**Free:**

- Personal and other noncommercial use.
- Individual developers who work alone may use Tinydroid to develop and test their own apps, also if those apps cost money or earn some. The license itself does not say this, so it is given here and in [NOTICE](NOTICE) in addition.
- Charities, schools, universities, public research and the other organizations that the [license](LICENSE) names under "Noncommercial Organizations".

**A paid license is needed** if

- a company uses Tinydroid, whether the app that it works on is free or paid, or
- Tinydroid becomes a part or a feature of another product.

For a paid license, or if you are not sure what holds for you, write to [fadla@biome.id](mailto:fadla@biome.id).

Android's system files and some libraries belong to others and have their own licenses, listed in [NOTICE](NOTICE).

Android is a trademark of Google LLC. Tinydroid is an independent project and has no connection with Google.
