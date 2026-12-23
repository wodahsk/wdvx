#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(not(target_os = "android"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    wdvx_rust::run_desktop()
}

#[cfg(target_os = "android")]
fn main() {}
