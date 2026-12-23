//! Local conversion through the system's FFmpeg.

use crate::library::Result;
use std::{
    fs::File,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Format {
    #[default]
    Mp3,
    Wav,
    Flac,
    M4a,
}

impl Format {
    pub const ALL: [Self; 4] = [Self::Mp3, Self::Wav, Self::Flac, Self::M4a];
    pub fn extension(self) -> &'static str {
        match self {
            Self::Mp3 => "mp3",
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::M4a => "m4a",
        }
    }
}

/// FFmpeg next to the executable (portable packages bundle it under
/// `ffmpeg/bin/` on Windows) or, failing that, one found on PATH.
#[cfg(not(target_os = "android"))]
fn ffmpeg_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for candidate in [
            dir.join("ffmpeg/bin/ffmpeg.exe"),
            dir.join("ffmpeg/bin/ffmpeg"),
            dir.join("ffmpeg.exe"),
            dir.join("ffmpeg"),
        ] {
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    PathBuf::from("ffmpeg")
}

#[cfg(target_os = "android")]
use crate::android::ffmpeg as ffmpeg_path;

fn run(source: &Path, target: &Path, format: Format) -> Result<()> {
    let codec = match format {
        Format::Mp3 => ["-c:a", "libmp3lame", "-q:a", "2"],
        Format::Wav => ["-c:a", "pcm_s24le", "-f", "wav"],
        Format::Flac => ["-c:a", "flac", "-f", "flac"],
        Format::M4a => ["-c:a", "aac", "-b:a", "256k"],
    };
    let mut command = Command::new(ffmpeg_path());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let result = command
        .args([
            "-hide_banner",
            "-nostdin",
            "-loglevel",
            "error",
            "-y",
            "-protocol_whitelist",
            "file,pipe",
            "-i",
        ])
        .arg(source.canonicalize()?)
        .args(["-map", "0:a:0"])
        .args(codec)
        .arg(target)
        .output()
        .map_err(|error| {
            if error.kind() == ErrorKind::NotFound {
                "Install FFmpeg to use this format".to_owned()
            } else {
                error.to_string()
            }
        })?;
    if result.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&result.stderr)
            .trim()
            .to_owned()
            .into())
    }
}

pub fn decode_to_wav(source: &Path) -> Result<File> {
    let temp = tempfile::Builder::new().suffix(".wav").tempfile()?;
    run(source, temp.path(), Format::Wav)?;
    Ok(File::open(temp.path())?)
}

pub fn convert(source: &Path, folder: &Path, format: Format) -> Result<()> {
    #[cfg(target_os = "android")]
    if folder.to_string_lossy().starts_with("content://") {
        let temporary = tempfile::tempdir()?;
        let output = convert_to_path(source, temporary.path(), format)?;
        return crate::android::export_folder(folder, &output);
    }
    convert_to_path(source, folder, format)?;
    Ok(())
}

fn convert_to_path(source: &Path, folder: &Path, format: Format) -> Result<PathBuf> {
    let stem = source
        .file_stem()
        .ok_or("Audio file has no name")?
        .to_string_lossy();
    let extension = format.extension();
    let suffix = format!(".{extension}");
    let mut temp = tempfile::Builder::new()
        .suffix(&suffix)
        .tempfile_in(folder)?;
    run(source, temp.path(), format)?;
    for attempt in 0..10_000 {
        let name = if attempt == 0 {
            format!("{stem}.{extension}")
        } else {
            format!("{stem} ({attempt}).{extension}")
        };
        let path = folder.join(name);
        match temp.persist_noclobber(&path) {
            Ok(_) => return Ok(path),
            Err(error) if error.error.kind() == ErrorKind::AlreadyExists => temp = error.file,
            Err(error) => return Err(error.into()),
        }
    }
    Err("Couldn't find a free name for the converted file".into())
}
