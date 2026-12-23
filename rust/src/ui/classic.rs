//! The Complete edition's desktop shell. It shares the Lite edition's library and transport.

use super::*;
use crate::preferences::{ICONS, Icon, PlayerStyle, Section, Sticker, StickerKind, preset};
use egui::{CornerRadius, Margin, Rect, Shadow, Stroke, StrokeKind, ViewportCommand, pos2, vec2};
use std::collections::BTreeMap;
use std::io::Write;
mod glass;
mod glyph;
mod style;
use style::{heading, icon_at, paint_glyph, semibold};

#[derive(Clone, Copy, Default, Eq, PartialEq)]
enum Category {
    #[default]
    Playback,
    Lyrics,
    Appearance,
    Player,
    Storage,
    Converter,
    Desktop,
    Privacy,
}

impl Category {
    const ITEMS: [(Self, &'static str); 8] = [
        (Self::Playback, "Playback"),
        (Self::Lyrics, "Lyrics"),
        (Self::Appearance, "Appearance"),
        (Self::Player, "Player"),
        (Self::Storage, "Storage"),
        (Self::Converter, "Audio Converter"),
        (Self::Desktop, "Desktop"),
        (Self::Privacy, "Privacy"),
    ];

    fn label(self) -> &'static str {
        if cfg!(target_os = "android") && self == Self::Desktop {
            return "Android";
        }
        Self::ITEMS
            .iter()
            .find(|(item, _)| *item == self)
            .unwrap()
            .1
    }
}

#[derive(Default)]
pub(super) struct State {
    category: Category,
    search: String,
    forward: Vec<Page>,
    full: bool,
    editor: bool,
    equalizer: bool,
    timer: bool,
    timer_minutes: u32,
    sticker: Option<String>,
    wide_sticker: bool,
    button_assets: HashMap<PathBuf, Option<TextureHandle>>,
    file_check: Option<Instant>,
    glass: glass::Glass,
    dock_glass: glass::Glass,
    wordmark: Option<TextureHandle>,
    player_artwork: Option<(PathBuf, Option<PlayerArtwork>)>,
}

struct PlayerArtwork {
    cover: TextureHandle,
    backdrop: TextureHandle,
}

pub(super) enum AssetKind {
    Sticker,
    Icon(String),
}

fn argb(color: u32) -> Color32 {
    let [_, r, g, b] = color.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

fn to_argb(color: Color32) -> u32 {
    u32::from_be_bytes([255, color.r(), color.g(), color.b()])
}

fn rounded(radius: f32) -> CornerRadius {
    CornerRadius::same(radius.round() as u8)
}

fn sidebar_fill(dark: bool) -> Color32 {
    if dark {
        argb(0xff262529)
    } else {
        argb(0xfff1eeeb)
    }
}

fn search_field(
    ui: &mut Ui,
    bounds: Rect,
    text: &mut String,
    hint: &str,
    compact: bool,
) -> egui::Response {
    let radius = bounds.height() / 2.0;
    let visuals = ui.visuals();
    ui.painter().rect(
        bounds,
        radius,
        visuals.extreme_bg_color,
        Stroke::new(
            0.7_f32,
            visuals.panel_fill.lerp_to_gamma(visuals.text_color(), 0.18),
        ),
        StrokeKind::Inside,
    );
    let inset = if compact { 11.0 } else { 14.0 };
    let icon = Rect::from_center_size(
        bounds.left_center() + vec2(inset + 8.0, 0.0),
        Vec2::splat(16.0),
    );
    paint_glyph(ui, glyph::SEARCH, icon, 18.0, visuals.weak_text_color());
    let input = Rect::from_min_max(
        pos2(icon.right() + 7.0, bounds.top()),
        bounds.max - vec2(10.0, 0.0),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(input)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.add(
                egui::TextEdit::singleline(text)
                    .frame(false)
                    .hint_text(hint)
                    .desired_width(input.width()),
            )
        },
    )
    .inner
}

impl App {
    pub(super) fn close_glass(&self, gl: &eframe::glow::Context) {
        self.classic.glass.close(gl);
        self.classic.dock_glass.close(gl);
    }
    pub(super) fn clear_forward(&mut self) {
        self.classic.forward.clear();
    }

    #[cfg(target_os = "android")]
    pub(super) fn close_player_overlay(&mut self) -> bool {
        for open in [
            &mut self.classic.timer,
            &mut self.classic.equalizer,
            &mut self.classic.editor,
            &mut self.classic.full,
        ] {
            if *open {
                *open = false;
                return true;
            }
        }
        false
    }

    pub(super) fn check_file_requests(&mut self) {
        if self.work.is_none()
            && self
                .classic
                .file_check
                .is_none_or(|last| last.elapsed() >= Duration::from_millis(800))
        {
            self.classic.file_check = Some(Instant::now());
            let files = crate::file_open::take(&self.dir);
            if !files.is_empty() {
                self.scan(files, true);
            }
        }
    }

