//! wdvx desktop for Linux.

mod analysis;
mod audio_converter;
mod charts;
mod control;
mod legacy;
mod library;
mod mpris;
mod playback;
mod transition;
mod ui;

use std::path::PathBuf;

// Prefer the system mixer (PipeWire/PulseAudio) for ALSA playback:
// route the ALSA default PCM through PipeWire for this process when a
// bundled asoundrc-wdvx sits next to the executable (Debian fix; the
// pipewire-alsa package provides the plugin module). Must run before
// any audio device is opened.
fn configure_system_mixer() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = exe.parent() else {
        return;
    };
    let config = dir.join("asoundrc-wdvx");
    if !config.is_file() {
        return;
    }
    // SAFETY: called once at startup, before any threads are spawned.
    unsafe {
        if std::env::var_os("ALSA_CONFIG_PATH").is_none() {
            std::env::set_var(
                "ALSA_CONFIG_PATH",
                format!("/usr/share/alsa/alsa.conf:{}", config.display()),
            );
        }
        let plugins = dir.join("alsa-plugins");
        if plugins.is_dir() && std::env::var_os("ALSA_PLUGIN_DIR").is_none() {
            std::env::set_var("ALSA_PLUGIN_DIR", &plugins);
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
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
    lock.try_lock().map_err(|error| {
        format!(
            "Couldn't lock {} (wdvx may already be running): {error}",
            data.display()
        )
    })?;
    eframe::run_native(
        "wdvx",
        eframe::NativeOptions {
            viewport: eframe::egui::ViewportBuilder::default()
                .with_inner_size([1100.0, 720.0])
                .with_min_inner_size([640.0, 420.0]),
            ..Default::default()
        },
        Box::new(move |context| Ok(Box::new(ui::App::new(context, data, files)))),
    )?;
    Ok(())
}
