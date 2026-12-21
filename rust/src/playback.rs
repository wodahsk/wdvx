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
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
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
    pub fn retain(&mut self, keep: impl Fn(&Path) -> bool) {
        self.manual.retain(|path| keep(path));
        self.automatic.retain(|path| keep(path));
        self.past.retain(|path| keep(path));
        self.context.retain(|path| keep(path));
        if self.current.as_deref().is_some_and(|path| !keep(path)) {
            self.current = None;
            self.position_ms = 0;
        }
    }

    pub fn remember_context(&mut self) {
        self.context = self
            .past
            .iter()
            .chain(self.current.iter())
            .chain(self.automatic.iter())
            .cloned()
            .collect();
    }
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

    /// The track `advance` would select next, without consuming it.
    pub fn peek_next(&self, natural_end: bool) -> Option<PathBuf> {
        if natural_end && self.repeat == Repeat::One {
            return self.current.clone();
        }
        if let Some(track) = self.manual.front() {
            return Some(track.clone());
        }
        if let Some(track) = self.automatic.front() {
            return Some(track.clone());
        }
        if self.repeat == Repeat::All && !self.shuffle {
            return self.context.first().cloned();
        }
        None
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

struct FadingOut {
    sink: Sink,
    elapsed: Duration,
    total: Duration,
    start_volume: f32,
}

struct FadeIn {
    elapsed: Duration,
    total: Duration,
    rate: f32,
}

/// A track already appended to the current sink for gapless playback:
/// it becomes audible when the outgoing source ends. Durations are of
/// the outgoing (`from`) and incoming (`into`) tracks.
pub struct Queued {
    pub path: PathBuf,
    pub into: Duration,
    started: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
}

impl Queued {
    pub fn started(&self) -> bool {
        self.started.load(Ordering::Acquire)
    }
}

struct Upcoming<S> {
    source: S,
    started: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
    first: bool,
}

impl<S: Source> Iterator for Upcoming<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.cancelled.load(Ordering::Relaxed) {
            return None;
        }
        let sample = self.source.next()?;
        if self.first {
            self.first = false;
            self.started.store(true, Ordering::Release);
        }
        Some(sample)
    }
}

impl<S: Source> Source for Upcoming<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.source.current_span_len()
    }
    fn channels(&self) -> rodio::ChannelCount {
        self.source.channels()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        self.source.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.source.total_duration()
    }
    fn try_seek(&mut self, pos: Duration) -> std::result::Result<(), rodio::source::SeekError> {
        self.source.try_seek(pos)
    }
}

/// Equal-power crossfade gains, matching the Java desktop envelope.
pub fn incoming_gain(progress: f32) -> f32 {
    (progress.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2).sin()
}

pub fn outgoing_gain(progress: f32) -> f32 {
    (progress.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2).cos()
}

#[derive(Default)]
pub struct Player {
    sink: Option<Sink>,
    stream: Option<MixerDeviceSink>,
    decoding: Option<Receiver<Result<Decoded>>>,
    fading: Option<FadingOut>,
    fade_in: Option<FadeIn>,
    pending_fade: Option<(Duration, f32)>,
    pending_position: Duration,
    position_offset: Duration,
    preloaded: Option<(PathBuf, Receiver<Result<Decoded>>)>,
    queued: Option<Queued>,
    base_volume: f32,
    #[cfg(feature = "complete")]
    equalizer: std::sync::Arc<crate::equalizer::LiveEq>,
    pub duration: Option<Duration>,
}

fn prepare_decoder(path: &Path) -> Result<Decoded> {
    let file = File::open(path)?;
    match Decoder::try_from(file) {
        Ok(decoder) => Ok(decoder),
        Err(_) => {
            let wav = crate::audio_converter::decode_to_wav(path)?;
            Ok(Decoder::try_from(wav)?)
        }
    }
}

impl Player {
    pub fn play(
        &mut self,
        path: &Path,
        volume: f32,
        duration_ms: u64,
        position: Duration,
    ) -> Result<bool> {
        self.stop();
        self.duration = (duration_ms > 0).then(|| Duration::from_millis(duration_ms));
        let file = File::open(path)?;
        match Decoder::try_from(file) {
            Ok(source) => {
                self.start(source, volume, position)?;
                Ok(true)
            }
            Err(_) => {
                // FFmpeg is only needed for formats without a decoder in Symphonia, such as Opus.
                let (sender, receiver) = mpsc::channel();
                let owned = path.to_path_buf();
                std::thread::spawn(move || {
                    let _ = sender.send(prepare_decoder(&owned));
                });
                self.decoding = Some(receiver);
                self.pending_position = position;
                Ok(false)
            }
        }
    }

