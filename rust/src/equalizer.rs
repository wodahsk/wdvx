//! Per-channel peaking filters, with edits applied at audio-block boundaries.

use crate::preferences::Equalizer;
use rodio::{ChannelCount, SampleRate, Source, source::SeekError};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

pub const FREQUENCIES: [u32; 10] = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

#[derive(Default)]
pub struct LiveEq {
    revision: AtomicU64,
    profile: Mutex<Equalizer>,
}

impl LiveEq {
    pub fn set(&self, profile: &Equalizer) {
        *self.profile.lock().unwrap() = profile.clone();
        self.revision.fetch_add(1, Ordering::Release);
    }
}

#[derive(Clone, Copy)]
struct Coefficients {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl Coefficients {
    fn peak(frequency: u32, rate: u32, gain: f32) -> Self {
        let phase = std::f32::consts::TAU * frequency as f32 / rate as f32;
        let alpha = phase.sin() / (2.0 * 1.41);
        let amplitude = 10.0f32.powf(gain / 40.0);
        let a0 = 1.0 + alpha / amplitude;
        let b1 = -2.0 * phase.cos() / a0;
        Self {
            b0: (1.0 + alpha * amplitude) / a0,
            b1,
            b2: (1.0 - alpha * amplitude) / a0,
            a1: b1,
            a2: (1.0 - alpha / amplitude) / a0,
        }
    }

    fn apply(self, input: f32, state: &mut [f32; 2]) -> f32 {
        let output = self.b0 * input + state[0];
        state[0] = self.b1 * input - self.a1 * output + state[1];
        state[1] = self.b2 * input - self.a2 * output;
        output
    }
}

pub struct Filtered<S> {
    source: S,
    shared: Arc<LiveEq>,
    revision: u64,
    until_refresh: u16,
    rate: u32,
    channels: usize,
    channel: usize,
    active: bool,
    preamp: f32,
    bands: Vec<(Coefficients, Vec<[f32; 2]>)>,
}

impl<S: Source> Filtered<S> {
    pub fn new(source: S, shared: Arc<LiveEq>) -> Self {
        Self {
            source,
            shared,
            revision: u64::MAX,
            until_refresh: 0,
            rate: 0,
            channels: 0,
            channel: 0,
            active: false,
            preamp: 1.0,
            bands: Vec::new(),
        }
    }

    fn refresh(&mut self) {
        let revision = self.shared.revision.load(Ordering::Acquire);
        let rate = self.source.sample_rate().get();
        let channels = usize::from(self.source.channels().get());
        if self.revision == revision && self.rate == rate && self.channels == channels {
            return;
        }
        let Ok(profile) = self.shared.profile.try_lock() else {
            return;
        };
        self.revision = revision;
        self.rate = rate;
        self.channels = channels;
        self.channel = 0;
        self.active = profile.enabled;
        self.preamp = 10.0f32.powf(profile.preamp.clamp(-20.0, 12.0) / 20.0);
        self.bands.clear();
        if self.active {
            for (frequency, gain) in FREQUENCIES.into_iter().zip(profile.gains) {
                if gain.abs() > 0.01 && frequency < rate / 2 {
                    self.bands.push((
                        Coefficients::peak(frequency, rate, gain.clamp(-12.0, 12.0)),
                        vec![[0.0; 2]; channels],
                    ));
                }
            }
        }
    }
}

impl<S: Source> Iterator for Filtered<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.until_refresh == 0 {
            self.refresh();
            self.until_refresh = 256;
        }
        self.until_refresh -= 1;
        let mut sample = self.source.next()?;
        if self.active {
            for (band, state) in &mut self.bands {
                sample = band.apply(sample, &mut state[self.channel]);
            }
            self.channel = (self.channel + 1) % self.channels;
            sample *= self.preamp;
        }
        Some(sample)
    }
}

impl<S: Source> Source for Filtered<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.source.current_span_len()
    }
    fn channels(&self) -> ChannelCount {
        self.source.channels()
    }
    fn sample_rate(&self) -> SampleRate {
        self.source.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.source.total_duration()
    }
    fn try_seek(&mut self, position: Duration) -> Result<(), SeekError> {
        self.source.try_seek(position)?;
        self.until_refresh = 0;
        self.revision = u64::MAX;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boosts_the_selected_band_without_touching_disabled_audio() {
        let frames = (0..4800)
            .map(|i| (std::f32::consts::TAU * i as f32 / 48.0).sin() * 0.05)
            .collect::<Vec<_>>();
        let buffer = || {
            rodio::buffer::SamplesBuffer::new(
                ChannelCount::new(1).unwrap(),
                SampleRate::new(48000).unwrap(),
                frames.clone(),
            )
        };
        let eq = Arc::new(LiveEq::default());
        assert_eq!(
            Filtered::new(buffer(), eq.clone()).collect::<Vec<_>>(),
            frames
        );
        let mut preset = Equalizer {
            enabled: true,
            ..Equalizer::default()
        };
        preset.gains[5] = 6.0;
        eq.set(&preset);
        let peak = Filtered::new(buffer(), eq)
            .skip(2000)
            .fold(0.0f32, |max, value| max.max(value.abs()));
        assert!((0.095..0.104).contains(&peak), "{peak}");
    }
}
