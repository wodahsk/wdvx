//! Native decoding, system-default audio output and the two upcoming queues.

use crate::library::Result;
use rand::seq::SliceRandom;
use rodio::{
    Decoder, DeviceSinkBuilder, MixerDeviceSink, Player as Sink, Source,
    cpal::{default_host, traits::HostTrait},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::Duration,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

impl Repeat {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Queue {
    pub current: Option<PathBuf>,
    pub manual: VecDeque<PathBuf>,
    pub automatic: VecDeque<PathBuf>,
    pub past: Vec<PathBuf>,
    context: Vec<PathBuf>,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub position_ms: u64,
}

impl Queue {
    pub fn start(
        &mut self,
        mut context: Vec<PathBuf>,
        index: usize,
        shuffle: bool,
    ) -> Option<PathBuf> {
        let track = context.get(index)?.clone();
        self.shuffle = shuffle;
        self.context.clone_from(&context);
        self.past.clear();
        if self.shuffle {
            context.remove(index);
            context.shuffle(&mut rand::thread_rng());
            self.automatic = context.into();
        } else {
            self.past.extend(context.drain(..index));
            context.remove(0);
            self.automatic = context.into();
        }
        self.current = Some(track.clone());
        Some(track)
    }

    pub fn advance(&mut self, natural_end: bool) -> Option<PathBuf> {
        if natural_end && self.repeat == Repeat::One {
            return self.current.clone();
        }
        let next = self
            .manual
            .pop_front()
            .or_else(|| self.automatic.pop_front())
            .or_else(|| {
                if self.repeat != Repeat::All || self.context.is_empty() {
                    return None;
                }
                self.automatic.extend(self.context.iter().cloned());
                if self.shuffle {
                    self.automatic
                        .make_contiguous()
                        .shuffle(&mut rand::thread_rng());
                }
                self.automatic.pop_front()
            })?;
        self.select(next)
    }

    pub fn jump(&mut self, manual: bool, index: usize) -> Option<PathBuf> {
        let next = if manual {
            self.manual.remove(index)
        } else {
            self.automatic.remove(index)
        }?;
        self.select(next)
    }

    fn select(&mut self, track: PathBuf) -> Option<PathBuf> {
        if let Some(previous) = self.current.replace(track.clone()) {
            self.past.push(previous);
        }
        Some(track)
    }

    pub fn previous(&mut self) -> Option<PathBuf> {
        let track = self.past.pop()?;
        if let Some(previous) = self.current.replace(track.clone()) {
            self.manual.push_front(previous);
        }
        Some(track)
    }

    pub fn toggle_shuffle(&mut self) {
        self.shuffle = !self.shuffle;
        if self.shuffle {
            self.automatic
                .make_contiguous()
                .shuffle(&mut rand::thread_rng());
        } else {
            self.automatic
                .make_contiguous()
                .sort_by_cached_key(|track| {
                    self.context
                        .iter()
                        .position(|original| original == track)
                        .unwrap_or(usize::MAX)
                });
        }
    }

    pub fn clear_upcoming(&mut self) {
        self.manual.clear();
        self.automatic.clear();
        self.context.clear();
    }
}

type Decoded = Decoder<BufReader<File>>;

#[derive(Default)]
pub struct Player {
    sink: Option<Sink>,
    stream: Option<MixerDeviceSink>,
    decoding: Option<Receiver<Result<Decoded>>>,
    pub duration: Option<Duration>,
}

impl Player {
    pub fn play(&mut self, path: &Path, volume: f32, duration_ms: u64) -> Result<bool> {
        self.stop();
        self.duration = (duration_ms > 0).then(|| Duration::from_millis(duration_ms));
        let file = File::open(path)?;
        match Decoder::try_from(file) {
            Ok(source) => {
                self.start(source, volume)?;
                Ok(true)
            }
            Err(_) => {
                // FFmpeg is only needed for formats without a decoder in Symphonia, such as Opus.
                let (sender, receiver) = mpsc::channel();
                let path = path.to_path_buf();
                std::thread::spawn(move || {
                    let _ = sender.send(
                        crate::audio_converter::decode_to_wav(&path)
                            .and_then(|file| Ok(Decoder::try_from(file)?)),
                    );
                });
                self.decoding = Some(receiver);
                Ok(false)
            }
        }
    }

    fn start(&mut self, source: Decoded, volume: f32) -> Result<()> {
        let stream = match &mut self.stream {
            Some(stream) => stream,
            slot @ None => {
                let device = default_host()
                    .default_output_device()
                    .ok_or("No default audio output was found")?;
                let mut stream = DeviceSinkBuilder::from_device(device)?.open_stream()?;
                stream.log_on_drop(false);
                slot.insert(stream)
            }
        };
        let sink = Sink::connect_new(stream.mixer());
        self.duration = source.total_duration().or(self.duration);
        sink.set_volume(volume);
        sink.append(source);
        self.sink = Some(sink);
        Ok(())
    }

    pub fn finish_loading(&mut self, volume: f32) -> Result<bool> {
        let Some(receiver) = &self.decoding else {
            return Ok(false);
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return Ok(false),
            Err(TryRecvError::Disconnected) => Err("The audio decoder stopped".into()),
        };
        self.decoding = None;
        self.start(result?, volume)?;
        Ok(true)
    }

    pub fn loading(&self) -> bool {
        self.decoding.is_some()
    }
    pub fn loaded(&self) -> bool {
        self.sink.is_some()
    }
    pub fn playing(&self) -> bool {
        self.sink
            .as_ref()
            .is_some_and(|sink| !sink.is_paused() && !sink.empty())
    }
    pub fn ended(&self) -> bool {
        self.sink.as_ref().is_some_and(Sink::empty)
    }
    pub fn position(&self) -> Duration {
        self.sink.as_ref().map(Sink::get_pos).unwrap_or_default()
    }

    pub fn pause(&self, paused: bool) {
        if let Some(sink) = &self.sink {
            if paused {
                sink.pause();
            } else {
                sink.play();
            }
        }
    }

    pub fn seek(&self, position: Duration) -> Result<()> {
        if let Some(sink) = &self.sink {
            sink.try_seek(
                self.duration
                    .map_or(position, |duration| position.min(duration)),
            )
            .map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    pub fn volume(&self, volume: f32) {
        if let Some(sink) = &self.sink {
            sink.set_volume(volume);
        }
    }

    pub fn stop(&mut self) {
        self.decoding = None;
        self.sink = None;
        self.duration = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn native_decoder_does_not_truncate_quiet_24_bit_samples() -> Result<()> {
        let mut file = tempfile::tempfile()?;
        file.write_all(b"RIFF\x30\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x44\xac\0\0\xcc\x04\x02\0\x03\0\x18\0data\x0c\0\0\0")?;
        for sample in [1_i32, -1, 4_096, 4_194_304] {
            file.write_all(&sample.to_le_bytes()[..3])?;
        }
        use std::io::Seek;
        file.rewind()?;
        let samples: Vec<_> = Decoder::try_from(file)?.collect();
        assert_eq!(samples.len(), 4);
        assert!(samples[0] > 0.0 && samples[0] <= 1.0 / 8_388_608.0);
        assert!(samples[1] < 0.0);
        assert_eq!(samples[3], 0.5);
        Ok(())
    }

    #[test]
    fn manually_queued_albums_and_playlists_keep_order_ahead_of_context() {
        let mut queue = Queue::default();
        queue.start(["intro", "outro"].map(PathBuf::from).into(), 0, true);
        queue
            .manual
            .extend(["one", "two", "two", "three"].map(PathBuf::from));
        for title in ["one", "two", "two", "three", "outro"] {
            assert_eq!(queue.advance(true), Some(PathBuf::from(title)));
        }
        assert_eq!(queue.advance(true), None);
    }
}
