//! Local library, audio metadata and an independent, atomic on-disk index.

use chrono::{DateTime, Local, NaiveDate, Utc};
use lofty::{
    file::{AudioFile, TaggedFileExt},
    prelude::{Accessor, ItemKey},
    probe::Probe,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    fs::{self, File},
    io::{BufReader, BufWriter, Write},
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[cfg(not(target_os = "android"))]
pub fn data_root() -> PathBuf {
    std::env::var_os("WDVX_RUST_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| xdg_data().join("wdvx-rust"))
}

pub fn xdg_data() -> PathBuf {
    #[cfg(windows)]
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local);
    }
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from(".local/share"))
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub struct Listening {
    pub plays: u64,
    pub millis: u64,
}

impl std::ops::AddAssign for Listening {
    fn add_assign(&mut self, other: Self) {
        self.plays = self.plays.saturating_add(other.plays);
        self.millis = self.millis.saturating_add(other.millis);
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct AlbumKey(pub String, pub String);

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub title: String,
    pub artists: Vec<String>,
    pub album: String,
    pub album_artist: String,
    pub disc: Option<u32>,
    pub number: Option<u32>,
    pub position: Option<u32>,
    pub duration_ms: u64,
    pub artwork: Option<PathBuf>,
    pub added_at: i64,
    pub downloaded: bool,
    pub lyrics: Option<String>,
    pub analysis: Option<crate::analysis::TrackAnalysis>,
}

impl Track {
    pub fn album_key(&self) -> Option<AlbumKey> {
        let artist = if self.album_artist.is_empty() {
            self.artists.first().map(String::as_str).unwrap_or("")
        } else {
            &self.album_artist
        };
        (!self.album.is_empty()).then(|| AlbumKey(artist.to_lowercase(), self.album.to_lowercase()))
    }

