# Android: why there is no APK, and what building one would take

RustCord is a **Windows, Linux and macOS** program. This fork did not change
that, and it is worth being plain about why an Android build was not simply
switched on here.

An Android APK is not a `--target` flag away. RustCord would have to be
**ported**, and the port is most of the app.

## Measured, not assumed

`.github/workflows/android-probe.yml` is a job that is allowed to fail: it runs

```sh
cargo check -p rustcord --target aarch64-linux-android   # against the runner's NDK
```

and posts what it finds. The result, on this fork's current code:

```
error: Either "game-activity" or "native-activity" must be enabled as features
error[E0583]: file not found for module `activity_impl`
error[E0425]: cannot find type `PointerImpl` / `PointersIterImpl`
              `HistoricalPointerImpl` / `PointerHistoryIterImpl` in this scope
```

Six errors, and **none of them are in RustCord's code**. The build stops inside
`android-activity` — the crate that turns a Rust program into an Android
activity — because nothing has asked for one of its two activity back ends. That
is the first item on the list below, and it is the honest summary of the whole
situation: an APK needs an Android *application* around the program, and there
isn't one. Everything else in this file is what that application would then have
to replace.

The job is not gating and never will be. It exists so this claim can be re-run
rather than argued about.

## What the app already does

* `eframe::run_native` (`apps/rustcord/src/main.rs`) — eframe *can* run on
  Android, but only through `android-activity` + `cargo-apk`, as an Android
  activity with a native-gl surface, and only for apps built to fit inside that.
  RustCord asks eframe for things an Android surface doesn't have:
  its own window frame and title bar (`window_frame.rs`, `window_place.rs`),
  a system tray (`tray.rs`), raw mouse motion, multiple windows, drag-and-drop
  of files onto a window, and `rfd` native dialogs.
* **222 `cfg(windows)` / `Win32` references** in `apps/rustcord/src` alone.
* The windowing, clipboard and file-dialog crates it depends on — `winit`,
  `arboard`, `rfd`, `tray-icon` — have no usable Android back end for what is
  asked of them here.
* `keyring` keeps the login in the Windows Credential Manager, the macOS
  Keychain or the Linux Secret Service (`apps/rustcord/src/accounts.rs`). Android
  has none of those, so the whole saved-accounts layer needs an Android
  keystore implementation before you can even log in.
* `wry` runs Discord's login page inside RustCord, which is how the newest
  versions authenticate. That is a desktop webview.
* `crates/discord` speaks to Discord through `wreq` over **BoringSSL** — RustCord
  does this on purpose, so its TLS handshake looks like Chrome's — and building
  BoringSSL needs CMake, libclang and an assembler for the target. Cross-building
  it for `armv7-linux-androideabi` and `aarch64-linux-android` is a project of its
  own.
* `crates/voice` is WebRTC-class work: `cpal` audio, `davey` MLS, screen capture,
  camera, video decode. Android needs AAudio/Oboe paths, RECORD_AUDIO and
  CAMERA permissions, a foreground service so a call survives the screen going
  off, and a route for the ringback path. None of it is there.
* System fonts are memory-mapped from the desktop's font folders
  (`system_fonts.rs`); Discord's fonts are installed from `apps/rustcord/fonts`.

## What it would take

In rough order, each a substantial piece of work on its own:

1. An Android project shell: `android-activity`, `cargo-apk` or a Gradle wrapper,
   `cargo build --target aarch64-linux-android` with the NDK, plus the manifest,
   icons and permissions.
2. BoringSSL (`wreq`) cross-built for both ABIs — or `crates/discord` moved to a
   TLS stack that builds cleanly for Android, which loses the browser-impersonating
   handshake RustCord is deliberately built around.
3. A credential store behind `accounts::token` for Android.
4. Login without `wry`: RustCord's login flow goes through a webview, so Android
   needs either the system WebView bridged in or a QR/token path.
5. Every desktop window surface gone: no tray, no native frame, no `rfd`
   dialogs, no drag-and-drop — replaced with Android equivalents or removed.
6. Voice: AAudio output through cpal's Android feature, camera and screen capture
   behind Android permissions, and a foreground service.
7. Layout: the interface is drawn for a mouse at desktop sizes, to Discord's own
   pixel measurements (that precision is most of RustCord's source). A phone
   needs touch targets and a one-column layout, which is a redesign rather than a
   recompile.

Steps 1–6 are the blockers; 7 decides whether the result is usable.

## So, on this fork's features

Nothing in BadgeForge, LocalNitro or Account Larp depends on a desktop API. All
of it is `larp.rs` state plus egui drawing, and it would go to Android with the
rest of the app. None of it is a reason an APK doesn't exist, and none of it was
held back waiting for one.

## What this repository does build

The Windows installer, on every pull request, on GitHub's machines
(`.github/workflows/windows.yml`) — built with `build-installer.cmd`, then
checked for a self-contained C runtime and installed and removed silently as a
test. Linux and macOS build the same way. That is the whole of what can be
honestly called a build here; there is deliberately no Android workflow, because
a job that cannot pass is noise rather than progress.

If an Android RustCord is actually wanted, the honest first step is the one
nobody likes: get `eframe::run_native` up on a `cargo-apk` skeleton with a "hello
RustCord" that connects over `crates/discord`, which is steps 1–2 and 4 above.
That is where the difficulty is, and it is worth finding out before any of the
interface work is repeated for a second platform.
