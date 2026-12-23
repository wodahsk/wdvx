use crate::{
    analysis::TrackAnalysis,
    audio_converter::{self, Format},
    charts::{self, Charts, Period},
    file_dialog, legacy,
    library::{self, AlbumKey, Collection, Library, Result, Track},
    mpris::Session,
    playback::{Player, Queue, Repeat},
    transition::{self, Mode as TransitionMode},
};
use chrono::{DateTime, Local};
use eframe::egui::{
    self, Align, Color32, Context, Frame, Id, Key, Layout, RichText, ScrollArea, Sense,
    TextureHandle, Ui, Vec2,
};
use souvlaki::{MediaControlEvent, SeekDirection};
#[cfg(feature = "complete")]
mod classic;
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
enum Page {
    #[default]
    Songs,
    #[cfg(feature = "complete")]
    Search,
    #[cfg(feature = "complete")]
    AllSongs,
    #[cfg(feature = "complete")]
    Folder(PathBuf),
    Recent,
    Albums,
    Album(AlbumKey),
    CustomAlbum(u64),
    Artists,
    Artist(String),
    Playlists,
    Playlist(u64),
    Favorites,
    Downloads,
    History,
    Charts,
    Settings,
}

#[derive(Clone)]
enum Entry {
    Track(PathBuf),
    Group(Page),
}

enum Action {
    Open(Page),
    Play(Entry, bool),
    Queue(Entry),
    AddToPlaylist(Entry),
    Favorite(Entry),
    Rename(Page),
    Delete(Page),
    EditAlbum(u64),
    Cover(Page),
    AutomaticCover(Page),
    Remove(Page, usize),
    Move(Page, usize, usize),
}

enum Dialog {
    AddToPlaylist(Vec<PathBuf>, String),
    Rename(Page, String),
    Delete(Page),
    EditAlbum(Option<u64>, String, Vec<PathBuf>, String),
}

enum Job {
    Scan {
        folders: Vec<PathBuf>,
        explicit: Vec<PathBuf>,
        tracks: Vec<(PathBuf, Track)>,
        play: bool,
    },
    Import(Box<legacy::Imported>),
    Cover(Page, PathBuf),
    Converted(usize),
    Analyzed(PathBuf, Option<TrackAnalysis>),
    #[cfg(feature = "complete")]
    Preset(Box<crate::preferences::preset::Desktop>),
    #[cfg(feature = "complete")]
    PlayerAsset(classic::AssetKind, String),
    #[cfg(feature = "complete")]
    Font(String),
    #[cfg(feature = "complete")]
    Notice(String),
    #[cfg(any(feature = "complete", target_os = "android"))]
    ConverterFiles(Vec<PathBuf>),
    #[cfg(any(feature = "complete", target_os = "android"))]
    ConverterFolder(PathBuf),
    Cancelled,
}

#[derive(Default)]
struct View {
    key: Option<(Page, String, u64)>,
    songs: Vec<PathBuf>,
    groups: Vec<(Page, String, bool)>,
}

pub struct App {
    library: Library,
    dir: PathBuf,
    context: Context,
    can_save: bool,
    dirty: bool,
    saved_at: Instant,
    revision: u64,
    page: Page,
    back: Vec<Page>,
    mobile_menu: bool,
    filter: String,
    view: View,
    artwork: HashMap<PathBuf, Option<TextureHandle>>,
    queue: Queue,
    player: Player,
    show_queue: bool,
    show_lyrics: bool,
    lyrics: Vec<(Option<Duration>, String)>,
    seek_preview: Option<f64>,
    dialog: Option<Dialog>,
    message: String,
    work: Option<Receiver<Result<Job>>>,
    manual_path: String,
    import_path: String,
    convert_paths: String,
    output_path: String,
    format: Format,
    period: Period,
    chart_category: usize,
    chart_data: Option<(Period, chrono::NaiveDate, u64, Charts)>,
    last_sample: Instant,
    listening_to: Option<PathBuf>,
    session: Option<Session>,
    window: Option<isize>,
    analyzing: HashSet<PathBuf>,
    last_publish: Instant,
    last_pos: Duration,
    sleep_until: Option<Instant>,
    sleep_at_end: bool,
    control: Option<std::sync::mpsc::Receiver<crate::control::ControlRequest>>,
    #[cfg(feature = "complete")]
    classic: classic::State,
}

impl App {
    pub fn new(context: &eframe::CreationContext<'_>, dir: PathBuf, files: Vec<PathBuf>) -> Self {
        let (mut library, can_save, message) = match Library::load(&dir) {
            Ok(library) => (library, true, String::new()),
            Err(error) => (
                Library::default(),
                false,
                format!("The library couldn't be read; saving is disabled: {error}"),
            ),
        };
        let queue = std::mem::take(&mut library.playback);
        let control = if cfg!(target_os = "android") {
            None
        } else {
            crate::control::serve(&dir)
        };
        #[cfg(windows)]
        let window = {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            context
                .window_handle()
                .ok()
                .and_then(|handle| match handle.as_raw() {
                    RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
                    _ => None,
                })
        };
        #[cfg(not(windows))]
        let window = None;
        let mut app = Self {
            library,
            dir,
            context: context.egui_ctx.clone(),
            can_save,
            message,
            dirty: false,
            saved_at: Instant::now(),
            revision: 0,
            page: Page::Songs,
            back: Vec::new(),
            mobile_menu: false,
            filter: String::new(),
            view: View::default(),
            artwork: HashMap::new(),
            queue,
            player: Player::default(),
            show_queue: false,
            show_lyrics: false,
            lyrics: Vec::new(),
            seek_preview: None,
            dialog: None,
            work: None,
            manual_path: String::new(),
            import_path: legacy::location().display().to_string(),
            convert_paths: String::new(),
            output_path: String::new(),
            format: Format::default(),
            period: Period::All,
            chart_category: 0,
            chart_data: None,
            last_sample: Instant::now(),
            listening_to: None,
            session: None,
            window,
            analyzing: HashSet::new(),
            last_publish: Instant::now(),
            last_pos: Duration::ZERO,
            sleep_until: None,
            sleep_at_end: false,
            control,
            #[cfg(feature = "complete")]
            classic: classic::State::default(),
        };
        #[cfg(feature = "complete")]
        app.player.set_equalizer(&app.library.offline.equalizer);
        app.theme();
        #[cfg(feature = "complete")]
        app.set_font();
        app.share_playback();
        if !files.is_empty() {
            app.scan(files, true);
        }
        app
    }