    fn classic_content(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 2.0;
        if self.page == Page::Charts {
            self.classic_charts(ui);
            return;
        }
        self.refresh_view();
        let page = self.page.clone();
        let title = self.title(&page);
        let detail = matches!(
            page,
            Page::Album(_) | Page::Artist(_) | Page::CustomAlbum(_) | Page::Playlist(_)
        );
        let mut action = None;
        if !detail {
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), 38.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.add(egui::Label::new(heading(&title, 32.0)).truncate());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| match page {
                        Page::Songs if !cfg!(target_os = "android") => {
                            if ui
                                .add_enabled(
                                    self.work.is_none(),
                                    egui::Button::new("Add music folder"),
                                )
                                .clicked()
                            {
                                self.browse_music(true);
                            }
                        }
                        Page::Playlists => {
                            if ui.button("New playlist").clicked() {
                                self.dialog =
                                    Some(Dialog::Rename(Page::Playlist(0), String::new()));
                            }
                        }
                        _ => {}
                    });
                },
            );
        }
        if cfg!(target_os = "android") && page == Page::Songs {
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(self.work.is_none(), |ui| {
                    if ui.button("Add music folder").clicked() {
                        self.browse_music(true);
                    }
                    if ui.button("Add files").clicked() {
                        self.browse_music(false);
                    }
                });
            });
        }
        self.classic_collection_tools(ui, &page, &mut action);
        if detail {
            self.classic_detail(ui, &page, &title, &mut action);
        }
        if matches!(page, Page::Artists | Page::Albums | Page::Playlists) {
            self.classic_groups(ui, &mut action);
        } else {
            self.classic_songs(ui, &page, &mut action);
        }
        if let Some(action) = action {
            self.action(action);
        }
    }

    fn classic_charts(&mut self, ui: &mut Ui) {
        ui.label(heading("Charts", 32.0));
        ui.add_space(14.0);
        ui.label(heading("Listening on this device", 20.0));
        ui.add_space(13.0);
        let accent = argb(self.library.offline.appearance.accent_argb);
        style::segments(ui, &mut self.period, &Period::LABELS, accent);
        self.refresh_charts();
        let data = &self.chart_data.as_ref().unwrap().3;
        ui.add_space(11.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(26.0, 10.0);
            for (label, value) in [
                ("Plays", data.total.plays.to_string()),
                (
                    "Time listened",
                    format!("{:.1} min", data.total.millis as f64 / 60_000.0),
                ),
                ("Songs played", data.songs.len().to_string()),
                ("Artists listened to", data.artists.len().to_string()),
                ("Albums listened to", data.albums.len().to_string()),
            ] {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(semibold(value, 21.0));
                    ui.label(RichText::new(label).weak());
                });
            }
        });
        ui.add_space(12.0);
        style::segments(
            ui,
            &mut self.chart_category,
            &[(0, "Songs"), (1, "Artists"), (2, "Albums")],
            accent,
        );
        ui.add_space(17.0);
        let rows = [&data.songs, &data.artists, &data.albums][self.chart_category];
        if rows.is_empty() {
            ui.weak("Play music from your folders or downloads to start your charts.");
        }
        ScrollArea::vertical()
            .max_height((ui.available_height() - 62.0).max(75.0))
            .show_rows(ui, 48.0, rows.len(), |ui, range| {
                for index in range {
                    let (name, total) = &rows[index];
                    let (bounds, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
                    let font = egui::FontId::proportional(13.0);
                    let color = ui.visuals().weak_text_color();
                    ui.painter().text(
                        bounds.left_center(),
                        egui::Align2::LEFT_CENTER,
                        (index + 1).to_string(),
                        font.clone(),
                        color,
                    );
                    let text = Rect::from_min_max(
                        bounds.min + vec2(52.0, 5.0),
                        bounds.max - vec2(130.0, 0.0),
                    );
                    ui.scope_builder(egui::UiBuilder::new().max_rect(text), |ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.add(egui::Label::new(RichText::new(name).size(14.0)).truncate());
                        if self.chart_category == 0
                            && let Some(track) = self
                                .library
                                .tracks
                                .values()
                                .find(|track| track.title == *name)
                        {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(track.artists.join(", ")).weak().size(14.0),
                                )
                                .truncate(),
                            );
                        }
                    });
                    let suffix = if total.plays == 1 { "play" } else { "plays" };
                    ui.painter().text(
                        bounds.right_center(),
                        egui::Align2::RIGHT_CENTER,
                        format!(
                            "{} {suffix} · {:.1} min",
                            total.plays,
                            total.millis as f64 / 60_000.0
                        ),
                        font,
                        color,
                    );
                }
            });
    }

    fn classic_queue(&mut self, ui: &mut Ui) {
        let (header, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
        let count = self.queue.manual.len()
            + self.queue.automatic.len()
            + usize::from(self.queue.current.is_some());
        let current = self
            .queue
            .current
            .as_ref()
            .and_then(|path| self.library.tracks.get(path));
        let text = Rect::from_min_max(header.min, header.max - vec2(78.0, 0.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(text), |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.label(heading("Queue", 19.0));
            let caption = current.map_or_else(
                || format!("{count} songs"),
                |track| format!("From {}", track.title),
            );
            ui.add(egui::Label::new(RichText::new(caption).weak()).truncate());
        });
        let close =
            Rect::from_center_size(header.right_center() - vec2(16.0, 0.0), Vec2::splat(30.0));
        if icon_at(ui, close, glyph::CLOSE_CIRCLE, 18.0, "Close queue", true).clicked() {
            self.show_queue = false;
        }
        let clear = Rect::from_center_size(close.center() - vec2(42.0, 9.0), vec2(48.0, 25.0));
        if ui
            .put(
                clear,
                egui::Button::new(RichText::new("Clear").color(ui.visuals().hyperlink_color))
                    .frame(false),
            )
            .clicked()
        {
            self.queue.clear_upcoming();
            self.player.cancel_queued();
            self.dirty = true;
        }
        if count == 0 {
            ui.add_space(18.0);
            ui.weak("Your queue is empty.");
            return;
        }
        let mut jump = None;
        ScrollArea::vertical()
            .id_salt("classic-queue")
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                if let Some(current) = current {
                    queue_entry(ui, &mut self.artwork, Some(current), true);
                }
                for (manual, upcoming) in [
                    (true, &mut self.queue.manual),
                    (false, &mut self.queue.automatic),
                ] {
                    let mut edit = None;
                    for (index, path) in upcoming.iter().enumerate() {
                        ui.push_id((manual, index), |ui| {
                            let (bounds, row) = queue_entry(
                                ui,
                                &mut self.artwork,
                                self.library.tracks.get(path),
                                false,
                            );
                            let more = Rect::from_center_size(
                                bounds.right_center() - vec2(13.0, 0.0),
                                Vec2::splat(26.0),
                            );
                            let button =
                                icon_at(ui, more, glyph::MORE, 20.0, "Queue options", true);
                            if row.clicked() {
                                jump = Some((manual, index));
                            }
                            let mut menu = |ui: &mut Ui| {
                                if ui.button("Play").clicked() {
                                    jump = Some((manual, index));
                                    ui.close();
                                }
                                if ui
                                    .add_enabled(index > 0, egui::Button::new("Move up"))
                                    .clicked()
                                {
                                    edit = Some((index, Some(index - 1)));
                                    ui.close();
                                }
                                if ui
                                    .add_enabled(
                                        index + 1 < upcoming.len(),
                                        egui::Button::new("Move down"),
                                    )
                                    .clicked()
                                {
                                    edit = Some((index, Some(index + 1)));
                                    ui.close();
                                }
                                if ui.button("Remove from Queue").clicked() {
                                    edit = Some((index, None));
                                    ui.close();
                                }
                            };
                            row.context_menu(&mut menu);
                            egui::Popup::menu(&button).show(menu);
                        });
                    }
                    if let Some((from, to)) = edit {
                        if let Some(to) = to {
                            upcoming.swap(from, to);
                        } else {
                            upcoming.remove(from);
                        }
                        self.dirty = true;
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

    fn classic_lyrics(&mut self, ui: &mut Ui) {
        let (header, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
        ui.painter().text(
            header.left_center() + vec2(8.0, 0.0),
            egui::Align2::LEFT_CENTER,
            "Local lyrics",
            egui::FontId::proportional(13.0),
            ui.visuals().weak_text_color(),
        );
        let close =
            Rect::from_center_size(header.right_center() - vec2(16.0, 0.0), Vec2::splat(32.0));
        if icon_at(ui, close, glyph::CLOSE, 23.0, "Close lyrics", true).clicked() {
            self.show_lyrics = false;
        }
        if self.lyrics.is_empty() {
            ui.painter().text(
                ui.max_rect().center(),
                egui::Align2::CENTER_CENTER,
                "No local lyrics for this track.",
                egui::FontId::proportional(16.0),
                ui.visuals().weak_text_color(),
            );
            return;
        }
        let position = Duration::from_millis(
            (self.player.position().as_millis() as i64 + self.library.offline.lyrics_offset_ms)
                .max(0) as u64,
        );
        let active = self
            .lyrics
            .iter()
            .rposition(|(time, _)| time.is_some_and(|time| time <= position));
        let changed = ui.data_mut(|data| {
            let id = Id::new("classic-active-lyric");
            let old = data.get_temp::<Option<usize>>(id).flatten();
            data.insert_temp(id, active);
            old != active
        });
        let mut seek = None;
        ScrollArea::vertical().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 18.0;
            for (index, (time, text)) in self.lyrics.iter().enumerate() {
                let size = self.library.offline.lyrics_font_size;
                let line = heading(text, size).color(if active == Some(index) {
                    ui.visuals().text_color()
                } else {
                    ui.visuals().weak_text_color()
                });
                let row = ui.add(egui::Label::new(line).wrap().sense(Sense::click()));
                if active == Some(index) && changed {
                    row.scroll_to_me(Some(Align::Center));
                }
                if row.clicked() {
                    seek = *time;
                }
            }
        });
        if let Some(seek) = seek {
            self.seek(seek);
        }
    }

    fn classic_detail(
        &mut self,
        ui: &mut Ui,
        page: &Page,
        title: &str,
        action: &mut Option<Action>,
    ) {
        ui.add_space(12.0);
        let mobile = cfg!(target_os = "android") && ui.available_width() < 600.0;
        let size = (ui.available_width() * if mobile { 0.32 } else { 0.46 }).min(240.0);
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = if mobile { 12.0 } else { 34.0 };
            let art = self.classic_cover(page);
            let corner = if matches!(page, Page::Artist(_)) {
                size / 2.0
            } else {
                12.0
            };
            draw_cover(&mut self.artwork, ui, &art, size, corner);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = vec2(10.0, 14.0);
                ui.add(egui::Label::new(heading(title, 26.0)).wrap());
                ui.label(RichText::new(format!("{} songs", self.view.songs.len())).weak());
                let group = Entry::Group(page.clone());
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Play").color(Color32::WHITE))
                                .fill(argb(self.library.offline.appearance.accent_argb)),
                        )
                        .clicked()
                    {
                        *action = Some(Action::Play(group.clone(), false));
                    }
                    if ui.button("Shuffle").clicked() {
                        *action = Some(Action::Play(group.clone(), true));
                    }
                    if !matches!(page, Page::Playlist(_)) {
                        let label = if self.favorite_group(page) {
                            "Remove from favourites"
                        } else if matches!(page, Page::Artist(_)) {
                            "Favourite artist"
                        } else {
                            "Favourite album"
                        };
                        if ui.button(label).clicked() {
                            *action = Some(Action::Favorite(group.clone()));
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Add to Queue").clicked() {
                        *action = Some(Action::Queue(group.clone()));
                    }
                    if !matches!(page, Page::Playlist(_)) && ui.button("Add to Playlist…").clicked()
                    {
                        *action = Some(Action::AddToPlaylist(group.clone()));
                    }
                });
                if let Some(list) = self.collection(page) {
                    ui.horizontal_wrapped(|ui| {
                        let edit = match page {
                            Page::CustomAlbum(id) => ("Edit album", Action::EditAlbum(*id)),
                            _ => ("Rename", Action::Rename(page.clone())),
                        };
                        if ui.button(edit.0).clicked() {
                            *action = Some(edit.1);
                        }
                        if ui.button("Delete").clicked() {
                            *action = Some(Action::Delete(page.clone()));
                        }
                        if ui.button("Choose cover…").clicked() {
                            *action = Some(Action::Cover(page.clone()));
                        }
                        if list.artwork.is_some() && ui.button("Use automatic cover").clicked() {
                            *action = Some(Action::AutomaticCover(page.clone()));
                        }
                    });
                }
            });
        });
        ui.add_space(28.0);
    }

    fn classic_collection_tools(&mut self, ui: &mut Ui, page: &Page, action: &mut Option<Action>) {
        if *page == Page::Search {
            if self.filter.is_empty() {
                if !self.library.offline.recent_searches.is_empty() {
                    ui.label(RichText::new("Recently searched").weak());
                    for term in self
                        .library
                        .offline
                        .recent_searches
                        .clone()
                        .into_iter()
                        .take(3)
                    {
                        if ui.small_button(&term).clicked() {
                            self.classic.search = term;
                            self.submit_search();
                        }
                    }
                }
            } else {
                let term = self.filter.to_lowercase();
                let matches = |text: &str| text.to_lowercase().contains(&term);
                let mut albums = BTreeMap::new();
                let mut artists = BTreeSet::new();
                for track in self.library.tracks.values() {
                    if matches(&track.album)
                        && let Some(key) = track.album_key()
                    {
                        albums.entry(key).or_insert(track.album.as_str());
                    }
                    artists.extend(
                        track
                            .artists
                            .iter()
                            .filter(|name| matches(name))
                            .map(String::as_str),
                    );
                }
                ui.horizontal_wrapped(|ui| {
                    for (key, title) in albums.into_iter().take(6) {
                        if ui.button(title).clicked() {
                            *action = Some(Action::Open(Page::Album(key)));
                        }
                    }
                    for artist in artists.into_iter().take(6) {
                        if ui.button(artist).clicked() {
                            *action = Some(Action::Open(Page::Artist(artist.into())));
                        }
                    }
                    for album in self
                        .library
                        .custom_albums
                        .iter()
                        .filter(|album| matches(&album.title))
                        .take(6)
                    {
                        if ui.button(&album.title).clicked() {
                            *action = Some(Action::Open(Page::CustomAlbum(album.id)));
                        }
                    }
                    for list in self
                        .library
                        .playlists
                        .iter()
                        .filter(|list| matches(&list.title))
                        .take(6)
                    {
                        if ui.button(&list.title).clicked() {
                            *action = Some(Action::Open(Page::Playlist(list.id)));
                        }
                    }
                });
            }
        } else if !cfg!(target_os = "android") || *page != Page::Songs {
            let (bounds, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
            search_field(
                ui,
                bounds,
                &mut self.filter,
                "Search songs, artists, albums, and playlists",
                false,
            );
        }
        if *page == Page::Songs {
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), 24.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.label(heading("Music folders", 20.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(self.work.is_none(), egui::Button::new("Rescan"))
                            .clicked()
                        {
                            self.scan(self.library.folders.iter().cloned().collect(), false);
                        }
                    });
                },
            );
            self.folder_rows(ui);
            ui.add_space(14.0);
            ui.label(heading("Songs on this device", 20.0));
        }
    }

    fn classic_groups(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        let sections: &[&str] = match self.page {
            Page::Albums => &["Favourite albums", "My albums", "From your music"],
            Page::Artists => &["Favourite artists", "From your music"],
            _ => &[""],
        };
        let width = ui.available_width();
        let tile = if cfg!(target_os = "android") {
            166.0
        } else {
            198.0
        };
        let columns = (((width + 18.0) / tile) as usize).max(1);
        let size = ((width - 18.0 * (columns - 1) as f32) / columns as f32).max(1.0);
        let groups = self.view.groups.clone();
        if self.page == Page::Playlists {
            if groups.is_empty() {
                ui.label(
                    "Create a playlist on this PC, then add songs from Search or your library.",
                );
            } else {
                ScrollArea::horizontal().show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 18.0;
                        for (page, title, favorite) in &groups {
                            self.classic_card(ui, page, title, *favorite, 212.0, action);
                        }
                    })
                });
            }
            return;
        }
        ScrollArea::vertical()
            .id_salt("classic-album-grid")
            .max_height((ui.available_height() - 62.0).max(100.0))
            .show(ui, |ui| {
                for (index, label) in sections.iter().enumerate() {
                    let entries = groups
                        .iter()
                        .filter(|(page, _, favorite)| match page {
                            Page::Album(_) => index == if *favorite { 0 } else { 2 },
                            Page::CustomAlbum(_) => index == if *favorite { 0 } else { 1 },
                            Page::Artist(_) => index == usize::from(!*favorite),
                            _ => true,
                        })
                        .collect::<Vec<_>>();
                    if *label == "From your music" && entries.is_empty() {
                        continue;
                    }
                    ui.add_space(14.0);
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), 24.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.label(heading(*label, 20.0));
                            if *label == "My albums" {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.button("New album").clicked() {
                                        self.dialog = Some(Dialog::EditAlbum(
                                            None,
                                            String::new(),
                                            Vec::new(),
                                            String::new(),
                                        ));
                                    }
                                });
                            }
                        },
                    );
                    ui.add_space(12.0);
                    if entries.is_empty() && index == 0 {
                        ui.weak(if self.page == Page::Artists {
                            "Star an artist to pin them here."
                        } else {
                            "Star an album to pin it here."
                        });
                    }
                    for row in entries.chunks(columns) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 18.0;
                            for (page, title, favorite) in row {
                                self.classic_card(ui, page, title, *favorite, size, action);
                            }
                        });
                        ui.add_space(14.0);
                    }
                }
            });
    }

    fn classic_card(
        &mut self,
        ui: &mut Ui,
        page: &Page,
        title: &str,
        favorite: bool,
        size: f32,
        action: &mut Option<Action>,
    ) {
        ui.push_id(format!("{page:?}"), |ui| {
            ui.allocate_ui_with_layout(
                vec2(size, size + 46.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(size);
                    ui.spacing_mut().item_spacing.y = 5.0;
                    let cover = self.classic_cover(page);
                    let rect = Rect::from_min_size(ui.cursor().min, Vec2::splat(size));
                    let response = ui.interact(rect, ui.id().with("card"), Sense::click());
                    draw_cover(
                        &mut self.artwork,
                        ui,
                        &cover,
                        size,
                        if matches!(page, Page::Artist(_)) {
                            size / 2.0
                        } else {
                            12.0
                        },
                    );
                    let label = ui.add(egui::Label::new(title).truncate().sense(Sense::click()));
                    let subtitle = if let Page::Album(key) = page {
                        self.library
                            .tracks
                            .values()
                            .find(|track| track.album_key().as_ref() == Some(key))
                            .map_or_else(String::new, |track| {
                                if track.album_artist.is_empty() {
                                    track.artists.join(", ")
                                } else {
                                    track.album_artist.clone()
                                }
                            })
                    } else {
                        format!("{} songs", self.tracks(page).len())
                    };
                    ui.add(egui::Label::new(RichText::new(subtitle).size(12.0).weak()).truncate());
                    if response.clicked() || label.clicked() {
                        *action = Some(Action::Open(page.clone()));
                    }
                    let custom = self
                        .collection(page)
                        .is_some_and(|list| list.artwork.is_some());
                    response.context_menu(|ui| group_menu(ui, page, favorite, custom, action));
                    label.context_menu(|ui| group_menu(ui, page, favorite, custom, action));
                    if !matches!(page, Page::Playlist(_)) {
                        let star = Rect::from_center_size(
                            rect.right_top() + vec2(-26.0, 26.0),
                            Vec2::splat(36.0),
                        );
                        ui.painter().circle_filled(
                            star.center(),
                            18.0,
                            ui.visuals().faint_bg_color,
                        );
                        if icon_at(
                            ui,
                            star,
                            if favorite { "★" } else { glyph::FAVORITE },
                            19.0,
                            "Favourite",
                            true,
                        )
                        .clicked()
                        {
                            *action = Some(Action::Favorite(Entry::Group(page.clone())));
                        }
                    }
                },
            )
        });
    }

    fn classic_cover(&self, page: &Page) -> Vec<PathBuf> {
        if self.collection(page).is_some() {
            return self.collection_cover(page);
        }
        self.library
            .tracks
            .values()
            .find_map(|track| {
                let matches = match page {
                    Page::Album(key) => track.album_key().as_ref() == Some(key),
                    Page::Artist(name) => track.artists.iter().any(|artist| artist == name),
                    _ => false,
                };
                matches.then(|| track.artwork.clone()).flatten()
            })
            .into_iter()
            .collect()
    }

    fn classic_songs(&mut self, ui: &mut Ui, page: &Page, action: &mut Option<Action>) {
        if self.view.songs.is_empty() {
            ui.weak(if self.library.tracks.is_empty() {
                "Add a music folder to start."
            } else {
                "No songs match this view."
            });
            return;
        }
        let can_edit = self
            .collection(page)
            .is_some_and(|list| list.tracks == self.view.songs);
        let size = self.view.songs.len();
        ScrollArea::vertical()
            .id_salt(("classic-song-table", format!("{page:?}")))
            .max_height((ui.available_height() - 62.0).max(90.0))
            .show_rows(ui, 54.0, size, |ui, range| {
                for index in range {
                    let path = &self.view.songs[index];
                    let track = &self.library.tracks[path];
                    let item = Entry::Track(path.clone());
                    let chosen = self.queue.current.as_ref() == Some(path);
                    let favorite = self.library.favorite_tracks.contains(path);
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::click());
                    if chosen || response.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            5.0,
                            if chosen {
                                ui.visuals().text_color().gamma_multiply(0.06)
                            } else {
                                ui.visuals().text_color().gamma_multiply(0.03)
                            },
                        );
                    }
                    ui.painter().line_segment(
                        [rect.left_bottom(), rect.right_bottom()],
                        Stroke::new(0.5_f32, ui.visuals().text_color().gamma_multiply(0.10)),
                    );
                    let mut row = ui.new_child(
                        egui::UiBuilder::new()
                            .id_salt(index)
                            .max_rect(rect.shrink2(vec2(6.0, 4.0)))
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    row.spacing_mut().item_spacing.x = 12.0;
                    let compact = cfg!(target_os = "android") && rect.width() < 550.0;
                    if !compact {
                        let (number, _) = row.allocate_exact_size(vec2(25.0, 28.0), Sense::hover());
                        row.painter().text(
                            number.left_center(),
                            egui::Align2::LEFT_CENTER,
                            (index + 1).to_string(),
                            egui::FontId::proportional(12.0),
                            row.visuals().weak_text_color(),
                        );
                    }
                    draw_cover(
                        &mut self.artwork,
                        &mut row,
                        track.artwork.as_slice(),
                        40.0,
                        12.0,
                    );
                    let text_width = (row.available_width()
                        - if compact {
                            98.0
                        } else if *page == Page::History {
                            286.0
                        } else {
                            171.0
                        })
                    .max(56.0);
                    row.allocate_ui_with_layout(
                        vec2(text_width, 34.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_min_width(text_width);
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.add(
                                egui::Label::new(RichText::new(&track.title).color(if chosen {
                                    ui.visuals().hyperlink_color
                                } else {
                                    ui.visuals().text_color()
                                }))
                                .selectable(
                                    !cfg!(target_os = "android")
                                        && ui.style().interaction.selectable_labels,
                                )
                                .truncate(),
                            );
                            let mut artist = track.artists.join(", ");
                            if compact
                                && *page == Page::History
                                && let Some(time) = self
                                    .library
                                    .history
                                    .get(path)
                                    .and_then(|time| DateTime::from_timestamp_millis(*time))
                            {
                                artist = format!(
                                    "{artist} · {}",
                                    time.with_timezone(&Local).format("%d %b %H:%M")
                                );
                            }
                            ui.add(
                                egui::Label::new(
                                    RichText::new(if artist.is_empty() {
                                        "Unknown Artist"
                                    } else {
                                        &artist
                                    })
                                    .weak()
                                    .size(12.0),
                                )
                                .selectable(
                                    !cfg!(target_os = "android")
                                        && ui.style().interaction.selectable_labels,
                                )
                                .truncate(),
                            );
                        },
                    );
                    if !compact && *page == Page::History {
                        let time = self
                            .library
                            .history
                            .get(path)
                            .and_then(|time| DateTime::from_timestamp_millis(*time));
                        if let Some(time) = time {
                            row.painter().text(
                                rect.right_center() - vec2(284.0, 0.0),
                                egui::Align2::LEFT_CENTER,
                                time.with_timezone(&Local).format("%Y-%m-%d %H:%M"),
                                egui::FontId::proportional(12.0),
                                row.visuals().weak_text_color(),
                            );
                        }
                    }
                    if !compact {
                        row.painter().text(
                            rect.right_center() - vec2(170.0, 0.0),
                            egui::Align2::LEFT_CENTER,
                            if track.duration_ms > 0 {
                                timecode(Duration::from_millis(track.duration_ms))
                            } else {
                                "—".into()
                            },
                            egui::FontId::proportional(12.0),
                            row.visuals().weak_text_color(),
                        );
                    }
                    let button = |offset| {
                        Rect::from_center_size(
                            rect.right_center() - vec2(offset, 0.0),
                            Vec2::splat(if compact { 44.0 } else { 30.0 }),
                        )
                    };
                    if icon_at(
                        &row,
                        button(if compact { 67.0 } else { 103.0 }),
                        if favorite { "★" } else { glyph::FAVORITE },
                        17.0,
                        "Favourite song",
                        true,
                    )
                    .clicked()
                    {
                        *action = Some(Action::Favorite(item.clone()));
                    }
                    if !compact
                        && icon_at(
                            &row,
                            button(61.0),
                            glyph::ADD_TO_PLAYLIST,
                            18.0,
                            "Add to Playlist…",
                            true,
                        )
                        .clicked()
                    {
                        *action = Some(Action::AddToPlaylist(item.clone()));
                    }
                    let options = |ui: &mut Ui, action: &mut Option<Action>| {
                        menu_item(ui, "Play", Action::Play(item.clone(), false), action);
                        menu_item(ui, "Add to Queue", Action::Queue(item.clone()), action);
                        menu_item(
                            ui,
                            "Add to Playlist…",
                            Action::AddToPlaylist(item.clone()),
                            action,
                        );
                        if can_edit {
                            if index > 0 {
                                menu_item(
                                    ui,
                                    "Move up",
                                    Action::Move(page.clone(), index, index - 1),
                                    action,
                                );
                            }
                            if index + 1 < size {
                                menu_item(
                                    ui,
                                    "Move down",
                                    Action::Move(page.clone(), index, index + 1),
                                    action,
                                );
                            }
                            menu_item(
                                ui,
                                "Remove from collection",
                                Action::Remove(page.clone(), index),
                                action,
                            );
                        }
                    };
                    let more = icon_at(
                        &row,
                        button(if compact { 23.0 } else { 20.0 }),
                        glyph::MORE,
                        19.0,
                        "Track options",
                        true,
                    );
                    egui::Popup::menu(&more).show(|ui| options(ui, action));
                    response.context_menu(|ui| options(ui, action));
                    if response.clicked() && action.is_none() {
                        *action = Some(Action::Play(item, false));
                    }
                }
            });
    }

    pub(super) fn theme(&self) {
        let a = &self.library.offline.appearance;
        let dark = if a.follow_system_theme {
            self.context
                .system_theme()
                .map_or(self.library.dark, |theme| theme == egui::Theme::Dark)
        } else {
            self.library.dark
        };
        if cfg!(target_os = "android") {
            self.context.set_theme(if dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            });
        }
        let mut style = (*self.context.style()).clone();
        let mut v = if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        let panel = if dark {
            a.dark_background_argb.unwrap_or(0xff1f1f1f)
        } else {
            a.light_background_argb.unwrap_or(0xffffffff)
        };
        let fg = if dark {
            a.dark_text_argb.unwrap_or(0xffe6e6e6)
        } else {
            a.light_text_argb.unwrap_or(0xff242424)
        };
        let accent = argb(a.accent_argb);
        v.panel_fill = argb(panel);
        v.window_fill = if dark {
            argb(0xff252528)
        } else {
            argb(0xfff7f7f8)
        };
        v.faint_bg_color = if dark {
            argb(0xff383838)
        } else {
            argb(0xfff2f2f7)
        };
        v.extreme_bg_color = if dark {
            argb(0xff2c2c2c)
        } else {
            argb(0xfff0f0f0)
        };
        v.override_text_color = None;
        v.weak_text_color = Some(if dark {
            argb(0xffa0a0a8)
        } else {
            argb(0xff8e8e93)
        });
        v.hyperlink_color = if a.accent_argb == 0xfffa233b {
            if dark {
                argb(0xff7ea4e0)
            } else {
                argb(0xff193b73)
            }
        } else {
            accent
        };
        v.selection.bg_fill =
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 36);
        v.selection.stroke = Stroke::new(1.0_f32, argb(fg));
        for widgets in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
        ] {
            widgets.fg_stroke.color = argb(fg);
            widgets.corner_radius = rounded(7.0);
        }
        v.widgets.inactive.bg_fill = if dark {
            argb(0xff2a2a2a)
        } else {
            argb(0xffefefef)
        };
        v.widgets.inactive.weak_bg_fill = v.widgets.inactive.bg_fill;
        v.widgets.hovered.bg_fill = v.panel_fill.lerp_to_gamma(argb(fg), 0.065);
        v.widgets.hovered.weak_bg_fill = v.widgets.hovered.bg_fill;
        v.widgets.noninteractive.bg_stroke =
            Stroke::new(0.5_f32, v.panel_fill.lerp_to_gamma(argb(fg), 0.10));
        v.window_corner_radius = CornerRadius::same(14);
        v.menu_corner_radius = CornerRadius::same(10);
        style.visuals = v;
        style.spacing.item_spacing = vec2(7.0, 6.0);
        style.spacing.button_padding = vec2(9.0, 4.0);
        if cfg!(target_os = "android") {
            style.spacing.interact_size.y = 34.0;
        }
        style.animation_time = if self.library.offline.reduced_motion {
            0.0
        } else {
            0.12
        };
        for (name, size) in [
            (egui::TextStyle::Body, 13.0),
            (egui::TextStyle::Button, 13.0),
            (egui::TextStyle::Small, 11.5),
            (egui::TextStyle::Heading, 32.0),
        ] {
            style.text_styles.insert(
                name.clone(),
                egui::FontId::new(
                    size * a.font_scale,
                    if name == egui::TextStyle::Heading {
                        style::weight("Bold")
                    } else {
                        egui::FontFamily::Proportional
                    },
                ),
            );
        }
        self.context.set_style(style);
    }

    pub(super) fn set_font(&self) {
        let mut fonts = egui::FontDefinitions::default();
        for (name, bytes) in [
            (
                "Inter",
                include_bytes!("../../assets/inter-regular.ttf").as_slice(),
            ),
            (
                "Inter Semibold",
                include_bytes!("../../assets/inter-semibold.ttf").as_slice(),
            ),
            (
                "Inter Bold",
                include_bytes!("../../assets/inter-bold.ttf").as_slice(),
            ),
            (
                "lucide",
                include_bytes!("../../assets/lucide.ttf").as_slice(),
            ),
        ] {
            fonts
                .font_data
                .insert(name.into(), egui::FontData::from_static(bytes).into());
        }
        let families = fonts.families[&egui::FontFamily::Proportional].clone();
        fonts
            .families
            .insert(style::weight("Icons"), vec!["lucide".into()]);
        let mut preferred = "Inter";
        if let Some(name) = &self.library.offline.appearance.custom_font_file
            && crate::preferences::safe_name(name)
            && let Ok(data) = fs::read(self.dir.join("fonts").join(name))
            && data.len() <= 32 * 1024 * 1024
            && ttf_parser::Face::parse(&data, 0).is_ok()
        {
            fonts
                .font_data
                .insert("user".to_string(), egui::FontData::from_owned(data).into());
            preferred = "user";
        } else if self.library.offline.appearance.font_family == "Monospace" {
            preferred = &fonts.families[&egui::FontFamily::Monospace][0];
        }
        let preferred = preferred.to_owned();
        for (key, default) in [
            (egui::FontFamily::Proportional, "Inter"),
            (style::weight("Semibold"), "Inter Semibold"),
            (style::weight("Bold"), "Inter Bold"),
        ] {
            let mut list = families.clone();
            list.insert(
                0,
                if preferred == "Inter" {
                    default.into()
                } else {
                    preferred.clone()
                },
            );
            fonts.families.insert(key, list);
        }
        self.context.set_fonts(fonts);
    }

    pub(super) fn draw_classic(&mut self, ctx: &Context) {
        if self.library.offline.appearance.follow_system_theme
            && ctx
                .system_theme()
                .is_some_and(|theme| (theme == egui::Theme::Dark) != ctx.style().visuals.dark_mode)
        {
            self.theme();
        }
        let visuals = ctx.style().visuals.clone();
        let a = self.library.offline.appearance.clone();
        if cfg!(target_os = "android") {
            self.classic_phone(ctx, &visuals, &a);
        } else {
            self.classic_desktop(ctx, &visuals, &a);
        }
        if self.classic.editor {
            self.editor(ctx);
        }
        if self.classic.equalizer {
            self.equalizer_dialog(ctx);
        }
        if self.classic.timer {
            self.timer_dialog(ctx);
        }
        if !self.message.is_empty() || self.work.is_some() {
            egui::Area::new(Id::new("feedback"))
                .anchor(egui::Align2::RIGHT_BOTTOM, [-12.0, -80.0])
                .show(ctx, |ui| {
                    ui.set_max_width(340.0);
                    Frame::popup(ui.style()).show(ui, |ui| {
                        if self.work.is_some() {
                            ui.spinner();
                        }
                        if !self.message.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(&self.message);
                                if ui.small_button("Dismiss").clicked() {
                                    self.message.clear();
                                }
                            });
                        }
                    });
                });
        }
    }

    fn classic_desktop(
        &mut self,
        ctx: &Context,
        visuals: &egui::Visuals,
        a: &crate::preferences::Appearance,
    ) {
        let width = ctx.content_rect().width();
        let sidebar = if (a.sidebar_width - 260.0).abs() < f32::EPSILON {
            if width < 1100.0 { 200.0 } else { 246.0 }
        } else {
            a.sidebar_width
        };
        let side_panel = self.show_lyrics || self.show_queue;
        let side_width = if side_panel {
            300.0_f32.min(width * 0.34)
        } else {
            0.0
        };
        if !self.classic.full {
            egui::SidePanel::left("wdvx-sidebar")
                .exact_width(sidebar)
                .frame(Frame::new().fill(sidebar_fill(visuals.dark_mode)))
                .show(ctx, |ui| self.classic_sidebar(ui));
        }
        let header_height = if self.classic.full { 52.0 } else { 56.0 };
        egui::TopBottomPanel::top("titlebar")
            .exact_height(header_height)
            .frame(Frame::new().fill(visuals.panel_fill))
            .show(ctx, |ui| {
                let (mut bounds, _) = ui
                    .allocate_exact_size(vec2(ui.available_width(), header_height), Sense::hover());
                if self.classic.full {
                    let mark = Rect::from_min_size(bounds.min, vec2(sidebar, header_height));
                    ui.painter()
                        .rect_filled(mark, 0.0, sidebar_fill(visuals.dark_mode));
                    self.wordmark(ui, mark);
                    bounds.min.x = mark.right();
                }
                self.classic_toolbar(ui, bounds);
            });
        if side_panel && self.classic.full {
            egui::SidePanel::right("wdvx-right")
                .exact_width(side_width)
                .frame(
                    Frame::new().inner_margin(Margin::symmetric(16, 16)).fill(
                        visuals
                            .faint_bg_color
                            .lerp_to_gamma(visuals.panel_fill, 0.27),
                    ),
                )
                .show(ctx, |ui| {
                    if self.show_queue {
                        self.classic_queue(ui);
                    } else {
                        self.classic_lyrics(ui);
                    }
                });
        }
        if self.classic.full {
            egui::CentralPanel::default()
                .frame(Frame::new().fill(argb(0xff1c1c1e)))
                .show(ctx, |ui| {
                    self.expanded_visuals(ui, visuals);
                    self.expanded(ui, false);
                });
        } else {
            egui::CentralPanel::default()
                .frame(
                    Frame::new()
                        .inner_margin(Margin::symmetric(40, 32))
                        .corner_radius(rounded(a.container_corner_radius))
                        .fill(visuals.panel_fill),
                )
                .show(ctx, |ui| {
                    if self.page == Page::Settings {
                        ui.set_max_height((ui.available_height() - 85.0).max(150.0));
                        self.classic_settings(ui);
                    } else {
                        self.classic_content(ui);
                    }
                });
            let handle_rect = ctx.content_rect();
            if side_panel {
                let dock = Rect::from_min_max(
                    pos2(handle_rect.right() - side_width, handle_rect.top() + 52.0),
                    handle_rect.max,
                );
                egui::Area::new(Id::new("player-dock"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(dock.min)
                    .show(ctx, |ui| {
                        let (bounds, _) = ui.allocate_exact_size(dock.size(), Sense::hover());
                        let tint = visuals
                            .faint_bg_color
                            .lerp_to_gamma(visuals.panel_fill, 0.27);
                        if a.glass_enabled {
                            let mut glass = a.clone();
                            glass.glass_opacity = 0.6;
                            glass.glass_lens_amount = 0.0;
                            glass.glass_saturation = 2.2;
                            self.classic.dock_glass.draw(ui, bounds, &glass, tint, 0.0);
                        }
                        ui.painter().rect_filled(
                            bounds,
                            0,
                            tint.gamma_multiply(if a.glass_enabled { 0.73 } else { 1.0 }),
                        );
                        ui.painter().line_segment(
                            [bounds.left_top(), bounds.left_bottom()],
                            visuals.widgets.noninteractive.bg_stroke,
                        );
                        ui.scope_builder(
                            egui::UiBuilder::new().max_rect(bounds.shrink(16.0)),
                            |ui| {
                                if self.show_queue {
                                    self.classic_queue(ui);
                                } else {
                                    self.classic_lyrics(ui);
                                }
                            },
                        );
                    });
            }
            let lane = handle_rect.width() - sidebar - side_width;
            let gutter = if lane < 600.0 { 16.0 } else { 40.0 };
            let width = (lane - 2.0 * gutter).max(1.0);
            let mini_width = (width - 24.0).max(420.0).min(width).min(668.0);
            let mini_x = handle_rect.left() + sidebar + (lane - mini_width) / 2.0;
            self.floating_player(
                ctx,
                a,
                pos2(mini_x, handle_rect.bottom() - 74.0),
                mini_width,
            );
        }
        let edge = ctx.content_rect().max - vec2(13.0, 13.0);
        egui::Area::new(Id::new("window-resize-grip"))
            .fixed_pos(edge)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let grip = ui.allocate_response(Vec2::splat(12.0), Sense::drag());
                if grip
                    .on_hover_cursor(egui::CursorIcon::ResizeNwSe)
                    .drag_started()
                {
                    ctx.send_viewport_cmd(ViewportCommand::BeginResize(
                        egui::ResizeDirection::SouthEast,
                    ));
                }
            });
    }

    fn floating_player(
        &mut self,
        ctx: &Context,
        a: &crate::preferences::Appearance,
        base: egui::Pos2,
        width: f32,
    ) {
        egui::Area::new(Id::new("floating-player"))
            .order(egui::Order::Foreground)
            .fixed_pos(base)
            .show(ctx, |ui| {
                let (area, _) = ui.allocate_exact_size(vec2(width, 56.0), Sense::hover());
                let shadow = Shadow {
                    offset: [0, 12],
                    blur: 18,
                    spread: 1,
                    color: Color32::from_black_alpha(77),
                };
                // Paint outside the pill so the glass samples the workspace, not its own shadow.
                let screen = ui.ctx().content_rect();
                for clip in [
                    Rect::from_min_max(screen.min, pos2(area.left(), screen.bottom())),
                    Rect::from_min_max(pos2(area.right(), screen.top()), screen.max),
                    Rect::from_min_max(
                        pos2(area.left(), area.bottom()),
                        pos2(area.right(), screen.bottom()),
                    ),
                ] {
                    ui.painter()
                        .with_clip_rect(clip)
                        .add(shadow.as_shape(area, CornerRadius::same(28)));
                }
                self.classic
                    .glass
                    .draw(ui, area, a, ui.visuals().faint_bg_color, 28.0);
                self.classic_mini(ui, area);
            });
    }

    fn classic_phone(
        &mut self,
        ctx: &Context,
        visuals: &egui::Visuals,
        a: &crate::preferences::Appearance,
    ) {
        egui::TopBottomPanel::top("titlebar")
            .exact_height(56.0)
            .frame(Frame::new().fill(visuals.panel_fill))
            .show(ctx, |ui| {
                let (bounds, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
                let button =
                    |x| Rect::from_center_size(pos2(x, bounds.center().y), Vec2::splat(44.0));
                let (glyph, label) = if self.mobile_menu {
                    (glyph::CLOSE, "Close library menu")
                } else {
                    (glyph::QUEUE, "Library menu")
                };
                if icon_at(ui, button(bounds.left() + 24.0), glyph, 21.0, label, true).clicked() {
                    self.mobile_menu = !self.mobile_menu;
                    self.classic.full = false;
                    self.show_queue = false;
                    self.show_lyrics = false;
                }
                let search =
                    Rect::from_min_max(bounds.min + vec2(52.0, 9.0), bounds.max - vec2(52.0, 9.0));
                self.toolbar_search(ui, search);
                if icon_at(
                    ui,
                    button(bounds.right() - 24.0),
                    glyph::SETTINGS,
                    20.0,
                    "Settings",
                    true,
                )
                .clicked()
                {
                    self.classic.full = false;
                    self.show_queue = false;
                    self.show_lyrics = false;
                    self.go(Page::Settings);
                }
            });

        let show_mini = !self.classic.full
            && !self.mobile_menu
            && (!ctx.wants_keyboard_input() || ctx.content_rect().height() >= 430.0);
        egui::CentralPanel::default()
            .frame(Frame::new().fill(
                if self.classic.full && !self.show_queue && !self.show_lyrics {
                    argb(0xff1c1c1e)
                } else {
                    visuals.panel_fill
                },
            ))
            .show(ctx, |ui| {
                if self.mobile_menu {
                    self.classic_sidebar(ui);
                } else if self.classic.full && !self.show_queue && !self.show_lyrics {
                    self.expanded_visuals(ui, visuals);
                    self.expanded(ui, false);
                } else {
                    ui.scope_builder(
                        egui::UiBuilder::new().max_rect(ui.max_rect().shrink(14.0)),
                        |ui| {
                            if self.show_queue {
                                self.classic_queue(ui);
                            } else if self.show_lyrics {
                                self.classic_lyrics(ui);
                            } else if self.page == Page::Settings {
                                if show_mini {
                                    ui.set_max_height((ui.available_height() - 64.0).max(80.0));
                                }
                                self.classic_settings(ui);
                            } else {
                                self.classic_content(ui);
                            }
                        },
                    );
                }
            });
        if show_mini {
            let screen = ctx.content_rect();
            let width = (screen.width() - 24.0).clamp(1.0, 668.0);
            self.floating_player(
                ctx,
                a,
                pos2(screen.center().x - width / 2.0, screen.bottom() - 66.0),
                width,
            );
        }
    }

    fn expanded_visuals(&self, ui: &mut Ui, visuals: &egui::Visuals) {
        let mut player_visuals = if visuals.dark_mode {
            visuals.clone()
        } else {
            egui::Visuals::dark()
        };
        player_visuals.hyperlink_color = ui.visuals().hyperlink_color;
        player_visuals.selection = ui.visuals().selection;
        player_visuals.override_text_color = Some(Color32::WHITE);
        player_visuals.weak_text_color = Some(argb(0xffb7b5b9));
        *ui.visuals_mut() = player_visuals;
    }

    fn wordmark(&mut self, ui: &Ui, bounds: Rect) {
        let response = ui.interact(bounds, ui.id().with("wordmark"), Sense::drag());
        if response.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        let texture = self.classic.wordmark.get_or_insert_with(|| {
            let image = image::load_from_memory(include_bytes!("../../assets/wdvx-wordmark.png"))
                .expect("valid wdvx wordmark")
                .into_rgba8();
            ui.ctx().load_texture(
                "wdvx wordmark",
                egui::ColorImage::from_rgba_unmultiplied(
                    [image.width() as usize, image.height() as usize],
                    &image,
                ),
                egui::TextureOptions::LINEAR,
            )
        });
        let mark = Rect::from_min_size(bounds.min + vec2(16.0, 24.0), vec2(58.0, 17.25));
        ui.painter().image(
            texture.id(),
            mark,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            ui.visuals().text_color(),
        );
    }

    fn classic_sidebar(&mut self, ui: &mut Ui) {
        let (bounds, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let header = Rect::from_min_size(bounds.min, vec2(bounds.width(), 66.0));
        self.wordmark(ui, header);
        let footer = Rect::from_min_max(pos2(bounds.left(), bounds.bottom() - 125.0), bounds.max);
        ui.painter()
            .rect_filled(footer, 0.0, ui.visuals().faint_bg_color);
        ui.painter().line_segment(
            [bounds.right_top(), bounds.right_bottom()],
            ui.visuals().widgets.noninteractive.bg_stroke,
        );
        let mut action = None;
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(Rect::from_min_max(
                pos2(bounds.left() + 10.0, header.bottom()),
                pos2(bounds.right() - 10.0, footer.top()),
            )),
            |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ScrollArea::vertical()
                    .id_salt("classic-sidebar")
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        self.nav(ui, Page::Search, "Search", glyph::SEARCH);
                        sidebar_section(ui, "Library");
                        for (page, label, icon) in [
                            (Page::Recent, "Recently Added", glyph::HISTORY),
                            (Page::Artists, "Artists", glyph::ARTIST),
                            (Page::Albums, "Albums", glyph::ALBUM),
                            (Page::AllSongs, "Songs", glyph::SONG),
                        ] {
                            self.nav(ui, page, label, icon);
                        }
                        sidebar_section(ui, "Playlists");
                        self.nav(ui, Page::Playlists, "All Playlists", glyph::PLAYLIST);
                        self.nav(ui, Page::Favorites, "Favourite Songs", "★");
                        let mut lists: Vec<_> = self.library.playlists.iter().collect();
                        lists.sort_by_cached_key(|list| list.title.to_lowercase());
                        for list in lists {
                            let page = Page::Playlist(list.id);
                            let response =
                                nav_row(ui, &list.title, glyph::PLAYLIST, page == self.page);
                            if response.clicked() {
                                action = Some(Action::Open(page.clone()));
                            }
                            response.context_menu(|ui| {
                                group_menu(ui, &page, false, list.artwork.is_some(), &mut action)
                            });
                        }
                        ui.add_space(16.0);
                        self.nav(ui, Page::History, "History", glyph::HISTORY);
                        self.nav(ui, Page::Charts, "Charts", glyph::CHARTS);
                    });
            },
        );
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(Rect::from_min_max(
                footer.min + vec2(10.0, 26.0),
                footer.max - vec2(10.0, 6.0),
            )),
            |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                self.nav(ui, Page::Songs, "Local Music", glyph::FOLDER);
                self.nav(ui, Page::Downloads, "Downloads", glyph::DOWNLOAD);
                self.nav(ui, Page::Settings, "Settings", glyph::SETTINGS);
            },
        );
        if let Some(action) = action {
            self.action(action);
        }
    }

    fn nav(&mut self, ui: &mut Ui, page: Page, label: &str, icon: &str) {
        let selected = page == self.page
            || matches!(
                (&page, &self.page),
                (Page::Albums, Page::Album(_) | Page::CustomAlbum(_))
                    | (Page::Artists, Page::Artist(_))
                    | (Page::Songs, Page::Folder(_))
            );
        if nav_row(ui, label, icon, selected).clicked() {
            self.go(page);
        }
    }

    fn classic_toolbar(&mut self, ui: &mut Ui, bounds: Rect) {
        let row = |x, width, height| {
            Rect::from_min_size(
                pos2(bounds.left() + x, bounds.top() + 28.0 - height / 2.0),
                vec2(width, height),
            )
        };
        let flex = ((bounds.width() - 302.0) / 10.7).max(0.0);
        if ui
            .interact(bounds, ui.id().with("title-drag"), Sense::drag())
            .drag_started()
        {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if icon_at(
            ui,
            row(16.0, 34.0, 34.0),
            glyph::BACK,
            16.0,
            "Back",
            !self.back.is_empty(),
        )
        .clicked()
            && let Some(previous) = self.back.pop()
        {
            self.classic
                .forward
                .push(std::mem::replace(&mut self.page, previous));
            self.classic.full = false;
            self.filter.clear();
        }
        if icon_at(
            ui,
            row(62.0, 34.0, 34.0),
            glyph::FORWARD,
            16.0,
            "Forward",
            !self.classic.forward.is_empty(),
        )
        .clicked()
            && let Some(next) = self.classic.forward.pop()
        {
            self.back.push(std::mem::replace(&mut self.page, next));
            self.classic.full = false;
            self.filter.clear();
        }
        self.toolbar_search(ui, row(120.0 + flex, 8.0 * flex, 34.0));
        if icon_at(
            ui,
            row(144.0 + 10.0 * flex, 32.0, 34.0),
            glyph::RELOAD,
            18.0,
            "Rescan",
            self.work.is_none(),
        )
        .clicked()
        {
            self.scan(self.library.folders.iter().cloned().collect(), false);
        }
        window_buttons(ui, row(bounds.width() - 102.0, 86.0, 30.0));
    }

    fn toolbar_search(&mut self, ui: &mut Ui, bounds: Rect) {
        let search = search_field(
            ui,
            bounds,
            &mut self.classic.search,
            "Search local music",
            true,
        );
        if ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, Key::F)) {
            search.request_focus();
        }
        if search.changed() {
            self.classic.full = false;
            if cfg!(target_os = "android") {
                self.show_queue = false;
                self.show_lyrics = false;
            }
            self.go(Page::Search);
            self.filter.clone_from(&self.classic.search);
        }
        if search.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
            self.submit_search();
        }
    }

    fn submit_search(&mut self) {
        let query = self.classic.search.trim().to_owned();
        self.go(Page::Search);
        self.filter.clone_from(&query);
        if !query.is_empty() && self.library.offline.record_search_history {
            let searches = &mut self.library.offline.recent_searches;
            searches.retain(|old| !old.eq_ignore_ascii_case(&query));
            searches.insert(0, query);
            searches.truncate(50);
            self.dirty = true;
            self.save();
        }
    }

    fn classic_mini(&mut self, ui: &mut Ui, area: Rect) {
        let glass = self.library.offline.appearance.glass_enabled;
        let tint = ui.visuals().faint_bg_color.gamma_multiply(if !glass {
            1.0
        } else if cfg!(target_os = "android") {
            0.58
        } else {
            0.10
        });
        ui.painter().rect(
            area,
            28,
            tint,
            Stroke::new(0.7_f32, Color32::from_white_alpha(102)),
            StrokeKind::Inside,
        );
        let mobile = cfg!(target_os = "android");
        let narrow = mobile || area.width() < 500.0;
        let controls_width = if mobile {
            126.0
        } else if narrow {
            90.0
        } else {
            150.0
        };
        let controls_x = if mobile {
            area.right() - controls_width - 10.0
        } else {
            area.left() + 10.0
        };
        let controls = Rect::from_min_size(
            pos2(controls_x, area.top() + 4.0),
            vec2(controls_width, 48.0),
        );
        self.transport(ui, controls, true, narrow);
        let (left, right) = if mobile {
            (area.left() + 14.0, controls.left() - 6.0)
        } else {
            (controls.right() + 10.0, area.right() - 164.0)
        };
        let track = self
            .queue
            .current
            .as_ref()
            .and_then(|path| self.library.tracks.get(path));
        let title = track.map_or("Nothing Playing", |track| track.title.as_str());
        let artist = track
            .map(|track| track.artists.join(", "))
            .unwrap_or_default();
        let title_row =
            Rect::from_min_max(pos2(left, area.top() + 7.0), pos2(right, area.top() + 41.0));
        let card = ui
            .interact(title_row, ui.id().with("expand"), Sense::click())
            .on_hover_text("Expand player");
        card.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Expand player")
        });
        if card.clicked() {
            self.classic.full = true;
        }
        let mut text = title_row;
        if let Some(cover) = track.and_then(|track| track.artwork.as_ref()) {
            let art_box = Rect::from_min_size(title_row.min, Vec2::splat(34.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(art_box), |ui| {
                draw_cover(
                    &mut self.artwork,
                    ui,
                    std::slice::from_ref(cover),
                    34.0,
                    5.0,
                );
            });
            text.min.x += 42.0;
        }
        text.min.y += 3.0;
        ui.scope_builder(egui::UiBuilder::new().max_rect(text), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add(
                egui::Label::new(semibold(title, 12.0))
                    .selectable(!mobile && ui.style().interaction.selectable_labels)
                    .truncate(),
            );
            ui.add(
                egui::Label::new(RichText::new(artist).size(10.0).weak())
                    .selectable(!mobile && ui.style().interaction.selectable_labels)
                    .truncate(),
            );
        });
        let seek = Rect::from_min_max(
            pos2(left, area.top() + 39.0),
            pos2(right, area.bottom() - 4.0),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(seek), |ui| {
            self.seek_bar(ui, true)
        });
        if mobile {
            return;
        }
        let button = |inset, width| {
            Rect::from_center_size(area.right_center() - vec2(inset, 0.0), vec2(width, 34.0))
        };
        self.favorite_button(ui, button(136.0, 36.0), 19.0);
        self.panel_buttons(ui, button(97.0, 32.0), button(61.0, 32.0), 17.0);
        let volume = self.volume_button(ui, button(25.0, 32.0), "Volume");
        egui::Popup::menu(&volume).show(|ui| {
            let (bounds, _) = ui.allocate_exact_size(vec2(174.0, 30.0), Sense::hover());
            self.volume_control(ui, bounds);
        });
    }

    fn panel_buttons(&mut self, ui: &Ui, lyrics: Rect, queue: Rect, face: f32) {
        if self
            .player_button(
                ui,
                lyrics,
                ("Lyrics", glyph::LYRICS, None),
                face,
                self.show_lyrics,
                self.queue.current.is_some(),
            )
            .clicked()
        {
            self.show_lyrics = !self.show_lyrics;
            self.show_queue = false;
        }
        if self
            .player_button(
                ui,
                queue,
                ("Queue", glyph::QUEUE, Some("QUEUE")),
                face,
                self.show_queue,
                self.queue.current.is_some() || self.queue.peek_next(false).is_some(),
            )
            .clicked()
        {
            self.show_queue = !self.show_queue;
            self.show_lyrics = false;
        }
    }

    fn transport(&mut self, ui: &Ui, bounds: Rect, mini: bool, narrow: bool) {
        let available = self.queue.current.is_some() || self.queue.peek_next(false).is_some();
        let playing = self.player.playing();
        let start = if playing {
            ("Pause", "Ⅱ", Some("PAUSE"))
        } else {
            ("Play", "▶", Some("PLAY"))
        };
        let spacing = bounds.width() / if narrow { 3.0 } else { 5.0 };
        let button = |index: f32| {
            Rect::from_center_size(
                bounds.center() + vec2(index * spacing, 0.0),
                vec2(spacing.min(60.0), bounds.height()),
            )
        };
        if !narrow
            && self
                .player_button(
                    ui,
                    button(-2.0),
                    ("Shuffle", glyph::SHUFFLE, Some("SHUFFLE")),
                    if mini { 16.0 } else { 22.0 },
                    self.queue.shuffle,
                    available,
                )
                .clicked()
        {
            self.queue.toggle_shuffle();
            self.dirty = true;
        }
        if self
            .player_button(
                ui,
                button(-1.0),
                ("Previous track", "◀◀", Some("PREVIOUS")),
                if mini { 16.0 } else { 30.0 },
                false,
                self.queue.current.is_some(),
            )
            .clicked()
        {
            self.previous();
        }
        if self
            .player_button(
                ui,
                button(0.0),
                start,
                if mini { 21.0 } else { 32.0 },
                false,
                available && !self.player.loading(),
            )
            .clicked()
        {
            self.pause(playing);
        }
        if self
            .player_button(
                ui,
                button(1.0),
                ("Next track", "▶▶", Some("NEXT")),
                if mini { 16.0 } else { 30.0 },
                false,
                self.queue.peek_next(false).is_some(),
            )
            .clicked()
        {
            self.next(false);
        }
        let repeat = self.queue.repeat;
        let (label, glyph) = match repeat {
            Repeat::Off => ("Repeat off", glyph::REPEAT),
            Repeat::All => ("Repeat all", glyph::REPEAT),
            Repeat::One => ("Repeat one", glyph::REPEAT_ONE),
        };
        if !narrow
            && self
                .player_button(
                    ui,
                    button(2.0),
                    (label, glyph, Some("REPEAT")),
                    if mini { 16.0 } else { 22.0 },
                    repeat != Repeat::Off,
                    available,
                )
                .clicked()
        {
            self.queue.repeat = repeat.next();
            self.dirty = true;
        }
    }

    fn volume_button(&mut self, ui: &Ui, bounds: Rect, label: &str) -> egui::Response {
        let (glyph, slot) = if self.library.volume > 0.0 {
            (glyph::VOLUME, "VOLUME")
        } else {
            (glyph::MUTE, "MUTE")
        };
        self.player_button(ui, bounds, (label, glyph, Some(slot)), 15.0, false, true)
    }

    fn volume_control(&mut self, ui: &mut Ui, bounds: Rect) {
        let mut value = f64::from(self.library.volume);
        let leading = Rect::from_min_size(bounds.min, vec2(24.0, bounds.height()));
        if self
            .volume_button(ui, leading, if value > 0.0 { "Mute" } else { "Unmute" })
            .clicked()
        {
            value = if value > 0.0 { 0.0 } else { 0.75 };
        }
        let rail = Rect::from_min_max(
            pos2(leading.right() + 14.0, bounds.center().y - 12.0),
            bounds.max,
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(rail), |ui| {
            style::slider(ui, &mut value, 1.0, false, true, "Volume")
        });
        if self.library.volume != value as f32 {
            self.library.volume = value as f32;
            self.player.volume(self.library.volume);
            self.publish_playback(false);
            self.dirty = true;
        }
    }

    fn seek_bar(&mut self, ui: &mut Ui, compact: bool) {
        let track = self
            .queue
            .current
            .as_ref()
            .and_then(|path| self.library.tracks.get(path));
        let duration = self
            .player
            .duration
            .unwrap_or_else(|| Duration::from_millis(track.map_or(0, |track| track.duration_ms)));
        let position = if self.player.loaded() {
            self.player.position()
        } else {
            Duration::from_millis(self.queue.position_ms)
        }
        .min(duration);
        let mut value = self.seek_preview.unwrap_or(position.as_secs_f64());
        let response = style::slider(
            ui,
            &mut value,
            duration.as_secs_f64(),
            compact,
            !duration.is_zero() && self.player.loaded(),
            "Playback position",
        );
        if response.dragged() {
            self.seek_preview = Some(value);
        } else if response.drag_stopped() || response.changed() {
            self.seek_preview = None;
            self.seek(Duration::from_secs_f64(value));
        }
        if !compact {
            let shown = Duration::from_secs_f64(value);
            let (time, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
            let color = ui.visuals().weak_text_color();
            let font = egui::FontId::proportional(11.0);
            ui.painter().text(
                time.left_center(),
                egui::Align2::LEFT_CENTER,
                timecode(shown),
                font.clone(),
                color,
            );
            ui.painter().text(
                time.right_center(),
                egui::Align2::RIGHT_CENTER,
                format!("−{}", timecode(duration.saturating_sub(shown))),
                font,
                color,
            );
        }
    }

    fn favorite_button(&mut self, ui: &Ui, bounds: Rect, face: f32) {
        let path = self.queue.current.clone();
        let selected = path
            .as_ref()
            .is_some_and(|path| self.library.favorite_tracks.contains(path));
        let glyph = if selected { "★" } else { glyph::FAVORITE };
        if self
            .player_button(
                ui,
                bounds,
                ("Favourite song", glyph, None),
                face,
                selected,
                path.is_some(),
            )
            .clicked()
            && let Some(path) = path
        {
            self.action(Action::Favorite(Entry::Track(path)));
        }
    }

    fn player_button(
        &mut self,
        ui: &Ui,
        bounds: Rect,
        (label, glyph, slot): (&str, &str, Option<&str>),
        face: f32,
        selected: bool,
        enabled: bool,
    ) -> egui::Response {
        let response = style::icon_hit(ui, bounds, label, enabled);
        let color = if selected {
            argb(self.library.offline.appearance.accent_argb)
        } else {
            ui.visuals().text_color()
        };
        let opacity = if enabled { 1.0 } else { 0.38 };
        if let Some(image) = slot.and_then(|slot| self.library.offline.player.icons.get(slot))
            && crate::preferences::safe_name(&image.file)
            && let Some(texture) = player_texture(
                &mut self.classic.button_assets,
                ui.ctx(),
                &self.dir.join("player-assets").join(&image.file),
            )
        {
            let tint = if image.tint { color } else { Color32::WHITE };
            let image = Rect::from_center_size(bounds.center(), Vec2::splat(face));
            ui.painter().image(
                texture,
                image,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                tint.gamma_multiply(opacity),
            );
        } else {
            paint_glyph(ui, glyph, bounds, face, color.gamma_multiply(opacity));
        }
        response
    }

    fn expanded(&mut self, ui: &mut Ui, preview: bool) {
        let (bounds, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let mobile = cfg!(target_os = "android") && bounds.width() < 700.0;
        let layout_rect = if preview {
            bounds.shrink(14.0)
        } else if mobile {
            Rect::from_min_max(bounds.min + vec2(16.0, 60.0), bounds.max - vec2(16.0, 10.0))
        } else {
            Rect::from_min_max(bounds.min + vec2(40.0, 70.0), bounds.max - vec2(40.0, 16.0))
        };
        let wide = if preview {
            self.classic.wide_sticker
        } else {
            self.library.offline.player.style == PlayerStyle::Wide && bounds.width() > 760.0
        };
        self.paint_player_backdrop(ui, bounds);
        self.draw_stickers(ui, bounds, wide, false);
        if !preview {
            let header_button =
                |x| Rect::from_center_size(pos2(x, bounds.top() + 34.0), Vec2::splat(40.0));
            if icon_at(
                ui,
                header_button(bounds.left() + if mobile { 34.0 } else { 60.0 }),
                glyph::COLLAPSE,
                27.0,
                "Collapse player",
                true,
            )
            .clicked()
            {
                self.classic.full = false;
            }
            self.panel_buttons(
                ui,
                header_button(bounds.right() - if mobile { 80.0 } else { 184.0 }),
                header_button(bounds.right() - if mobile { 34.0 } else { 144.0 }),
                23.0,
            );
        }
        let order = self.library.offline.player.order.clone();
        let hidden = self.library.offline.player.hidden.clone();
        let show_menu = !hidden.contains(&Section::ActionRow);
        let cover = if preview && !wide {
            (bounds.height() - 224.0).max(60.0).min(layout_rect.width())
        } else if wide {
            (bounds.width() * 0.43)
                .min(bounds.height() * 0.74)
                .min(600.0)
        } else if mobile {
            (bounds.height() - 300.0)
                .max(160.0)
                .min(layout_rect.width())
                .min(430.0)
        } else {
            (bounds.height() - 320.0)
                .max(180.0)
                .min(bounds.width() * 0.56)
                .min(600.0)
        };
        ui.scope_builder(egui::UiBuilder::new().max_rect(layout_rect), |ui| {
            ScrollArea::vertical()
                .id_salt("expanded-player")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 12.0;
                    if wide && !hidden.contains(&Section::AlbumArt) {
                        let width = ui.available_width().min(1240.0);
                        ui.add_space(((layout_rect.height() - cover) / 2.0).max(0.0));
                        ui.vertical_centered(|ui| {
                            ui.allocate_ui_with_layout(
                                vec2(width, cover),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    self.player_section(ui, Section::AlbumArt, cover, false);
                                    ui.add_space(if preview { 16.0 } else { 62.0 });
                                    ui.vertical(|ui| {
                                        let width = ui.available_width().max(150.0);
                                        for section in order.iter().copied().filter(|item| {
                                            *item != Section::AlbumArt && !hidden.contains(item)
                                        }) {
                                            self.player_section(ui, section, width, false);
                                        }
                                    });
                                },
                            );
                        });
                    } else {
                        ui.vertical_centered(|ui| {
                            for section in
                                order.iter().copied().filter(|item| !hidden.contains(item))
                            {
                                self.player_section(
                                    ui,
                                    section,
                                    cover,
                                    show_menu && !hidden.contains(&Section::TrackInfo),
                                );
                            }
                        });
                    }
                });
        });
        self.draw_stickers(ui, bounds, wide, true);
    }

    fn paint_player_backdrop(&mut self, ui: &Ui, bounds: Rect) {
        let cover = self
            .queue
            .current
            .as_ref()
            .and_then(|path| self.library.tracks.get(path))
            .and_then(|song| song.artwork.as_ref());
        if let Some(cover) = cover {
            if self
                .classic
                .player_artwork
                .as_ref()
                .is_none_or(|(cached, _)| cached != cover)
            {
                let textures = player_artwork(cover, ui.ctx());
                self.classic.player_artwork = Some((cover.clone(), textures));
            }
            if let Some((_, Some(artwork))) = &self.classic.player_artwork {
                let texture = &artwork.backdrop;
                let scale = texture.aspect_ratio() / (bounds.width() / bounds.height());
                let transparent = Color32::from_white_alpha(64);
                let uv = Rect::from_center_size(
                    pos2(0.5, 0.5),
                    vec2((1.0 / scale).min(1.0), scale.min(1.0)),
                );
                ui.painter().image(texture.id(), bounds, uv, transparent);
                style::gradient(
                    ui,
                    bounds,
                    Color32::from_rgba_unmultiplied(28, 28, 30, 51),
                    Color32::from_rgba_unmultiplied(28, 28, 30, 166),
                );
            }
        } else {
            self.classic.player_artwork = None;
        }
    }

    fn player_section(&mut self, ui: &mut Ui, section: Section, width: f32, menu_in_title: bool) {
        if section == Section::ActionRow && menu_in_title {
            return;
        }
        let height = match section {
            Section::AlbumArt => width,
            Section::TrackInfo => 44.0,
            Section::SeekBar => 44.0,
            Section::Controls => 94.0,
            Section::ActionRow => 36.0,
        };
        let (bounds, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        match section {
            Section::AlbumArt => {
                let scale = ui.ctx().animate_bool_with_time(
                    ui.id().with("artwork-scale"),
                    self.player.playing() || self.classic.editor,
                    if self.library.offline.reduced_motion {
                        0.0
                    } else {
                        0.26
                    },
                );
                let size = width * (0.94 + scale * 0.06);
                let art = Rect::from_center_size(bounds.center(), Vec2::splat(size));
                let radius = self.library.offline.appearance.artwork_corner_radius;
                ui.painter().add(
                    Shadow {
                        offset: [0, 14],
                        blur: 34,
                        spread: 2,
                        color: Color32::from_black_alpha(78),
                    }
                    .as_shape(art, rounded(radius)),
                );
                if let Some((_, Some(artwork))) = &self.classic.player_artwork {
                    let ratio = artwork.cover.aspect_ratio();
                    let uv = Rect::from_center_size(
                        pos2(0.5, 0.5),
                        vec2((1.0 / ratio).min(1.0), ratio.min(1.0)),
                    );
                    ui.painter().add(
                        egui::epaint::RectShape::filled(art, radius, Color32::WHITE)
                            .with_texture(artwork.cover.id(), uv),
                    );
                } else {
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(art)
                            .layout(Layout::top_down(Align::Min)),
                        |ui| {
                            draw_cover(&mut self.artwork, ui, &[], size, radius);
                        },
                    );
                }
            }
            Section::TrackInfo => {
                let track = self
                    .queue
                    .current
                    .as_ref()
                    .and_then(|path| self.library.tracks.get(path));
                let title = track.map_or("Nothing Playing", |song| &song.title);
                let artist = track.map_or_else(String::new, |song| song.artists.join(", "));
                let right = if menu_in_title { 64.0 } else { 32.0 };
                let text = Rect::from_min_max(bounds.min, bounds.max - vec2(right, 0.0));
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(text)
                        .layout(Layout::top_down(Align::Min)),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.add(egui::Label::new(heading(title, 18.0)).truncate());
                        ui.add(
                            egui::Label::new(RichText::new(artist).weak().size(16.0)).truncate(),
                        );
                    },
                );
                let right_button = |offset| {
                    Rect::from_center_size(
                        bounds.right_center() - vec2(offset, 0.0),
                        Vec2::splat(32.0),
                    )
                };
                self.favorite_button(
                    ui,
                    right_button(if menu_in_title { 48.0 } else { 16.0 }),
                    18.0,
                );
                if menu_in_title {
                    let menu = icon_at(
                        ui,
                        right_button(16.0),
                        glyph::MORE,
                        20.0,
                        "Playback options",
                        true,
                    );
                    egui::Popup::menu(&menu).show(|ui| self.player_options(ui));
                }
            }
            Section::SeekBar => {
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(bounds)
                        .layout(Layout::top_down(Align::Min)),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        self.seek_bar(ui, false);
                    },
                );
            }
            Section::Controls => {
                let controls = Rect::from_center_size(
                    bounds.center_top() + vec2(0.0, 26.0),
                    vec2(width.min(346.0), 52.0),
                );
                self.transport(ui, controls, false, false);
                let volume = Rect::from_min_size(bounds.min + vec2(0.0, 63.0), vec2(width, 30.0));
                self.volume_control(ui, volume);
            }
            Section::ActionRow => {
                let menu = icon_at(
                    ui,
                    Rect::from_center_size(bounds.center(), Vec2::splat(34.0)),
                    glyph::MORE,
                    20.0,
                    "Playback options",
                    true,
                );
                egui::Popup::menu(&menu).show(|ui| self.player_options(ui));
            }
        }
    }

    fn player_options(&mut self, ui: &mut Ui) {
        if ui
            .button(if self.library.crossfade_enabled {
                "Turn Off Crossfade"
            } else {
                "Crossfade"
            })
            .clicked()
        {
            self.library.crossfade_enabled = !self.library.crossfade_enabled;
            self.player.cancel_queued();
            self.dirty = true;
            ui.close();
        }
        if ui
            .button(if self.library.automix_enabled {
                "Turn Off AutoMix"
            } else {
                "AutoMix"
            })
            .clicked()
        {
            self.library.automix_enabled = !self.library.automix_enabled;
            if self.library.automix_enabled {
                self.library.crossfade_enabled = true;
            }
            self.player.cancel_queued();
            self.dirty = true;
            ui.close();
        }
        if ui.button("Equalizer").clicked() {
            self.classic.equalizer = true;
            ui.close();
        }
        if ui.button("Sleep Timer").clicked() {
            self.classic.timer = true;
            ui.close();
        }
    }

    fn classic_settings(&mut self, ui: &mut Ui) {
        let area = ui.max_rect();
        let width = area.width().min(816.0);
        let bounds = Rect::from_min_size(
            pos2(area.center().x - width / 2.0, area.top()),
            vec2(width, ui.available_height()),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(bounds), |ui| {
            ScrollArea::vertical().id_salt("classic-settings").auto_shrink([false, true]).show(ui, |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.allocate_ui_with_layout(vec2(width, 40.0), Layout::left_to_right(Align::Center), |ui| {
                    ui.label(heading("Settings", 34.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("settings-category").width(96.0).selected_text(self.classic.category.label()).show_ui(ui, |ui| {
                            for (choice, _) in Category::ITEMS { ui.selectable_value(&mut self.classic.category, choice, choice.label()); }
                        });
                    });
                });
                ui.add_space(39.0);
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    ui.label(RichText::new(self.classic.category.label().to_uppercase()).size(11.0).weak());
                });
                ui.add_space(20.0);
                Frame::new().corner_radius(18).inner_margin(Margin::symmetric(24, 20)).fill(ui.visuals().faint_bg_color).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 16.0;
                    ui.set_min_width((width - 48.0).max(100.0));
                    match self.classic.category {
                    Category::Playback => self.classic_playback_settings(ui),
                    Category::Lyrics => {
                        ui.label("Embedded lyrics and local .lrc / .txt files.");
                        let settings = &mut self.library.offline;
                        let changed = ui.add(egui::Slider::new(&mut settings.lyrics_font_size, 18.0..=48.0).text("Text size")).changed()
                            | ui.add(egui::Slider::new(&mut settings.lyrics_offset_ms, -5000..=5000).step_by(50.0).text("Timing offset (ms)")).changed();
                        if changed { self.dirty = true; self.save(); }
                    }
                    Category::Appearance => self.appearance_settings(ui),
                    Category::Player => {
                        style::setting(ui, "Player customization", "Reorder sections, place stickers, replace control icons, and share a preset.", |ui| {
                            if ui.button("Open editor").clicked() {
                                self.classic.wide_sticker = self.library.offline.player.style == PlayerStyle::Wide;
                                self.classic.editor = true;
                            }
                        });
                    }
                    Category::Storage => self.storage_settings(ui),
                    Category::Converter => self.converter_settings(ui),
                    Category::Desktop => {
                        self.media_settings(ui);
                        #[cfg(windows)]
                        if ui.button("Set as default audio player…").clicked() {
                            self.job(|| crate::file_open::register().map(|()| Job::Notice("Select wdvx in Windows Settings.".into())));
                        }
                    }
                    Category::Privacy => {
                        if ui.checkbox(&mut self.library.offline.record_search_history, "Keep recent searches on this device").changed() { self.dirty = true; }
                        ui.label(format!("{} saved searches", self.library.offline.recent_searches.len()));
                        if ui.button("Clear recent searches").clicked() { self.library.offline.recent_searches.clear(); self.dirty = true; }
                    }
                    }
                });
            });
        });
    }

    fn classic_playback_settings(&mut self, ui: &mut Ui) {
        let accent = argb(self.library.offline.appearance.accent_argb);
        let previous = (
            self.library.crossfade_enabled,
            self.library.automix_enabled,
            self.library.crossfade_duration_ms,
        );
        style::setting(
            ui,
            "Crossfade",
            "Blend the end of a song into the next one.",
            |ui| {
                style::switch(ui, &mut self.library.crossfade_enabled, "Crossfade", accent);
            },
        );
        style::setting(
            ui,
            "Transition duration",
            &format!("{} seconds", self.library.crossfade_duration_ms / 1000),
            |ui| {
                if ui.add_sized([33.0, 24.0], egui::Button::new("+")).clicked() {
                    self.library.crossfade_duration_ms =
                        (self.library.crossfade_duration_ms + 1000).min(12_000);
                }
                if ui.add_sized([33.0, 24.0], egui::Button::new("−")).clicked() {
                    self.library.crossfade_duration_ms = self
                        .library
                        .crossfade_duration_ms
                        .saturating_sub(1000)
                        .max(1000);
                }
            },
        );
        style::setting(
            ui,
            "AutoMix",
            "Choose transitions using the track's timing and analysis.",
            |ui| {
                style::switch(ui, &mut self.library.automix_enabled, "AutoMix", accent);
            },
        );
        if self.library.automix_enabled && !previous.1 {
            self.library.crossfade_enabled = true;
        }
        style::setting(
            ui,
            "Equalizer",
            if self.library.offline.equalizer.enabled {
                "Enabled"
            } else {
                "Off"
            },
            |ui| {
                if ui.button("Adjust").on_hover_text("Equalizer").clicked() {
                    self.classic.equalizer = true;
                }
            },
        );
        if previous
            != (
                self.library.crossfade_enabled,
                self.library.automix_enabled,
                self.library.crossfade_duration_ms,
            )
        {
            self.player.cancel_queued();
            self.dirty = true;
            self.save();
        }
    }

    fn appearance_settings(&mut self, ui: &mut Ui) {
        let a = &mut self.library.offline.appearance;
        let dark = ui.visuals().dark_mode;
        let mut changed = false;
        ui.label(heading("Appearance", 23.0));
        ui.horizontal(|ui| {
            if ui
                .selectable_label(a.follow_system_theme, "System")
                .clicked()
            {
                a.follow_system_theme = true;
                changed = true;
            }
            if ui
                .selectable_label(!a.follow_system_theme && !dark, "Light")
                .clicked()
            {
                a.follow_system_theme = false;
                self.library.dark = false;
                changed = true;
            }
            if ui
                .selectable_label(!a.follow_system_theme && dark, "Dark")
                .clicked()
            {
                a.follow_system_theme = false;
                self.library.dark = true;
                changed = true;
            }
        });
        let mut custom_accent = Some(a.accent_argb);
        if color_setting(ui, "Accent color", &mut custom_accent, argb(0xfffa233b)) {
            a.accent_argb = custom_accent.unwrap_or(0xfffa233b);
            changed = true;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for color in [
                0xfffa233b, 0xffff9500, 0xff34c759, 0xff007aff, 0xffaf52de, 0xffff2d55,
            ] {
                let (bounds, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                ui.painter()
                    .circle_filled(bounds.center(), 14.0, argb(color));
                let label = format!("#{:06X}", color & 0xffffff);
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::RadioButton,
                        true,
                        color == a.accent_argb,
                        &label,
                    )
                });
                if response.on_hover_text(label).clicked() {
                    a.accent_argb = color;
                    changed = true;
                }
            }
        });
        let background = if dark {
            &mut a.dark_background_argb
        } else {
            &mut a.light_background_argb
        };
        let foreground = if dark {
            &mut a.dark_text_argb
        } else {
            &mut a.light_text_argb
        };
        changed |= color_setting(
            ui,
            if dark {
                "Dark background"
            } else {
                "Light background"
            },
            background,
            if dark {
                argb(0xff1f1f1f)
            } else {
                Color32::WHITE
            },
        );
        changed |= color_setting(ui, "Text color", foreground, ui.visuals().text_color());
        let mut font = a.font_family.clone();
        let had_custom_font = a.custom_font_file.is_some();
        let mut import = false;
        style::setting(
            ui,
            "Font",
            if a.custom_font_file.is_some() {
                "Custom"
            } else {
                &a.font_family
            },
            |ui| {
                import = ui
                    .add_enabled(self.work.is_none(), egui::Button::new("Import font"))
                    .clicked();
                egui::ComboBox::from_id_salt("font-family")
                    .selected_text("Choose")
                    .show_ui(ui, |ui| {
                        for option in ["System", "Monospace"] {
                            if ui
                                .selectable_value(&mut font, option.to_owned(), option)
                                .clicked()
                                && a.custom_font_file.is_some()
                            {
                                a.custom_font_file = None;
                                changed = true;
                            }
                        }
                    });
            },
        );
        let mut refresh_font =
            font != a.font_family || (had_custom_font && a.custom_font_file.is_none());
        if refresh_font {
            a.font_family = font;
            a.custom_font_file = None;
            changed = true;
        }
        ui.label(RichText::new("Aa Bb Cc 0123456789").size(25.0));
        for (value, label, range) in [
            (&mut a.font_scale, "Text size", 0.8..=1.4),
            (&mut a.sidebar_width, "Sidebar width", 220.0..=320.0),
            (
                &mut a.container_corner_radius,
                "Content corners",
                0.0..=24.0,
            ),
            (
                &mut a.artwork_corner_radius,
                "Player artwork corners",
                0.0..=60.0,
            ),
        ] {
            changed |= appearance_number(ui, label, value, range);
        }
        ui.label(heading("Glass player", 21.0));
        let accent = argb(a.accent_argb);
        changed |= appearance_toggle(ui, "Liquid glass", &mut a.glass_enabled, accent);
        for (value, label, range) in [
            (&mut a.glass_blur_radius, "Blur", 0.0..=40.0),
            (&mut a.glass_lens_amount, "Refraction", 0.0..=40.0),
            (&mut a.glass_opacity, "Tint opacity", 0.1..=0.9),
            (&mut a.glass_saturation, "Saturation", 0.0..=3.0),
        ] {
            changed |= appearance_number(ui, label, value, range);
        }
        changed |= appearance_toggle(
            ui,
            "Chromatic edges",
            &mut a.glass_chromatic_aberration,
            accent,
        );
        changed |= appearance_toggle(ui, "Depth effect", &mut a.glass_depth_effect, accent);
        changed |= appearance_toggle(
            ui,
            "Reduced motion",
            &mut self.library.offline.reduced_motion,
            accent,
        );
        if ui.button("Reset appearance").clicked() {
            *a = Default::default();
            changed = true;
            refresh_font = true;
        }
        if changed {
            self.theme();
            self.dirty = true;
            self.save();
        }
        if refresh_font {
            self.set_font();
        }
        if import {
            let dir = self.dir.join("fonts");
            self.job(move || {
                let Some(path) = file_dialog::file("Fonts", &["ttf", "otf"])? else {
                    return Ok(Job::Cancelled);
                };
                let mut bytes = Vec::new();
                File::open(&path)?
                    .take(32 * 1024 * 1024 + 1)
                    .read_to_end(&mut bytes)?;
                if bytes.len() > 32 * 1024 * 1024 || ttf_parser::Face::parse(&bytes, 0).is_err() {
                    return Err("Choose a valid OpenType or TrueType font".into());
                }
                fs::create_dir_all(&dir)?;
                let name = format!("font-{:016x}.ttf", rand::random::<u64>());
                let mut file = tempfile::NamedTempFile::new_in(&dir)?;
                file.write_all(&bytes)?;
                file.persist(dir.join(&name))?;
                Ok(Job::Font(name))
            });
        }
    }

    fn equalizer_dialog(&mut self, ctx: &Context) {
        let mut open = self.classic.equalizer;
        let mut changed = false;
        egui::Window::new("Equalizer")
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .collapsible(false)
            .open(&mut open)
            .default_width(if cfg!(target_os = "android") {
                (ctx.content_rect().width() - 22.0).min(555.0)
            } else {
                555.0
            })
            .vscroll(cfg!(target_os = "android"))
            .show(ctx, |ui| {
                let profile = &mut self.library.offline.equalizer;
                changed |= ui
                    .checkbox(&mut profile.enabled, "Enable equalizer")
                    .changed();
                ui.horizontal_wrapped(|ui| {
                    for (label, gains) in [
                        ("Flat", [0.0; 10]),
                        (
                            "Bass Boost",
                            [6.0, 6.0, 4.5, 2.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                        ),
                        (
                            "Treble Boost",
                            [0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 2.5, 4.5, 5.5, 6.0],
                        ),
                        (
                            "Rock",
                            [5.0, 3.5, -1.0, -3.0, -1.5, 2.5, 5.0, 6.0, 6.0, 6.0],
                        ),
                        (
                            "Vocal",
                            [-2.0, -3.0, -1.0, 0.0, 3.5, 5.0, 4.0, 1.0, -1.0, -1.5],
                        ),
                    ] {
                        if ui.button(label).clicked() {
                            profile.gains = gains;
                            profile.enabled = true;
                            changed = true;
                        }
                    }
                });
                changed |= ui
                    .add(egui::Slider::new(&mut profile.preamp, -20.0..=12.0).text("Preamp (dB)"))
                    .changed();
                ui.horizontal_wrapped(|ui| {
                    for (frequency, gain) in crate::equalizer::FREQUENCIES
                        .into_iter()
                        .zip(&mut profile.gains)
                    {
                        ui.vertical_centered(|ui| {
                            ui.set_width(47.0);
                            changed |= ui
                                .add(
                                    egui::Slider::new(gain, -12.0..=12.0)
                                        .vertical()
                                        .show_value(false),
                                )
                                .changed();
                            ui.small(if frequency >= 1000 {
                                format!("{}k", frequency / 1000)
                            } else {
                                frequency.to_string()
                            });
                            ui.small(format!("{gain:.0} dB"));
                        });
                    }
                });
            });
        self.classic.equalizer = open;
        if changed {
            self.player.set_equalizer(&self.library.offline.equalizer);
            self.dirty = true;
            self.save();
        }
    }

    fn timer_dialog(&mut self, ctx: &Context) {
        let mut open = self.classic.timer;
        let mut done = false;
        egui::Window::new("Sleep Timer")
            .open(&mut open)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                if let Some(until) = self.sleep_until {
                    ui.label(format!(
                        "Pauses in {}",
                        timecode(until.saturating_duration_since(Instant::now()))
                    ));
                }
                if self.sleep_at_end {
                    ui.label("Pauses at the end of this track.");
                }
                if self.classic.timer_minutes == 0 {
                    self.classic.timer_minutes = 30;
                }
                ui.add(egui::Slider::new(&mut self.classic.timer_minutes, 1..=120).text("minutes"));
                ui.horizontal(|ui| {
                    if ui.button("Start timer").clicked() {
                        self.sleep_until = Some(
                            Instant::now()
                                + Duration::from_secs(u64::from(self.classic.timer_minutes) * 60),
                        );
                        self.sleep_at_end = false;
                        done = true;
                    }
                    if ui.button("End of track").clicked() {
                        self.sleep_at_end = true;
                        self.sleep_until = None;
                        self.player.cancel_queued();
                        done = true;
                    }
                    if ui.button("Turn off").clicked() {
                        self.sleep_at_end = false;
                        self.sleep_until = None;
                        done = true;
                    }
                });
            });
        self.classic.timer = open && !done;
    }

    fn editor(&mut self, ctx: &Context) {
        let mut open = self.classic.editor;
        let mut changed = false;
        let mut asset = None;
        let mut archive = None;
        let compact = cfg!(target_os = "android") && ctx.content_rect().width() < 700.0;
        let margin = if compact {
            vec2(22.0, 46.0)
        } else {
            vec2(56.0, 72.0)
        };
        let size = (ctx.content_rect().size() - margin)
            .max(vec2(120.0, 120.0))
            .min(vec2(1160.0, 722.0));
        egui::Window::new("Customize player")
            .open(&mut open)
            .fixed_size(size)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                let header = |ui: &mut Ui| {
                    style::segments(
                        ui,
                        &mut self.classic.wide_sticker,
                        &[(false, "Portrait"), (true, "Landscape")],
                        argb(self.library.offline.appearance.accent_argb),
                    );
                    let archive_actions = |ui: &mut Ui| {
                        if ui.button("Export preset").clicked() {
                            archive = Some(true);
                        }
                        if ui.button("Import preset").clicked() {
                            archive = Some(false);
                        }
                    };
                    if compact {
                        ui.horizontal_wrapped(archive_actions);
                    } else {
                        ui.with_layout(Layout::right_to_left(Align::Center), archive_actions);
                    }
                };
                let header_height = if compact {
                    ui.vertical(header).response.rect.height() + 9.0
                } else {
                    ui.horizontal(header);
                    46.0
                };
                ui.add_space(9.0);
                let (body, _) = ui.allocate_exact_size(
                    vec2(size.x, (size.y - header_height).max(80.0)),
                    Sense::hover(),
                );
                let sidebar_width = (body.width() * 0.40).min(328.0);
                let (left, controls) = if compact {
                    let preview_bottom = body.top() + body.height() * 0.53;
                    (
                        Rect::from_min_max(body.min, pos2(body.right(), preview_bottom)),
                        Rect::from_min_max(pos2(body.left(), preview_bottom + 9.0), body.max),
                    )
                } else {
                    (
                        Rect::from_min_max(body.min, body.max - vec2(sidebar_width + 22.0, 0.0)),
                        Rect::from_min_max(
                            pos2(body.right() - sidebar_width, body.top()),
                            body.max,
                        ),
                    )
                };
                let aspect = if self.classic.wide_sticker {
                    1.60
                } else {
                    0.68
                };
                let height = (left.height() - 41.0)
                    .min((left.width() - 18.0) / aspect)
                    .max(16.0);
                let preview = Rect::from_center_size(
                    left.center() - vec2(0.0, 18.0),
                    vec2(height * aspect, height),
                );
                ui.painter()
                    .rect_filled(left, 12, ui.visuals().faint_bg_color);
                ui.painter().rect_filled(preview, 10, argb(0xff1c1c1e));
                ui.scope_builder(egui::UiBuilder::new().max_rect(preview), |ui| {
                    ui.set_clip_rect(preview.intersect(ui.clip_rect()));
                    let mut visuals = egui::Visuals::dark();
                    visuals.override_text_color = Some(Color32::WHITE);
                    visuals.weak_text_color = Some(argb(0xffb7b5b9));
                    *ui.visuals_mut() = visuals;
                    self.expanded(ui, true);
                });
                ui.painter().text(
                    left.left_bottom() + vec2(12.0, -12.0),
                    egui::Align2::LEFT_BOTTOM,
                    if compact {
                        "Live player · drag a sticker to place it"
                    } else {
                        "Live player · drag a sticker to place it. Changes save automatically."
                    },
                    egui::FontId::proportional(12.0),
                    ui.visuals().weak_text_color(),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(controls), |ui| {
                    ScrollArea::vertical()
                        .id_salt("player-editor-controls")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let player = &mut self.library.offline.player;
                            ui.label(heading("Layout", 21.0));
                            let previous = player.style;
                            style::segments(
                                ui,
                                &mut player.style,
                                &[
                                    (PlayerStyle::Stacked, "Stacked"),
                                    (PlayerStyle::Wide, "Wide"),
                                ],
                                argb(self.library.offline.appearance.accent_argb),
                            );
                            changed |= previous != player.style;
                            let mut move_part = None;
                            for (index, part) in player.order.iter().copied().enumerate() {
                                ui.horizontal(|ui| {
                                    let mut visible = !player.hidden.contains(&part);
                                    if ui
                                        .add_enabled(
                                            part != Section::Controls,
                                            egui::Checkbox::new(&mut visible, section_label(part)),
                                        )
                                        .changed()
                                    {
                                        if visible {
                                            player.hidden.remove(&part);
                                        } else {
                                            player.hidden.insert(part);
                                        }
                                        changed = true;
                                    }
                                    if index > 0 && ui.small_button("↑").clicked() {
                                        move_part = Some((index, index - 1));
                                    }
                                    if index + 1 < player.order.len()
                                        && ui.small_button("↓").clicked()
                                    {
                                        move_part = Some((index, index + 1));
                                    }
                                });
                            }
                            if let Some((from, to)) = move_part {
                                player.order.swap(from, to);
                                changed = true;
                            }
                            ui.separator();
                            ui.label(heading(
                                format!("Stickers · {}/10", player.diy.stickers.len()),
                                19.0,
                            ));
                            ui.horizontal(|ui| {
                                let room = player.diy.stickers.len() < 10;
                                if ui
                                    .add_enabled(room, egui::Button::new("Add emoji"))
                                    .clicked()
                                {
                                    let item = Sticker {
                                        id: format!("{:016x}", rand::random::<u64>()),
                                        ..Sticker::default()
                                    };
                                    self.classic.sticker = Some(item.id.clone());
                                    player.diy.stickers.push(item);
                                    changed = true;
                                }
                                if ui.add_enabled(room, egui::Button::new("Image…")).clicked() {
                                    asset = Some(AssetKind::Sticker);
                                }
                            });
                            for (index, item) in player.diy.stickers.iter().enumerate() {
                                let label = if item.kind == StickerKind::Emoji {
                                    item.source.clone()
                                } else {
                                    format!("Image {}", index + 1)
                                };
                                if ui
                                    .selectable_label(
                                        self.classic.sticker.as_ref() == Some(&item.id),
                                        label,
                                    )
                                    .clicked()
                                {
                                    self.classic.sticker = Some(item.id.clone());
                                }
                            }
                            if let Some(id) = &self.classic.sticker
                                && let Some(item) =
                                    player.diy.stickers.iter_mut().find(|item| &item.id == id)
                            {
                                if item.kind == StickerKind::Emoji {
                                    changed |= ui.text_edit_singleline(&mut item.source).changed();
                                }
                                let pose = if self.classic.wide_sticker {
                                    &mut item.landscape
                                } else {
                                    &mut item.portrait
                                };
                                for (value, label, range) in [
                                    (&mut pose.x, "Horizontal position", -0.5..=1.5),
                                    (&mut pose.y, "Vertical position", -0.5..=1.5),
                                    (&mut pose.scale, "Size", 0.03..=2.0),
                                    (&mut pose.rotation, "Rotation", -180.0..=180.0),
                                    (&mut item.opacity, "Opacity", 0.05..=1.0),
                                    (&mut item.corner, "Corners", 0.0..=0.5),
                                ] {
                                    changed |= ui
                                        .add(egui::Slider::new(value, range).text(label))
                                        .changed();
                                }
                                changed |= ui
                                    .add(egui::Slider::new(&mut item.z, -20..=20).text("Layer"))
                                    .changed();
                                changed |=
                                    ui.checkbox(&mut item.flip, "Flip horizontally").changed();
                                changed |= ui.checkbox(&mut item.shadow, "Shadow").changed();
                                if ui.button("Remove sticker").clicked() {
                                    player.diy.stickers.retain(|item| &item.id != id);
                                    self.classic.sticker = None;
                                    changed = true;
                                }
                            }
                            ui.separator();
                            ui.label(heading("Control icons", 19.0));
                            for slot in ICONS {
                                ui.horizontal(|ui| {
                                    ui.label(slot);
                                    if ui.small_button("Choose…").clicked() {
                                        asset = Some(AssetKind::Icon(slot.into()));
                                    }
                                    if let Some(icon) = player.icons.get_mut(slot) {
                                        changed |= ui.checkbox(&mut icon.tint, "Tint").changed();
                                        if ui.small_button("Reset").clicked() {
                                            player.icons.remove(slot);
                                            changed = true;
                                        }
                                    }
                                });
                            }
                            if ui.button("Reset player").clicked() {
                                *player = Default::default();
                                changed = true;
                            }
                        });
                });
            });
        if let Some(kind) = asset {
            let dir = self.dir.join("player-assets");
            self.job(move || {
                let Some(path) =
                    file_dialog::file("Image", &["png", "jpg", "jpeg", "gif", "bmp", "webp"])?
                else {
                    return Ok(Job::Cancelled);
                };
                Ok(Job::PlayerAsset(kind, preset::install(&path, &dir)?))
            });
        }
        if let Some(export) = archive {
            let dir = self.dir.join("player-assets");
            let desktop = preset::Desktop {
                appearance: self.library.offline.appearance.clone(),
                player: self.library.offline.player.clone(),
                dark_theme: self.library.dark,
                lyrics_font_size: self.library.offline.lyrics_font_size,
            };
            self.job(move || {
                let extensions = &["convxpreset", "zip"];
                if export {
                    let written =
                        file_dialog::save("wdvx.convxpreset", "wdvx preset", extensions, |path| {
                            preset::write(path, &dir, desktop)
                        })?;
                    if !written {
                        return Ok(Job::Cancelled);
                    }
                    Ok(Job::Notice("Player preset saved.".into()))
                } else {
                    let Some(path) = file_dialog::file("wdvx preset", extensions)? else {
                        return Ok(Job::Cancelled);
                    };
                    Ok(Job::Preset(Box::new(preset::read(&path, &dir)?)))
                }
            });
        }
        self.classic.editor = open;
        if changed {
            self.dirty = true;
            self.save();
        }
    }

    pub(super) fn add_player_asset(&mut self, kind: AssetKind, name: String) {
        let player = &mut self.library.offline.player;
        match kind {
            AssetKind::Sticker if player.diy.stickers.len() < 10 => {
                let item = Sticker {
                    id: format!("{:016x}", rand::random::<u64>()),
                    kind: StickerKind::Image,
                    source: name,
                    ..Sticker::default()
                };
                self.classic.sticker = Some(item.id.clone());
                player.diy.stickers.push(item);
            }
            AssetKind::Icon(slot) => {
                player.icons.insert(
                    slot,
                    Icon {
                        file: name,
                        tint: false,
                    },
                );
            }
            AssetKind::Sticker => return,
        }
        self.dirty = true;
        self.save();
    }

    fn draw_stickers(&mut self, ui: &mut Ui, bounds: Rect, wide: bool, foreground: bool) {
        let dir = self.dir.join("player-assets");
        let stickers = &mut self.library.offline.player.diy.stickers;
        stickers.sort_by_key(|item| item.z);
        for item in stickers
            .iter_mut()
            .filter(|item| (item.z >= 0) == foreground)
        {
            let pose = if wide {
                &mut item.landscape
            } else {
                &mut item.portrait
            };
            let center = bounds.min + vec2(pose.x * bounds.width(), pose.y * bounds.height());
            let size = (bounds.width().min(bounds.height()) * pose.scale.clamp(0.03, 2.0)).max(6.0);
            let rect = Rect::from_center_size(center, Vec2::splat(size));
            if self.classic.editor {
                let response = ui.interact(rect, Id::new(("sticker", &item.id)), Sense::drag());
                if response.dragged() {
                    let delta = ui.input(|input| input.pointer.delta());
                    pose.x = (pose.x + delta.x / bounds.width()).clamp(-0.5, 1.5);
                    pose.y = (pose.y + delta.y / bounds.height()).clamp(-0.5, 1.5);
                    self.classic.sticker = Some(item.id.clone());
                    self.classic.wide_sticker = wide;
                    self.dirty = true;
                }
                if self.classic.sticker.as_ref() == Some(&item.id) {
                    ui.painter().rect_stroke(
                        rect,
                        5.0,
                        Stroke::new(1.0_f32, Color32::WHITE),
                        StrokeKind::Inside,
                    );
                }
            }
            let color = Color32::WHITE.gamma_multiply(item.opacity.clamp(0.05, 1.0));
            if item.shadow {
                ui.painter().rect_filled(
                    rect.translate(vec2(3.0, 6.0)),
                    rounded(size * item.corner),
                    Color32::from_black_alpha(68),
                );
            }
            let angle = pose.rotation.to_radians();
            if item.kind == StickerKind::Emoji {
                let galley = ui.painter().layout_no_wrap(
                    item.source.clone(),
                    egui::FontId::proportional(size * 0.75),
                    color,
                );
                let text =
                    egui::epaint::TextShape::new(center - galley.size() / 2.0, galley, color)
                        .with_angle_and_anchor(angle, egui::Align2::CENTER_CENTER);
                ui.painter().add(text);
            } else if crate::preferences::safe_name(&item.source)
                && let Some(texture) = player_texture(
                    &mut self.classic.button_assets,
                    ui.ctx(),
                    &dir.join(&item.source),
                )
            {
                let mut mesh = egui::Mesh::with_texture(texture);
                let (left, right) = if item.flip { (1.0, 0.0) } else { (0.0, 1.0) };
                mesh.add_rect_with_uv(
                    rect,
                    Rect::from_min_max(pos2(left, 0.0), pos2(right, 1.0)),
                    color,
                );
                let rotation = egui::emath::Rot2::from_angle(angle);
                for vertex in &mut mesh.vertices {
                    vertex.pos = center + rotation * (vertex.pos - center);
                }
                ui.painter().add(egui::Shape::mesh(mesh));
            }
        }
    }
}

