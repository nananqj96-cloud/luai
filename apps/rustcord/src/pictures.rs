//! Pictures that live inside the app's own save files.
//!
//! LocalNitro and FakeConvos let you pick a file from the PC instead of pasting a
//! link. A link is easy: every image loader can reach it. A file isn't — the file
//! may be moved or deleted, so the bytes are kept inside larp.json / fake.json as
//! base64, and egui has no way to draw a base64 blob directly.
//!
//! This module is the bridge. The first time a blob is seen its bytes are handed
//! to egui under a `bytes://` address of its own, and the address is what the rest
//! of the app is given. From there it is an ordinary picture: it can be an avatar,
//! a banner, an animation — a GIF picked from disk plays, because egui decodes the
//! bytes rather than fetching a URL.
//!
//! The egui context is set once at startup ([`set_ctx`]) because the functions
//! that build a `User` (`LarpAccount::user`, `FakeDm::user`) are model code and
//! have no context of their own.

use eframe::egui::{self, Context};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

/// Addresses already handed to egui, so the bytes are decoded once per picture.
static KNOWN: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();
static CTX: OnceLock<Context> = OnceLock::new();

/// Called once, when the app has a context. Without it the helpers pass links
/// through and drop blobs, which is exactly what happened before this module.
pub fn set_ctx(ctx: &Context) {
    let _ = CTX.set(ctx.clone());
}

/// A file's bytes, small enough to live in a save file, as base64.
///
/// `data:` URIs are deliberately not used: egui's loaders do not read them, while
/// a `bytes://` address registered through [`uri_of`] works everywhere a URL does,
/// including animated GIFs and APNGs.
pub fn keep(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.is_empty() || bytes.len() > 4 * 1024 * 1024 {
        return None;
    }
    use base64::Engine;
    Some(base64::engine::general_purpose::STANDARD.encode(&bytes))
}

/// What a stored picture can be given to egui as, right now: a link, a
/// `bytes://` address, or a base64 blob from the save file. `None` when there is
/// nothing to show, or when a blob could not be decoded.
pub fn uri_of(stored: &str) -> Option<String> {
    let v = stored.trim();
    if v.is_empty() {
        return None;
    }
    if v.starts_with("http://") || v.starts_with("https://") || v.starts_with("bytes://") || v.starts_with("file://") {
        return Some(v.to_string());
    }
    // A `data:` URI is unwrapped here rather than by every caller.
    let blob = match v.strip_prefix("data:") {
        Some(rest) => rest.rsplit(',').next().unwrap_or(rest),
        None => v,
    };
    if blob.len() < 64 || !blob.chars().all(|c| c.is_ascii_alphanumeric() || "+/=".contains(c)) {
        return None;
    }
    let address = format!("bytes://stored-{:x}.img",hash(blob));
    let known = KNOWN.get_or_init(Default::default);
    let mut seen = known.lock().ok()?;
    if seen.contains(&address) {
        return Some(address);
    }
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD.decode(blob.as_bytes()).ok()?;
    if bytes.is_empty() {
        return None;
    }
    let ctx = CTX.get()?;
    ctx.include_bytes(address.clone(), std::sync::Arc::new(bytes));
    seen.insert(address.clone());
    Some(address)
}

/// The same, for a field that may be empty.
pub fn uri_of_opt(stored: &Option<String>) -> Option<String> {
    uri_of(stored.as_deref()?)
}

/// A cheap, stable hash of the blob's text, so the same picture always gets the
/// same address (and egui's texture cache holds one copy, not one per frame).
fn hash(s: &str) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for b in s.as_bytes() {
        h = (h ^ *b as u64).wrapping_mul(0x100000001b3);
    }
    h
}