    #[cfg(not(feature = "complete"))]
    fn theme(&self) {
        let mut visuals = if self.library.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        if self.library.dark {
            visuals.panel_fill = Color32::from_rgb(28, 28, 32);
            visuals.window_fill = Color32::from_rgb(40, 40, 46);
        }
        visuals.selection.bg_fill = Color32::from_rgb(166, 43, 66);
        if cfg!(target_os = "android") {
            self.context.set_theme(if self.library.dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            });
            self.context
                .style_mut(|style| style.spacing.interact_size.y = 32.0);
        }
        self.context.set_visuals(visuals);
    }

    fn save(&mut self) {
        if !self.can_save || !self.dirty {
            return;
        }
        self.saved_at = Instant::now();
        if self.player.loaded() {
            self.queue.position_ms = self.player.position().as_millis() as u64;
        }
        self.library.playback = self.queue.clone();
        match self.library.save(&self.dir) {
            Ok(()) => {
                self.dirty = false;
                self.chart_data = None;
            }
            Err(error) => self.message = format!("Couldn't save the library: {error}"),
        }
    }

    fn changed(&mut self) {
        self.revision += 1;
        self.dirty = true;
    }

    fn go(&mut self, page: Page) {
        self.mobile_menu = false;
        if page != self.page {
            #[cfg(feature = "complete")]
            self.clear_forward();
            self.back.push(std::mem::replace(&mut self.page, page));
            self.filter.clear();
        }
    }

    fn job(&mut self, run: impl FnOnce() -> Result<Job> + Send + 'static) {
        if self.work.is_some() {
            return;
        }
        let (send, receive) = mpsc::channel();
        let context = self.context.clone();
        std::thread::spawn(move || {
            let _ = send.send(run());
            context.request_repaint();
        });
        self.work = Some(receive);
    }

    fn scan(&mut self, paths: Vec<PathBuf>, play: bool) {
        let art = self.dir.join("artwork");
        self.job(move || {
            #[cfg(target_os = "android")]
            for folder in paths.iter().filter(|path| path.is_dir()) {
                crate::android::refresh(folder)?;
            }
            scan_job(paths, &art, play)
        });
    }

    fn ensure_analysis(&mut self, path: &Path) {
        if self.work.is_some() || self.analyzing.contains(path) {
            return;
        }
        let needs = self
            .library
            .tracks
            .get(path)
            .is_some_and(|track| track.analysis.is_none());
        if !needs {
            return;
        }
        self.analyzing.insert(path.to_path_buf());
        let owned = path.to_path_buf();
        self.job(move || {
            Ok(Job::Analyzed(
                owned.clone(),
                crate::analysis::analyze(&owned),
            ))
        });
    }

    fn browse_music(&mut self, folder: bool) {
        let art = self.dir.join("artwork");
        self.job(move || {
            let paths = if folder {
                file_dialog::music_folders()?
            } else {
                file_dialog::files("Audio", file_dialog::AUDIO, true)?
            };
            match paths {
                Some(paths) => scan_job(paths, &art, false),
                None => Ok(Job::Cancelled),
            }
        });
    }

    fn finish_job(&mut self) {
        let Some(work) = &self.work else { return };
        let result = match work.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("The background task stopped".into()),
        };
        self.work = None;
        match result {
            Err(error) => {
                self.analyzing.clear();
                self.message = error.to_string();
            }
            Ok(Job::Cancelled) => {}
            Ok(Job::Scan {
                folders,
                explicit,
                tracks,
                play,
            }) => {
                let files: Vec<_> = tracks.iter().map(|(path, _)| path.clone()).collect();
                self.library.folders.extend(folders);
                self.library.files.extend(explicit);
                self.library.scan(tracks);
                if cfg!(feature = "complete") && !files.is_empty() {
                    self.message.clear();
                } else {
                    self.message = format!("{} audio files indexed.", files.len());
                }
                self.changed();
                self.save();
                if play {
                    self.play_group(files, 0, false);
                }
            }
            Ok(Job::Import(result)) => self.merge_import(*result),
            Ok(Job::Cover(page, artwork)) => {
                if let Some(collection) = self.collection_mut(&page) {
                    collection.artwork = Some(artwork);
                    self.changed();
                    self.save();
                }
            }
            Ok(Job::Converted(count)) => self.message = format!("Converted {count} files."),
            #[cfg(feature = "complete")]
            Ok(Job::Notice(message)) => self.message = message,
            #[cfg(feature = "complete")]
            Ok(Job::Preset(preset)) => {
                self.library.offline.appearance = preset.appearance;
                self.library.offline.player = preset.player;
                self.library.dark = preset.dark_theme;
                self.library.offline.lyrics_font_size = preset.lyrics_font_size;
                self.library.offline.normalize();
                self.theme();
                self.set_font();
                self.dirty = true;
                self.save();
            }
            #[cfg(feature = "complete")]
            Ok(Job::Font(name)) => {
                self.library.offline.appearance.custom_font_file = Some(name);
                self.set_font();
                self.dirty = true;
                self.save();
            }
            #[cfg(feature = "complete")]
            Ok(Job::PlayerAsset(kind, name)) => self.add_player_asset(kind, name),
            #[cfg(any(feature = "complete", target_os = "android"))]
            Ok(Job::ConverterFiles(paths)) => {
                self.convert_paths = paths
                    .iter()
                    .map(|path| path.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("\n");
            }
            #[cfg(any(feature = "complete", target_os = "android"))]
            Ok(Job::ConverterFolder(path)) => self.output_path = path.display().to_string(),
            Ok(Job::Analyzed(path, analysis)) => {
                self.analyzing.remove(&path);
                if let Some(analysis) = analysis {
                    if let Some(track) = self.library.tracks.get_mut(&path) {
                        track.analysis = Some(analysis);
                    }
                    self.changed();
                    self.save();
                }
            }
        }
    }

    fn merge_import(&mut self, imported: legacy::Imported) {
        if self.library.legacy_imported {
            return;
        }
        let old = imported.library;
        let new_profile = self.library.tracks.is_empty() && self.library.playlists.is_empty();
        if new_profile {
            self.library.offline = old.offline.clone();
            self.library.crossfade_enabled = old.crossfade_enabled;
            self.library.crossfade_duration_ms = old.crossfade_duration_ms;
            self.library.automix_enabled = old.automix_enabled;
            self.library.dark = old.dark;
            self.library.volume = old.volume;
            self.library.share_playback = old.share_playback;
            if self.queue.current.is_none() && self.queue.manual.is_empty() {
                self.queue = old.playback.clone();
            }
            #[cfg(feature = "complete")]
            {
                self.player.set_equalizer(&self.library.offline.equalizer);
                self.set_font();
            }
            self.theme();
            self.share_playback();
        }
        self.library.folders.extend(old.folders);
        self.library.files.extend(old.files);
        for (path, track) in old.tracks {
            self.library.tracks.entry(path).or_insert(track);
        }
        self.library.favorite_tracks.extend(old.favorite_tracks);
        self.library.favorite_albums.extend(old.favorite_albums);
        self.library.favorite_artists.extend(old.favorite_artists);
        for (file, time) in old.history {
            let stamp = self.library.history.entry(file).or_default();
            *stamp = (*stamp).max(time);
        }
        for (file, total) in old.totals {
            *self.library.totals.entry(file).or_default() += total;
        }
        for (date, day) in old.days {
            let entries = self.library.days.entry(date).or_default();
            for (file, amount) in day {
                *entries.entry(file).or_default() += amount;
            }
        }
        for mut playlist in old.playlists {
            playlist.id = next_id(&self.library.playlists);
            self.library.playlists.push(playlist);
        }
        for mut album in old.custom_albums {
            album.id = next_id(&self.library.custom_albums);
            self.library.custom_albums.push(album);
        }
        self.library.legacy_imported = true;
        self.message = format!(
            "Library imported. {} entries without a local path were skipped.",
            imported.unavailable
        );
        self.changed();
        self.save();
    }

    fn collection(&self, page: &Page) -> Option<&Collection> {
        match page {
            Page::Playlist(id) => self.library.playlists.iter().find(|entry| entry.id == *id),
            Page::CustomAlbum(id) => self
                .library
                .custom_albums
                .iter()
                .find(|entry| entry.id == *id),
            _ => None,
        }
    }

    fn collection_mut(&mut self, page: &Page) -> Option<&mut Collection> {
        match page {
            Page::Playlist(id) => self
                .library
                .playlists
                .iter_mut()
                .find(|entry| entry.id == *id),
            Page::CustomAlbum(id) => self
                .library
                .custom_albums
                .iter_mut()
                .find(|entry| entry.id == *id),
            _ => None,
        }
    }

    fn title(&self, page: &Page) -> String {
        match page {
            Page::Songs => "Local Music".into(),
            #[cfg(feature = "complete")]
            Page::Search => "Search".into(),
            #[cfg(feature = "complete")]
            Page::AllSongs => "Songs".into(),
            #[cfg(feature = "complete")]
            Page::Folder(path) => path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into(),
            Page::Recent => "Recently Added".into(),
            Page::Albums => "Albums".into(),
            Page::Artists => "Artists".into(),
            Page::Playlists => "Playlists".into(),
            Page::Favorites => "Favourite Songs".into(),
            Page::Downloads => "Downloads".into(),
            Page::History => "History".into(),
            Page::Charts => "Charts".into(),
            Page::Settings => "Settings".into(),
            Page::Artist(name) => name.clone(),
            Page::Album(key) => self
                .library
                .tracks
                .values()
                .find(|track| track.album_key().as_ref() == Some(key))
                .map_or_else(|| key.1.clone(), |track| track.album.clone()),
            Page::Playlist(_) | Page::CustomAlbum(_) => self
                .collection(page)
                .map_or("Collection", |list| &list.title)
                .into(),
        }
    }

    fn tracks(&self, page: &Page) -> Vec<PathBuf> {
        match page {
            Page::Album(key) => self.library.album_tracks(key),
            Page::CustomAlbum(_) | Page::Playlist(_) => self
                .collection(page)
                .map(|list| {
                    list.tracks
                        .iter()
                        .filter(|path| self.library.tracks.contains_key(*path))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default(),
            Page::History => {
                let mut history: Vec<_> = self.library.history.iter().collect();
                history.sort_by_key(|(_, stamp)| std::cmp::Reverse(**stamp));
                history.into_iter().map(|(file, _)| file.clone()).collect()
            }
            _ => {
                let mut rows: Vec<_> = self
                    .library
                    .tracks
                    .iter()
                    .filter(|(path, track)| match page {
                        Page::Favorites => self.library.favorite_tracks.contains(*path),
                        Page::Downloads => track.downloaded,
                        #[cfg(feature = "complete")]
                        Page::Folder(folder) => path.starts_with(folder),
                        Page::Artist(name) => track.artists.iter().any(|artist| {
                            artist.eq_ignore_ascii_case(name)
                                || artist.to_lowercase() == name.to_lowercase()
                        }),
                        _ => true,
                    })
                    .collect();
                if *page == Page::Recent {
                    rows.sort_by_key(|(_, track)| std::cmp::Reverse(track.added_at));
                } else {
                    rows.sort_by_cached_key(|(_, track)| track.title.to_lowercase());
                }
                rows.into_iter().map(|(path, _)| path.clone()).collect()
            }
        }
    }

    fn refresh_view(&mut self) {
        let key = (self.page.clone(), self.filter.to_lowercase(), self.revision);
        if self.view.key.as_ref() == Some(&key) {
            return;
        }
        let query = &key.1;
        let mut groups = Vec::new();
        match self.page {
            Page::Albums => {
                let mut seen = HashSet::new();
                for track in self.library.tracks.values() {
                    if let Some(album) = track.album_key()
                        && seen.insert(album.clone())
                    {
                        let favorite = self.library.favorite_albums.contains(&album);
                        groups.push((Page::Album(album), track.album.clone(), favorite));
                    }
                }
                groups.extend(self.library.custom_albums.iter().map(|list| {
                    (
                        Page::CustomAlbum(list.id),
                        list.title.clone(),
                        list.favorite,
                    )
                }));
            }
            Page::Artists => {
                let mut seen = HashSet::new();
                for name in self
                    .library
                    .tracks
                    .values()
                    .flat_map(|track| &track.artists)
                {
                    let id = name.to_lowercase();
                    if seen.insert(id.clone()) {
                        groups.push((
                            Page::Artist(name.clone()),
                            name.clone(),
                            self.library.favorite_artists.contains(&id),
                        ));
                    }
                }
            }
            Page::Playlists => groups.extend(
                self.library
                    .playlists
                    .iter()
                    .map(|list| (Page::Playlist(list.id), list.title.clone(), false)),
            ),
            _ => {}
        }
        groups.retain(|(page, title, _)| {
            let label = match page {
                Page::Album(album) => format!("{} {}", album.0, title.to_lowercase()),
                _ => title.to_lowercase(),
            };
            query.split_whitespace().all(|term| label.contains(term))
        });
        groups.sort_by_cached_key(|(_, title, favorite)| (!*favorite, title.to_lowercase()));
        let songs = if matches!(
            self.page,
            Page::Albums | Page::Artists | Page::Playlists | Page::Charts | Page::Settings
        ) {
            Vec::new()
        } else {
            self.tracks(&self.page)
                .into_iter()
                .filter(|path| {
                    self.library
                        .tracks
                        .get(path)
                        .is_some_and(|track| track.matches(query))
                })
                .collect()
        };
        self.view = View {
            key: Some(key),
            songs,
            groups,
        };
    }

    fn share_playback(&mut self) {
        if !self.library.share_playback {
            self.session = None;
        } else {
            match Session::open(self.context.clone(), self.window) {
                Ok(session) => {
                    self.session = Some(session);
                    self.publish_playback(true);
                }
                Err(error) => {
                    self.library.share_playback = false;
                    self.message = error;
                }
            }
        }
    }

    fn publish_playback(&mut self, metadata: bool) {
        if let Some(session) = &mut self.session {
            if metadata {
                session.track(
                    self.queue
                        .current
                        .as_ref()
                        .and_then(|path| self.library.tracks.get(path)),
                    self.player.duration,
                );
            }
            session.status(
                self.player.loaded().then(|| self.player.playing()),
                self.player.position(),
            );
            session.volume(self.library.volume);
            self.last_publish = Instant::now();
        }
    }

    fn account_listening(&mut self) {
        let wall = Local::now();
        let elapsed = self.last_sample.elapsed().min(Duration::from_secs(1));
        self.last_sample = Instant::now();
        if let Some(path) = &self.listening_to {
            let millis = elapsed.as_millis() as u64;
            if millis > 0 {
                let start = wall - chrono::TimeDelta::milliseconds(millis as i64);
                if start.date_naive() == wall.date_naive() {
                    self.library.record(path, wall, 0, millis);
                } else {
                    let today = u64::from(wall.timestamp_subsec_millis()).min(millis);
                    self.library.record(path, start, 0, millis - today);
                    self.library.record(path, wall, 0, today);
                }
                self.dirty = true;
            }
        }
        self.listening_to = self.queue.current.clone().filter(|_| self.player.playing());
    }

    fn started(&mut self, path: &Path) {
        if self.library.automix_enabled {
            self.ensure_analysis(path);
        }
        self.lyrics = local_lyrics(path);
        if self.lyrics.is_empty()
            && let Some(text) = self
                .library
                .tracks
                .get(path)
                .and_then(|track| track.lyrics.as_deref())
        {
            self.lyrics = parse_lyrics(text);
        }
        self.library.record(path, Local::now(), 1, 0);
        self.listening_to = Some(path.to_owned());
        self.last_sample = Instant::now();
        self.last_pos = self.player.position();
        self.changed();
        self.publish_playback(true);
    }

    fn begin(&mut self, path: &Path, position_ms: u64) {
        self.begin_inner(path, position_ms, None);
    }

    fn begin_inner(
        &mut self,
        path: &Path,
        position_ms: u64,
        fade: Option<(Duration, Duration, f32)>,
    ) {
        self.queue.position_ms = position_ms;
        self.dirty = true;
        self.listening_to = None;
        self.lyrics.clear();
        self.seek_preview = None;
        let duration = self
            .library
            .tracks
            .get(path)
            .map_or(0, |track| track.duration_ms);
        let played = match fade {
            Some((fade_duration, cue, rate)) => self.player.play_crossfade(
                path,
                self.library.volume,
                duration,
                fade_duration,
                cue,
                rate,
            ),
            None => self.player.play(
                path,
                self.library.volume,
                duration,
                Duration::from_millis(position_ms),
            ),
        };
        match played {
            Ok(true) => self.started(path),
            Ok(false) => self.publish_playback(true),
            Err(error) => {
                self.player.stop();
                self.message = format!(
                    "Couldn't play {}: {error}",
                    path.file_name().unwrap_or_default().to_string_lossy()
                );
                self.publish_playback(true);
            }
        }
    }

    fn play_group(&mut self, tracks: Vec<PathBuf>, index: usize, shuffle: bool) {
        self.account_listening();
        if let Some(track) = self.queue.start(tracks, index, shuffle) {
            self.begin(&track, 0);
        }
    }

    fn next(&mut self, natural: bool) {
        self.account_listening();
        if let Some(track) = self.queue.advance(natural) {
            self.begin(&track, 0);
        } else if natural {
            self.listening_to = None;
            self.queue.position_ms = 0;
            self.publish_playback(false);
            self.save();
        }
    }

    fn maybe_start_crossfade(&mut self) {
        let mode = TransitionMode::from_settings(
            self.library.crossfade_enabled,
            self.library.automix_enabled,
        );
        if self.sleep_at_end
            || mode == TransitionMode::Off
            || !self.player.playing()
            || !self.player.loaded()
            || self.player.ended()
            || self.player.loading()
        {
            return;
        }
        let Some(current_path) = self.queue.current.clone() else {
            return;
        };
        let Some(next_path) = self.queue.peek_next(true) else {
            return;
        };
        if mode == TransitionMode::Smart {
            self.ensure_analysis(&current_path);
            self.ensure_analysis(&next_path);
        }
        let (plan, preload) = {
            let Some(current) = self.library.tracks.get(&current_path) else {
                return;
            };
            let Some(next) = self.library.tracks.get(&next_path) else {
                return;
            };
            let duration = self
                .player
                .duration
                .map(|d| d.as_secs_f64())
                .filter(|d| *d > 0.0)
                .unwrap_or(current.duration_ms as f64 / 1000.0);
            let sequential = current.album_key().is_some()
                && current.album_key() == next.album_key()
                && matches!((current.number, next.number), (Some(c), Some(n)) if n == c + 1);
            let plan = transition::plan(
                mode,
                duration,
                self.player.position().as_secs_f64(),
                self.library.crossfade_duration_ms as f64 / 1000.0,
                current.analysis.as_ref(),
                next.analysis.as_ref(),
                current,
                next,
                sequential,
            );
            let preload = duration - self.player.position().as_secs_f64() <= plan.fade + 10.0;
            (plan, preload)
        };
        if preload {
            self.player.ensure_preload(&next_path);
        }
        if !plan.should_start || plan.fade <= 0.0 {
            return;
        }
        self.account_listening();
        if let Some(next) = self.queue.advance(true) {
            self.begin_inner(
                &next,
                (plan.cue * 1000.0) as u64,
                Some((
                    Duration::from_secs_f64(plan.fade),
                    Duration::from_secs_f64(plan.cue),
                    plan.rate,
                )),
            );
        }
    }

    fn previous(&mut self) {
        self.account_listening();
        if self.player.position() > Duration::from_secs(3) && self.player.loaded() {
            self.seek(Duration::ZERO);
        } else if let Some(track) = self.queue.previous() {
            self.begin(&track, 0);
        } else if self.player.loaded() {
            self.seek(Duration::ZERO);
        }
    }

    fn seek(&mut self, position: Duration) {
        if let Err(error) = self.player.seek(position) {
            self.message = format!("Couldn't seek: {error}");
        } else if self.player.loaded() {
            self.dirty = true;
        }
        self.last_pos = self.player.position();
        self.publish_playback(false);
    }

    fn pause(&mut self, paused: bool) {
        self.account_listening();
        if paused || self.player.loaded() && !self.player.ended() {
            self.player.pause(paused);
            self.listening_to = self.queue.current.clone().filter(|_| self.player.playing());
            self.publish_playback(false);
            if paused {
                self.save();
            }
        } else if !self.player.loading() {
            if let Some(path) = self.queue.current.clone() {
                self.begin(&path, self.queue.position_ms);
            } else {
                self.next(false);
            }
        }
    }

    fn tick(&mut self) {
        self.finish_job();
        let control_requests: Vec<crate::control::ControlRequest> = self
            .control
            .as_ref()
            .map(|control| {
                let mut requests = Vec::new();
                while let Ok(request) = control.try_recv() {
                    requests.push(request);
                }
                requests
            })
            .unwrap_or_default();
        for request in control_requests {
            let crate::control::ControlRequest::Command { action, respond } = request;
            match action.as_str() {
                "toggle_shuffle" => {
                    self.queue.toggle_shuffle();
                    self.dirty = true;
                }
                "cycle_repeat" => {
                    self.queue.repeat = self.queue.repeat.next();
                    self.dirty = true;
                }
                "rescan" => {
                    let folders: Vec<PathBuf> = self.library.folders.iter().cloned().collect();
                    if !folders.is_empty() {
                        self.scan(folders, false);
                    }
                }
                _ => {}
            }
            let repeat = match self.queue.repeat {
                Repeat::Off => "Off",
                Repeat::All => "All",
                Repeat::One => "One",
            };
            let _ = respond.send(crate::control::ControlState {
                shuffle: self.queue.shuffle,
                repeat,
                current_path: self
                    .queue
                    .current
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned()),
                next_path: self
                    .queue
                    .peek_next(true)
                    .map(|p| p.to_string_lossy().into_owned()),
            });
        }
        let dt = self.last_sample.elapsed().min(Duration::from_secs(1));
        self.account_listening();
        self.player.tick(dt);
        match self.player.finish_loading(self.library.volume) {
            Ok(true) => {
                if let Some(path) = self.queue.current.clone() {
                    self.started(&path);
                }
            }
            Ok(false) => {}
            Err(error) => {
                self.player.stop();
                self.message = error.to_string();
                self.publish_playback(false);
            }
        }
        // The MPRIS backend reports the last published position verbatim
        // instead of extrapolating it, so refresh it while playing.
        if self.session.is_some()
            && self.player.playing()
            && self.last_publish.elapsed() >= Duration::from_secs(1)
        {
            self.publish_playback(false);
        }
        // Gapless (no crossfade): append the pre-decoded next track to
        // the current sink shortly before the end so it starts without
        // a pause; promote queue/metadata once it becomes audible.
        if self
            .sleep_until
            .is_some_and(|deadline| deadline <= Instant::now())
        {
            self.sleep_until = None;
            self.pause(true);
        }
        if !self.library.crossfade_enabled
            && !self.sleep_at_end
            && self.player.loaded()
            && !self.player.ended()
        {
            if let Some(queued) = self.player.queued_info() {
                let queued_path = queued.path.clone();
                let incoming = queued.into;
                let expected = self.queue.peek_next(true);
                if expected.as_ref() != Some(&queued_path) {
                    let playing_wrong_track = queued.started();
                    self.player.cancel_queued();
                    if playing_wrong_track {
                        self.player.stop();
                        self.next(true);
                    }
                } else if queued.started() {
                    self.player.take_queued();
                    self.account_listening();
                    if let Some(next) = self.queue.advance(true) {
                        self.queue.position_ms = 0;
                        self.player.duration = Some(incoming);
                        self.started(&next);
                    }
                }
            } else if let (Some(current_path), Some(next_path)) =
                (self.queue.current.clone(), self.queue.peek_next(true))
            {
                let duration = self.player.duration.unwrap_or_else(|| {
                    self.library
                        .tracks
                        .get(&current_path)
                        .map_or(Duration::ZERO, |t| Duration::from_millis(t.duration_ms))
                });
                if !duration.is_zero()
                    && duration.saturating_sub(self.player.position()) <= Duration::from_secs(10)
                {
                    self.player.ensure_preload(&next_path);
                    self.player.append_preloaded();
                }
            }
        }
        self.last_pos = self.player.position();
        self.maybe_start_crossfade();
        if self.player.ended() {
            self.player.stop();
            if std::mem::take(&mut self.sleep_at_end) {
                self.queue.position_ms = 0;
                self.listening_to = None;
                self.publish_playback(false);
                self.save();
            } else {
                self.next(true);
            }
        }
        if self.saved_at.elapsed() >= Duration::from_secs(15) {
            self.save();
        }
        while let Some(event) = self.session.as_ref().and_then(Session::event) {
            match event {
                MediaControlEvent::Play => self.pause(false),
                MediaControlEvent::Pause => self.pause(true),
                MediaControlEvent::Toggle => self.pause(self.player.playing()),
                MediaControlEvent::Next => self.next(false),
                MediaControlEvent::Previous => self.previous(),
                MediaControlEvent::Stop => {
                    self.player.stop();
                    self.listening_to = None;
                    self.publish_playback(false);
                }
                MediaControlEvent::SetPosition(position) => self.seek(position.0),
                MediaControlEvent::Seek(direction) => {
                    self.seek_relative(direction, Duration::from_secs(5))
                }
                MediaControlEvent::SeekBy(direction, span) => self.seek_relative(direction, span),
                MediaControlEvent::SetVolume(volume) if volume.is_finite() => {
                    self.library.volume = volume.clamp(0.0, 1.0) as f32;
                    self.player.volume(self.library.volume);
                    self.publish_playback(false);
                    self.dirty = true;
                }
                MediaControlEvent::Raise => {
                    self.context.send_viewport_cmd(egui::ViewportCommand::Focus)
                }
                MediaControlEvent::Quit => {
                    self.context.send_viewport_cmd(egui::ViewportCommand::Close)
                }
                _ => {}
            }
        }
    }

    #[cfg(target_os = "android")]
    pub(crate) fn tick_background(&mut self) -> Duration {
        if crate::android::take_back() {
            self.android_back();
            self.context.request_repaint();
        }
        self.tick();
        if self.player.playing() || self.player.loading() || self.work.is_some() {
            Duration::from_millis(100)
        } else {
            Duration::from_millis(350)
        }
    }

    #[cfg(target_os = "android")]
    fn android_back(&mut self) {
        if egui::Popup::is_any_open(&self.context) {
            egui::Popup::close_all(&self.context);
            return;
        }
        if self.dialog.take().is_some() {
            return;
        }
        if self.mobile_menu || self.show_queue || self.show_lyrics {
            self.mobile_menu = false;
            self.show_queue = false;
            self.show_lyrics = false;
            return;
        }
        #[cfg(feature = "complete")]
        if self.close_player_overlay() {
            return;
        }
        if let Some(page) = self.back.pop() {
            self.page = page;
            self.filter.clear();
        } else {
            self.save();
            crate::android::background_app();
        }
    }

    fn seek_relative(&mut self, direction: SeekDirection, span: Duration) {
        let position = self.player.position();
        self.seek(match direction {
            SeekDirection::Forward => position.saturating_add(span),
            SeekDirection::Backward => position.saturating_sub(span),
        });
    }

    fn toggle_favorite(&mut self, page: &Page) {
        match page {
            Page::Album(key) => toggle(&mut self.library.favorite_albums, key.clone()),
            Page::Artist(name) => toggle(&mut self.library.favorite_artists, name.to_lowercase()),
            Page::CustomAlbum(_) => {
                if let Some(album) = self.collection_mut(page) {
                    album.favorite = !album.favorite;
                }
            }
            _ => return,
        }
        self.changed();
        self.save();
    }

    fn selection(&self, entry: &Entry) -> Vec<PathBuf> {
        match entry {
            Entry::Track(path) => vec![path.clone()],
            Entry::Group(page) => self.tracks(page),
        }
    }

    fn action(&mut self, action: Action) {
        match action {
            Action::Open(page) => self.go(page),
            Action::Play(entry, shuffle) => {
                let (items, index) = match &entry {
                    Entry::Track(path) => {
                        if let Some(index) = self.view.songs.iter().position(|other| other == path)
                        {
                            (self.view.songs.clone(), index)
                        } else {
                            (vec![path.clone()], 0)
                        }
                    }
                    Entry::Group(_) => {
                        let tracks = self.selection(&entry);
                        let index = if shuffle && !tracks.is_empty() {
                            rand::random::<usize>() % tracks.len()
                        } else {
                            0
                        };
                        (tracks, index)
                    }
                };
                self.play_group(items, index, shuffle);
            }
            Action::Queue(entry) => {
                let tracks = self.selection(&entry);
                self.message = format!("Added {} tracks to the queue.", tracks.len());
                self.queue.manual.extend(tracks);
                self.dirty = true;
            }
            Action::AddToPlaylist(entry) => {
                self.dialog = Some(Dialog::AddToPlaylist(self.selection(&entry), String::new()))
            }
            Action::Favorite(Entry::Track(path)) => {
                toggle(&mut self.library.favorite_tracks, path);
                self.changed();
                self.save();
            }
            Action::Favorite(Entry::Group(page)) => self.toggle_favorite(&page),
            Action::Rename(page) => {
                self.dialog = Some(Dialog::Rename(page.clone(), self.title(&page)))
            }
            Action::Delete(page) => self.dialog = Some(Dialog::Delete(page)),
            Action::EditAlbum(id) => {
                if let Some(list) = self.collection(&Page::CustomAlbum(id)) {
                    self.dialog = Some(Dialog::EditAlbum(
                        Some(id),
                        list.title.clone(),
                        list.tracks.clone(),
                        String::new(),
                    ));
                }
            }
            Action::Cover(page) => {
                let dir = self.dir.join("artwork");
                self.job(move || {
                    let Some(file) =
                        file_dialog::file("Image", &["png", "jpg", "jpeg", "webp", "gif", "bmp"])?
                    else {
                        return Ok(Job::Cancelled);
                    };
                    let mut bytes = Vec::new();
                    File::open(file)?
                        .take(16 * 1024 * 1024 + 1)
                        .read_to_end(&mut bytes)?;
                    Ok(Job::Cover(page, library::cache_art(&bytes, &dir)?))
                });
            }
            Action::AutomaticCover(page) => {
                if let Some(list) = self.collection_mut(&page) {
                    list.artwork = None;
                    self.changed();
                    self.save();
                }
            }
            Action::Remove(page, index) => {
                if let Some(list) = self.collection_mut(&page)
                    && index < list.tracks.len()
                {
                    list.tracks.remove(index);
                    self.changed();
                    self.save();
                }
            }
            Action::Move(page, from, to) => {
                if let Some(list) = self.collection_mut(&page)
                    && from < list.tracks.len()
                    && to < list.tracks.len()
                {
                    let path = list.tracks.remove(from);
                    list.tracks.insert(to, path);
                    self.changed();
                    self.save();
                }
            }
        }
    }

    fn collection_cover(&self, page: &Page) -> Vec<PathBuf> {
        if let Some(list) = self.collection(page) {
            if let Some(path) = &list.artwork {
                return vec![path.clone()];
            }
            return artwork_for(
                &self.library,
                &list.tracks,
                if matches!(page, Page::Playlist(_)) {
                    4
                } else {
                    1
                },
            );
        }
        artwork_for(&self.library, &self.view.songs, 1)
    }

    #[cfg(not(feature = "complete"))]
    fn sidebar(&mut self, ui: &mut Ui) {
        ui.heading(RichText::new("wdvx").size(27.0).strong());
        ui.add_space(14.0);
        ScrollArea::vertical().id_salt("sidebar").show(ui, |ui| {
            let mut action = None;
            for page in [
                Page::Songs,
                Page::Recent,
                Page::Albums,
                Page::Artists,
                Page::Playlists,
                Page::Favorites,
            ] {
                let response = ui.selectable_label(self.page == page, self.title(&page));
                if response.clicked() {
                    action = Some(Action::Open(page));
                }
            }
            for list in &self.library.playlists {
                let page = Page::Playlist(list.id);
                let response = ui.selectable_label(self.page == page, format!("   {}", list.title));
                if response.clicked() {
                    action = Some(Action::Open(page.clone()));
                }
                response.context_menu(|ui| {
                    group_menu(ui, &page, false, list.artwork.is_some(), &mut action)
                });
            }
            ui.separator();
            for page in [Page::Downloads, Page::History, Page::Charts, Page::Settings] {
                if ui
                    .selectable_label(self.page == page, self.title(&page))
                    .clicked()
                {
                    action = Some(Action::Open(page));
                }
            }
            if let Some(action) = action {
                self.action(action);
            }
        });
    }

    #[cfg(not(feature = "complete"))]
    fn toolbar(&mut self, ui: &mut Ui) {
        let search = |ui: &mut Ui, app: &mut Self| {
            if ui
                .add_enabled(!app.back.is_empty(), egui::Button::new("Back"))
                .clicked()
                && let Some(page) = app.back.pop()
            {
                app.page = page;
                app.filter.clear();
            }
            let search = ui.add(
                egui::TextEdit::singleline(&mut app.filter)
                    .hint_text("Search local music")
                    .desired_width(if cfg!(target_os = "android") {
                        ui.available_width()
                    } else {
                        (ui.available_width() - 230.0).max(120.0)
                    }),
            );
            if search.changed() && matches!(app.page, Page::Settings | Page::Charts) {
                app.back.push(std::mem::replace(&mut app.page, Page::Songs));
            }
            if ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, Key::F)) {
                search.request_focus();
            }
        };
        let add_music = |ui: &mut Ui, app: &mut Self| {
            let enabled = app.work.is_none();
            if ui
                .add_enabled(enabled, egui::Button::new("Add folder"))
                .clicked()
            {
                app.browse_music(true);
            }
            if ui
                .add_enabled(enabled, egui::Button::new("Add files"))
                .clicked()
            {
                app.browse_music(false);
            }
            if ui
                .add_enabled(
                    enabled && !app.library.folders.is_empty(),
                    egui::Button::new("Rescan"),
                )
                .clicked()
            {
                app.scan(app.library.folders.iter().cloned().collect(), false);
            }
        };
        if cfg!(target_os = "android") {
            ui.horizontal(|ui| search(ui, self));
            ui.horizontal_wrapped(|ui| add_music(ui, self));
        } else {
            ui.horizontal(|ui| {
                search(ui, self);
                add_music(ui, self);
            });
        }
    }

    #[cfg(not(feature = "complete"))]
    fn player_bar(&mut self, ui: &mut Ui) {
        let details = |ui: &mut Ui, app: &mut Self| {
            if ui.selectable_label(app.show_queue, "Queue").clicked() {
                app.show_queue = !app.show_queue;
                app.show_lyrics = false;
                app.mobile_menu = false;
            }
            if ui.selectable_label(app.show_lyrics, "Lyrics").clicked() {
                app.show_lyrics = !app.show_lyrics;
                app.show_queue = false;
                app.mobile_menu = false;
            }
            if ui
                .add(egui::Slider::new(&mut app.library.volume, 0.0..=1.0).show_value(false))
                .on_hover_text("Volume")
                .changed()
            {
                app.player.volume(app.library.volume);
                app.publish_playback(false);
                app.dirty = true;
            }
        };
        ui.horizontal(|ui| {
            if ui
                .add_enabled(self.queue.current.is_some(), egui::Button::new("Previous"))
                .clicked()
            {
                self.previous();
            }
            let label = if self.player.loading() {
                "Loading…"
            } else if self.player.playing() {
                "Pause"
            } else {
                "Play"
            };
            let can_play = !self.player.loading()
                && (self.queue.current.is_some()
                    || !self.queue.manual.is_empty()
                    || !self.queue.automatic.is_empty());
            if ui.add_enabled(can_play, egui::Button::new(label)).clicked() {
                self.pause(self.player.playing());
            }
            if ui
                .add_enabled(can_play, egui::Button::new("Next"))
                .clicked()
            {
                self.next(false);
            }
            if ui.selectable_label(self.queue.shuffle, "Shuffle").clicked() {
                self.queue.toggle_shuffle();
                self.dirty = true;
            }
            let repeat = match self.queue.repeat {
                Repeat::Off => "Repeat",
                Repeat::All => "Repeat all",
                Repeat::One => "Repeat one",
            };
            if ui
                .selectable_label(self.queue.repeat != Repeat::Off, repeat)
                .clicked()
            {
                self.queue.repeat = self.queue.repeat.next();
                self.dirty = true;
            }
            if !cfg!(target_os = "android") {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| details(ui, self));
            }
        });
        if cfg!(target_os = "android") {
            ui.horizontal(|ui| details(ui, self));
        }
        ui.horizontal(|ui| {
            let title = self
                .queue
                .current
                .as_ref()
                .and_then(|path| self.library.tracks.get(path))
                .map_or("Nothing playing", |track| track.title.as_str());
            ui.add_sized(
                [
                    if cfg!(target_os = "android") {
                        (ui.available_width() - 185.0).clamp(48.0, 185.0)
                    } else {
                        185.0
                    },
                    22.0,
                ],
                egui::Label::new(RichText::new(title).strong()).truncate(),
            );
            let duration = self.player.duration.unwrap_or_default();
            let position = self.player.position().min(duration);
            ui.label(timecode(position));
            let mut value = self.seek_preview.unwrap_or(position.as_secs_f64());
            let response = ui.add_enabled(
                !duration.is_zero() && self.player.loaded(),
                egui::Slider::new(&mut value, 0.0..=duration.as_secs_f64().max(0.1))
                    .show_value(false),
            );
            if response.dragged() {
                self.seek_preview = Some(value);
            } else if response.drag_stopped() || response.changed() {
                self.seek_preview = None;
                self.seek(Duration::from_secs_f64(value));
            }
            ui.label(timecode(duration));
        });
        if !self.message.is_empty() {
            ui.add(egui::Label::new(&self.message).truncate())
                .on_hover_text(&self.message);
        }
        if self.work.is_some() {
            ui.spinner();
        }
    }

    #[cfg(not(feature = "complete"))]
    fn queue_panel(&mut self, ui: &mut Ui) {
        ui.heading("Queue");
        let track = self
            .queue
            .current
            .as_ref()
            .and_then(|path| self.library.tracks.get(path))
            .map_or("Nothing playing", |track| track.title.as_str());
        ui.label(track);
        if ui.button("Clear upcoming").clicked() {
            self.queue.clear_upcoming();
            self.dirty = true;
        }
        let mut jump = None;
        ScrollArea::vertical().show(ui, |ui| {
            for (manual, name, upcoming) in [
                (true, "Manually queued", &mut self.queue.manual),
                (false, "Continue playing", &mut self.queue.automatic),
            ] {
                ui.separator();
                ui.strong(name);
                let mut edit = None;
                for (index, path) in upcoming.iter().enumerate() {
                    let title = self
                        .library
                        .tracks
                        .get(path)
                        .map_or("Unavailable", |track| track.title.as_str());
                    let row = ui.add(egui::Button::new(title).truncate());
                    if row.clicked() {
                        jump = Some((manual, index));
                    }
                    row.context_menu(|ui| {
                        if index > 0 && ui.button("Move up").clicked() {
                            edit = Some((index, Some(index - 1)));
                            ui.close();
                        }
                        if index + 1 < upcoming.len() && ui.button("Move down").clicked() {
                            edit = Some((index, Some(index + 1)));
                            ui.close();
                        }
                        if ui.button("Remove from Queue").clicked() {
                            edit = Some((index, None));
                            ui.close();
                        }
                    });
                }
                if let Some((from, to)) = edit {
                    self.dirty = true;
                    if let Some(to) = to {
                        upcoming.swap(from, to);
                    } else {
                        upcoming.remove(from);
                    }
                }
            }
        });
        if let Some((manual, index)) = jump {
            self.account_listening();
            if let Some(path) = self.queue.jump(manual, index) {
                self.begin(&path, 0);
            }
        }
    }

    #[cfg(not(feature = "complete"))]
    fn lyrics_panel(&mut self, ui: &mut Ui) {
        ui.heading("Lyrics");
        if self.lyrics.is_empty() {
            ui.label("No local lyrics for this track.");
        } else {
            let position_ms = self.player.position().as_millis() as i64;
            let position = Duration::from_millis(
                (position_ms + self.library.offline.lyrics_offset_ms).max(0) as u64,
            );
            let active = self
                .lyrics
                .iter()
                .rposition(|(time, _)| time.is_some_and(|time| time <= position));
            let new_line = ui.data_mut(|data| {
                let id = Id::new("active-lyric");
                let old = data.get_temp::<usize>(id);
                if let Some(index) = active {
                    data.insert_temp(id, index);
                }
                old != active
            });
            ScrollArea::vertical().show(ui, |ui| {
                let mut seek = None;
                for (index, (time, text)) in self.lyrics.iter().enumerate() {
                    let line = if Some(index) == active {
                        RichText::new(text).strong()
                    } else {
                        RichText::new(text)
                    }
                    .size(if cfg!(feature = "complete") {
                        self.library.offline.lyrics_font_size
                    } else {
                        14.0
                    });
                    let row = ui.add(egui::Label::new(line).wrap().sense(Sense::click()));
                    if Some(index) == active && new_line {
                        row.scroll_to_me(Some(Align::Center));
                    }
                    if row.clicked() {
                        seek = *time;
                    }
                }
                if let Some(seek) = seek {
                    self.seek(seek);
                }
            });
        }
    }

    #[cfg(not(feature = "complete"))]
    fn content(&mut self, ui: &mut Ui) {
        #[cfg(not(feature = "complete"))]
        {
            self.toolbar(ui);
            ui.separator();
        }
        if self.page == Page::Settings {
            #[cfg(not(feature = "complete"))]
            ScrollArea::vertical().show(ui, |ui| self.settings(ui));
            return;
        }
        if self.page == Page::Charts {
            self.charts(ui);
            return;
        }
        self.refresh_view();
        let page = self.page.clone();
        let title = self.title(&page);
        let is_group = matches!(
            page,
            Page::Album(_) | Page::Artist(_) | Page::Playlist(_) | Page::CustomAlbum(_)
        );
        let mut action = None;
        ui.horizontal(|ui| {
            if is_group {
                let covers = self.collection_cover(&page);
                draw_cover(&mut self.artwork, ui, &covers, 77.0, 8.0);
            }
            ui.vertical(|ui| {
                ui.heading(title);
                if is_group {
                    ui.label(format!("{} tracks", self.view.songs.len()));
                    ui.horizontal_wrapped(|ui| {
                        let group = Entry::Group(page.clone());
                        if ui.button("Play").clicked() {
                            action = Some(Action::Play(group.clone(), false));
                        }
                        if ui.button("Shuffle").clicked() {
                            action = Some(Action::Play(group.clone(), true));
                        }
                        if ui.button("Add to Queue").clicked() {
                            action = Some(Action::Queue(group.clone()));
                        }
                        if !matches!(page, Page::Playlist(_))
                            && ui.button("Add to Playlist…").clicked()
                        {
                            action = Some(Action::AddToPlaylist(group));
                        }
                        ui.menu_button("More", |ui| {
                            group_menu(
                                ui,
                                &page,
                                self.favorite_group(&page),
                                self.collection(&page)
                                    .is_some_and(|list| list.artwork.is_some()),
                                &mut action,
                            )
                        });
                    });
                } else if page == Page::Playlists && ui.button("New playlist").clicked() {
                    self.dialog = Some(Dialog::Rename(Page::Playlist(0), String::new()));
                } else if page == Page::Albums && ui.button("New album").clicked() {
                    self.dialog = Some(Dialog::EditAlbum(
                        None,
                        String::new(),
                        Vec::new(),
                        String::new(),
                    ));
                }
            });
        });
        ui.separator();
        if matches!(page, Page::Artists | Page::Albums | Page::Playlists) {
            self.group_rows(ui, &mut action);
        } else {
            self.song_rows(ui, &page, &mut action);
        }
        if let Some(action) = action {
            self.action(action);
        }
    }

    fn favorite_group(&self, page: &Page) -> bool {
        match page {
            Page::Album(key) => self.library.favorite_albums.contains(key),
            Page::Artist(name) => self.library.favorite_artists.contains(&name.to_lowercase()),
            Page::CustomAlbum(_) => self.collection(page).is_some_and(|entry| entry.favorite),
            _ => false,
        }
    }

    #[cfg(not(feature = "complete"))]
    fn group_rows(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        if self.view.groups.is_empty() {
            ui.label("Nothing matches this view.");
            return;
        }
        let row_height = 47.0;
        ScrollArea::vertical()
            .id_salt(("groups", format!("{:?}", self.page)))
            .show_rows(ui, row_height, self.view.groups.len(), |ui, range| {
                for index in range {
                    let (page, title, favorite) = self.view.groups[index].clone();
                    ui.push_id(index, |ui| {
                        ui.horizontal(|ui| {
                            let custom = self
                                .collection(&page)
                                .and_then(|list| list.artwork.as_ref())
                                .is_some();
                            let cover = match &page {
                                Page::Album(key) => {
                                    artwork_for(&self.library, &self.library.album_tracks(key), 1)
                                }
                                Page::Artist(name) => {
                                    let songs: Vec<PathBuf> = self
                                        .library
                                        .tracks
                                        .iter()
                                        .filter(|(_, track)| {
                                            track
                                                .artists
                                                .iter()
                                                .any(|artist| artist.eq_ignore_ascii_case(name))
                                        })
                                        .map(|(path, _)| path.clone())
                                        .collect();
                                    artwork_for(&self.library, &songs, 1)
                                }
                                _ => self.collection_cover(&page),
                            };
                            draw_cover(&mut self.artwork, ui, &cover, 38.0, 5.0);
                            let text = if favorite {
                                format!("★  {title}")
                            } else {
                                title
                            };
                            let row = ui.add_sized(
                                [ui.available_width() - 34.0, 43.0],
                                egui::Button::new(text).truncate().frame(false),
                            );
                            if row.clicked() {
                                *action = Some(Action::Open(page.clone()));
                            }
                            row.context_menu(|ui| group_menu(ui, &page, favorite, custom, action));
                            ui.menu_button("…", |ui| {
                                group_menu(ui, &page, favorite, custom, action)
                            });
                        });
                    });
                }
            });
    }

    #[cfg(not(feature = "complete"))]
    fn song_rows(&mut self, ui: &mut Ui, page: &Page, action: &mut Option<Action>) {
        if self.view.songs.is_empty() {
            ui.label(
                if self.filter.is_empty() && self.library.tracks.is_empty() {
                    "Add a music folder or open an audio file to start."
                } else {
                    "No songs match this view."
                },
            );
            return;
        }
        ScrollArea::vertical()
            .id_salt(("songs", format!("{page:?}")))
            .show_rows(ui, 42.0, self.view.songs.len(), |ui, range| {
                for index in range {
                    let path = &self.view.songs[index];
                    let track = &self.library.tracks[path];
                    let entry = Entry::Track(path.clone());
                    let favorite = self.library.favorite_tracks.contains(path);
                    ui.push_id(index, |ui| {
                        ui.horizontal(|ui| {
                            let title = if self.queue.current.as_ref() == Some(path) {
                                RichText::new(&track.title)
                                    .strong()
                                    .color(ui.visuals().hyperlink_color)
                            } else {
                                RichText::new(&track.title)
                            };
                            let label = ui.add_sized(
                                [ui.available_width() * 0.46, 37.0],
                                egui::Button::new(title).truncate().frame(false),
                            );
                            if label.clicked() {
                                *action = Some(Action::Play(entry.clone(), false));
                            }
                            let caption = if *page == Page::History {
                                self.library
                                    .history
                                    .get(path)
                                    .and_then(|time| DateTime::from_timestamp_millis(*time))
                                    .map(|time| {
                                        time.with_timezone(&Local)
                                            .format("%Y-%m-%d %H:%M")
                                            .to_string()
                                    })
                                    .unwrap_or_default()
                            } else {
                                [track.artists.join(", "), track.album.clone()]
                                    .into_iter()
                                    .filter(|item| !item.is_empty())
                                    .collect::<Vec<_>>()
                                    .join(" · ")
                            };
                            ui.add_sized(
                                [ui.available_width() - 76.0, 33.0],
                                egui::Label::new(caption).truncate(),
                            );
                            if ui
                                .small_button(if favorite { "★" } else { "☆" })
                                .on_hover_text("Favourite song")
                                .clicked()
                            {
                                *action = Some(Action::Favorite(entry.clone()));
                            }
                            let menu = |ui: &mut Ui, action: &mut Option<Action>| {
                                menu_item(ui, "Play", Action::Play(entry.clone(), false), action);
                                menu_item(ui, "Add to Queue", Action::Queue(entry.clone()), action);
                                menu_item(
                                    ui,
                                    "Add to Playlist…",
                                    Action::AddToPlaylist(entry.clone()),
                                    action,
                                );
                                if self.filter.is_empty()
                                    && self
                                        .collection(page)
                                        .is_some_and(|list| list.tracks == self.view.songs)
                                {
                                    menu_item(
                                        ui,
                                        "Remove from collection",
                                        Action::Remove(page.clone(), index),
                                        action,
                                    );
                                    if index > 0 {
                                        menu_item(
                                            ui,
                                            "Move up",
                                            Action::Move(page.clone(), index, index - 1),
                                            action,
                                        );
                                    }
                                    if index + 1 < self.view.songs.len() {
                                        menu_item(
                                            ui,
                                            "Move down",
                                            Action::Move(page.clone(), index, index + 1),
                                            action,
                                        );
                                    }
                                }
                            };
                            label.context_menu(|ui| menu(ui, action));
                            ui.menu_button("…", |ui| menu(ui, action));
                        });
                    });
                }
            });
    }

    fn refresh_charts(&mut self) {
        let today = Local::now().date_naive();
        let cache_key = (self.period, today, self.revision);
        if self
            .chart_data
            .as_ref()
            .is_none_or(|(period, date, revision, _)| (*period, *date, *revision) != cache_key)
        {
            self.chart_data = Some((
                self.period,
                today,
                self.revision,
                charts::calculate(&self.library, self.period, today),
            ));
        }
    }

    #[cfg(not(feature = "complete"))]
    fn charts(&mut self, ui: &mut Ui) {
        ui.heading("Charts");
        ui.label("Listening on this device");
        ui.horizontal_wrapped(|ui| {
            for (period, title) in Period::LABELS {
                ui.selectable_value(&mut self.period, period, title);
            }
        });
        self.refresh_charts();
        let charts = &self.chart_data.as_ref().unwrap().3;
        ui.horizontal_wrapped(|ui| {
            for (value, title) in [
                (charts.total.plays.to_string(), "Plays"),
                (
                    format!("{:.1} min", charts.total.millis as f64 / 60_000.0),
                    "Time listened",
                ),
                (charts.songs.len().to_string(), "Songs"),
                (charts.artists.len().to_string(), "Artists"),
                (charts.albums.len().to_string(), "Albums"),
            ] {
                ui.vertical(|ui| {
                    ui.heading(value);
                    ui.label(title);
                });
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            for (i, label) in ["Songs", "Artists", "Albums"].into_iter().enumerate() {
                ui.selectable_value(&mut self.chart_category, i, label);
            }
        });
        let rows = [&charts.songs, &charts.artists, &charts.albums][self.chart_category];
        ScrollArea::vertical().show_rows(ui, 30.0, rows.len(), |ui, range| {
            for index in range {
                let (name, total) = &rows[index];
                ui.horizontal(|ui| {
                    ui.label(format!("{:>2}.", index + 1));
                    ui.add_sized(
                        [(ui.available_width() - 158.0).max(75.0), 26.0],
                        egui::Label::new(name).truncate(),
                    );
                    ui.label(format!(
                        "{} plays · {:.1} min",
                        total.plays,
                        total.millis as f64 / 60_000.0
                    ));
                });
            }
        });
    }

    #[cfg(not(feature = "complete"))]
    fn settings(&mut self, ui: &mut Ui) {
        ui.heading("Settings");
        if ui
            .checkbox(&mut self.library.dark, "Dark appearance")
            .changed()
        {
            self.theme();
            self.dirty = true;
            self.save();
        }
        self.media_settings(ui);
        self.playback_settings(ui);
        self.storage_settings(ui);
        self.converter_settings(ui);
    }

    fn media_settings(&mut self, ui: &mut Ui) {
        if ui
            .checkbox(
                &mut self.library.share_playback,
                if cfg!(target_os = "android") {
                    "Share playback with Android"
                } else {
                    "Share playback with the desktop"
                },
            )
            .changed()
        {
            self.share_playback();
            self.dirty = true;
            self.save();
        }
        ui.label(if cfg!(target_os = "android") {
            "Shows playback controls in Android and keeps the queue running when the screen is off."
        } else {
            "Lets local media controls and third-party players see the current track through the operating system."
        });
    }

    #[cfg(not(feature = "complete"))]
    fn playback_settings(&mut self, ui: &mut Ui) {
        ui.heading("Playback");
        if ui
            .checkbox(&mut self.library.crossfade_enabled, "Crossfade")
            .changed()
        {
            self.player.cancel_queued();
            self.dirty = true;
            self.save();
        }
        ui.label("Blend the end of a song into the next one.");
        ui.horizontal(|ui| {
            ui.label(format!(
                "Transition duration: {} seconds",
                self.library.crossfade_duration_ms / 1000
            ));
            if ui.button("-").clicked() {
                self.library.crossfade_duration_ms = self
                    .library
                    .crossfade_duration_ms
                    .saturating_sub(1000)
                    .max(1000);
                self.dirty = true;
                self.save();
            }
            if ui.button("+").clicked() {
                self.library.crossfade_duration_ms =
                    (self.library.crossfade_duration_ms + 1000).min(12_000);
                self.dirty = true;
                self.save();
            }
        });
        if ui
            .checkbox(&mut self.library.automix_enabled, "AutoMix")
            .changed()
        {
            if self.library.automix_enabled {
                self.library.crossfade_enabled = true;
                self.player.cancel_queued();
            }
            self.dirty = true;
            self.save();
        }
        ui.label("Choose transitions using the track's timing and analysis.");
    }

    fn storage_settings(&mut self, ui: &mut Ui) {
        ui.separator();
        ui.heading("Music folders");
        if cfg!(target_os = "android") {
            ui.label("Imported music is stored privately on this device. Rescan refreshes the selected folders.");
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(self.work.is_none(), |ui| {
                    if ui.button("Add music folder").clicked() {
                        self.browse_music(true);
                    }
                    if ui.button("Add files").clicked() {
                        self.browse_music(false);
                    }
                    if ui.button("Rescan").clicked() && !self.library.folders.is_empty() {
                        self.scan(self.library.folders.iter().cloned().collect(), false);
                    }
                });
            });
            self.folder_rows(ui);
            return;
        }
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.manual_path)
                    .hint_text("Path to a folder or audio file"),
            );
            if ui
                .add_enabled(
                    self.work.is_none() && !self.manual_path.trim().is_empty(),
                    egui::Button::new("Add path"),
                )
                .clicked()
            {
                self.scan(vec![self.manual_path.trim().into()], false);
            }
            if ui
                .add_enabled(
                    self.work.is_none() && !self.library.folders.is_empty(),
                    egui::Button::new("Rescan"),
                )
                .clicked()
            {
                self.scan(self.library.folders.iter().cloned().collect(), false);
            }
        });
        self.folder_rows(ui);
        ui.separator();
        ui.heading("Import wdvx 0.4.2");
        ui.label("Copies playlists, custom albums, favourites and listening data. Close the old app before importing.");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.import_path).desired_width(340.0));
            let label = if self.library.legacy_imported {
                "Imported"
            } else {
                "Import"
            };
            if ui
                .add_enabled(
                    self.can_save && self.work.is_none() && !self.library.legacy_imported,
                    egui::Button::new(label),
                )
                .clicked()
            {
                let profile = PathBuf::from(self.import_path.trim());
                let art = self.dir.join("artwork");
                self.job(move || Ok(Job::Import(Box::new(legacy::read(&profile, &art)?))));
            }
        });
        ui.small(format!(
            "Rust library: {}",
            self.dir.join("library.json").display()
        ));
    }

    fn folder_rows(&mut self, ui: &mut Ui) {
        let mut remove = None;
        #[cfg(feature = "complete")]
        let mut open = None;
        for folder in &self.library.folders {
            ui.horizontal(|ui| {
                let name = if cfg!(target_os = "android") {
                    folder
                        .file_name()
                        .unwrap_or(folder.as_os_str())
                        .to_string_lossy()
                } else {
                    folder.to_string_lossy()
                };
                #[cfg(feature = "complete")]
                if ui
                    .add(if cfg!(target_os = "android") {
                        egui::Button::new(name).truncate()
                    } else {
                        egui::Button::new(name)
                    })
                    .clicked()
                {
                    open = Some(folder.clone());
                }
                #[cfg(not(feature = "complete"))]
                ui.add(if cfg!(target_os = "android") {
                    egui::Label::new(name).truncate()
                } else {
                    egui::Label::new(name)
                });
                if ui
                    .add_enabled(self.work.is_none(), egui::Button::new("Remove"))
                    .clicked()
                {
                    remove = Some(folder.clone());
                }
            });
        }
        #[cfg(feature = "complete")]
        if let Some(folder) = open {
            self.go(Page::Folder(folder));
        }
        if let Some(folder) = remove {
            self.account_listening();
            self.library.remove_folder(&folder);
            self.queue
                .retain(|path| self.library.tracks.contains_key(path));
            self.player.cancel_queued();
            if self.queue.current.is_none() {
                self.player.stop();
                self.listening_to = None;
                self.lyrics.clear();
            }
            self.publish_playback(true);
            self.changed();
            self.save();
        }
    }

    fn converter_settings(&mut self, ui: &mut Ui) {
        ui.separator();
        ui.heading("Audio Converter");
        #[cfg(not(target_os = "android"))]
        ui.label("Requires FFmpeg. The original files are kept.");
        #[cfg(target_os = "android")]
        ui.label("Converts on this device. The original files are kept.");
        #[cfg(any(feature = "complete", target_os = "android"))]
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.work.is_none(),
                    egui::Button::new("Choose audio files…"),
                )
                .clicked()
            {
                self.job(|| {
                    #[cfg(not(target_os = "android"))]
                    let extensions = &[];
                    #[cfg(target_os = "android")]
                    let extensions = file_dialog::AUDIO;
                    Ok(file_dialog::files("Audio", extensions, true)?
                        .map_or(Job::Cancelled, Job::ConverterFiles))
                });
            }
            if ui
                .add_enabled(
                    self.work.is_none(),
                    egui::Button::new("Choose output folder…"),
                )
                .clicked()
            {
                self.job(|| {
                    Ok(file_dialog::output_folder()?.map_or(Job::Cancelled, Job::ConverterFolder))
                });
            }
        });
        if cfg!(target_os = "android") {
            ui.label(format!(
                "{} files selected",
                self.convert_paths.lines().count()
            ));
            ui.label(if self.output_path.is_empty() {
                "Choose an output folder."
            } else {
                "Output folder selected."
            });
        } else {
            ui.add(
                egui::TextEdit::multiline(&mut self.convert_paths)
                    .hint_text("Audio paths, one per line")
                    .desired_rows(3),
            );
        }
        ui.horizontal_wrapped(|ui| {
            if !cfg!(target_os = "android") {
                ui.add(
                    egui::TextEdit::singleline(&mut self.output_path).hint_text("Output folder"),
                );
            }
            egui::ComboBox::from_id_salt("conversion-format")
                .selected_text(self.format.extension())
                .show_ui(ui, |ui| {
                    for format in Format::ALL {
                        ui.selectable_value(&mut self.format, format, format.extension());
                    }
                });
            let ready = self.work.is_none()
                && !self.convert_paths.trim().is_empty()
                && !self.output_path.trim().is_empty();
            if ui
                .add_enabled(ready, egui::Button::new("Convert"))
                .clicked()
            {
                let paths: Vec<_> = self
                    .convert_paths
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .map(PathBuf::from)
                    .collect();
                let output = PathBuf::from(self.output_path.trim());
                let format = self.format;
                self.job(move || {
                    for (i, path) in paths.iter().enumerate() {
                        audio_converter::convert(path, &output, format).map_err(|error| {
                            format!(
                                "Converted {i} files before {} failed: {error}",
                                path.display()
                            )
                        })?;
                    }
                    Ok(Job::Converted(paths.len()))
                });
            }
        });
    }

    fn show_dialog(&mut self, ctx: &Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let mut open = true;
        let title = match &dialog {
            Dialog::AddToPlaylist(..) => "Add to Playlist",
            Dialog::Rename(Page::Playlist(0), _) => "New playlist",
            Dialog::Rename(..) => "Rename",
            Dialog::Delete(_) => "Delete collection",
            Dialog::EditAlbum(None, ..) => "New album",
            Dialog::EditAlbum(Some(_), ..) => "Edit album",
        };
        let mut done = false;
        egui::Window::new(title)
            .id(Id::new("collection-dialog"))
            .open(&mut open)
            .collapsible(false)
            .default_width(if cfg!(target_os = "android") {
                (ctx.content_rect().width() - 20.0).min(420.0)
            } else {
                420.0
            })
            .vscroll(cfg!(target_os = "android"))
            .show(ctx, |ui| match &mut dialog {
                Dialog::AddToPlaylist(files, name) => {
                    ui.label(format!("{} tracks", files.len()));
                    ScrollArea::vertical().max_height(210.0).show(ui, |ui| {
                        for list in &mut self.library.playlists {
                            if ui.button(&list.title).clicked() {
                                list.tracks.extend(files.iter().cloned());
                                done = true;
                            }
                        }
                    });
                    ui.add(egui::TextEdit::singleline(name).hint_text("New playlist name"));
                    if ui
                        .add_enabled(!name.trim().is_empty(), egui::Button::new("Create and add"))
                        .clicked()
                    {
                        self.library.playlists.push(Collection {
                            id: next_id(&self.library.playlists),
                            title: name.trim().into(),
                            tracks: files.clone(),
                            ..Default::default()
                        });
                        done = true;
                    }
                }
                Dialog::Rename(page, name) => {
                    ui.add(egui::TextEdit::singleline(name).hint_text("Name"));
                    if ui
                        .add_enabled(!name.trim().is_empty(), egui::Button::new("Save"))
                        .clicked()
                    {
                        if *page == Page::Playlist(0) {
                            let id = next_id(&self.library.playlists);
                            self.library.playlists.push(Collection {
                                id,
                                title: name.trim().into(),
                                ..Default::default()
                            });
                            self.go(Page::Playlist(id));
                        } else if let Some(list) = self.collection_mut(page) {
                            list.title = name.trim().into();
                        }
                        done = true;
                    }
                }
                Dialog::Delete(page) => {
                    ui.label(format!(
                        "Delete “{}”? Your audio files will stay on disk.",
                        self.title(page)
                    ));
                    if ui.button("Delete").clicked() {
                        match page {
                            Page::Playlist(id) => {
                                self.library.playlists.retain(|entry| entry.id != *id)
                            }
                            Page::CustomAlbum(id) => {
                                self.library.custom_albums.retain(|entry| entry.id != *id)
                            }
                            _ => {}
                        }
                        if self.page == *page {
                            self.go(if matches!(page, Page::Playlist(_)) {
                                Page::Playlists
                            } else {
                                Page::Albums
                            });
                        }
                        self.back.retain(|previous| previous != page);
                        done = true;
                    }
                }
                Dialog::EditAlbum(id, name, selected, filter) => {
                    ui.add(egui::TextEdit::singleline(name).hint_text("Album name"));
                    ui.add(egui::TextEdit::singleline(filter).hint_text("Find tracks"));
                    ui.label(format!("{} selected", selected.len()));
                    let query = filter.to_lowercase();
                    let tracks: Vec<_> = self
                        .library
                        .tracks
                        .iter()
                        .filter(|(_, track)| track.matches(&query))
                        .collect();
                    ScrollArea::vertical().max_height(250.0).show_rows(
                        ui,
                        22.0,
                        tracks.len(),
                        |ui, range| {
                            for index in range {
                                let (path, track) = tracks[index];
                                let mut checked = selected.contains(path);
                                if ui.checkbox(&mut checked, &track.title).changed() {
                                    if checked {
                                        selected.push(path.clone());
                                    } else {
                                        selected.retain(|other| other != path);
                                    }
                                }
                            }
                        },
                    );
                    if ui
                        .add_enabled(
                            !name.trim().is_empty() && !selected.is_empty(),
                            egui::Button::new("Save"),
                        )
                        .clicked()
                    {
                        if let Some(id) = *id {
                            if let Some(list) = self.collection_mut(&Page::CustomAlbum(id)) {
                                list.title = name.trim().into();
                                list.tracks.clone_from(selected);
                            }
                        } else {
                            let id = next_id(&self.library.custom_albums);
                            self.library.custom_albums.push(Collection {
                                id,
                                title: name.trim().into(),
                                tracks: selected.clone(),
                                ..Default::default()
                            });
                            self.go(Page::CustomAlbum(id));
                        }
                        done = true;
                    }
                }
            });
        if done {
            self.changed();
            self.save();
        } else if open {
            self.dialog = Some(dialog);
        }
    }
}

