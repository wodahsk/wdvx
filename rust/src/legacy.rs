//! Read-only import from wdvx 0.4.2's media index and local playlist database.

use crate::library::{Collection, Library, Listening, Result, Track, cache_art};
use chrono::NaiveDate;
use rusqlite::{Connection, OpenFlags};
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
    library
        .folders
        .extend(index.folders.into_iter().filter(|path| path.is_absolute()));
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
            artwork: old.artwork_path.filter(|art| art.is_absolute()),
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
        let copy = tempfile::tempdir()?;
        for name in ["client-library.db", "client-library.db-wal"] {
            let source = dir.join(name);
            if source.exists() {
                fs::copy(source, copy.path().join(name))?;
            }
        }
        let db = Connection::open_with_flags(
            copy.path().join("client-library.db"),
            OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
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
                .and_then(|path| File::open(path).ok())
                .and_then(|file| {
                    let mut bytes = Vec::new();
                    file.take(16 * 1024 * 1024 + 1)
                        .read_to_end(&mut bytes)
                        .ok()?;
                    cache_art(&bytes, artwork_dir).ok()
                });
            library.playlists.push(Collection {
                id: number as u64 + 1,
                title,
                tracks,
                artwork: cover,
                favorite: false,
            });
        }
    }
    Ok(Imported {
        library,
        unavailable,
    })
}

pub fn location() -> PathBuf {
    std::env::var_os("CONVX_DESKTOP_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::library::xdg_data().join("convx"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_history_daily_counts_and_playlist_order_without_touching_source() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let media = dir.path().join("media-index.json");
        let json = br#"{
            "tracks":[{"id":"file:/music/a.flac","filePath":"/music/a.flac","title":"A","playCount":2},
                      {"id":"legacy-file","filePath":"/music/b.flac","title":"B","lastPlayedAt":1234,
                       "downloadedFrom":{"providerId":"youtube_music","id":"download"}}],
            "listeningDays":{"2026-11-02":[{"id":{"providerId":"youtube_music","value":"download"},"plays":1,"millis":500}]}
        }"#;
        fs::write(&media, json)?;
        let path = dir.path().join("client-library.db");
        {
            let db = Connection::open(&path)?;
            db.execute_batch("CREATE TABLE music_library_playlist(id TEXT, name TEXT, isLocal INT);
                CREATE TABLE music_library_playlist_entry(id INT, playlistId TEXT, songId TEXT, position INT);
                INSERT INTO music_library_playlist VALUES ('p','Mix',1);
                INSERT INTO music_library_playlist_entry VALUES
                  (1,'p','file:/music/a.flac',1),(2,'p','catalog:youtube_music:download',0),(3,'p','gone',2);")?;
        }
        let before = fs::read(&path)?;
        let imported = read(dir.path(), &dir.path().join("art"))?;
        assert_eq!(
            imported.library.playlists[0].tracks,
            ["/music/b.flac", "/music/a.flac"].map(PathBuf::from)
        );
        assert_eq!(imported.library.history[Path::new("/music/b.flac")], 1234);
        assert_eq!(
            imported.library.days.values().next().unwrap()[Path::new("/music/b.flac")].millis,
            500
        );
        assert_eq!(imported.unavailable, 1);
        assert_eq!(fs::read(&media)?, json);
        assert_eq!(fs::read(&path)?, before);
        Ok(())
    }
}
