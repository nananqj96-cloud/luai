//! The desktop entry: a `main` that hands over to the library (see `src/lib.rs`).
//! Android has no `main` at all — the platform calls `android_main` in the cdylib.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> eframe::Result<()> {
    rustcord::real_main()
}
