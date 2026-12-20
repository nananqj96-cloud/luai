//! Discord Rohie, as a library.
//!
//! The whole program lives here rather than in `main.rs` because an Android APK
//! carries no executable at all: it holds a shared library that the platform's
//! activity loads and calls `android_main` in. The desktop entry (`src/main.rs`) is
//! now the thin case — it calls [`real_main`] — and the Android entry at the bottom
//! of this file does the same after handing eframe the activity it was given.
//!
//! What is and is not ported is written up in `docs/android.md`. The build is
//! `.github/workflows/android.yml`, which reports every compiler error as a check
//! annotation, because that is the only place this fork can read them.

mod accounts;
mod fake;
mod pictures;
mod flood;
mod filepick;
mod fun;
mod app;
mod cache;
mod clipboard;
mod i18n;
mod quest_video;
mod registry;
mod rpc;
mod tray;
mod voice_call;
mod camera;
mod golive;
mod audio;
mod autostart;
mod backdrop;
mod backend;
mod browser_locale;
mod dates;
mod demo;
mod diagnostics;
mod emoji;
mod emoji_data;
mod features;
mod games;
mod login_view;
mod larp;
mod captcha_view;
#[cfg(feature = "memprof")]
mod memprof;
mod embed_view;
mod video_player;
mod net_images;
#[cfg(windows)]
mod overlay;
mod lottie;
mod palette;
mod paths;
mod presence;
mod shortcodes;
mod spellcheck;
mod highlight;
mod hotkey;
#[cfg(target_os = "linux")]
mod linux;
mod markdown;
mod media_copy;
mod store;
mod style;
mod system_fonts;
mod ui;
mod updater;
mod video;
mod window_frame;
mod window_place;

use eframe::egui;

/// mimalloc hands freed memory back to Windows (the default heap mostly
/// keeps it), so the big burst while loading 100+ servers doesn't stay
/// resident for the rest of the session.
#[cfg(not(feature = "memprof"))]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
#[cfg(feature = "memprof")]
#[global_allocator]
static GLOBAL: memprof::Prof = memprof::Prof;

/// Window / taskbar icon: the blurple "R" (the .exe gets it from rustcord.rc).
fn app_icon() -> egui::IconData {
    match image::load_from_memory(include_bytes!("../assets/icon-256.png")) {
        Ok(img) => {
            let rgba = img.to_rgba8();
            egui::IconData { width: rgba.width(), height: rgba.height(), rgba: rgba.into_raw() }
        }
        Err(_) => egui::IconData::default(),
    }
}
/// Start the program: the folders, the log, the network thread, the window.
pub fn real_main() -> eframe::Result<()> {
    // Before anything (the log, the saved accounts) is written there.
    cache::make_folders_private();
    #[cfg(target_os = "linux")]
    linux::prefer_x11();
    // The uninstaller's "delete my saved login": end every saved session at
    // Discord and forget it, with no window.
    if std::env::args().any(|a| a == "--logout-all") {
        accounts::log_out_all();
        return Ok(());
    }
    diagnostics::tune_allocator();
    diagnostics::init();
    #[cfg(target_os = "linux")]
    linux::init();
    diagnostics::close_other_instances();
    diagnostics::idle::start();
    i18n::init();
    let demo = std::env::args().any(|a| a == "--demo");
    // The network thread and the saved login's session start now, while the
    // window, its GPU context and the fonts are being set up.
    let backend = backend::Backend::spawn(demo);
    let launch = app::Launch::begin(&backend, demo);

    let viewport = egui::ViewportBuilder::default()
        .with_title(if demo { "Discord Rohie (demo)" } else { "Discord Rohie" })
        // Linux: matches rustcord.desktop, so the dock shows RustCord's icon.
        .with_app_id("rustcord")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([940.0, 560.0])
        .with_icon(app_icon())
        // Started at sign-in with "Start RustCord minimized": shown without
        // taking the focus, on its way to the tray (see `RustCord::update`).
        .with_active(!autostart::started_minimized());
    // Discord's desktop app draws its own title bar. On macOS it keeps the
    // window's traffic lights, over the left end of that bar. On Windows it
    // can be Windows' own instead (see window_frame.rs).
    #[cfg(not(target_os = "macos"))]
    let viewport = viewport.with_decorations(cfg!(windows) && features::windows_title_bar(paths::config_dir().as_deref()));
    #[cfg(target_os = "macos")]
    let viewport = viewport.with_fullsize_content_view(true).with_titlebar_shown(false).with_title_shown(false);
    let mut options = eframe::NativeOptions { viewport, ..Default::default() };
    #[cfg(target_os = "android")]
    android::configure(&mut options);
    // Dev aid: RUSTCORD_DEV_DISPLAY_HZ=200 paces frames that weren't drawn as
    // on a 200 Hz screen, whatever screen the (test) window is on.
    if let Some(hz) = diagnostics::dev_var("RUSTCORD_DEV_DISPLAY_HZ").ok().and_then(|v| v.parse().ok()) {
        eframe::DISPLAY_HZ.store(hz, std::sync::atomic::Ordering::Relaxed);
    }

    let result = eframe::run_native(
        "Discord Rohie",
        options,
        Box::new(move |cc| {
            #[cfg(target_os = "linux")]
            {
                linux::keep_x_errors_apart(cc);
                linux::wake_on_quit_request(&cc.egui_ctx);
            }
            #[cfg(target_os = "macos")]
            tray::add_edit_menu();
            Ok(Box::new(app::RustCord::new(cc, demo, backend, launch)))
        }),
    );
    // No icon left behind in the notification area.
    tray::remove();
    match &result {
        Ok(()) => log::info!("RustCord exited normally (window closed)"),
        Err(e) => log::error!("RustCord exited with an error: {e}"),
    }
    result
}