fn player_artwork(path: &Path, ctx: &Context) -> Option<PlayerArtwork> {
    if fs::metadata(path).ok()?.len() > 16 * 1024 * 1024 {
        return None;
    }
    let mut reader = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?;
    reader.limits(library::artwork_limits());
    let image = reader.decode().ok()?.thumbnail(768, 768);
    let blurred = image.thumbnail(160, 160).blur(12.0).into_rgba8();
    let load = |name, image: image::RgbaImage| {
        ctx.load_texture(
            name,
            egui::ColorImage::from_rgba_unmultiplied(
                [image.width() as usize, image.height() as usize],
                image.as_raw(),
            ),
            egui::TextureOptions::LINEAR,
        )
    };
    Some(PlayerArtwork {
        cover: load("player cover", image.into_rgba8()),
        backdrop: load("player backdrop", blurred),
    })
}

fn queue_entry(
    ui: &mut Ui,
    artwork: &mut HashMap<PathBuf, Option<TextureHandle>>,
    track: Option<&Track>,
    current: bool,
) -> (Rect, egui::Response) {
    let (bounds, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
    if current || response.hovered() {
        ui.painter().rect_filled(
            bounds,
            4,
            ui.visuals()
                .text_color()
                .gamma_multiply(if current { 0.055 } else { 0.03 }),
        );
    }
    let icon = Rect::from_center_size(bounds.left_center() + vec2(12.0, 0.0), Vec2::splat(17.0));
    paint_glyph(ui, glyph::QUEUE, icon, 15.0, ui.visuals().weak_text_color());
    let art = Rect::from_min_size(bounds.min + vec2(34.0, 8.0), Vec2::splat(40.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(art), |ui| {
        let cover = track
            .and_then(|track| track.artwork.as_ref())
            .map(std::slice::from_ref)
            .unwrap_or_default();
        draw_cover(artwork, ui, cover, 40.0, 5.0);
    });
    let text = Rect::from_min_max(bounds.min + vec2(84.0, 10.0), bounds.max - vec2(28.0, 7.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(text), |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.add(egui::Label::new(track.map_or("Unavailable", |track| &track.title)).truncate());
        if let Some(track) = track {
            ui.add(
                egui::Label::new(RichText::new(track.artists.join(", ")).weak().size(12.0))
                    .truncate(),
            );
        }
    });
    let line = Stroke::new(0.5_f32, ui.visuals().text_color().gamma_multiply(0.10));
    ui.painter().line_segment(
        [
            bounds.left_bottom() + vec2(50.0, 0.0),
            bounds.right_bottom(),
        ],
        line,
    );
    (bounds, response)
}

fn player_texture(
    cache: &mut HashMap<PathBuf, Option<TextureHandle>>,
    ctx: &Context,
    path: &Path,
) -> Option<egui::TextureId> {
    cache
        .entry(path.into())
        .or_insert_with(|| {
            if fs::metadata(path).ok()?.len() > 16 * 1024 * 1024 {
                return None;
            }
            let mut reader = image::ImageReader::open(path)
                .ok()?
                .with_guessed_format()
                .ok()?;
            reader.limits(library::artwork_limits());
            let image = reader.decode().ok()?.thumbnail(768, 768).into_rgba8();
            Some(ctx.load_texture(
                path.display().to_string(),
                egui::ColorImage::from_rgba_unmultiplied(
                    [image.width() as usize, image.height() as usize],
                    image.as_raw(),
                ),
                egui::TextureOptions::LINEAR,
            ))
        })
        .as_ref()
        .map(TextureHandle::id)
}

fn nav_row(ui: &mut Ui, label: &str, icon: &str, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 31.0), Sense::click());
    if selected || response.hovered() {
        ui.painter().rect_filled(
            rect,
            7.0,
            if selected {
                ui.visuals().selection.bg_fill
            } else {
                ui.visuals().widgets.hovered.bg_fill
            },
        );
    }
    let glyph_box = Rect::from_center_size(rect.left_center() + vec2(21.0, 0.0), Vec2::splat(18.0));
    paint_glyph(ui, icon, glyph_box, 19.0, ui.visuals().hyperlink_color);
    ui.painter().text(
        rect.left_center() + vec2(40.0, 0.0),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::new(
            13.0,
            if selected {
                style::weight("Semibold")
            } else {
                egui::FontFamily::Proportional
            },
        ),
        ui.visuals().text_color(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, label)
    });
    response
}