    fn start(&mut self, mut source: Decoded, volume: f32, position: Duration) -> Result<()> {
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
        let position = self
            .duration
            .map_or(position, |length| position.min(length));
        self.position_offset = if !position.is_zero() && source.try_seek(position).is_ok() {
            position
        } else {
            Duration::ZERO
        };
        self.base_volume = volume;
        sink.set_volume(if self.fade_in.is_some() { 0.0 } else { volume });
        if let Some(fade) = &self.fade_in {
            sink.set_speed(fade.rate);
        }
        self.append(&sink, source);
        self.sink = Some(sink);
        Ok(())
    }

    fn append(&self, sink: &Sink, source: impl Source + Send + 'static) {
        #[cfg(feature = "complete")]
        sink.append(crate::equalizer::Filtered::new(
            source,
            self.equalizer.clone(),
        ));
        #[cfg(not(feature = "complete"))]
        sink.append(source);
    }

    #[cfg(feature = "complete")]
    pub fn set_equalizer(&self, profile: &crate::preferences::Equalizer) {
        self.equalizer.set(profile);
    }

    fn begin_fade(&mut self, fade: Duration, rate: f32) {
        if fade.is_zero() || self.sink.is_none() {
            return;
        }
        if let Some(old) = self.sink.take() {
            self.fading = Some(FadingOut {
                sink: old,
                elapsed: Duration::ZERO,
                total: fade,
                start_volume: self.base_volume,
            });
        }
        self.fade_in = Some(FadeIn {
            elapsed: Duration::ZERO,
            total: fade,
            rate,
        });
    }