impl eframe::App for App {
    #[cfg(any(feature = "complete", target_os = "android"))]
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }

    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        #[cfg(feature = "complete")]
        self.check_file_requests();
        #[cfg(not(target_os = "android"))]
        self.tick();
        let dropped: Vec<_> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .filter_map(|file| file.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            self.scan(dropped, false);
        }
        #[cfg(not(feature = "complete"))]
        {
            let frame = Frame::new()
                .inner_margin(if cfg!(target_os = "android") { 10 } else { 14 })
                .fill(ctx.style().visuals.panel_fill);
            if cfg!(target_os = "android") {
                egui::TopBottomPanel::top("library-toggle")
                    .frame(frame)
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            let label = if self.mobile_menu {
                                "Close library menu"
                            } else {
                                "Library"
                            };
                            if ui.button(label).clicked() {
                                self.mobile_menu = !self.mobile_menu;
                                self.show_queue = false;
                                self.show_lyrics = false;
                            }
                            ui.strong("wdvx Lite");
                        });
                    });
            }
            egui::TopBottomPanel::bottom("player")
                .frame(frame)
                .show(ctx, |ui| self.player_bar(ui));
            if !cfg!(target_os = "android") {
                egui::SidePanel::left("library")
                    .frame(frame)
                    .exact_width(171.0)
                    .show(ctx, |ui| self.sidebar(ui));
                if self.show_queue || self.show_lyrics {
                    egui::SidePanel::right("details")
                        .frame(frame)
                        .default_width(245.0)
                        .show(ctx, |ui| {
                            if self.show_queue {
                                self.queue_panel(ui);
                            } else {
                                self.lyrics_panel(ui);
                            }
                        });
                }
            }
            egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                if cfg!(target_os = "android") && self.mobile_menu {
                    self.sidebar(ui);
                } else if cfg!(target_os = "android") && self.show_queue {
                    self.queue_panel(ui);
                } else if cfg!(target_os = "android") && self.show_lyrics {
                    self.lyrics_panel(ui);
                } else {
                    self.content(ui);
                }
            });
        }
        #[cfg(feature = "complete")]
        self.draw_classic(ctx);
        self.show_dialog(ctx);
        if self.player.playing()
            || self.player.loading()
            || self.control.is_some()
            || self.dirty && self.can_save
        {
            ctx.request_repaint_after(Duration::from_millis(
                if self.player.playing() || self.player.loading() {
                    100
                } else {
                    1000
                },
            ));
        }
        if let Some(until) = self.sleep_until {
            ctx.request_repaint_after(
                until
                    .saturating_duration_since(Instant::now())
                    .min(Duration::from_secs(1)),
            );
        }
        #[cfg(feature = "complete")]
        ctx.request_repaint_after(Duration::from_secs(1));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        #[cfg(feature = "complete")]
        if let Some(gl) = _gl {
            self.close_glass(gl);
        }
        self.account_listening();
        self.save();
    }
}

