//! File choosing that works on both desktop (native dialogs) and iPad
//! (the app's Documents folder, which shows up in the Files app).

use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PickFor {
    Open,
    ImportLayer,
}

/// Where a file named `default_name` should be saved. On desktop a save
/// dialog is shown; on iPad the file goes straight into Documents.
#[cfg(not(target_os = "ios"))]
pub fn save_path(filter_name: &str, exts: &[&str], default_name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().add_filter(filter_name, exts).set_file_name(default_name).save_file()
}

#[cfg(target_os = "ios")]
pub fn save_path(_filter_name: &str, _exts: &[&str], default_name: &str) -> Option<PathBuf> {
    let dir = documents_dir();
    let _ = std::fs::create_dir_all(&dir);
    let p = std::path::Path::new(default_name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("painting");
    let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("png");
    let mut path = dir.join(default_name);
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{stem} {n}.{ext}"));
        n += 1;
    }
    Some(path)
}

/// Desktop: native open dialog.
#[cfg(not(target_os = "ios"))]
pub fn pick_file(exts: &[&str]) -> Option<PathBuf> {
    rfd::FileDialog::new().add_filter("Supported files", exts).pick_file()
}

/// The app's Documents folder (visible in Files → On My iPad → Free Paint Studio).
pub fn documents_dir() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    if cfg!(target_os = "ios") {
        home.join("Documents")
    } else {
        home
    }
}

/// Files in Documents with one of the given extensions, newest first.
pub fn list_documents(exts: &[&str]) -> Vec<PathBuf> {
    let mut out: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(documents_dir()) {
        for e in rd.flatten() {
            let p = e.path();
            let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
            if p.is_file() && exts.contains(&ext.as_str()) {
                let t = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                out.push((t, p));
            }
        }
    }
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out.into_iter().map(|(_, p)| p).collect()
}