    /// Start decoding `path` in the background so a later crossfade to
    /// it does not block the UI thread (or leave an audible gap) while
    /// the format is being probed/decoded.
    pub fn ensure_preload(&mut self, path: &Path) {
        if self.decoding.is_some() {
            return;
        }
        if self
            .preloaded
            .as_ref()
            .is_some_and(|(preloaded, _)| preloaded == path)
        {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        let owned = path.to_path_buf();
        std::thread::spawn(move || {
            let _ = sender.send(prepare_decoder(&owned));
        });
        self.preloaded = Some((path.to_path_buf(), receiver));
    }

    /// Cue the next track without seeking the sink, which would cancel the fade.
    pub fn play_crossfade(
        &mut self,
        path: &Path,
        volume: f32,
        duration_ms: u64,
        fade: Duration,
        cue: Duration,
        rate: f32,
    ) -> Result<bool> {
        let has_current = self.sink.is_some();
        self.duration = (duration_ms > 0).then(|| Duration::from_millis(duration_ms));
        if self
            .preloaded
            .as_ref()
            .is_some_and(|(preloaded, _)| preloaded == path)
        {
            let (_, receiver) = self.preloaded.take().unwrap();
            match receiver.try_recv() {
                Ok(Ok(source)) => {
                    if has_current {
                        self.begin_fade(fade, rate);
                    }
                    self.start(source, volume, cue)?;
                    return Ok(true);
                }
                Ok(Err(error)) => return Err(error),
                Err(TryRecvError::Empty) => {
                    self.decoding = Some(receiver);
                    self.pending_position = cue;
                    if has_current && !fade.is_zero() {
                        self.pending_fade = Some((fade, rate));
                    }
                    return Ok(false);
                }
                Err(TryRecvError::Disconnected) => {
                    return Err("The audio decoder stopped".into());
                }
            }
        }
        let file = File::open(path)?;
        match Decoder::try_from(file) {
            Ok(source) => {
                if has_current {
                    self.begin_fade(fade, rate);
                }
                self.start(source, volume, cue)?;
                Ok(true)
            }
            Err(_) => {
                let (sender, receiver) = mpsc::channel();
                let owned = path.to_path_buf();
                std::thread::spawn(move || {
                    let _ = sender.send(prepare_decoder(&owned));
                });
                self.decoding = Some(receiver);
                self.pending_position = cue;
                if has_current && !fade.is_zero() {
                    self.pending_fade = Some((fade, rate));
                }
                Ok(false)
            }
        }
    }

    /// Advance active crossfade envelopes by `dt` of playing time.
    pub fn tick(&mut self, dt: Duration) {
        let playing = self
            .sink
            .as_ref()
            .is_some_and(|sink| !sink.is_paused() && !sink.empty());
        if !playing || dt.is_zero() {
            return;
        }
        let base_volume = self.base_volume;
        let mut finish_fade_in = false;
        if let Some(fade_in) = &mut self.fade_in {
            fade_in.elapsed += dt;
            let progress =
                (fade_in.elapsed.as_secs_f32() / fade_in.total.as_secs_f32()).clamp(0.0, 1.0);
            if let Some(sink) = &self.sink {
                sink.set_volume(base_volume * incoming_gain(progress));
            }
            finish_fade_in = progress >= 1.0;
        }
        if finish_fade_in {
            self.fade_in = None;
            if let Some(sink) = &self.sink {
                sink.set_volume(base_volume);
                sink.set_speed(1.0);
            }
        }
        let finish_fading = if let Some(outgoing) = self.fading.as_mut() {
            outgoing.elapsed += dt;
            let progress =
                (outgoing.elapsed.as_secs_f32() / outgoing.total.as_secs_f32()).clamp(0.0, 1.0);
            outgoing
                .sink
                .set_volume(outgoing.start_volume * outgoing_gain(progress));
            progress >= 1.0
        } else {
            false
        };
        if finish_fading {
            self.fading = None;
        }
    }

    /// Append the pre-decoded next track to the current sink for
    /// gapless playback. Returns its path when appended. The caller
    /// promotes it once the audio mixer actually starts pulling samples.
    pub fn append_preloaded(&mut self) -> Option<PathBuf> {
        if self.queued.is_some() || self.sink.is_none() {
            return None;
        }
        let (path, receiver) = self.preloaded.take()?;
        match receiver.try_recv() {
            Ok(Ok(source)) => {
                let into = source.total_duration().unwrap_or_default();
                let started = Arc::new(AtomicBool::new(false));
                let cancelled = Arc::new(AtomicBool::new(false));
                self.append(
                    self.sink.as_ref()?,
                    Upcoming {
                        source,
                        started: started.clone(),
                        cancelled: cancelled.clone(),
                        first: true,
                    },
                );
                self.queued = Some(Queued {
                    path: path.clone(),
                    into,
                    started,
                    cancelled,
                });
                Some(path)
            }
            Ok(Err(_)) => None,
            Err(TryRecvError::Empty) => {
                self.preloaded = Some((path, receiver));
                None
            }
            Err(TryRecvError::Disconnected) => None,
        }
    }

    pub fn queued_info(&self) -> Option<&Queued> {
        self.queued.as_ref()
    }

    pub fn take_queued(&mut self) -> Option<Queued> {
        self.position_offset = Duration::ZERO;
        self.queued.take()
    }

    pub fn cancel_queued(&mut self) {
        if let Some(track) = self.queued.take() {
            track.cancelled.store(true, Ordering::Release);
        }
        self.preloaded = None;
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
        let position = std::mem::take(&mut self.pending_position);
        let fade = self.pending_fade.take();
        let decoded = result?;
        if let Some((fade, rate)) = fade {
            self.begin_fade(fade, rate);
        }
        self.start(decoded, volume, position)?;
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
        self.sink
            .as_ref()
            .map(|sink| self.position_offset + sink.get_pos())
            .unwrap_or_default()
    }

    pub fn pause(&self, paused: bool) {
        let sinks = [
            self.sink.as_ref(),
            self.fading.as_ref().map(|fading| &fading.sink),
        ];
        for sink in sinks.into_iter().flatten() {
            if paused {
                sink.pause();
            } else {
                sink.play();
            }
        }
    }

    pub fn seek(&mut self, position: Duration) -> Result<()> {
        self.cancel_queued();
        if let Some(sink) = &self.sink {
            sink.try_seek(
                self.duration
                    .map_or(position, |duration| position.min(duration)),
            )
            .map_err(|error| error.to_string())?;
            self.position_offset = Duration::ZERO;
        }
        // A seek abandons any in-flight transition.
        self.fading = None;
        self.fade_in = None;
        self.pending_fade = None;
        if let Some(sink) = &self.sink {
            sink.set_volume(self.base_volume);
            sink.set_speed(1.0);
        }
        Ok(())
    }

    pub fn volume(&mut self, volume: f32) {
        self.base_volume = volume;
        if self.fade_in.is_none()
            && let Some(sink) = &self.sink
        {
            sink.set_volume(volume);
        }
    }

    pub fn stop(&mut self) {
        self.decoding = None;
        self.sink = None;
        self.fading = None;
        self.fade_in = None;
        self.pending_fade = None;
        self.pending_position = Duration::ZERO;
        self.position_offset = Duration::ZERO;
        self.cancel_queued();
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

    #[test]
    fn crossfade_envelope_is_equal_power() {
        assert_eq!(incoming_gain(0.0), 0.0);
        assert_eq!(outgoing_gain(0.0), 1.0);
        assert_eq!(incoming_gain(1.0), 1.0);
        assert!(outgoing_gain(1.0).abs() < 1e-6);
        for p in [0.25f32, 0.5, 0.75] {
            let power = incoming_gain(p).powi(2) + outgoing_gain(p).powi(2);
            assert!((power - 1.0).abs() < 1e-6, "p={p} power={power}");
        }
    }

    #[test]
    fn peek_next_mirrors_advance_without_consuming() {
        let mut queue = Queue::default();
        queue.start(["intro", "outro"].map(PathBuf::from).into(), 0, false);
        assert_eq!(queue.peek_next(true), Some(PathBuf::from("outro")));
        assert_eq!(queue.advance(true), Some(PathBuf::from("outro")));
        assert_eq!(queue.peek_next(true), None);
        queue.repeat = Repeat::One;
        assert_eq!(queue.peek_next(true), Some(PathBuf::from("outro")));
    }
}
