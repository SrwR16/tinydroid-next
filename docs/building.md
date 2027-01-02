# Building

Tinydroid is developed on Linux, x86-64 (Ubuntu 24.04 and Debian 13). The Windows program is built on Linux as well. WSL2 with Ubuntu is enough to build both, but [no device starts in it](usage.md#one-device-per-computer): start the [Windows program](#windows) on Windows itself. Building directly on Windows has not been tried.

## From nothing to the home screen

    sudo apt install clang lld openjdk-17-jdk zip unzip curl python3 e2fsprogs ca-certificates
    curl --proto '=https' -sSf https://sh.rustup.rs | sh        # Rust, see https://rustup.rs

    git clone https://github.com/zhinea/tinydroid
    cd tinydroid
    tools/dev/setup.sh                        # Google's build tools and the system image
    tools/dev/java.sh                           # the system services and the home screen, in Java
    cargo build --profile quick -p tinydroid    # the program
    target/quick/tinydroid --serve 8080 --net

Then open http://localhost:8080. [usage.md](usage.md) says how to go on from there, [testing.md](testing.md) how to run the tests.

A stable Rust from the last months is fine; 1.97 and 1.99 are known to work. A computer with 8 GB of RAM and 5 GB of free disk is enough.

`setup.sh` fetches 570 MB from Google, needs 1.4 GB while it works and leaves 0.4 GB. It asks you to accept the licence of the Android SDK first; with `-y` you say that you have. What it leaves:

| Path | |
|---|---|
| `~/tinydroid-tools/android-15` | build tools: `aapt2`, `d8`, `apksigner` |
| `~/tinydroid-tools/android-11` | `android.jar` of platform 30 |
| `~/tinydroid-tools/platform-tools` | `adb` |
| `~/tinydroid-tools/fwstubs.jar` | the classes of the framework with the hidden ones, made out of the image by `tools/dev/dexstub.py`; our Java code is compiled against it |
| `image/` | the system image, 100 MB |

## After a change

| What you changed | What to build |
|---|---|
| `core/`, `host/` | `cargo build --profile quick -p tinydroid` |
| `java/`, `apps/home/` | `tools/dev/java.sh`, which puts the result into `image/` |
| `tests/<app>/` | nothing, the scripts build their apps with `tests/apk.sh` |
| `tools/mkimage.py` | the image: by hand as [below](#the-system-image), or delete `image/` and run `tools/dev/setup.sh`, which fetches the package again; then `tools/dev/java.sh` |

The `Makefile` has short names for these commands and those of [testing.md](testing.md): `make` lists them.

The profile `quick` is for work: a few per cent slower than a release, and much faster to build.

## With and without test switches

The cargo feature `trace` is on by default. It contains what only tests need: `--raw`, `--trace`, `--dex` and `--stats`, the checks of the heap, and several of the environment variables that [testing.md](testing.md) describes. Our tests run on the virtual computers of GitHub, and with this feature a device starts there too. The packages are built without it:

    cargo build --release -p tinydroid --no-default-features

`--script` is in both, because the check of the Windows package needs it; so are some variables that change speed and memory. The rules are the same in both: one device per computer, on the computer itself, and only apps under development can be automated.

Whoever works on the code should check once that this still compiles.

## Windows

    rustup target add x86_64-pc-windows-gnu
    python3 -m venv ~/zig && . ~/zig/bin/activate && pip install --require-hashes -r tools/dev/zig.txt
    cargo zigbuild --profile quick -p tinydroid --target x86_64-pc-windows-gnu

(On Ubuntu, `python3 -m venv` needs the package `python3-venv`.)

The flags for this target are in `.cargo/config.toml`. `RUSTFLAGS` in the environment would replace them, and the program would break at its first exception.

Under Wine it starts for [our tests on GitHub](testing.md#windows-and-the-browser) only, because no program can see from in there what else runs on the computer. To try it yourself, make a [package](#packages) and start that on a computer with Windows.

## WebAssembly

    rustup target add wasm32-unknown-unknown
    cargo build --profile quick -p tinydroid
    tools/web.sh image calculator=calculator.apk
    python3 -m http.server -d web/www 8000

`tools/web.sh` puts the page together in `web/www`: the program, the image as a pack that is loaded piece by piece, the apps that you name, and what the licences want beside them. All of it has to go onto the server. `NOTICE.txt` there lists the apps with their versions and where F-Droid keeps the source code of each; if it does not have an app, the script says so, and you have to add it. The program for Linux looks into them once, so that the page knows their names and icons. SQLite is compiled with `clang` for this target. Browsers give a page its storage only on `https` or on `localhost`.

Behind the address of the page, `?level=2` puts every message into its log, and `?forget` starts without what is stored.

## Packages

    tools/dist.sh image tinydroid-linux-x86_64.tar.xz
    tools/dist-win.sh image tinydroid-windows-x86_64.zip

Both need `tools/dev/java.sh` before, and a [real computer](usage.md#one-device-per-computer), because a device starts on the way. They build the program without the test switches, start a development build once to make the index of all classes, and pack the program with the image, `LICENSE` and `NOTICE`. Beside the package they put `openjdk-classes-src.tar.gz`, the source code of the classes in the image that come from OpenJDK (`tools/licences.sh`). The GPL wants it offered at the same place, so it has to go wherever the package goes. A program from these scripts also has the Java part in it, so that it can repair the `image/` of another version when somebody updates by copying only the program (`host/src/own.rs`).

Before you give a package to others, read the next section, [NOTICE](../NOTICE) and the [license](../LICENSE), which does not allow business use.

## The system image

`image/` is the part of Android 11 that runs unchanged: the framework, the core libraries, ICU, fonts, libc and the dynamic linker. It is not in this repository.

`setup.sh` makes it in two steps, which you can also do by hand:

    tools/dev/sysroot.py arm64-v8a-30_r02.zip SYSROOT
    tools/mkimage.py SYSROOT image --d8 ~/tinydroid-tools/android-15/lib/d8.jar

`sysroot.py` reads the system partition and its modules (APEX) out of the package `system-images;android-30;aosp_atd;arm64-v8a` of the Android SDK. That is Android 11 as Google builds it from the sources of AOSP for automated tests, without apps of Google. `mkimage.py` takes what apps need and leaves out the rest: 20 JAR files become one set of DEX files, resources and locale data keep the languages and densities that are asked for (`--locales`, `--density`, `--width`), and of the fonts a few remain. The locale data of all other languages go into a file of their own, `world66l.dat`, of which only the pages of the languages in use are read. The words of Android itself, such as Copy and Cancel, are in `java/words/words.txt` for 80 other languages: `java.sh` makes a second table of resources out of them (`tools/words.py`), which only a device opens that speaks one of these. The code itself is not changed, with one exception: the libraries `libssl.so` and `libcrypto.so` get other names, because apps bring their own under these.

The image in that package is from 2020 and 2021. `mkimage.py` adds the root certificates that are trusted today, from the package `ca-certificates` of your system. `tools/mkimage.py --certs image` does only that, for an image that is there already. Images that were made with an older `mkimage.py` lack some pictures of old themes: `java.sh` adds them out of the `android.jar` of the SDK. If they lack `world66l.dat` as well, a device knows only English and Indonesian: `tools/mkimage.py --world image SYSROOT` adds it, and so does `setup.sh`, which fetches the package for that. The package scripts do not take an image without it.

### Licences

| Part | Licence |
|---|---|
| Framework, modules, most native code | Apache License 2.0 |
| `core-oj`, the part of the core libraries that comes from OpenJDK | GNU GPL version 2 with the Classpath Exception |
| ICU and its data | Unicode License |
| bionic, linker, libc++, zlib | BSD, Apache 2.0 with LLVM exceptions, zlib and others |
| Conscrypt, BoringSSL | Apache License 2.0; OpenSSL, SSLeay and ISC licences |
| Roboto, Droid Sans Mono | Apache License 2.0 |
| Noto Sans Symbols, Noto Serif | SIL Open Font License 1.1 |
| Time zones | public domain |
| Root certificates | those of AOSP, and Mozilla's list (MPL 2.0) |

`mkimage.py` writes the full texts into `image/NOTICE.txt`, as they come with Google's package, for the parts that are in the image. The package scripts do not take an image without it. [NOTICE](../NOTICE) names the same parts once more, together with everything else that is in a package.

About the package itself: Google offers it under the [Android SDK License Agreement](https://developer.android.com/studio/terms). You accept it for yourself when you run `setup.sh`, so read it first. It is for developing apps for compatible implementations of Android (3.1, 3.2), and it does not allow passing the SDK on (3.4). It also says that components under an open-source licence are governed by that licence alone (3.5), and the parts in the image are all of that kind. Whoever does not want to rely on that can build the image from the sources of AOSP, tag `android-11.0.0_r48` or a similar one: `mkimage.py` takes any folder with `system/`, the unpacked modules in `apex/<name>/`, and a `NOTICE.txt`. We have not tried that yet. This is what we understand, not legal advice.

### The order of things in the image

What every start needs should lie on the same pages, because pages are what memory costs. `tools/arrange.py` puts strings and code that starts need next to each other within each DEX file. `mkimage.py`, `java.sh` and the package scripts call it. The list is `tools/start.used`, with hashes of names, so that it fits any image. To make it anew, open some apps with a development build and let each write down what it used:

    TINYDROID_USED=1 target/quick/tinydroid app.apk --script "wait 8000; used /tmp/app.used"
    tools/arrange.py --learn image /tmp/*.used

`mkimage.py --profile FILE` also sorts classes by whether they ran. A development build writes such a file with the script command `profile FILE`. On the home screen we could not measure a difference, so `setup.sh` does without.

## Environment variables

| Variable | Meaning |
|---|---|
| `TOOLS` | where Google's tools are, `~/tinydroid-tools` unless you say something else |
| `SYS`, `WSYS` | the system image, and the one for Windows: `image`, `image-win` |
| `BIN`, `EXE` | the program that scripts start: `target/quick/tinydroid` and the one for Windows |
| `BT`, `PF`, `STUBS`, `LIB` | single tools in other places: the build tools, `android.jar` for apps, `fwstubs.jar`, `android.jar` for our Java part |
| `WINE`, `WINEPREFIX` | another Wine, another folder for it |

`tools/dev/env.sh` sets what is missing.

## Making a release

Releases are built manually from GitHub Actions. Repository Actions workflow permissions must allow GitHub Actions to create pull requests, so publish runs can open `release/v<tag>`. The Test workflow also runs manually or once a week on Monday at 03:17 UTC, not on every push.

1. Open Actions, then Release, then Run workflow. Choose the version bump: `patch`, `minor`, or `major`. The workflow calculates the next version from the latest `v*` tag and updates `host/Cargo.toml`, `Cargo.lock`, `host/win/tinydroid.rc`, `host/win/tinydroid.manifest`, and the Windows resource object during the build.
2. Choose `dry-run` for `publish` to build and test only. The workflow builds the packages, verifies the signed manifest and `SHA256SUMS`, tests the Windows package on a real Windows runner, then deletes the draft and temporary tag. Nothing is committed.
3. Choose `publish` for `publish` to release the version. The workflow builds the packages, verifies the signed manifest and `SHA256SUMS`, creates a release commit with the version bump and release artwork through GitHub's signed commit API on a branch named `release/v<tag>`, and creates a draft release from that tested commit. GitHub signs the release commit, so the tagged release shows a verified signature without storing a private signing key in Actions. It then tests the Windows package on a real Windows runner. After all checks pass, it opens a pull request from `release/v<tag>` to `main`. Merging that pull request runs the publish workflow, which tags the tested commit and publishes the existing draft release. `main` does not change before the merge. If a build fails or a release pull request is closed without merging, the draft release, temporary tag, and release branch are cleaned up.
4. On Windows, copy only the new program into the folder of the version before, and look whether apps and data are still there.

### Release notes

Release artwork lives under `assets/releases/<tag>/`. `tools/releasebanner.py` writes `release-note.svg` with the release version; the layout, mascot, palette, tagline, and wording stay the same. `tools/releaseextras.py` keeps the shared download buttons and verification card in `assets/releases/shared/`, because they do not change between releases. `tools/releasehighlights.py` builds `release-highlights.svg` from the three highlights extracted from the generated notes, and each card grows vertically to show the full text. Each release gets its own folder for the banner and highlights strip so older release notes never depend on a path that a newer release changes. The workflow commits that folder with the version bump on the release branch, and `tools/releasenotes.py` embeds the files using URLs that point at the tested commit, which is also the commit the release tags. The files therefore render while the release is still a draft. Dry runs do not commit artwork, so their temporary draft uses text-only notes. The banner also supplies the product identity reference for the AI notes prompt so naming, tone, and platform labels stay consistent.

`tools/releasenotes.py` collects commits since the previous tag that touch application paths (`core/`, `host/`, `java/`, `web/`, `apps/`, `lang/`), touched areas, diff stats, and any existing `docs/releases/<tag>.md`. Changes outside those paths, such as workflow, release tooling, documentation, website, assets, and tests, stay out of the release notes, and commits that only update release version metadata are skipped. When `publish` is set to `publish` it sends a compact prompt to Token Harbor and writes the returned Markdown as the release message. Without a key, on dry runs, or when every configured key and model fails, it writes a deterministic changelog instead.

Token Harbor is the default endpoint:

    AI_API_BASE = https://tokenharbor.ai/v1

Add up to three Token Harbor keys as repository secrets named `TOKENHARBOR_API_KEY`, `TOKENHARBOR_API_KEY_2`, and `TOKENHARBOR_API_KEY_3`. The same suffixes work for `AI_API_KEY` and `OPENAI_API_KEY`. Anthropic uses `ANTHROPIC_API_KEY`, also with `_2` and `_3`. Empty secrets are skipped and duplicate key values are tried once. The script tries configured keys and models in order and stops at the first working response. Key values are never printed; the log shows the provider base, key slot number, and model. The default model order is:

    deepseek-v4.1-flash:free
    mimo-v2.6-flash:free

Override the order with the repository variable `AI_MODELS` as a comma-separated list, or set `AI_MODEL` to one model. Anthropic also supports the optional `ANTHROPIC_MODEL` variable. If a key or model is rejected, the script logs that attempt and tries the next model or key. If all configured attempts fail, the release still publishes with the fallback changelog, so a provider outage does not block a release.

If a workflow is canceled while a draft release exists, the next run removes stale draft releases, temporary tags, and release branches before calculating the next version. Open release pull requests or merged release pull requests waiting to publish stop another run instead of deleting their draft. Published releases are never removed. If a canceled or failed publish left `host/Cargo.toml` ahead of the latest published release, the next run detects that and resumes that exact version instead of bumping past it or rewriting it.

`tools/release.sh OUT` makes the same files on a computer of your own. Try them, and publish them with GitHub's tool:

    gh release create v0.12.0 --title "TinyDroid-Next 0.12.0" --notes-file docs/releases/v0.12.0.md OUT/*
