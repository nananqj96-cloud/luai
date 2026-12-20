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

## What has been done, and where it stands now

`.github/workflows/android.yml` is the Android build: it points the NDK's
`aarch64-linux-android` target at the crate, compiles the library, packages an APK and
publishes it to the same rolling release as the Windows installer, as
`DiscordRohie-android-arm64.apk` with a `.sha256` beside it. It is `continue-on-error`, so a
Windows build never waits on it, and every compiler, linker and packager error it hits is
posted as a check annotation, because the Actions log is served from a host this fork is
developed on without network access to.

The APK is assembled by `.github/workflows/package-apk.sh` with the SDK's own
`aapt2`/`zipalign`/`apksigner`, not by `cargo-apk`: twice, cargo-apk wrote an APK whose
`lib/arm64-v8a/librustcord.so` was 0 bytes with a 25 MB program, and reported a green build
doing it. `[package.metadata.android]` in `Cargo.toml` still describes the app (package,
label, permissions, SDK versions) and `package-apk.sh` reads it from there rather than
repeating it, so the two routes cannot drift far. The step measures the library inside the
file it is about to publish and refuses to publish an APK that does not contain the program.

**Signing.** Without the `ANDROID_KEYSTORE` and `ANDROID_KEYSTORE_PASSWORD` repository
secrets the build generates a keystore inside the runner, signs with it and loses it, so a
newer APK cannot be installed over an older one — uninstall first. Set those two secrets to
a base64 keystore (with key alias `rustcord`) and the signature becomes stable, which is
what an app people keep installed needs.

Step 1 of the list above is in the code:

* `apps/rustcord/src/lib.rs` holds the program, and `src/main.rs` is a desktop `main`
  that calls `rustcord::real_main()`. An APK carries no executable, so the library is
  built as a `cdylib` and `android_main` is the entry the platform calls.
* The activity handle is handed to eframe through `NativeOptions::event_loop_builder`
  with winit's `with_android_app` — eframe 0.29 has the Android resume/suspend
  handling but no entry point of its own, so without that hook the event loop cannot
  be built at all.
* `paths.rs` takes its two folders from the activity's own data directory (Android has
  no `~/.config`, and `directories` knows nothing about Android), and the log goes to
  logcat under the tag `rustcord`, since a phone's stderr is nowhere.
* Out for Android, with a real answer rather than a panic: `arboard` (no backend there
  — a phone's paste comes from the keyboard into the focused field, and copying a
  picture says it is not available), `rfd` (already stood in by `filepick.rs`), and the
  manifest asks for INTERNET, RECORD_AUDIO and the notification permission.

What is still missing is the rest of the list, and it is not small: no credential
store behind the saved login (`keyring` builds, but there is nothing on Android for it
to talk to, so a token does not survive a restart), no webview for Discord's own login
page, no BoringSSL cross-build decision, no AAudio path for voice, and no touch layout
— the interface is drawn to Discord's desktop pixel measurements. There is also no
device: nothing here has been run on a phone, so the most that can be claimed is that
it builds and installs, and it is labelled as a preview build for that reason.

## Trying it on a phone

The APK is built for `arm64-v8a` only (recent Pixel / Samsung / Xiaomi phones; not an
older 32-bit one), and it is debug-signed, so it is not a Play release and it will not
install over a store build of anything. Either download it on the phone and allow "install
unknown apps" once, or:

```
adb install DiscordRohie-android-arm64.apk
adb logcat -s rustcord      # the log, since a phone has no console
```

A build after the one you already have needs `-r`, or an uninstall first: unless the
repository has a signing key of its own, every APK is signed by a different throwaway key,
and Android refuses to update across signatures (`adb install -r -d`, or
`adb uninstall dev.rustcord.app`).

Signing in is the part a phone cannot do the way a desktop does: Discord's login page is
a webview, and on Android a webview belongs to the activity rather than to a window this
app draws into. So the login screen asks for the token itself. To get one, log in to
discord.com in a browser (it can be the phone's own, requested as the desktop site) and
take it from there:

* DevTools → **Application** (or Storage) → **Local Storage** → `https://discord.com` →
  the value of the key `token`; or
* DevTools → **Network** → any request to `/api/v9/…` → the `Authorization` header.

Paste that into the box. It is a whole login: it is kept in this app's own folder on the
phone (`/data/user/0/dev.rustcord.app/files/config/`, which no other app can read), and
logging out of the account deletes it. A phone's clipboard tends to add a newline, which
Discord reads as a broken token, so the box strips whitespace as it is typed.

That token is the account, not a session tied to the device: anyone holding it can sign
in as you until you change your password. Do not paste it anywhere else, and do not ask
anyone for theirs. The same warning applies to the desktop app, which reads the token out
of Discord's own login page — the point of this fork has never been a second way to sign
in, and Discord's terms do not permit automating a user account with it either way.