    pub fn matches(&self, query: &str) -> bool {
        let searchable = format!(
            "{} {} {} {}",
            self.title,
            self.artists.join(" "),
            self.album,
            self.album_artist
        )
        .to_lowercase();
        query
            .split_whitespace()
            .all(|term| searchable.contains(term))
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Collection {
    pub id: u64,
    pub title: String,
    pub tracks: Vec<PathBuf>,
    pub artwork: Option<PathBuf>,
    pub favorite: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub folders: BTreeSet<PathBuf>,
    pub files: BTreeSet<PathBuf>,
    pub tracks: BTreeMap<PathBuf, Track>,
    pub playlists: Vec<Collection>,
    pub custom_albums: Vec<Collection>,
    pub favorite_tracks: BTreeSet<PathBuf>,
    pub favorite_albums: BTreeSet<AlbumKey>,
    pub favorite_artists: BTreeSet<String>,
    pub history: BTreeMap<PathBuf, i64>,
    pub totals: BTreeMap<PathBuf, Listening>,
    pub days: BTreeMap<NaiveDate, BTreeMap<PathBuf, Listening>>,
    pub volume: f32,
    pub dark: bool,
    pub share_playback: bool,
    pub crossfade_enabled: bool,
    pub crossfade_duration_ms: u64,
    pub automix_enabled: bool,
    pub legacy_imported: bool,
    pub playback: crate::playback::Queue,
    pub offline: crate::preferences::Offline,
}

impl Default for Library {
    fn default() -> Self {
        Self {
            folders: Default::default(),
            files: Default::default(),
            tracks: Default::default(),
            playlists: Vec::new(),
            custom_albums: Vec::new(),
            favorite_tracks: Default::default(),
            favorite_albums: Default::default(),
            favorite_artists: Default::default(),
            history: Default::default(),
            totals: Default::default(),
            days: Default::default(),
            volume: 1.0,
            dark: !cfg!(feature = "complete"),
            share_playback: cfg!(target_os = "android"),
            crossfade_enabled: false,
            crossfade_duration_ms: 5_000,
            automix_enabled: false,
            legacy_imported: false,
            playback: Default::default(),
            offline: Default::default(),
        }
    }
}

impl Library {
    pub fn load(dir: &Path) -> Result<Self> {
        let path = dir.join("library.json");
        match File::open(path) {
            Ok(file) => {
                let mut library: Self = serde_json::from_reader(BufReader::new(file))?;
                library.offline.normalize();
                library.volume = library.volume.clamp(0.0, 1.0);
                library.crossfade_duration_ms = library.crossfade_duration_ms.clamp(1000, 12_000);
                Ok(library)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error.into()),
        }
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir)?;
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        {
            let mut writer = BufWriter::new(temp.as_file_mut());
            serde_json::to_writer(&mut writer, self)?;
            writer.flush()?;
        }
        temp.as_file().sync_all()?;
        temp.persist(dir.join("library.json"))?;
        #[cfg(unix)]
        File::open(dir)?.sync_all()?;
        Ok(())
    }

    pub fn scan(&mut self, files: Vec<(PathBuf, Track)>) {
        for (path, mut track) in files {
            if let Some(old) = self.tracks.get(&path) {
                track.added_at = old.added_at;
                track.downloaded = old.downloaded;
                track.position = old.position;
                track.artwork = track.artwork.or_else(|| old.artwork.clone());
                track.lyrics = track.lyrics.or_else(|| old.lyrics.clone());
            }
            self.tracks.insert(path, track);
        }
    }

    pub fn remove_folder(&mut self, folder: &Path) {
        self.folders.remove(folder);
        self.tracks.retain(|path, track| {
            !path.starts_with(folder)
                || track.downloaded
                || self.files.contains(path)
                || self.folders.iter().any(|root| path.starts_with(root))
        });
    }

    pub fn album_tracks(&self, key: &AlbumKey) -> Vec<PathBuf> {
        let mut tracks: Vec<_> = self
            .tracks
            .iter()
            .filter(|(_, track)| track.album_key().as_ref() == Some(key))
            .collect();
        tracks.sort_by_cached_key(|(path, track)| {
            (
                track.position.unwrap_or(u32::MAX),
                track.disc.unwrap_or(1),
                track.number.unwrap_or(u32::MAX),
                track.title.to_lowercase(),
                *path,
            )
        });
        tracks.into_iter().map(|(path, _)| path.clone()).collect()
    }

    pub fn record(&mut self, path: &Path, at: DateTime<Local>, plays: u64, millis: u64) {
        let amount = Listening { plays, millis };
        *self.totals.entry(path.into()).or_default() += amount;
        *self
            .days
            .entry(at.date_naive())
            .or_default()
            .entry(path.into())
            .or_default() += amount;
        if plays != 0 {
            self.history.insert(path.into(), at.timestamp_millis());
        }
    }
}

pub fn scan_paths(inputs: &[PathBuf], artwork_dir: &Path) -> Vec<(PathBuf, Track)> {
    // Preserve input order (explicit file arguments are a queue the
    // caller composed); only deduplicate exact paths.
    let mut seen = HashSet::new();
    let mut paths = Vec::new();
    for input in inputs {
        for entry in WalkDir::new(input)
            .follow_root_links(true)
            .into_iter()
            .filter_map(std::result::Result::ok)
        {
            let path = entry.path();
            if !is_audio_path(path) {
                continue;
            }
            let Ok(path) = path.canonicalize() else {
                continue;
            };
            if !path.is_file() || path.to_str().is_none() || !seen.insert(path.clone()) {
                continue;
            }
            paths.push(path);
        }
    }
    paths
        .into_iter()
        .map(|path| {
            let track = read_track(&path, artwork_dir);
            (path, track)
        })
        .collect()
}

pub fn is_audio_path(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        matches!(
            extension.to_ascii_lowercase().to_str(),
            Some(
                "aac"
                    | "aif"
                    | "aiff"
                    | "alac"
                    | "flac"
                    | "m4a"
                    | "mka"
                    | "mp3"
                    | "mp4"
                    | "oga"
                    | "ogg"
                    | "opus"
                    | "wav"
                    | "wave"
                    | "webm"
                    | "wma"
                    | "wv"
            )
        )
    })
}

