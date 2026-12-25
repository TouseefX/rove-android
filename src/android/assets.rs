//! Data files shipped inside the APK (`assets/`, listed under `assets:` in
//! crates/rustudio-android/manifest.yaml). The desktop build finds
//! `api-dump.json` next to its executable (`paths::resource`); here it is
//! copied out of the APK into the app's files folder, and `paths::resource`
//! looks there.
//!
//! **Why this verifies content instead of trusting a version stamp.** This
//! used to unpack only when the `.apk-version` stamp differed from
//! `CARGO_PKG_VERSION`. That is wrong for an in-place APK update: Android
//! keeps `/data/data/<package>/files` across an update, the stamp still reads
//! `0.5.2` and the new APK is also `0.5.2`, so `unpack` returned early and the
//! **old** `api-dump.json` stayed in place. The dump is SHA-256 pinned by
//! `security::load_rules_from`, which fails *closed* on a mismatch, so every
//! LocalScript was refused — no `PlayerScriptsLoader`, therefore no
//! `PlayerModule`, therefore no `CameraModule`/`ControlModule`: the place
//! rendered, the CoreGui opened and closed, and the camera could not be moved
//! at all. Uninstalling (or clearing app data) wiped the files dir, the dump
//! was copied fresh, and the app worked — which is exactly the reported
//! difference between "updated the APK" and "reinstalled it".
//!
//! So the stamp is no longer trusted. Each file's bytes are read out of the APK
//! and compared by SHA-256 with the copy on disk; a missing or different file
//! is written again. One asset read plus one hash per file per start — tens of
//! milliseconds for the 8 MB dump, against a startup that already spends over a
//! hundred installing CoreScripts — and it closes the whole class of bugs: an
//! updated APK, a same-version rebuild, a truncated copy, and a stale file left
//! behind by any earlier build all heal on the next start.

use std::io::Read;
use std::path::Path;

use super::AndroidApp;

/// The files to unpack, by their name in `assets/`.
const FILES: &[&str] = &["api-dump.json"];

/// The stamp kept beside the unpacked files. It is now informational only —
/// the decision to re-copy is made by comparing content hashes, never by this
/// string — but it is still written, so a log or a bug report can say which
/// build last wrote the files.
const STAMP_NAME: &str = ".apk-version";

/// Unpacks [`FILES`] into [`super::resource_dir`] whenever the copy on disk is
/// missing or does not match the APK's own bytes.
pub fn unpack(app: &AndroidApp) -> Result<(), String> {
    let dir = super::resource_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let manager = app.asset_manager();
    let mut rewritten = 0usize;
    for name in FILES {
        let want = read_asset(&manager, name)?;
        let want_hash = rustudio_core::studio_target::sha256_hex(&want);
        let target = dir.join(name);
        let have_hash = std::fs::read(&target).ok().map(|b| rustudio_core::studio_target::sha256_hex(&b));
        if have_hash.as_deref() == Some(want_hash.as_str()) {
            log::info!("assets: {name} is current ({} bytes, sha256 {want_hash})", want.len());
            continue;
        }
        match &have_hash {
            None => log::warn!(
                "assets: {name} is missing from {} — unpacking it from the APK",
                dir.display()
            ),
            Some(got) => log::warn!(
                "assets: {name} on disk is not this APK's copy — unpacking it again (on disk sha256 {got}, in the APK sha256 {want_hash})"
            ),
        }
        write_atomically(&target, &want)?;
        log::info!("assets: unpacked {name} ({} bytes, sha256 {want_hash})", want.len());
        rewritten += 1;
    }
    // Informational only; see the module comment.
    let stamp = dir.join(STAMP_NAME);
    let _ = write_atomically(&stamp, env!("CARGO_PKG_VERSION").as_bytes());
    if rewritten > 0 {
        log::info!("assets: {rewritten} file(s) refreshed from this APK");
    }
    Ok(())
}

/// Reads one file out of the APK's `assets/`.
fn read_asset(manager: &ndk::asset::AssetManager, name: &str) -> Result<Vec<u8>, String> {
    let cname = std::ffi::CString::new(name).map_err(|e| e.to_string())?;
    let mut asset = manager
        .open(&cname)
        .ok_or_else(|| format!("assets/{name} is not in the APK"))?;
    let mut bytes = Vec::with_capacity(asset.length());
    asset.read_to_end(&mut bytes).map_err(|e| format!("assets/{name}: {e}"))?;
    Ok(bytes)
}

/// Writes through a temporary file, so a kill mid-copy leaves either the
/// old file or the new one.
fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}
