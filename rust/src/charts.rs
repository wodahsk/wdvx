use crate::library::{Library, Listening};
use chrono::{Datelike, Days, NaiveDate};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Period {
    #[default]
    All,
    Week,
    Month,
    Year,
}

impl Period {
    pub const LABELS: [(Self, &'static str); 4] = [
        (Self::All, "All time"),
        (Self::Week, "This week"),
        (Self::Month, "This month"),
        (Self::Year, "This year"),
    ];

    fn start(self, today: NaiveDate) -> NaiveDate {
        match self {
            Self::All => NaiveDate::MIN,
            Self::Week => today - Days::new(u64::from(today.weekday().num_days_from_monday())),
            Self::Month => today.with_day(1).unwrap_or(today),
            Self::Year => today.with_ordinal(1).unwrap_or(today),
        }
    }
}

#[derive(Default)]
pub struct Charts {
    pub total: Listening,
    pub songs: Vec<(String, Listening)>,
    pub artists: Vec<(String, Listening)>,
    pub albums: Vec<(String, Listening)>,
}

pub fn calculate(library: &Library, period: Period, today: NaiveDate) -> Charts {
    let mut by_day = BTreeMap::<_, Listening>::new();
    let totals = if period == Period::All {
        &library.totals
    } else {
        for (_, entries) in library.days.range(period.start(today)..=today) {
            for (path, listening) in entries {
                *by_day.entry(path.clone()).or_default() += *listening;
            }
        }
        &by_day
    };
    let mut chart = Charts::default();
    let mut artists = BTreeMap::new();
    let mut albums = BTreeMap::new();
    for (file, amount) in totals {
        let Some(track) = library.tracks.get(file) else {
            continue;
        };
        if amount.plays == 0 && amount.millis == 0 {
            continue;
        }
        chart.total += *amount;
        chart.songs.push((track.title.clone(), *amount));
        let mut seen = HashSet::new();
        for name in &track.artists {
            let key = name.to_lowercase();
            if seen.insert(key.clone()) {
                let row = artists
                    .entry(key)
                    .or_insert((name.clone(), Listening::default()));
                row.1 += *amount;
            }
        }
        if let Some(key) = track.album_key() {
            let row = albums
                .entry(key)
                .or_insert((track.album.clone(), Listening::default()));
            row.1 += *amount;
        }
    }
    chart.artists = artists.into_values().collect();
    chart.albums = albums.into_values().collect();
    for custom in &library.custom_albums {
        let mut total = Listening::default();
        for path in custom.tracks.iter().collect::<HashSet<_>>() {
            if let Some(amount) = totals.get(path) {
                total += *amount;
            }
        }
        if total.plays > 0 || total.millis > 0 {
            chart.albums.push((custom.title.clone(), total));
        }
    }
    for rows in [&mut chart.songs, &mut chart.artists, &mut chart.albums] {
        rows.sort_by(|(a, first), (b, second)| {
            second
                .plays
                .cmp(&first.plays)
                .then(second.millis.cmp(&first.millis))
                .then(a.cmp(b))
        });
    }
    chart
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekly_totals_start_on_monday_and_do_not_use_legacy_totals() {
        let mut library = Library::default();
        let today = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
        let path = "music.flac".into();
        let total = Listening {
            plays: 98,
            millis: 492_000,
        };
        let weekly = Listening {
            plays: 3,
            millis: 60_000,
        };
        library.tracks.insert(
            path,
            crate::library::Track {
                title: "Song".into(),
                ..Default::default()
            },
        );
        library.totals.insert("music.flac".into(), total);
        library.days.insert(
            today - Days::new(3),
            BTreeMap::from([("music.flac".into(), total)]),
        );
        library.days.insert(
            today - Days::new(2),
            BTreeMap::from([("music.flac".into(), weekly)]),
        );
        assert_eq!(calculate(&library, Period::Week, today).total.plays, 3);
        assert_eq!(
            calculate(&library, Period::All, today).total.millis,
            492_000
        );
    }
}
