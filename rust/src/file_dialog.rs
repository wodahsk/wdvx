//! Desktop paths and Android's user-selected documents share the same import flows.

use crate::library::Result;
#[cfg(feature = "complete")]
use std::path::Path;
use std::path::PathBuf;

pub const AUDIO: &[&str] = &[
    "mp3", "flac", "wav", "ogg", "m4a", "opus", "aac", "webm", "aiff", "wma",
];

pub fn files(label: &str, extensions: &[&str], multiple: bool) -> Result<Option<Vec<PathBuf>>> {
    #[cfg(not(target_os = "android"))]
    {
        let mut dialog = rfd::FileDialog::new();
        if !extensions.is_empty() {
            dialog = dialog.add_filter(label, extensions);
        }
        Ok(if multiple {
            dialog.pick_files()
        } else {
            dialog.pick_file().map(|file| vec![file])
        })
    }
    #[cfg(target_os = "android")]
    {
        let _ = label;
        crate::android::choose(i32::from(multiple), extensions, None)
    }
}

pub fn file(label: &str, extensions: &[&str]) -> Result<Option<PathBuf>> {
    Ok(files(label, extensions, false)?.and_then(|mut paths| paths.pop()))
}

pub fn music_folders() -> Result<Option<Vec<PathBuf>>> {
    #[cfg(not(target_os = "android"))]
    return Ok(rfd::FileDialog::new().pick_folders());
    #[cfg(target_os = "android")]
    return crate::android::choose(2, AUDIO, None);
}

#[cfg(any(feature = "complete", target_os = "android"))]
pub fn output_folder() -> Result<Option<PathBuf>> {
    #[cfg(not(target_os = "android"))]
    return Ok(rfd::FileDialog::new().pick_folder());
    #[cfg(target_os = "android")]
    return Ok(crate::android::choose(3, &[], None)?.and_then(|mut paths| paths.pop()));
}

#[cfg(feature = "complete")]
pub fn save(
    name: &str,
    label: &str,
    extensions: &[&str],
    write: impl FnOnce(&Path) -> Result<()>,
) -> Result<bool> {
    #[cfg(not(target_os = "android"))]
    {
        let Some(path) = rfd::FileDialog::new()
            .add_filter(label, extensions)
            .set_file_name(name)
            .save_file()
        else {
            return Ok(false);
        };
        write(&path)?;
        Ok(true)
    }
    #[cfg(target_os = "android")]
    {
        let _ = label;
        let dir = tempfile::tempdir()?;
        let source = dir.path().join(name);
        write(&source)?;
        Ok(crate::android::choose(4, extensions, Some(&source))?.is_some())
    }
}