fn menu_item(ui: &mut Ui, title: &str, item: Action, action: &mut Option<Action>) {
    if ui.button(title).clicked() {
        *action = Some(item);
        ui.close();
    }
}

fn group_menu(
    ui: &mut Ui,
    page: &Page,
    favorite: bool,
    custom_cover: bool,
    action: &mut Option<Action>,
) {
    let entry = Entry::Group(page.clone());
    menu_item(ui, "Play", Action::Play(entry.clone(), false), action);
    menu_item(ui, "Shuffle", Action::Play(entry.clone(), true), action);
    menu_item(ui, "Add to Queue", Action::Queue(entry.clone()), action);
    if !matches!(page, Page::Playlist(_)) {
        menu_item(
            ui,
            if favorite {
                "Remove favourite"
            } else {
                "Favourite"
            },
            Action::Favorite(entry.clone()),
            action,
        );
        menu_item(ui, "Add to Playlist…", Action::AddToPlaylist(entry), action);
    }
    if matches!(page, Page::Playlist(_) | Page::CustomAlbum(_)) {
        if let Page::CustomAlbum(id) = page {
            menu_item(ui, "Edit album", Action::EditAlbum(*id), action);
        } else {
            menu_item(ui, "Rename", Action::Rename(page.clone()), action);
        }
        menu_item(ui, "Choose cover…", Action::Cover(page.clone()), action);
        if custom_cover {
            menu_item(
                ui,
                "Use automatic cover",
                Action::AutomaticCover(page.clone()),
                action,
            );
        }
        menu_item(ui, "Delete…", Action::Delete(page.clone()), action);
    }
}

