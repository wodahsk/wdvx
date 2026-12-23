//! wdvx's shared offline player.

mod analysis;
#[cfg(target_os = "android")]
mod android;
mod audio_converter;
mod charts;
mod control;
#[cfg(feature = "complete")]
mod equalizer;
mod file_dialog;
#[cfg(feature = "complete")]
mod file_open;
mod legacy;
mod library;
mod mpris;
mod playback;
mod preferences;
mod transition;
mod ui;

#[cfg(not(target_os = "android"))]
use std::path::PathBuf;

// Prefer the system mixer (PipeWire/PulseAudio) for ALSA playback:
// route the ALSA default PCM through PipeWire for this process when a
// bundled asoundrc-wdvx sits next to the executable (Debian fix; the
// pipewire-alsa package provides the plugin module). Must run before
// any audio device is opened.
#[cfg(target_os = "linux")]
fn configure_system_mixer() {
    if std::env::var_os("ALSA_CONFIG_PATH").is_some() {
        return;
    }
    let triplet = match std::env::consts::ARCH {
        "aarch64" => "aarch64-linux-gnu",
        "x86_64" => "x86_64-linux-gnu",
        _ => return,
    };
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = exe.parent() else {
        return;
    };
    let config = dir.join("asoundrc-wdvx");
    let plugins = dir.join("alsa-plugins");
    let plugin = "libasound_module_pcm_pipewire.so";
    let installed = PathBuf::from("/usr/lib")
        .join(triplet)
        .join("alsa-lib")
        .join(plugin);
    let active_pipewire = std::env::var_os("XDG_RUNTIME_DIR")
        .is_some_and(|dir| PathBuf::from(dir).join("pipewire-0").exists());
    if !config.is_file()
        || !active_pipewire
        || !(plugins.join(plugin).is_file() || installed.is_file())
    {
        return;
    }
    // SAFETY: called once at startup, before any threads are spawned.
    unsafe {
        std::env::set_var("ALSA_CONFIG_PATH", &config);
        if plugins.join(plugin).is_file() && std::env::var_os("ALSA_PLUGIN_DIR").is_none() {
            std::env::set_var("ALSA_PLUGIN_DIR", &plugins);
        }
    }
}

#[cfg(not(target_os = "android"))]
pub fn run_desktop() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(target_os = "linux")]
    configure_system_mixer();
    let mut files = Vec::new();
    for argument in std::env::args_os().skip(1) {
        if argument == "--version" {
            println!("wdvx-rust {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        if argument == "--help" {
            println!("Usage: wdvx-rust [AUDIO_FILE ...]");
            return Ok(());
        }
        files.push(PathBuf::from(argument));
    }
    let data = library::data_root();
    std::fs::create_dir_all(&data)?;
    let lock = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(data.join("instance.lock"))?;
    if let Err(error) = lock.try_lock() {
        #[cfg(feature = "complete")]
        if matches!(error, std::fs::TryLockError::WouldBlock) && !files.is_empty() {
            file_open::send(&data, &files).map_err(|error| error.to_string())?;
            return Ok(());
        }
        return Err(format!(
            "Couldn't lock {} (wdvx may already be running): {error}",
            data.display()
        )
        .into());
    }
    let icon = image::load_from_memory(include_bytes!("../assets/wdvx.png"))?.into_rgba8();
    let (width, height) = icon.dimensions();
    eframe::run_native(
        if cfg!(feature = "complete") {
            "wdvx"
        } else {
            "wdvx Lite"
        },
        eframe::NativeOptions {
            viewport: eframe::egui::ViewportBuilder::default()
                .with_inner_size(if cfg!(feature = "complete") {
                    [1440.0, 900.0]
                } else {
                    [1100.0, 720.0]
                })
                .with_min_inner_size(if cfg!(feature = "complete") {
                    [900.0, 640.0]
                } else {
                    [640.0, 420.0]
                })
                .with_icon(eframe::egui::IconData {
                    rgba: icon.into_raw(),
                    width,
                    height,
                })
                .with_decorations(!cfg!(feature = "complete")),
            ..Default::default()
        },
        Box::new(move |context| Ok(Box::new(ui::App::new(context, data, files)))),
    )?;
    Ok(())
}
