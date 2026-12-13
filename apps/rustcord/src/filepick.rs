//! The file dialogs, and what happens where there aren't any.
//!
//! `rfd` has no Android backend: its dialog types exist there but nothing
//! implements them, so every `pick_file()` is a trait-bound error and the whole
//! app stops compiling. Desktop gets rfd itself; Android gets a dialog that has
//! nothing to show and answers that nothing was chosen, which is what every call
//! site already does when the person presses Cancel.

#[cfg(not(target_os = "android"))]
pub use crate::filepick::FileDialog;

/// Android: no window to pick from. Uploads, saved images and picked icons are
/// unavailable, and nothing else about the app is.
#[cfg(target_os = "android")]
pub struct FileDialog;

#[cfg(target_os = "android")]
impl FileDialog {
    pub fn new() -> Self {
        Self
    }

    /// The arguments are left generic: on desktop rfd decides what it accepts, and
    /// a stub that agreed with it exactly would be one more thing to keep in step.
    pub fn set_title<T>(self, _title: T) -> Self {
        self
    }

    pub fn set_file_name<T>(self, _name: T) -> Self {
        self
    }

    pub fn set_directory<T>(self, _dir: T) -> Self {
        self
    }

    pub fn add_filter<N, E>(self, _name: N, _extensions: E) -> Self {
        self
    }

    pub fn pick_file(self) -> Option<std::path::PathBuf> {
        None
    }

    pub fn pick_files(self) -> Option<Vec<std::path::PathBuf>> {
        None
    }

    pub fn save_file(self) -> Option<std::path::PathBuf> {
        None
    }

    pub fn pick_folder(self) -> Option<std::path::PathBuf> {
        None
    }
}