fn artwork_for(library: &Library, songs: &[PathBuf], max: usize) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    songs
        .iter()
        .filter_map(|file| library.tracks.get(file)?.artwork.as_ref())
        .filter(|art| seen.insert(*art))
        .take(max)
        .cloned()
        .collect()
}

fn draw_cover(
    cache: &mut HashMap<PathBuf, Option<TextureHandle>>,
    ui: &mut Ui,
    covers: &[PathBuf],
    size: f32,
    radius: f32,
) {
    let (area, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    ui.painter()
        .rect_filled(area, radius, ui.visuals().faint_bg_color);
    if covers.is_empty() {
        ui.painter().text(
            area.center(),
            egui::Align2::CENTER_CENTER,
            "♪",
            egui::FontId::proportional(size * 0.43),
            ui.visuals().weak_text_color(),
        );
    }
    for (index, cover) in covers.iter().enumerate() {
        if cache.len() >= 64
            && !cache.contains_key(cover)
            && let Some(old) = cache.keys().next().cloned()
        {
            cache.remove(&old);
        }
        let texture = cache.entry(cover.clone()).or_insert_with(|| {
            if fs::metadata(cover).ok()?.len() > 16 * 1024 * 1024 {
                return None;
            }
            let mut reader = image::ImageReader::open(cover)
                .ok()?
                .with_guessed_format()
                .ok()?;
            reader.limits(library::artwork_limits());
            let image = reader.decode().ok()?.thumbnail(256, 256).into_rgba8();
            Some(ui.ctx().load_texture(
                cover.to_string_lossy(),
                egui::ColorImage::from_rgba_unmultiplied(
                    [image.width() as usize, image.height() as usize],
                    &image,
                ),
                egui::TextureOptions::LINEAR,
            ))
        });
        if let Some(texture) = texture {
            let rect = if covers.len() == 1 {
                area
            } else {
                let half = size / 2.0;
                egui::Rect::from_min_size(
                    area.min + egui::vec2((index % 2) as f32 * half, (index / 2) as f32 * half),
                    Vec2::splat(half),
                )
            };
            let ratio = texture.aspect_ratio();
            let scale = if ratio > 1.0 {
                egui::vec2(1.0 / ratio, 1.0)
            } else {
                egui::vec2(1.0, ratio)
            };
            let uv = egui::Rect::from_center_size(egui::pos2(0.5, 0.5), scale);
            let radius = if covers.len() == 1 { radius } else { 0.0 };
            ui.painter().add(
                egui::epaint::RectShape::filled(rect, radius, Color32::WHITE)
                    .with_texture(texture.id(), uv),
            );
        }
    }
}

fn toggle<T: Ord>(set: &mut BTreeSet<T>, item: T) {
    if !set.remove(&item) {
        set.insert(item);
    }
}

fn next_id(lists: &[Collection]) -> u64 {
    lists.iter().map(|list| list.id).max().unwrap_or(0) + 1
}

fn scan_job(paths: Vec<PathBuf>, art: &Path, play: bool) -> Result<Job> {
    let existing: Vec<_> = paths
        .iter()
        .filter_map(|path| path.canonicalize().ok())
        .collect();
    if existing.is_empty() {
        return Err("Choose a readable file or music folder".into());
    }
    let folders = existing
        .iter()
        .filter(|path| path.is_dir() && path.to_str().is_some())
        .cloned()
        .collect();
    let tracks = library::scan_paths(&existing, art);
    let explicit = tracks
        .iter()
        .filter(|(path, _)| existing.contains(path))
        .map(|(path, _)| path.clone())
        .collect();
    Ok(Job::Scan {
        folders,
        explicit,
        tracks,
        play,
    })
}

fn timecode(duration: Duration) -> String {
    format!("{}:{:02}", duration.as_secs() / 60, duration.as_secs() % 60)
}

fn local_lyrics(path: &Path) -> Vec<(Option<Duration>, String)> {
    for extension in ["lrc", "txt"] {
        let path = path.with_extension(extension);
        let Ok(file) = File::open(path) else { continue };
        let mut text = String::new();
        if file.take(1_000_000).read_to_string(&mut text).is_ok() {
            return parse_lyrics(&text);
        }
    }
    Vec::new()
}

fn parse_lyrics(text: &str) -> Vec<(Option<Duration>, String)> {
    let mut timed = Vec::new();
    let mut plain = Vec::new();
    for source in text.lines() {
        let mut line = source.trim_start_matches('\u{feff}').trim();
        let mut times = Vec::new();
        while let Some((tag, rest)) = line
            .strip_prefix('[')
            .and_then(|slice| slice.split_once(']'))
        {
            let duration = tag.split_once(':').and_then(|(minutes, seconds)| {
                let elapsed = minutes.parse::<f64>().ok()? * 60.0 + seconds.parse::<f64>().ok()?;
                Duration::try_from_secs_f64(elapsed).ok()
            });
            if let Some(duration) = duration {
                times.push(duration);
            }
            line = rest;
        }
        if times.is_empty() {
            if !line.is_empty() {
                plain.push((None, line.into()));
            }
        } else {
            timed.extend(times.into_iter().map(|time| (Some(time), line.to_owned())));
        }
    }
    if timed.is_empty() {
        plain
    } else {
        timed.sort_by_key(|(time, _)| *time);
        timed
    }
}
