# Direction review for TinyDroid-Next

This review maps what the fork inherited from [Tinydroid](https://github.com/zhinea/tinydroid), what the fork has added, and where the next useful work is. It is a working document, not a promise of dates. The project limits in [CONTRIBUTING.md](../CONTRIBUTING.md) and [usage.md](usage.md#what-tinydroid-does-not-do-and-why) stay in force.

## What is implemented today

| Area | Where | State | Main gap |
|---|---|---|---|
| Android 11 framework, DEX VM and JIT | `core/src/interp.rs`, `core/src/dj/`, `java/tinydroid/` | Inherited and mature | More app coverage, debugger |
| ARM64 native translation and syscalls | `core/src/a64/` | Inherited and mature | ARM64 host testing |
| Memory packing, GC, photo release | `core/src/pack/`, `core/src/heap.rs`, `host/src/cold.rs` | Inherited and core to the project | Keep new capture paths out of the hot memory path |
| OpenGL ES, software renderer, GPU path | `core/src/gl/`, `host/src/unix/gl.rs`, `host/src/win/gl.rs` | Inherited | Real GPU coverage, camera/video zero-copy |
| Video decode, audio playback | `core/src/h264/`, `core/src/h265/`, `core/src/fw/audio.rs`, `core/src/a64/sound.rs` | Inherited | Encoders, MediaRecorder |
| Microphone capture | `core/src/fw/audio.rs`, `host/src/unix/sound.rs`, `host/src/win/sound.rs`, `web/src/lib.rs`, `web/www/`, `java/tinydroid/Sys.java` | Added: Linux ALSA, Windows winmm `waveIn`, browser `getUserMedia`, `AudioRecord`, PCM 8/16/float, permission and AppOps | Windows and browser runtime verification, OpenSL ES capture, MediaRecorder audio, multiple streams |
| Location | `java/tinydroid/Where.java`, `host/src/main.rs`, `web/src/lib.rs`, `web/www/device.js`, `web/www/index.html` | Added: `gps`, `network`, `passive`, `fused`, permission, current/periodic callbacks, configured fix, browser geolocation | Real GPS or network source on desktop hosts, geocoding |
| Camera | `core/src/fw/camera.rs`, `host/src/unix/camera.rs`, `host/src/win/camera.rs`, `host/src/nv21.rs`, `web/src/lib.rs`, `web/www/` | Added: Linux Camera1 through V4L2, Windows Camera1 through Media Foundation, browser Camera1 through `getUserMedia`, permission | Camera2, CameraX, preview callbacks, video, multiple cameras, live Windows/browser verification |
| Permissions and AppOps | `java/tinydroid/Ask.java`, `Pm.java`, `Ops.java` | Extended for microphone, camera and location | Privacy indicators, access history, per-source picker |
| adb, shell and developer tools | `core/src/adb/`, `java/tinydroid/Adb.java` | Inherited, plus `location` command | More diagnostics, device profiles |
| WebView | `java/tinydroid/WebEngine.java`, `host/src/web.rs`, `host/src/win/web.rs` | Inherited | Browser capture and geolocation bridge |
| Release packaging | `tools/dist*.sh`, `tools/release.sh`, `.github/workflows/release.yml`, `host/src/own.rs`, `host/src/update.rs`, `host/src/ed25519.rs` | Inherited, plus signed check, download, apply and rollback on Linux and wired for Windows; automatic build, tag and publish on main | Windows runtime verification and overlap key-rotation releases |
| Browser runtime | `web/src/`, `web/www/`, `tools/web.sh` | Inherited, plus browser geolocation, microphone and camera | Interactive browser verification and browser-specific gaps |

## What the fork changed

The fork keeps the one-process design, the host boundary and the upstream limits. It adds hardware-facing Android APIs where the host can provide a real source.

- Microphone uses a host capture API. The core owns `AudioRecord` state, format conversion, blocking reads and position events. Linux uses ALSA and Windows uses winmm `waveIn` on the default capture device, and the browser captures mono 48 kHz input through `getUserMedia` and resamples it. The permission prompt and AppOps check run before native setup.
- Location uses a Java `ILocationManager` service. The fix comes from `TINYDROID_LOCATION` or `adb shell location set LAT LON [ACCURACY]`, with `location clear`, or from the browser's geolocation in the page. This is deliberately honest: without a configured fix on the desktop hosts there is no invented GPS position.
- Camera1 uses a host V4L2 backend on Linux, Media Foundation on Windows and `getUserMedia` in the browser. Linux streams `/dev/video0` through memory-mapped buffers; Windows asks Media Foundation for NV12/YUY2/RGB32 and converts it to NV21; the browser draws video to a canvas. All hand NV21 frames to the same preview Surface and JPEG encoder. Camera2 and video recording are still open work.
- The README now identifies the fork as TinyDroid-Next and credits the original project. The license and commercial contact stay with the original project.

## Recommended order

1. **Safe updater and release manifest.** Design is in [updater.md](updater.md). Signed check, verified download, apply helper, automatic rollback and manual `--rollback` now work on Linux and are wired for Windows with WinINet and `MoveFileExW`; the Windows path still needs a real Windows run.
2. **Hardware verification harness.** Add suite tests that skip cleanly on a computer without hardware, plus deterministic fake backends for CI. A fake ALSA capture, a V4L2 loopback or file-backed camera, and a fixed location let tests exercise permission, format and callback behavior without a physical device.
3. **Camera2 and recording.** CameraX and many current camera apps expect Camera2. A Camera2 service that reuses the Camera1 frame source is the next compatibility layer. After that, MediaRecorder audio and video can reuse the existing media muxer and codecs; video encoders are still missing.
4. **Windows and browser capture.** Windows microphone capture now uses winmm `waveIn` and the browser uses `getUserMedia`; both still need interactive verification on their real targets. Windows camera and browser camera are now wired; both still need live verification on real hardware and in a browser. The core already asks the host for capture and location.
5. **Permission and privacy surface.** Add microphone, camera and location indicators, a recent-access list, and per-app toggles next to the existing AppOps state. This makes the new hardware APIs understandable and safe to test.
6. **Capture quality and memory.** Avoid per-frame copies where a Surface or YUV shader can consume the frame directly. Keep camera and microphone buffers small and outside the Java heap. Measure the cost with the existing memory and frame tools before changing the pipeline.

## New ideas worth prototyping

These are candidates, not commitments. Each one should start as a small prototype and a measurable check.

| Idea | User value | First check |
|---|---|---|
| Update channels (`stable`, `beta`) with signed manifests | Users can try new hardware work without risking the stable folder | Manifest parser and rollback test |
| `--doctor` hardware report | One command shows audio, camera, location, permissions and image version | Read-only report with no device identifiers |
| Capture source picker | Choose the webcam or microphone when a computer has several | Host API with source names and a Settings page |
| Fake hardware profile for developers | Test mic, camera and location without physical hardware | Loopback ALSA, v4l2loopback and configured location fixtures |
| Camera2 shim over the Camera1 frame source | CameraX and modern camera apps start working | A CameraX preview and JPEG capture sample |
| MediaRecorder audio and video | Voice notes and video capture become useful | Audio-only MP4 first, then H.264 encoding |
| Privacy indicators and access log | Users see when an app uses mic, camera or location | Status bar indicator plus per-app recent list |
| Device data export and import | Moving a device folder keeps apps and settings | Export manifest with checksums and a restore test |
| Signed release checks in CI | A bad or incomplete release cannot be published | Release workflow fails on missing asset or hash mismatch |

## Constraints that must stay

- One device per computer. No second device, no virtual machine, no container, no root, no disguise.
- The memory budget and low idle cost remain first-class. New features must not allocate in the frame loop without measurement.
- No new crate or thread without a strong reason. The host boundary exists for this.
- The original Tinydroid credit, `LICENSE` and `NOTICE` stay intact. TinyDroid-Next is a non-commercial fork. Commercial licensing questions go to the original owner named in the license.
- No commercial app names, APKs or analyses in the repository.

## Open questions for the maintainer

- Should the fork keep the `tinydroid` executable and asset prefix for compatibility, or rename releases to `tinydroid-next` before the first updater release?
- Who holds the update signing key, and how is it rotated?
- Is the update check manual only, or opt-in periodic?
- Should the first Camera2 work target preview and still capture, or go straight to CameraX?
- Should Windows capture use the same host API names as Linux, with a shared test fixture?