fn sidebar_section(ui: &mut Ui, label: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 33.0), Sense::hover());
    ui.painter().text(
        rect.left_bottom() + vec2(7.0, -5.0),
        egui::Align2::LEFT_BOTTOM,
        label,
        egui::FontId::new(12.0, style::weight("Semibold")),
        ui.visuals().weak_text_color(),
    );
}

fn window_buttons(ui: &Ui, bounds: Rect) {
    let visuals = ui.visuals();
    let shade = if visuals.dark_mode {
        argb(0xff39393b)
    } else {
        argb(0xffeaeaec)
    };
    ui.painter().add(
        Shadow {
            offset: [2, 2],
            blur: 5,
            spread: 0,
            color: Color32::from_black_alpha(49),
        }
        .as_shape(bounds, CornerRadius::same(15)),
    );
    ui.painter().rect(
        bounds,
        15,
        shade,
        visuals.widgets.noninteractive.bg_stroke,
        StrokeKind::Inside,
    );
    let button = |offset| {
        Rect::from_center_size(bounds.left_center() + vec2(offset, 0.0), Vec2::splat(24.0))
    };
    if icon_at(ui, button(68.0), glyph::CLOSE, 17.0, "Close", true).clicked() {
        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
    }
    if icon_at(
        ui,
        button(44.0),
        glyph::MAXIMIZE,
        16.0,
        "Maximize / restore",
        true,
    )
    .clicked()
    {
        let maximized = ui.input(|input| input.viewport().maximized.unwrap_or(false));
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    }
    if icon_at(ui, button(20.0), glyph::MINIMIZE, 16.0, "Minimize", true).clicked() {
        ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
    }
}

