//! Transition planning mirroring the Java desktop planner's tiers:
//! standard equal-power crossfade, plus a smart (AutoMix) mode that
//! degrades to a plain crossfade when analysis evidence is missing or
//! untrusted. Tempo stretching, bass swap, and EQ/filter sweeps from
//! the Java smart renderer are not reproduced; AutoMix here uses the
//! analyzed timing (beat grid, content end/outro, energy) to choose
//! the transition anchor, duration, and incoming cue point.

use crate::analysis::TrackAnalysis;
use crate::library::Track;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Off,
    Standard,
    Smart,
}

impl Mode {
    pub fn from_settings(crossfade: bool, automix: bool) -> Self {
        if !crossfade {
            Self::Off
        } else if automix {
            Self::Smart
        } else {
            Self::Standard
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub should_start: bool,
    /// Seconds on the outgoing track's timeline.
    pub transition_start: f64,
    pub transition_end: f64,
    pub fade: f64,
    /// Seconds into the incoming track to cue from.
    pub cue: f64,
    pub rate: f32,
}

impl Plan {
    fn blocked() -> Self {
        Self {
            should_start: false,
            transition_start: 0.0,
            transition_end: 0.0,
            fade: 0.0,
            cue: 0.0,
            rate: 1.0,
        }
    }
}

const MIN_SMART_DURATION: f64 = 45.0;
const BLOCKED_WORDS: [&str; 6] = [
    "podcast",
    "episode",
    "audiobook",
    "live",
    "concert",
    "performance",
];

fn clamp(value: f64, min: f64, max: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        min
    }
}

fn duration_of(track: &Track, fallback: f64) -> f64 {
    if fallback > 0.0 {
        fallback
    } else {
        track.duration_ms as f64 / 1000.0
    }
}

fn text_blocked(current: &Track, next: &Track) -> bool {
    let text = format!(
        "{} {} {} {} {} {}",
        current.title,
        current.artists.join(" "),
        current.album,
        next.title,
        next.artists.join(" "),
        next.album
    )
    .to_lowercase();
    // Word-boundary-ish match on non-alphanumeric splits.
    text.split(|c: char| !c.is_alphanumeric())
        .any(|word| BLOCKED_WORDS.contains(&word))
}

fn same_album_sequential(current: &Track, next: &Track) -> bool {
    let (Some(cur_key), Some(next_key)) = (current.album_key(), next.album_key()) else {
        return false;
    };
    if cur_key != next_key {
        return false;
    }
    match (current.number, next.number) {
        (Some(cur), Some(nxt)) => nxt == cur + 1,
        _ => false,
    }
}

/// Folds `next_bpm` into the same octave as `current_bpm`.
fn normalized_ratio(current_bpm: f64, next_bpm: f64) -> f64 {
    if current_bpm <= 0.0 || next_bpm <= 0.0 {
        return 1.0;
    }
    let mut ratio = next_bpm / current_bpm;
    while ratio > 1.5 {
        ratio /= 2.0;
    }
    while ratio < 0.67 {
        ratio *= 2.0;
    }
    ratio
}

fn content_end_of(analysis: Option<&TrackAnalysis>, duration: f64) -> f64 {
    match analysis {
        Some(a) if a.content_end > 0.0 && a.content_end <= duration => a.content_end,
        _ => duration,
    }
}

fn mix_out_of(analysis: Option<&TrackAnalysis>, duration: f64) -> f64 {
    let end = content_end_of(analysis, duration);
    match analysis {
        Some(a) if a.outro_start > 0.0 && a.outro_start < end - 1.0 => a.outro_start,
        _ => end,
    }
}

fn audible_start_of(analysis: Option<&TrackAnalysis>) -> f64 {
    analysis.map_or(0.0, |a| a.audible_start.max(0.0))
}

/// Standard mode: equal-power fade of the configured length at track end.
fn standard_plan(
    duration: f64,
    position: f64,
    fade_setting: f64,
    next: Option<&TrackAnalysis>,
) -> Plan {
    let fade = clamp(fade_setting, 1.0, 12.0);
    let start = (duration - fade).max(0.0);
    Plan {
        should_start: position >= start,
        transition_start: start,
        transition_end: duration,
        fade,
        cue: audible_start_of(next),
        rate: 1.0,
    }
}

/// Plain crossfade fallback used by Smart mode without usable analysis:
/// vary the fade by tempo and by how loud the outro is (Java planner).
fn plain_plan(
    duration: f64,
    position: f64,
    fade_setting: f64,
    current: Option<&TrackAnalysis>,
    next: Option<&TrackAnalysis>,
) -> Plan {
    let standard = clamp(fade_setting, 1.0, 12.0);
    let bpm = current
        .filter(|a| a.bpm > 0.0)
        .map(|a| a.bpm)
        .or_else(|| next.filter(|a| a.bpm > 0.0).map(|a| a.bpm));
    let varied = match bpm {
        Some(bpm) => standard * (120.0 / bpm).clamp(0.75, 1.35),
        None => standard * (0.85 + (duration % 23.0) / 23.0 * 0.3),
    };
    let energy_factor = match current {
        Some(a) if a.outro_level_ratio > 0.0 => {
            if a.outro_level_ratio < 0.35 {
                1.4
            } else if a.outro_level_ratio > 0.8 {
                0.8
            } else {
                1.0
            }
        }
        _ => 1.0,
    };
    let fade = clamp(varied * energy_factor, 1.0, 16.0);
    let anchor = content_end_of(current, duration);
    let start = (anchor - fade).max(0.0);
    Plan {
        should_start: position >= start,
        transition_start: start,
        transition_end: anchor,
        fade: anchor - start,
        cue: audible_start_of(next),
        rate: 1.0,
    }
}

/// Adaptive overlap from tempo affinity (Java `adaptiveOverlap`, minus
/// vocal/key evidence this port does not compute: vocal factor is 1.0
/// and the key factor is the neutral 0.5).
fn adaptive_overlap(current: &TrackAnalysis, next: &TrackAnalysis) -> f64 {
    let ratio = normalized_ratio(current.bpm, next.bpm);
    let tempo_score = 1.0 - ((1.0 - ratio).abs() / 0.08).clamp(0.0, 1.0);
    let confidence = current
        .beat_confidence
        .min(next.beat_confidence)
        .clamp(0.0, 1.0);
    let affinity = 0.35 * tempo_score + 0.25 * confidence + 0.2 * 0.5 + 0.2 * 1.0;
    let beats: f64 = if affinity >= 0.8 {
        32.0
    } else if affinity >= 0.55 || (1.0 - ratio).abs() > 0.07 {
        16.0
    } else {
        8.0
    };
    let beat_seconds = 60.0 / current.bpm;
    let minimum = if current.bpm >= 140.0 { 6.0 } else { 4.0 };
    let cap = 8.0 + affinity * 16.0;
    clamp(beats * beat_seconds, minimum, cap)
}

pub fn plan(
    mode: Mode,
    duration: f64,
    position: f64,
    fade_setting: f64,
    current: Option<&TrackAnalysis>,
    next: Option<&TrackAnalysis>,
    current_track: &Track,
    next_track: &Track,
    sequential: bool,
) -> Plan {
    if mode == Mode::Off {
        return Plan::blocked();
    }
    let duration = duration.max(duration_of(current_track, duration));
    if duration <= 0.0 {
        return Plan::blocked();
    }
    if mode == Mode::Standard {
        return standard_plan(duration, position, fade_setting, next);
    }

    // Smart (AutoMix) from here on.
    if duration < MIN_SMART_DURATION {
        return Plan::blocked();
    }
    if text_blocked(current_track, next_track) {
        return Plan::blocked();
    }

    let mix_out = mix_out_of(current, duration);
    let content_end = content_end_of(current, duration);
    let interior_mix_out = mix_out < content_end - 1.0;
    if sequential && same_album_sequential(current_track, next_track) && !interior_mix_out {
        let start = (duration - 0.45).max(0.0);
        return Plan {
            should_start: position >= start,
            transition_start: start,
            transition_end: duration,
            fade: 0.12,
            cue: audible_start_of(next),
            rate: 1.0,
        };
    }

    let (Some(cur), Some(nxt)) = (current, next) else {
        return plain_plan(duration, position, fade_setting, current, next);
    };
    if !cur.usable() || !nxt.usable() {
        return plain_plan(duration, position, fade_setting, current, next);
    }

    let overlap = adaptive_overlap(cur, nxt);
    let mut start = (mix_out - overlap).max(0.0);
    if cur.beat_interval > 0.0 {
        // Beat-align the start on the outgoing grid.
        let snapped = cur.first_beat
            + ((start - cur.first_beat) / cur.beat_interval).round() * cur.beat_interval;
        start = clamp(
            snapped,
            (mix_out - overlap - 2.0).max(0.0),
            (mix_out - 0.05).max(0.0),
        );
    }
    let fade = (mix_out - start).max(0.0);
    let ratio = normalized_ratio(cur.bpm, nxt.bpm);
    let rate = if cfg!(feature = "complete") && (ratio - 1.0).abs() <= 0.08 {
        ratio as f32
    } else {
        1.0
    };
    Plan {
        should_start: position >= start,
        transition_start: start,
        transition_end: mix_out,
        fade,
        cue: audible_start_of(next),
        rate,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::TrackAnalysis;

    fn track(title: &str, album: &str, number: Option<u32>) -> Track {
        let mut t = Track {
            title: title.into(),
            album: album.into(),
            number,
            duration_ms: 240_000,
            ..Default::default()
        };
        t.artists = vec!["Artist".into()];
        t
    }

    fn analysis(bpm: f64, confidence: f64) -> TrackAnalysis {
        TrackAnalysis {
            bpm,
            beat_interval: 60.0 / bpm,
            beat_confidence: confidence,
            first_beat: 0.0,
            audible_start: 0.0,
            content_end: 240.0,
            outro_start: 240.0,
            energy_rms: 0.1,
            outro_level_ratio: 0.9,
        }
    }

    #[test]
    fn standard_fade_starts_at_duration_minus_setting() {
        let cur = track("a", "x", Some(1));
        let nxt = track("b", "y", Some(1));
        let before = plan(
            Mode::Standard,
            240.0,
            232.0,
            5.0,
            None,
            None,
            &cur,
            &nxt,
            false,
        );
        assert!(!before.should_start);
        let at = plan(
            Mode::Standard,
            240.0,
            236.0,
            5.0,
            None,
            None,
            &cur,
            &nxt,
            false,
        );
        assert!(at.should_start);
        assert_eq!(at.fade, 5.0);
        assert_eq!(at.transition_start, 235.0);
    }

    #[test]
    fn smart_blocks_short_and_spoken_tracks() {
        let cur = track("a", "x", Some(1));
        let nxt = track("b", "y", Some(1));
        let short = plan(Mode::Smart, 30.0, 29.0, 5.0, None, None, &cur, &nxt, false);
        assert!(!short.should_start);
        let live = track("Live at Red Rocks", "y", Some(1));
        let blocked = plan(
            Mode::Smart,
            240.0,
            239.0,
            5.0,
            Some(&analysis(120.0, 0.9)),
            Some(&analysis(120.0, 0.9)),
            &cur,
            &live,
            false,
        );
        assert!(!blocked.should_start && blocked.fade == 0.0);
    }

    #[test]
    fn smart_uses_plain_fallback_without_analysis() {
        let cur = track("a", "x", Some(1));
        let nxt = track("b", "y", Some(1));
        let p = plan(
            Mode::Smart,
            240.0,
            238.0,
            5.0,
            None,
            None,
            &cur,
            &nxt,
            false,
        );
        assert!(p.should_start);
        assert!(p.fade >= 1.0 && p.fade <= 16.0, "fade={}", p.fade);
        assert!((p.transition_start + p.fade - 240.0).abs() < 1e-9);
    }

    #[test]
    fn smart_adaptive_overlap_for_matching_tempi() {
        let cur = track("a", "x", Some(1));
        let nxt = track("b", "y", Some(1));
        let p = plan(
            Mode::Smart,
            240.0,
            200.0,
            5.0,
            Some(&analysis(120.0, 0.9)),
            Some(&analysis(120.0, 0.9)),
            &cur,
            &nxt,
            false,
        );
        // affinity 0.875 -> 32 beats at 120 BPM = 16 s overlap.
        assert!((p.fade - 16.0).abs() < 1e-9, "fade={}", p.fade);
        assert_eq!(p.transition_end, 240.0);
    }

    #[test]
    fn smart_gapless_for_sequential_album_tracks() {
        let cur = track("a", "Album", Some(2));
        let nxt = track("b", "Album", Some(3));
        let p = plan(
            Mode::Smart,
            240.0,
            239.8,
            5.0,
            Some(&analysis(120.0, 0.9)),
            Some(&analysis(121.0, 0.9)),
            &cur,
            &nxt,
            true,
        );
        assert!(p.should_start);
        assert_eq!(p.fade, 0.12);
    }
}
