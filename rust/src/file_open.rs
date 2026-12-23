//! File associations hand new paths to the process that owns the local library.

#[cfg(any(not(target_os = "android"), test))]
use crate::library::{Result, is_audio_path};
#[cfg(any(not(target_os = "android"), test))]
use std::io::Write;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::Duration,
};

#[cfg(any(not(target_os = "android"), test))]
pub fn send(profile: &Path, arguments: &[PathBuf]) -> Result<()> {
    let paths: Vec<_> = arguments
        .iter()
        .take(256)
        .filter_map(|path| path.canonicalize().ok())
        .filter(|path| path.is_file() && is_audio_path(path) && path.to_str().is_some())
        .collect();
    if paths.is_empty() {
        return Err("No readable audio files selected".into());
    }
    let dir = profile.join("file-open");
    fs::create_dir_all(&dir)?;
    let mut pending = tempfile::NamedTempFile::new_in(&dir)?;
    pending.write_all(&serde_json::to_vec(&paths)?)?;
    pending.persist_noclobber(dir.join(format!("{:016x}.json", rand::random::<u64>())))?;
    Ok(())
}

pub fn take(profile: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(profile.join("file-open")) else {
        return Vec::new();
    };
    let mut pending: Vec<_> = entries
        .filter_map(std::result::Result::ok)
        .filter_map(|entry| {
            let metadata = entry.metadata().ok()?;
            if !entry.file_type().ok()?.is_file() || entry.path().extension()? != "json" {
                return None;
            }
            Some((metadata.modified().ok()?, entry.path()))
        })
        .collect();
    pending.sort();
    let mut paths = Vec::new();
    for (stamp, path) in pending.into_iter().take(16) {
        if stamp
            .elapsed()
            .is_ok_and(|age| age < Duration::from_secs(120))
            && let Ok(file) = fs::File::open(&path)
            && let Ok(request) = serde_json::from_reader::<_, Vec<PathBuf>>(file.take(1024 * 1024))
        {
            paths.extend(request.into_iter().take(256));
        }
        let _ = fs::remove_file(path);
    }
    paths
}

#[cfg(windows)]
pub fn register() -> Result<()> {
    use std::process::Command;

    fn value(key: &str, name: Option<&str>, data: &str) -> Result<()> {
        let mut args = vec!["add", key];
        if let Some(name) = name {
            args.extend(["/v", name]);
        } else {
            args.push("/ve");
        }
        args.extend(["/t", "REG_SZ", "/d", data, "/f"]);
        let result = Command::new("reg.exe").args(args).output()?;
        if !result.status.success() {
            return Err("Windows couldn't register wdvx for audio files".into());
        }
        Ok(())
    }

    let executable = std::env::current_exe()?;
    let shell = format!("\"{}\" \"%1\"", executable.display());
    let id = "wdvx.Audio";
    let class = format!("HKCU\\Software\\Classes\\{id}");
    let capabilities = "Software\\wdvx\\Capabilities";
    let key = format!("HKCU\\{capabilities}");
    value(&class, None, "wdvx audio")?;
    value(&format!("{class}\\shell\\open\\command"), None, &shell)?;
    value(&key, Some("ApplicationName"), "wdvx")?;
    value(
        &key,
        Some("ApplicationDescription"),
        "Play your local music with wdvx.",
    )?;
    for extension in [
        "aac", "aiff", "flac", "m4a", "mp3", "ogg", "opus", "wav", "webm", "wma",
    ] {
        value(
            &format!("{key}\\FileAssociations"),
            Some(&format!(".{extension}")),
            id,
        )?;
        value(
            &format!("HKCU\\Software\\Classes\\.{extension}\\OpenWithProgids"),
            Some(id),
            "",
        )?;
    }
    value(
        "HKCU\\Software\\RegisteredApplications",
        Some("wdvx"),
        capabilities,
    )?;
    Command::new("explorer.exe")
        .arg("ms-settings:defaultapps?registeredAppUser=wdvx")
        .spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_queued_once_for_the_running_instance() -> Result<()> {
        let root = tempfile::tempdir()?;
        let song = root.path().join("A song.flac");
        fs::write(&song, b"fixture")?;
        let profile = root.path().join("profile");
        send(&profile, std::slice::from_ref(&song))?;
        assert_eq!(take(&profile), [song.canonicalize()?]);
        assert!(take(&profile).is_empty());
        Ok(())
    }
}
