//! Lightweight per-track audio analysis for AutoMix transitions.
//!
//! The Java build ships a full offline analyzer (beat grid, phrases,
//! energy/vocal curves). This module computes only the evidence the
//! Rust transition planner consumes: tempo + confidence, first audible
//! point, content end, outro start, overall and outro energy levels.
//! Missing or unusable analysis always degrades planning to a plain
//! crossfade, matching the Java planner's fallback ladder.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackAnalysis {
    pub bpm: f64,
    pub beat_interval: f64,
    pub beat_confidence: f64,
    pub first_beat: f64,
    pub audible_start: f64,
    pub content_end: f64,
    pub outro_start: f64,
    pub energy_rms: f64,
    /// Mean RMS in the last 10 s before content end, relative to the
    /// track's 95th-percentile frame RMS (0..~1.5).
    pub outro_level_ratio: f64,
}

impl TrackAnalysis {
    pub fn usable(&self) -> bool {
        self.bpm >= 40.0 && self.bpm <= 220.0 && self.beat_confidence >= 0.2
    }
}

const FRAME_SAMPLES: usize = 256;

/// Analyze a file by streaming decode (native decoder first, FFmpeg
/// decoding to WAV as fallback for formats like Opus).
pub fn analyze(path: &Path) -> Option<TrackAnalysis> {
    use rodio::Source;
    let decoder = {
        let file = std::fs::File::open(path).ok()?;
        match rodio::Decoder::try_from(file) {
            Ok(decoder) => decoder,
            Err(_) => {
                let wav = crate::audio_converter::decode_to_wav(path).ok()?;
                rodio::Decoder::try_from(wav).ok()?
            }
        }
    };
    let sample_rate = decoder.sample_rate().get();
    let channels = decoder.channels().get() as usize;
    let mut frames: Vec<f32> = Vec::new();
    let mut sum = 0.0f64;
    let mut count = 0usize;
    for sample in decoder {
        sum += f64::from(sample) * f64::from(sample);
        count += 1;
        if count == FRAME_SAMPLES * channels {
            frames.push((sum / count as f64).sqrt() as f32);
            sum = 0.0;
            count = 0;
        }
    }
    analyze_frames(&frames, FRAME_SAMPLES as f64 / sample_rate as f64)
}

/// Pure core: frame RMS series (one value per `hop_seconds`) -> analysis.
pub fn analyze_frames(frames: &[f32], hop_seconds: f64) -> Option<TrackAnalysis> {
    if frames.len() < 10 || hop_seconds <= 0.0 {
        return None;
    }
    let peak = frames.iter().copied().fold(0.0f32, f32::max);
    if peak <= 0.0 {
        return None;
    }
    let threshold = peak * 0.1;
    let first = frames.iter().position(|&r| r >= threshold)?;
    let last = frames.iter().rposition(|&r| r >= threshold)?;
    let audible_start = first as f64 * hop_seconds;
    let content_end = (last + 1) as f64 * hop_seconds;
    let energy_rms =
        (frames.iter().map(|r| f64::from(*r).powi(2)).sum::<f64>() / frames.len() as f64).sqrt();
    let outro_from = ((content_end - 10.0).max(0.0) / hop_seconds) as usize;
    let outro_frames = &frames[outro_from.min(frames.len())..=last.min(frames.len() - 1)];
    let outro_level_ratio = if outro_frames.is_empty() {
        1.0
    } else {
        (outro_frames.iter().sum::<f32>() / outro_frames.len() as f32) / peak
    };
    let half_peak = peak * 0.5;
    let last_loud = frames[..=last]
        .iter()
        .rposition(|&r| r >= half_peak)
        .unwrap_or(last);
    let outro_start = if last_loud < last {
        (last_loud + 1) as f64 * hop_seconds
    } else {
        content_end
    };

    let (bpm, confidence, first_beat) = estimate_tempo(frames, hop_seconds, first);
    Some(TrackAnalysis {
        bpm,
        beat_interval: if bpm > 0.0 { 60.0 / bpm } else { 0.0 },
        beat_confidence: confidence,
        first_beat,
        audible_start,
        content_end,
        outro_start,
        energy_rms,
        outro_level_ratio: f64::from(outro_level_ratio),
    })
}

