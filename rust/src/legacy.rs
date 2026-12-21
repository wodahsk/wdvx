//! Read-only import from wdvx 0.4.2's media index and local playlist database.

use crate::library::{Collection, Library, Listening, Result, Track, cache_art};
use chrono::NaiveDate;
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, File},
    io::{BufReader, Read},
    path::{Path, PathBuf},
};

#[derive(Clone, Default, Deserialize, Eq, Hash, PartialEq)]
#[serde(default, rename_all = "camelCase")]
struct Id {
    provider_id: String,
    value: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Index {
    folders: Vec<PathBuf>,
    files: Vec<PathBuf>,
    tracks: Vec<LegacyTrack>,
    #[serde(rename = "downloadAlbums")]
    albums: Vec<LegacyCollection>,
    favorite_tracks: Vec<LegacyFavorite>,
    favorite_albums: Vec<LegacyFavorite>,
    favorite_local_album_keys: HashSet<String>,
    favorite_artist_keys: Vec<String>,
    listening_days: BTreeMap<NaiveDate, Vec<LegacyListening>>,
    recent_plays: Vec<LegacyPlay>,
    playlist_covers: HashMap<String, String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LegacyTrack {
    id: String,
    file_path: PathBuf,
    title: String,
    artists: Vec<String>,
    album: Option<String>,
    album_artist: Option<String>,
    disc_number: Option<u32>,
    track_number: Option<u32>,
    catalog_album_position: Option<u32>,
    duration_ms: Option<u64>,
    artwork_path: Option<PathBuf>,
    added_at: i64,
    downloaded_from: Option<LegacyRequest>,
    favorite: bool,
    play_count: u64,
    last_played_at: Option<i64>,
    listened_millis: u64,
    lyrics_text: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LegacyRequest {
    provider_id: String,
    id: String,
    album: Option<LegacyAlbum>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct LegacyAlbum {
    id: Option<String>,
    title: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct LegacyFavorite {
    id: Id,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct LegacyCollection {
    id: String,
    title: String,
    songs: Vec<Id>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct LegacyListening {
    id: Id,
    plays: u64,
    millis: u64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LegacyPlay {
    track: LegacyRequest,
    played_at: i64,
}

impl LegacyRequest {
    fn identity(&self) -> Id {
        Id {
            provider_id: self.provider_id.clone(),
            value: self.id.clone(),
        }
    }
}

pub struct Imported {
    pub library: Library,
    pub unavailable: usize,
}

pub fn read(dir: &Path, artwork_dir: &Path) -> Result<Imported> {
    let index: Index =
        serde_json::from_reader(BufReader::new(File::open(dir.join("media-index.json"))?))?;
    let mut library = Library::default();
    let mut paths = HashMap::new();
    let mut entry_ids = HashMap::new();
    let mut unavailable = 0;
    let absolute = |path: PathBuf| {
        path.is_absolute()
            .then(|| path.canonicalize().unwrap_or(path))
    };
    library
        .folders
        .extend(index.folders.into_iter().filter_map(absolute));
    library
        .files
        .extend(index.files.into_iter().filter_map(absolute));
    library.favorite_artists.extend(index.favorite_artist_keys);
    let saved_tracks: HashSet<_> = index
        .favorite_tracks
        .into_iter()
        .map(|track| track.id)
        .collect();
    let saved_albums: HashSet<_> = index
        .favorite_albums
        .into_iter()
        .map(|album| album.id)
        .collect();
    for old in index.tracks {
        if !old.file_path.is_absolute() {
            unavailable += 1;
            continue;
        }
        let path = old.file_path.canonicalize().unwrap_or(old.file_path);
        let local = Id {
            provider_id: "local".into(),
            value: old.id.clone(),
        };
        paths.insert(local, path.clone());
        entry_ids.insert(old.id, path.clone());
        let mut favorite = old.favorite;
        let mut favorite_album = false;
        let mut album = old.album.unwrap_or_default();
        let downloaded = old.downloaded_from.is_some();
        if let Some(source) = old.downloaded_from {
            let identity = source.identity();
            favorite |= saved_tracks.contains(&identity);
            paths.insert(identity, path.clone());
            entry_ids.insert(source.id.clone(), path.clone());
            entry_ids.insert(
                format!("catalog:{}:{}", source.provider_id, source.id),
                path.clone(),
            );
            if let Some(saved) = source.album {
                if album.is_empty() {
                    album = saved.title;
                }
                if let Some(id) = saved.id {
                    let legacy_key = format!("catalog\0{}\0{id}", source.provider_id);
                    favorite_album = index.favorite_local_album_keys.contains(&legacy_key)
                        || saved_albums.contains(&Id {
                            provider_id: source.provider_id,
                            value: id,
                        });
                }
            }
        }
        let track = Track {
            title: old.title,
            artists: old.artists,
            album,
            album_artist: old.album_artist.unwrap_or_default(),
            disc: old.disc_number,
            number: old.track_number,
            position: old.catalog_album_position,
            duration_ms: old.duration_ms.unwrap_or(0),
            artwork: old
                .artwork_path
                .filter(|art| art.is_absolute())
                .and_then(|path| import_art(path, artwork_dir)),
            added_at: old.added_at,
            downloaded,
            lyrics: old.lyrics_text,
            analysis: None,
        };
        if favorite {
            library.favorite_tracks.insert(path.clone());
        }
        if let Some(key) = track.album_key() {
            let legacy_key = format!(
                "{}\0{}",
                track
                    .artists
                    .first()
                    .map(|artist| artist.to_lowercase())
                    .unwrap_or_default(),
                key.1
            );
            if favorite_album
                || index.favorite_local_album_keys.contains(&legacy_key)
                || index
                    .favorite_local_album_keys
                    .contains(&format!("{}\0{}", key.0, key.1))
            {
                library.favorite_albums.insert(key);
            }
        }
        if let Some(time) = old.last_played_at {
            library.history.insert(path.clone(), time);
        }
        library.totals.insert(
            path.clone(),
            Listening {
                plays: old.play_count,
                millis: old.listened_millis,
            },
        );
        library.tracks.insert(path, track);
    }
    for recent in index.recent_plays {
        if let Some(path) = paths.get(&recent.track.identity()) {
            let time = library.history.entry(path.clone()).or_default();
            *time = (*time).max(recent.played_at);
        }
    }
    for (day, entries) in index.listening_days {
        let totals = library.days.entry(day).or_default();
        for row in entries {
            if let Some(path) = paths.get(&row.id) {
                *totals.entry(path.clone()).or_default() += Listening {
                    plays: row.plays,
                    millis: row.millis,
                };
            }
        }
    }
    for (number, album) in index.albums.into_iter().enumerate() {
        let tracks: Vec<_> = album
            .songs
            .iter()
            .filter_map(|song| paths.get(song).cloned())
            .collect();
        unavailable += album.songs.len() - tracks.len();
        library.custom_albums.push(Collection {
            id: number as u64 + 1,
            title: album.title,
            tracks,
            favorite: index
                .favorite_local_album_keys
                .contains(&format!("custom:{}", album.id)),
            artwork: None,
        });
    }
    let database = dir.join("client-library.db");
    if database.is_file() {
        let (_copy, db) = snapshot_db(dir, "client-library.db")?;
        let mut lists = db.prepare(
            "SELECT id, name FROM music_library_playlist WHERE isLocal = 1 ORDER BY name, id",
        )?;
        let mut entries = db.prepare("SELECT songId FROM music_library_playlist_entry WHERE playlistId = ?1 ORDER BY position, id")?;
        let rows = lists.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for (number, row) in rows.enumerate() {
            let (id, title) = row?;
            let mut tracks = Vec::new();
            for song in entries.query_map([&id], |row| row.get::<_, String>(0))? {
                match entry_ids.get(&song?) {
                    Some(path) => tracks.push(path.clone()),
                    None => unavailable += 1,
                }
            }
            let cover = index
                .playlist_covers
                .get(&format!("local\0{id}"))
                .and_then(|name| {
                    let name = Path::new(name);
                    (name.file_name()? == name.as_os_str())
                        .then(|| dir.join("media-artwork").join(name))
                })
                .and_then(|path| import_art(path, artwork_dir));
            library.playlists.push(Collection {
                id: number as u64 + 1,
                title,
                tracks,
                artwork: cover,
                favorite: false,
            });
        }
    }
    if dir.join("client-playback-settings.db").is_file() {
        let (_copy, db) = snapshot_db(dir, "client-playback-settings.db")?;
        if let Some(json) = db
            .query_row(
                "SELECT settingsJson FROM playback_settings WHERE id = 1",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()?
            && let Ok(settings) = serde_json::from_str::<OldSettings>(&json)
        {
            library.volume = settings.volume.clamp(0.0, 1.0);
            library.dark = settings.dark_theme;
            library.share_playback = settings.desktop_media_sharing_enabled;
            library.crossfade_enabled = settings.crossfade_enabled;
            library.crossfade_duration_ms = settings.crossfade_duration_ms.clamp(1000, 12_000);
            library.automix_enabled = settings.auto_mix_enabled;
            let o = &mut library.offline;
            o.appearance = settings.appearance;
            let target = artwork_dir.parent().unwrap_or(artwork_dir);
            o.appearance.custom_font_file = o.appearance.custom_font_file.take().filter(|name| {
                copy_asset(
                    &dir.join("fonts"),
                    &target.join("fonts"),
                    name,
                    32 * 1024 * 1024,
                )
            });
            o.reduced_motion = settings.reduced_motion;
            o.lyrics_font_size = settings.lyrics_font_size;
            o.lyrics_offset_ms = settings.lyrics_offset_ms;
            o.record_search_history = settings.record_search_history;
            o.recent_searches = settings.recent_searches;
            o.equalizer.enabled = settings.equalizer_enabled;
            o.equalizer.preamp = settings.equalizer_profile.preamp.clamp(-20.0, 12.0);
            for band in settings
                .equalizer_profile
                .bands
                .iter()
                .filter(|band| band.enabled)
            {
                let center = [
                    32.0f32, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
                ];
                if let Some(index) = center
                    .iter()
                    .position(|frequency| (frequency - band.frequency).abs() <= 2.0)
                {
                    o.equalizer.gains[index] = band.gain.clamp(-12.0, 12.0);
                }
            }
            o.player = settings.player_customization;
            let assets = dir.join("player-assets");
            let target = target.join("player-assets");
            let install = |name: &str| copy_asset(&assets, &target, name, 8 * 1024 * 1024);
            for item in &mut o.player.diy.stickers {
                if item.kind == crate::preferences::StickerKind::Image && !install(&item.source) {
                    item.source.clear();
                }
            }
            o.player.icons.retain(|_, icon| install(&icon.file));
            o.normalize();
        }
        if let Some(json) = db
            .query_row(
                "SELECT checkpointJson FROM playback_checkpoint WHERE id = 1",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .ok()
            .flatten()
            && let Ok(checkpoint) = serde_json::from_str::<OldQueue>(&json)
        {
            library.playback.shuffle = checkpoint.shuffle_enabled;
            library.playback.repeat = match checkpoint.repeat_mode.as_str() {
                "ALL" => crate::playback::Repeat::All,
                "ONE" => crate::playback::Repeat::One,
                _ => crate::playback::Repeat::Off,
            };
            for (index, entry) in checkpoint.queue.into_iter().enumerate() {
                let Some(file) = paths.get(&entry.request.identity()).cloned() else {
                    continue;
                };
                match (index as i64).cmp(&checkpoint.current_index.unwrap_or(-1)) {
                    std::cmp::Ordering::Less => library.playback.past.push(file),
                    std::cmp::Ordering::Equal => library.playback.current = Some(file),
                    std::cmp::Ordering::Greater if entry.queue_origin == "MANUAL" => {
                        library.playback.manual.push_back(file)
                    }
                    std::cmp::Ordering::Greater => library.playback.automatic.push_back(file),
                }
            }
            if library.playback.current.is_some() {
                library.playback.position_ms = checkpoint.position_ms;
            }
            library.playback.remember_context();
        }
    }
    Ok(Imported {
        library,
        unavailable,
    })
}

fn import_art(path: PathBuf, directory: &Path) -> Option<PathBuf> {
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    cache_art(&bytes, directory).ok()
}

fn snapshot_db(dir: &Path, name: &str) -> Result<(tempfile::TempDir, Connection)> {
    let staging = tempfile::tempdir()?;
    fs::copy(dir.join(name), staging.path().join(name))?;
    let wal = format!("{name}-wal");
    if dir.join(&wal).is_file() {
        fs::copy(dir.join(&wal), staging.path().join(wal))?;
    }
    let db =
        Connection::open_with_flags(staging.path().join(name), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    Ok((staging, db))
}

#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct OldSettings {
    volume: f32,
    dark_theme: bool,
    desktop_media_sharing_enabled: bool,
    crossfade_enabled: bool,
    crossfade_duration_ms: u64,
    auto_mix_enabled: bool,
    appearance: crate::preferences::Appearance,
    player_customization: crate::preferences::Customization,
    reduced_motion: bool,
    lyrics_font_size: f32,
    lyrics_offset_ms: i64,
    record_search_history: bool,
    recent_searches: Vec<String>,
    equalizer_enabled: bool,
    equalizer_profile: OldEq,
}

impl Default for OldSettings {
    fn default() -> Self {
        Self {
            volume: 1.0,
            dark_theme: false,
            desktop_media_sharing_enabled: false,
            crossfade_enabled: false,
            crossfade_duration_ms: 5000,
            auto_mix_enabled: false,
            appearance: Default::default(),
            player_customization: Default::default(),
            reduced_motion: false,
            lyrics_font_size: 30.0,
            lyrics_offset_ms: 0,
            record_search_history: true,
            recent_searches: Vec::new(),
            equalizer_enabled: false,
            equalizer_profile: OldEq::default(),
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct OldEq {
    preamp: f32,
    bands: Vec<OldBand>,
}

#[derive(Deserialize)]
struct OldBand {
    frequency: f32,
    gain: f32,
    #[serde(default = "yes")]
    enabled: bool,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OldQueue {
    #[serde(default)]
    queue: Vec<OldEntry>,
    current_index: Option<i64>,
    #[serde(default)]
    position_ms: u64,
    #[serde(default)]
    repeat_mode: String,
    #[serde(default)]
    shuffle_enabled: bool,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct OldEntry {
    #[serde(flatten)]
    request: LegacyRequest,
    queue_origin: String,
}

fn copy_asset(source: &Path, target: &Path, name: &str, limit: u64) -> bool {
    if !crate::preferences::safe_name(name) {
        return false;
    }
    let file = source.join(name);
    if !file
        .metadata()
        .is_ok_and(|meta| meta.is_file() && meta.len() <= limit)
    {
        return false;
    }
    fs::create_dir_all(target).is_ok()
        && (target.join(name).is_file() || fs::copy(file, target.join(name)).is_ok())
}

pub fn location() -> PathBuf {
    if let Some(dir) = std::env::var_os("CONVX_DESKTOP_DATA_DIR") {
        return dir.into();
    }
    #[cfg(windows)]
    if let Some(dir) = std::env::var_os("APPDATA") {
        return PathBuf::from(dir).join("Convx");
    }
    crate::library::xdg_data().join("convx")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_history_daily_counts_and_playlist_order_without_touching_source() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let media = dir.path().join("media-index.json");
        let first = dir.path().join("a.flac");
        let second = dir.path().join("b.flac");
        fs::write(&first, [])?;
        fs::write(&second, [])?;
        let first = first.canonicalize()?;
        let second = second.canonicalize()?;
        let json = serde_json::to_vec(&serde_json::json!({
            "tracks":[{"id":"file-a","filePath":first,"title":"A","playCount":2},
                      {"id":"file-b","filePath":second,"title":"B","lastPlayedAt":1234,
                       "downloadedFrom":{"providerId":"youtube_music","id":"download"}}],
            "listeningDays":{"2026-11-02":[{"id":{"providerId":"youtube_music","value":"download"},"plays":1,"millis":500}]},
            "files": [first]
        }))?;
        fs::write(&media, &json)?;
        let path = dir.path().join("client-library.db");
        {
            let db = Connection::open(&path)?;
            db.execute_batch("CREATE TABLE music_library_playlist(id TEXT, name TEXT, isLocal INT);
                CREATE TABLE music_library_playlist_entry(id INT, playlistId TEXT, songId TEXT, position INT);
                INSERT INTO music_library_playlist VALUES ('p','Mix',1);
                INSERT INTO music_library_playlist_entry VALUES
                  (1,'p','file-a',1),(2,'p','catalog:youtube_music:download',0),(3,'p','gone',2);")?;
        }
        let preferences = dir.path().join("client-playback-settings.db");
        Connection::open(&preferences)?.execute_batch(r#"
            CREATE TABLE playback_settings(id INT, settingsJson TEXT);
            CREATE TABLE playback_checkpoint(id INT, checkpointJson TEXT);
            INSERT INTO playback_settings VALUES (1, '{"volume":0.42,"darkTheme":true,"appearance":{"glassEnabled":false},
                "equalizerEnabled":true,"equalizerProfile":{"preamp":-2,"bands":[{"frequency":1000,"gain":3}]}}');
            INSERT INTO playback_checkpoint VALUES (1, '{"currentIndex":0,"positionMs":321,"repeatMode":"ALL",
                "queue":[{"providerId":"local","id":"file-a"},
                         {"providerId":"youtube_music","id":"download","queueOrigin":"MANUAL"}]}');
        "#)?;
        let before = fs::read(&path)?;
        let settings_before = fs::read(&preferences)?;
        let imported = read(dir.path(), &dir.path().join("art"))?;
        let library = imported.library;
        assert_eq!(library.playlists[0].tracks, [second.clone(), first.clone()]);
        assert_eq!(library.history[&second], 1234);
        assert_eq!(library.days.values().next().unwrap()[&second].millis, 500);
        assert!(library.files.contains(&first));
        assert_eq!(library.volume, 0.42);
        assert!(library.dark && library.offline.equalizer.enabled);
        assert!(!library.offline.appearance.glass_enabled);
        assert_eq!(library.offline.equalizer.gains[5], 3.0);
        assert_eq!(library.playback.current.as_ref(), Some(&first));
        assert_eq!(library.playback.manual.front(), Some(&second));
        assert_eq!(library.playback.position_ms, 321);
        assert_eq!(library.playback.repeat, crate::playback::Repeat::All);
        assert_eq!(imported.unavailable, 1);
        assert_eq!(fs::read(&media)?, json);
        assert_eq!(fs::read(&path)?, before);
        assert_eq!(fs::read(&preferences)?, settings_before);
        Ok(())
    }
}
