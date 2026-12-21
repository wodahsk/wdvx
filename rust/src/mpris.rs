//! Opt-in local media controls: MPRIS on Linux and SMTC on Windows.

#[cfg(any(target_os = "linux", windows))]
mod imp {
    use crate::library::Track;
    use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
    use souvlaki::{
        MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition,
        PlatformConfig,
    };
    use std::{
        sync::mpsc::{self, Receiver},
        time::Duration,
    };

    pub struct Session {
        controls: MediaControls,
        events: Receiver<MediaControlEvent>,
    }

    impl Session {
        pub fn open(context: eframe::egui::Context, window: Option<isize>) -> Result<Self, String> {
            let (send, events) = mpsc::channel();
            let mut controls = MediaControls::new(PlatformConfig {
                display_name: "wdvx",
                dbus_name: "wdvx",
                hwnd: window.map(|handle| handle as *mut std::ffi::c_void),
            })
            .map_err(|error| format!("Couldn't create media controls: {error:?}"))?;
            controls
                .attach(move |event| {
                    let _ = send.send(event);
                    context.request_repaint();
                })
                .map_err(|error| {
                    format!("Couldn't connect to the desktop media session: {error:?}")
                })?;
            Ok(Self { controls, events })
        }

        pub fn event(&self) -> Option<MediaControlEvent> {
            self.events.try_recv().ok()
        }

        pub fn track(&mut self, track: Option<&Track>, duration: Option<Duration>) {
            let Some(track) = track else {
                let _ = self.controls.set_metadata(MediaMetadata::default());
                return;
            };
            const FILE_ESCAPE: &AsciiSet =
                &CONTROLS.add(b' ').add(b'%').add(b'#').add(b'?').add(b'"');
            let artist = track.artists.join(", ");
            let cover = track.artwork.as_ref().map(|path| {
                let path = path.to_string_lossy().replace('\\', "/");
                let slash = if path.starts_with('/') { "" } else { "/" };
                format!("file://{slash}{}", utf8_percent_encode(&path, FILE_ESCAPE))
            });
            let _ = self.controls.set_metadata(MediaMetadata {
                title: Some(&track.title),
                artist: (!artist.is_empty()).then_some(&artist),
                album: (!track.album.is_empty()).then_some(&track.album),
                cover_url: cover.as_deref(),
                duration,
            });
        }

        pub fn status(&mut self, status: Option<bool>, position: Duration) {
            let progress = Some(MediaPosition(position));
            let _ = self.controls.set_playback(match status {
                Some(true) => MediaPlayback::Playing { progress },
                Some(false) => MediaPlayback::Paused { progress },
                None => MediaPlayback::Stopped,
            });
        }

        pub fn volume(&mut self, volume: f32) {
            #[cfg(target_os = "linux")]
            let _ = self.controls.set_volume(f64::from(volume));
            #[cfg(windows)]
            let _ = volume;
        }
    }
}

#[cfg(any(target_os = "linux", windows))]
pub use imp::Session;

/// Non-Linux stub: desktop media-session sharing (MPRIS on Linux,
/// SMTC on Windows) is not wired up yet, so opening a session fails
/// gracefully and playback itself is unaffected.
#[cfg(not(any(target_os = "linux", windows)))]
pub struct Session;

#[cfg(not(any(target_os = "linux", windows)))]
impl Session {
    pub fn open(_context: eframe::egui::Context, _window: Option<isize>) -> Result<Self, String> {
        Err("Desktop media session sharing is not available on this platform yet".into())
    }

    pub fn event(&self) -> Option<souvlaki::MediaControlEvent> {
        None
    }

    pub fn track(
        &mut self,
        _track: Option<&crate::library::Track>,
        _duration: Option<std::time::Duration>,
    ) {
    }

    pub fn status(&mut self, _status: Option<bool>, _position: std::time::Duration) {}

    pub fn volume(&mut self, _volume: f32) {}
}