/// Tempo from the onset envelope by autocorrelation (40..=220 BPM).
/// Among lags with near-peak correlation, prefer the tempo closest to
/// 120 BPM to avoid octave errors.
fn estimate_tempo(frames: &[f32], hop_seconds: f64, first: usize) -> (f64, f64, f64) {
    let end = frames.len().min(first + (120.0 / hop_seconds) as usize);
    if end <= first + 10 {
        return (0.0, 0.0, 0.0);
    }
    let mut onset: Vec<f64> = Vec::with_capacity(end - first);
    let mut prev = 0.0f64;
    for &rms in &frames[first..end] {
        let v = f64::from(rms);
        onset.push((v - prev).max(0.0));
        prev = v;
    }
    let mean = onset.iter().sum::<f64>() / onset.len() as f64;
    for v in &mut onset {
        *v -= mean;
    }
    let energy0: f64 = onset.iter().map(|v| v * v).sum();
    if energy0 <= 0.0 {
        return (0.0, 0.0, 0.0);
    }
    let mut best: Vec<(f64, f64)> = Vec::new(); // (bpm, correlation)
    for bpm_int in 40..=220 {
        let bpm = bpm_int as f64;
        let lag = ((60.0 / bpm) / hop_seconds).round() as usize;
        if lag == 0 || lag >= onset.len() {
            continue;
        }
        let mut num = 0.0;
        let mut ea = 0.0;
        let mut eb = 0.0;
        for i in 0..onset.len() - lag {
            num += onset[i] * onset[i + lag];
            ea += onset[i] * onset[i];
            eb += onset[i + lag] * onset[i + lag];
        }
        let den = (ea * eb).sqrt();
        let corr = if den > 0.0 { num / den } else { 0.0 };
        best.push((bpm, corr));
    }
    let Some(&(_, best_corr)) = best
        .iter()
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
    else {
        return (0.0, 0.0, 0.0);
    };
    if best_corr <= 0.0 {
        return (0.0, 0.0, 0.0);
    }
    let bpm = best
        .iter()
        .filter(|&&(_, c)| c >= best_corr * 0.85)
        .min_by(|a, b| {
            let da = (a.0 / 120.0).ln().abs();
            let db = (b.0 / 120.0).ln().abs();
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|&(b, _)| b)
        .unwrap_or(0.0);
    let confidence = best_corr.clamp(0.0, 1.0);
    // Phase: offset within one beat that maximizes onset sum on the grid.
    let bpm = if bpm > 0.0 {
        bpm
    } else {
        return (0.0, 0.0, 0.0);
    };
    let beat_frames = ((60.0 / bpm) / hop_seconds).round().max(1.0) as usize;
    let mut best_offset = 0usize;
    let mut best_sum = f64::NEG_INFINITY;
    for offset in 0..beat_frames {
        let sum: f64 = (0..onset.len())
            .step_by(beat_frames)
            .map(|i| onset.get(offset + i).copied().unwrap_or(0.0))
            .sum();
        if sum > best_sum {
            best_sum = sum;
            best_offset = offset;
        }
    }
    let first_beat = (first + best_offset) as f64 * hop_seconds;
    (bpm, confidence, first_beat)
}

/// Analyze decoded mono samples (used by tests). `sample_rate` in Hz.
#[cfg(test)]
fn analyze_samples(samples: &[f32], sample_rate: u32) -> Option<TrackAnalysis> {
    if sample_rate == 0 {
        return None;
    }
    let mut frames = Vec::new();
    for chunk in samples.chunks(FRAME_SAMPLES) {
        let rms = (chunk.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / chunk.len() as f64)
            .sqrt() as f32;
        frames.push(rms);
    }
    analyze_frames(&frames, FRAME_SAMPLES as f64 / sample_rate as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click_track(bpm: f64, seconds: f64, sr: u32) -> Vec<f32> {
        let mut out = vec![0.0f32; (seconds * sr as f64) as usize];
        let beat = (60.0 / bpm * sr as f64) as usize;
        let mut i = beat;
        while i < out.len() {
            // 5 ms decaying click burst
            for j in 0..(sr as usize * 5 / 1000) {
                if i + j < out.len() {
                    let decay = 1.0 - j as f32 / (sr as f32 * 0.005);
                    out[i + j] = 0.8 * decay;
                }
            }
            i += beat;
        }
        out
    }

    #[test]
    fn estimates_tempo_of_click_track() {
        let samples = click_track(120.0, 20.0, 48000);
        let a = analyze_samples(&samples, 48000).expect("analysis");
        assert!((a.bpm - 120.0).abs() < 3.0, "bpm={}", a.bpm);
        assert!(a.beat_confidence > 0.5, "conf={}", a.beat_confidence);
        assert!(a.audible_start < 1.0, "start={}", a.audible_start);
        assert!(a.content_end > 18.0, "end={}", a.content_end);
    }

    #[test]
    fn content_end_ignores_trailing_silence() {
        let mut samples = vec![0.0f32; 48000 * 12];
        for s in &mut samples[48000..48000 * 8] {
            *s = 0.3;
        }
        let a = analyze_samples(&samples, 48000).expect("analysis");
        assert!((a.content_end - 8.0).abs() < 0.2, "end={}", a.content_end);
    }
}