fn color_setting(ui: &mut Ui, label: &str, color: &mut Option<u32>, default: Color32) -> bool {
    let mut color32 = color.map_or(default, argb);
    let mut changed = false;
    let hex = format!("#{:06X}", to_argb(color32) & 0xffffff);
    style::setting(ui, label, &hex, |ui| {
        if ui.small_button("Reset").clicked() {
            *color = None;
            changed = true;
        }
        if ui.color_edit_button_srgba(&mut color32).changed() {
            *color = Some(to_argb(color32));
            changed = true;
        }
    });
    changed
}

fn appearance_number(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
) -> bool {
    let previous = *value;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.horizontal(|ui| {
            ui.label(RichText::new(label).size(14.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("{value:.2}")).weak())
            });
        });
        let mut offset = f64::from(*value - range.start());
        if style::slider(
            ui,
            &mut offset,
            f64::from(range.end() - range.start()),
            false,
            true,
            label,
        )
        .changed()
        {
            *value = *range.start() + offset as f32;
        }
    });
    *value != previous
}

fn appearance_toggle(ui: &mut Ui, label: &str, value: &mut bool, accent: Color32) -> bool {
    let previous = *value;
    style::setting(ui, label, "", |ui| style::switch(ui, value, label, accent));
    *value != previous
}

fn section_label(section: Section) -> &'static str {
    match section {
        Section::AlbumArt => "Artwork",
        Section::TrackInfo => "Track info",
        Section::SeekBar => "Seek bar",
        Section::Controls => "Playback controls",
        Section::ActionRow => "Playback options",
    }
}