fn read_track(path: &Path, artwork_dir: &Path) -> Track {
    let mut track = Track {
        title: path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        added_at: Utc::now().timestamp_millis(),
        ..Track::default()
    };
    if let Ok(tagged) = Probe::open(path).and_then(Probe::read) {
        track.duration_ms = tagged.properties().duration().as_millis() as u64;
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            if let Some(title) = tag.title().filter(|title| !title.trim().is_empty()) {
                track.title = title.trim().to_owned();
            }
            track.artists = tag
                .get_strings(ItemKey::TrackArtist)
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .collect();
            track.album = tag.album().unwrap_or_default().trim().to_owned();
            track.album_artist = tag
                .get_string(ItemKey::AlbumArtist)
                .unwrap_or("")
                .trim()
                .to_owned();
            track.disc = tag.disk();
            track.number = tag.track();
            track.lyrics = tag
                .get_string(ItemKey::Lyrics)
                .or_else(|| tag.get_string(ItemKey::UnsyncLyrics))
                .filter(|text| text.len() <= 1_000_000)
                .map(str::to_owned);
            track.artwork = tag
                .pictures()
                .first()
                .and_then(|picture| cache_art(picture.data(), artwork_dir).ok());
        }
    }
    track.artwork = track.artwork.or_else(|| {
        path.parent().and_then(|folder| {
            ["cover.jpg", "folder.jpg", "cover.png", "folder.png"]
                .into_iter()
                .map(|name| folder.join(name))
                .find(|candidate| candidate.is_file())
        })
    });
    track
}

pub fn cache_art(data: &[u8], dir: &Path) -> Result<PathBuf> {
    if !(1..=16 * 1024 * 1024).contains(&data.len()) {
        return Err("Artwork must be at most 16 MiB".into());
    }
    let key = std::hash::BuildHasher::hash_one(
        &std::hash::BuildHasherDefault::<std::hash::DefaultHasher>::default(),
        data,
    );
    let path = dir.join(format!("{key:016x}.jpg"));
    if !path.is_file() {
        fs::create_dir_all(dir)?;
        let mut reader =
            image::ImageReader::new(std::io::Cursor::new(data)).with_guessed_format()?;
        reader.limits(artwork_limits());
        let image = reader.decode()?.thumbnail(512, 512).into_rgb8();
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        image.write_to(&mut temp, image::ImageFormat::Jpeg)?;
        temp.persist(&path)?;
    }
    Ok(path)
}

pub fn artwork_limits() -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8_192);
    limits.max_image_height = Some(8_192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    limits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removing_a_folder_keeps_explicit_files_and_other_registered_folders() {
        let mut library = Library::default();
        let folder = Path::new("music");
        let nested = folder.join("live");
        let shared = nested.join("keep.flac");
        let explicit = folder.join("picked.flac");
        let removed = folder.join("album.flac");
        library.folders.extend([folder.to_owned(), nested]);
        library.files.insert(explicit.clone());
        library.tracks.extend(
            [shared.clone(), explicit.clone(), removed.clone()]
                .map(|path| (path, Track::default())),
        );
        library.remove_folder(folder);
        assert!(library.tracks.contains_key(&explicit));
        assert!(library.tracks.contains_key(&shared));
        assert!(!library.tracks.contains_key(&removed));
    }

    #[test]
    fn keeps_track_order_and_listening_across_restart_and_rescan() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let mut library = Library::default();
        let make = |title: &str, disc, number| Track {
            title: title.into(),
            album: "Release".into(),
            album_artist: "Group".into(),
            disc: Some(disc),
            number: Some(number),
            ..Track::default()
        };
        library.scan(vec![
            ("c".into(), make("A", 2, 1)),
            ("b".into(), make("B", 1, 2)),
            ("a".into(), make("C", 1, 1)),
        ]);
        library.record(Path::new("a"), Local::now(), 1, 42_000);
        library.save(folder.path())?;
        let mut reopened = Library::load(folder.path())?;
        reopened.scan(vec![("a".into(), make("C", 1, 1))]);
        assert_eq!(
            reopened.album_tracks(&AlbumKey("group".into(), "release".into())),
            ["a", "b", "c"].map(PathBuf::from)
        );
        assert_eq!(reopened.totals[Path::new("a")].millis, 42_000);
        Ok(())
    }
}