/// The Android entry: what the platform calls once the activity is up, on a thread
/// of its own. Everything above is the shared program; this is the part that knows
/// about the activity, the folders it is allowed to write in, and that logcat is the
/// only log on a phone.
///
/// Built by `.github/workflows/android.yml` with `cargo-apk`, which writes the
/// manifest from `[package.metadata.android]` in `Cargo.toml`.
#[cfg(target_os = "android")]
mod android {
    use android_activity::AndroidApp;
    use std::sync::{OnceLock, Mutex};

    static APP: OnceLock<AndroidApp> = OnceLock::new();
    /// `android_main` runs once per activity; eframe's `run_native` must not be
    /// re-entered from two of them at a time.
    static BUSY: Mutex<()> = Mutex::new(());

    /// The activity that started this process, if it was Android that started it.
    pub fn app() -> Option<&'static AndroidApp> {
        APP.get()
    }

    /// eframe builds its own winit event loop and offers no Android entry of its
    /// own, so the handle has to be pushed into the builder from here: without it
    /// winit has no activity to draw into and the loop fails to build at once.
    pub fn configure(options: &mut eframe::NativeOptions) {
        use winit::platform::android::EventLoopBuilderExtAndroid;
        let Some(app) = APP.get().cloned() else { return };
        options.event_loop_builder = Some(Box::new(move |builder| {
            builder.with_android_app(app);
        }));
        // A phone is not a 1280x800 window: the surface is the screen, and the
        // desktop's minimum size would not fit on it. The custom title bar is a
        // desktop thing, so the activity asks for no decorations.
        options.viewport.min_inner_size = None;
        options.viewport.inner_size = None;
        options.viewport.decorations = Some(false);
        options.viewport.transparent = Some(false);
    }

    /// Where an app may write on Android: its own data folder, which no other app
    /// can read. Handed to `paths` before anything tries to open a file.
    pub fn data_dir() -> Option<std::path::PathBuf> {
        APP.get().and_then(|a| a.internal_data_path())
    }

    /// The screen's density as a scale factor, so a font sized for a monitor is not
    /// the size of a thumbnail on a phone.
    pub fn scale() -> f32 {
        APP.get().map(|a| (a.display_metrics().density as f32) / 160.0_f32).unwrap_or(1.0)
    }

    /// The entry the platform's `NativeActivity` looks for, on a thread of the
    /// activity's own. `real_main` installs the logcat logger through
    /// `diagnostics::init` (see `paths::android::adopt` for the folders), so nothing
    /// is logged here before it runs; the exit line is the first thing that can be.
    #[no_mangle]
    pub extern "C" fn android_main(app: AndroidApp) {
        let _ = APP.set(app.clone());
        crate::paths::android::adopt(&app);
        let _keep = BUSY.lock();
        if let Err(e) = real_main() {
            log::error!("the window ended: {e}");
        }
        log::info!("Discord Rohie {} left the window", env!("CARGO_PKG_VERSION"));
    }
}
