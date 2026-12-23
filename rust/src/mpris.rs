//! Local media controls: MPRIS, SMTC, and Android's media session.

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

#[cfg(target_os = "android")]
mod android {
    use crate::{android, library::Track};
    use jni::objects::JValue;
    use souvlaki::{MediaControlEvent, MediaPosition};
    use std::time::Duration;

    pub struct Session;

    fn enabled(value: bool) -> crate::library::Result<()> {
        android::activity(|env, activity| {
            env.call_method(
                activity,
                "enableMedia",
                "(Z)V",
                &[JValue::Bool(value.into())],
            )?;
            Ok(())
        })
    }

    impl Session {
        pub fn open(_: eframe::egui::Context, _: Option<isize>) -> Result<Self, String> {
            enabled(true)
                .map(|()| Self)
                .map_err(|error| error.to_string())
        }

        pub fn event(&self) -> Option<MediaControlEvent> {
            let command = android::activity(|env, activity| {
                env.call_method(activity, "nextMediaCommand", "()J", &[])?
                    .j()
            })
            .ok()?;
            Some(match command {
                1 => MediaControlEvent::Play,
                2 => MediaControlEvent::Pause,
                3 => MediaControlEvent::Next,
                4 => MediaControlEvent::Previous,
                5 => MediaControlEvent::Stop,
                1_000_000.. => MediaControlEvent::SetPosition(MediaPosition(
                    Duration::from_millis((command - 1_000_000) as u64),
                )),
                _ => return None,
            })
        }

        pub fn track(&mut self, track: Option<&Track>, duration: Option<Duration>) {
            if let Err(error) = android::activity(|env, activity| {
                let title = env.new_string(track.map_or("", |track| &track.title))?;
                let artist = env
                    .new_string(track.map_or_else(String::new, |track| track.artists.join(", ")))?;
                let album = env.new_string(track.map_or("", |track| &track.album))?;
                let artwork = env.new_string(
                    track
                        .and_then(|track| track.artwork.as_deref())
                        .map(|path| path.to_string_lossy())
                        .unwrap_or_default(),
                )?;
                env.call_method(
                    activity,
                    "mediaTrack",
                    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;J)V",
                    &[
                        JValue::Object(&title),
                        JValue::Object(&artist),
                        JValue::Object(&album),
                        JValue::Object(&artwork),
                        JValue::Long(duration.unwrap_or_default().as_millis() as i64),
                    ],
                )?;
                Ok(())
            }) {
                android::report(error);
            }
        }

        pub fn status(&mut self, status: Option<bool>, position: Duration) {
            if let Err(error) = android::activity(|env, activity| {
                env.call_method(
                    activity,
                    "mediaStatus",
                    "(IJ)V",
                    &[
                        JValue::Int(status.map(i32::from).unwrap_or(-1)),
                        JValue::Long(position.as_millis() as i64),
                    ],
                )?;
                Ok(())
            }) {
                android::report(error);
            }
        }

        pub fn volume(&mut self, _: f32) {}
    }

    impl Drop for Session {
        fn drop(&mut self) {
            let _ = enabled(false);
        }
    }
}

#[cfg(target_os = "android")]
pub use android::Session;

/// Non-Linux stub: desktop media-session sharing (MPRIS on Linux,
/// SMTC on Windows) is not wired up yet, so opening a session fails
/// gracefully and playback itself is unaffected.
#[cfg(not(any(target_os = "linux", target_os = "android", windows)))]
pub struct Session;

#[cfg(not(any(target_os = "linux", target_os = "android", windows)))]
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
