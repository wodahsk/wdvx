//! The Complete edition's desktop shell. It shares the Lite edition's library and transport.

use super::*;
use crate::preferences::{ICONS, Icon, PlayerStyle, Section, Sticker, StickerKind, preset};
use egui::{CornerRadius, Margin, Rect, Shadow, Stroke, StrokeKind, ViewportCommand, pos2, vec2};
use std::collections::BTreeMap;
use std::io::Write;
mod glass;
mod glyph;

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

fn glass_panel(ui: &Ui, appearance: &crate::preferences::Appearance, radius: u8) -> Frame {
    let visuals = ui.visuals();
    let alpha = if appearance.glass_enabled { 80 } else { 255 };
    let tone = if visuals.dark_mode { 0.26 } else { 0.29 };
    let neutral = visuals
        .panel_fill
        .lerp_to_gamma(visuals.widgets.inactive.bg_fill, tone);
    Frame::new()
        .inner_margin(Margin::symmetric(13, 7))
        .corner_radius(radius)
        .fill(Color32::from_rgba_unmultiplied(
            neutral.r(),
            neutral.g(),
            neutral.b(),
            alpha,
        ))
        .stroke(Stroke::new(
            0.6_f32,
            visuals.widgets.noninteractive.bg_stroke.color,
        ))
        .shadow(if appearance.glass_enabled {
            Shadow {
                offset: [0, 7],
                blur: 18,
                spread: 1,
                color: Color32::from_black_alpha(65),
            }
        } else {
            Shadow::NONE
        })
}

impl App {
    pub(super) fn close_glass(&self, gl: &eframe::glow::Context) {
        self.classic.glass.close(gl);
    }
    pub(super) fn clear_forward(&mut self) {
        self.classic.forward.clear();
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

    pub(super) fn classic_collection_tools(
        &mut self,
        ui: &mut Ui,
        page: &Page,
        action: &mut Option<Action>,
    ) {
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
                        .take(5)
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
        } else {
            ui.scope(|ui| {
                ui.visuals_mut().widgets.inactive.corner_radius = CornerRadius::same(21);
                Frame::new()
                    .fill(ui.visuals().extreme_bg_color)
                    .corner_radius(21)
                    .inner_margin(Margin::symmetric(12, 7))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(glyph::SEARCH).size(17.0).weak());
                            ui.add(
                                egui::TextEdit::singleline(&mut self.filter)
                                    .hint_text("Search songs, artists, albums, and playlists")
                                    .desired_width(ui.available_width())
                                    .frame(false),
                            );
                        })
                    });
            });
        }
        if *page == Page::Songs {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Music folders").size(20.0).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled(self.work.is_none(), egui::Button::new("Rescan"))
                        .clicked()
                    {
                        self.scan(self.library.folders.iter().cloned().collect(), false);
                    }
                });
            });
            self.folder_rows(ui);
            ui.add_space(8.0);
            ui.label(RichText::new("Songs on this device").size(20.0).strong());
        }
    }

    pub(super) fn classic_groups(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        let sections: &[&str] = match self.page {
            Page::Albums => &["Favourite albums", "My albums", "From your music"],
            Page::Artists => &["Favourite artists", "From your music"],
            _ => &["Your playlists"],
        };
        let width = ui.available_width();
        let columns = ((width / 188.0) as usize).max(1);
        let size = ((width - 20.0 * (columns.saturating_sub(1)) as f32) / columns as f32)
            .clamp(85.0, 186.0);
        let groups = self.view.groups.clone();
        ScrollArea::vertical()
            .id_salt("classic-album-grid")
            .show(ui, |ui| {
                for (index, label) in sections.iter().enumerate() {
                    ui.label(RichText::new(*label).size(20.0).strong());
                    let entries = groups
                        .iter()
                        .filter(|(page, _, favorite)| match page {
                            Page::Album(_) => index == if *favorite { 0 } else { 2 },
                            Page::CustomAlbum(_) => index == if *favorite { 0 } else { 1 },
                            Page::Artist(_) => index == usize::from(!*favorite),
                            _ => true,
                        })
                        .collect::<Vec<_>>();
                    if entries.is_empty() {
                        ui.weak(if index == 0 && sections.len() > 1 {
                            "Star an item to pin it here."
                        } else {
                            "No items here yet."
                        });
                    }
                    for row in entries.chunks(columns) {
                        ui.horizontal_top(|ui| {
                            for (page, title, favorite) in row {
                                ui.push_id(format!("{page:?}"), |ui| {
                                    ui.vertical(|ui| {
                                        ui.set_width(size);
                                        let cover = self.classic_cover(page);
                                        let start = ui.cursor().min;
                                        let rect = Rect::from_min_size(start, Vec2::splat(size));
                                        let response =
                                            ui.interact(rect, ui.id().with("card"), Sense::click());
                                        draw_cover(&mut self.artwork, ui, &cover, size, 12.0);
                                        let card = ui.add_sized(
                                            [size, 25.0],
                                            egui::Label::new(
                                                RichText::new(title.as_str()).strong(),
                                            )
                                            .truncate()
                                            .sense(Sense::click()),
                                        );
                                        if response.clicked() || card.clicked() {
                                            *action = Some(Action::Open(page.clone()));
                                        }
                                        let custom = self
                                            .collection(page)
                                            .is_some_and(|list| list.artwork.is_some());
                                        response.context_menu(|ui| {
                                            group_menu(ui, page, *favorite, custom, action)
                                        });
                                        card.context_menu(|ui| {
                                            group_menu(ui, page, *favorite, custom, action)
                                        });
                                        ui.horizontal(|ui| {
                                            if matches!(
                                                page,
                                                Page::Album(_)
                                                    | Page::Artist(_)
                                                    | Page::CustomAlbum(_)
                                            ) && ui
                                                .small_button(if *favorite { "★" } else { "☆" })
                                                .on_hover_text("Favourite")
                                                .clicked()
                                            {
                                                *action = Some(Action::Favorite(Entry::Group(
                                                    page.clone(),
                                                )));
                                            }
                                            ui.menu_button("…", |ui| {
                                                group_menu(ui, page, *favorite, custom, action)
                                            });
                                        });
                                    });
                                });
                            }
                        });
                    }
                    ui.add_space(14.0);
                }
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

    pub(super) fn classic_songs(&mut self, ui: &mut Ui, page: &Page, action: &mut Option<Action>) {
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
            .show_rows(ui, 49.0, size, |ui, range| {
                for index in range {
                    let path = &self.view.songs[index];
                    let track = &self.library.tracks[path];
                    let item = Entry::Track(path.clone());
                    let chosen = self.queue.current.as_ref() == Some(path);
                    let favorite = self.library.favorite_tracks.contains(path);
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 49.0), Sense::click());
                    if chosen || response.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            5.0,
                            if chosen {
                                ui.visuals().selection.bg_fill
                            } else {
                                ui.visuals().widgets.hovered.bg_fill
                            },
                        );
                    }
                    ui.painter().line_segment(
                        [rect.left_bottom(), rect.right_bottom()],
                        ui.visuals().widgets.noninteractive.bg_stroke,
                    );
                    let mut row = ui.new_child(
                        egui::UiBuilder::new()
                            .id_salt(index)
                            .max_rect(rect.shrink2(vec2(5.0, 4.0)))
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    row.add_sized(
                        [26.0, 29.0],
                        egui::Label::new(RichText::new((index + 1).to_string()).weak().size(11.5)),
                    );
                    draw_cover(
                        &mut self.artwork,
                        &mut row,
                        track.artwork.as_slice(),
                        38.0,
                        11.0,
                    );
                    let text_width = (row.available_width()
                        - if *page == Page::History { 244.0 } else { 156.0 })
                    .max(80.0);
                    row.allocate_ui_with_layout(
                        vec2(text_width, 40.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_min_width(text_width);
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.add(
                                egui::Label::new(RichText::new(&track.title).color(if chosen {
                                    ui.visuals().hyperlink_color
                                } else {
                                    ui.visuals().text_color()
                                }))
                                .truncate(),
                            );
                            let artist = track.artists.join(", ");
                            ui.add(
                                egui::Label::new(
                                    RichText::new(if artist.is_empty() {
                                        "Unknown artist"
                                    } else {
                                        &artist
                                    })
                                    .weak()
                                    .size(11.5),
                                )
                                .truncate(),
                            );
                        },
                    );
                    if *page == Page::History {
                        let time = self
                            .library
                            .history
                            .get(path)
                            .and_then(|time| DateTime::from_timestamp_millis(*time));
                        if let Some(time) = time {
                            row.label(
                                RichText::new(
                                    time.with_timezone(&Local)
                                        .format("%Y-%m-%d %H:%M")
                                        .to_string(),
                                )
                                .weak()
                                .size(11.0),
                            );
                        }
                    }
                    row.label(
                        RichText::new(if track.duration_ms > 0 {
                            timecode(Duration::from_millis(track.duration_ms))
                        } else {
                            "—".into()
                        })
                        .weak()
                        .size(11.5),
                    );
                    if row
                        .add(egui::Button::new(if favorite { "★" } else { "☆" }).frame(false))
                        .on_hover_text("Favourite song")
                        .clicked()
                    {
                        *action = Some(Action::Favorite(item.clone()));
                    }
                    if row
                        .add(
                            egui::Button::new(RichText::new(glyph::ADD_TO_PLAYLIST).size(17.0))
                                .frame(false),
                        )
                        .on_hover_text("Add to Playlist…")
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
                    row.menu_button("…", |ui| options(ui, action))
                        .response
                        .on_hover_text("Track options");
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
            argb(0xff292929)
        } else {
            argb(0xfffafafa)
        };
        v.faint_bg_color = if dark {
            argb(0xff2c2c30)
        } else {
            argb(0xfff0f0f4)
        };
        v.extreme_bg_color = if dark {
            argb(0xff292929)
        } else {
            argb(0xffefefef)
        };
        v.override_text_color = None;
        v.weak_text_color = Some(if dark {
            argb(0xffa0a0a8)
        } else {
            argb(0xff898a90)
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
        v.selection.bg_fill = Color32::from_rgba_unmultiplied(
            accent.r(),
            accent.g(),
            accent.b(),
            if dark { 54 } else { 40 },
        );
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
            Stroke::new(0.6_f32, v.panel_fill.lerp_to_gamma(argb(fg), 0.12));
        style.visuals = v;
        style.spacing.item_spacing = vec2(7.0, 6.0);
        style.spacing.button_padding = vec2(9.0, 4.0);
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
            style
                .text_styles
                .insert(name, egui::FontId::proportional(size * a.font_scale));
        }
        self.context.set_style(style);
    }

    pub(super) fn set_font(&self) {
        let mut fonts = egui::FontDefinitions::default();
        if let Some(name) = &self.library.offline.appearance.custom_font_file
            && crate::preferences::safe_name(name)
            && let Ok(data) = fs::read(self.dir.join("fonts").join(name))
            && data.len() <= 32 * 1024 * 1024
            && ttf_parser::Face::parse(&data, 0).is_ok()
        {
            fonts
                .font_data
                .insert("user".to_string(), egui::FontData::from_owned(data).into());
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "user".into());
        } else if self.library.offline.appearance.font_family == "Monospace" {
            fonts.families.insert(
                egui::FontFamily::Proportional,
                fonts.families[&egui::FontFamily::Monospace].clone(),
            );
        }
        fonts.font_data.insert(
            "lucide".into(),
            egui::FontData::from_static(include_bytes!("../../assets/lucide.ttf")).into(),
        );
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .push("lucide".into());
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
        let width = ctx.content_rect().width();
        let sidebar = if (a.sidebar_width - 260.0).abs() < f32::EPSILON {
            if width < 1100.0 { 200.0 } else { 246.0 }
        } else {
            a.sidebar_width
        };
        let side_panel = self.show_lyrics || self.show_queue;
        let side_width = if side_panel { 285.0 } else { 0.0 };
        if !self.classic.full {
            let fill = if visuals.dark_mode {
                argb(0xff252427)
            } else {
                argb(0xffefede9)
            };
            egui::SidePanel::left("wdvx-sidebar")
                .exact_width(sidebar)
                .frame(
                    Frame::new()
                        .fill(fill)
                        .inner_margin(Margin::symmetric(10, 10))
                        .stroke(visuals.widgets.noninteractive.bg_stroke),
                )
                .show(ctx, |ui| self.classic_sidebar(ui));
        }
        if !self.classic.full {
            let width = ctx.available_rect().width();
            egui::TopBottomPanel::top("titlebar")
                .exact_height(64.0)
                .frame(Frame::new().fill(visuals.panel_fill))
                .show(ctx, |ui| self.classic_toolbar(ui, width));
        }
        if side_panel {
            egui::SidePanel::right("wdvx-right")
                .exact_width(side_width)
                .frame(
                    Frame::new()
                        .inner_margin(Margin::same(17))
                        .fill(visuals.window_fill)
                        .stroke(visuals.widgets.noninteractive.bg_stroke),
                )
                .show(ctx, |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("×").on_hover_text("Close panel").clicked() {
                            self.show_lyrics = false;
                            self.show_queue = false;
                        }
                    });
                    if self.show_queue {
                        self.queue_panel(ui);
                    } else {
                        self.lyrics_panel(ui);
                    }
                });
        }
        if self.classic.full {
            let panel_color = self.player_color(visuals.panel_fill);
            egui::CentralPanel::default()
                .frame(
                    Frame::new()
                        .inner_margin(Margin::same(22))
                        .fill(panel_color),
                )
                .show(ctx, |ui| {
                    let mut player_visuals = egui::Visuals::dark();
                    player_visuals.hyperlink_color = ui.visuals().hyperlink_color;
                    player_visuals.selection = ui.visuals().selection;
                    *ui.visuals_mut() = player_visuals;
                    self.expanded(ui);
                });
        } else {
            let content = egui::CentralPanel::default()
                .frame(
                    Frame::new()
                        .inner_margin(Margin::symmetric(40, 18))
                        .corner_radius(rounded(a.container_corner_radius))
                        .fill(visuals.panel_fill),
                )
                .show(ctx, |ui| {
                    if self.page == Page::Settings {
                        ui.set_max_height((ui.available_height() - 85.0).max(150.0));
                        self.classic_settings(ui);
                    } else {
                        self.content(ui);
                    }
                })
                .response
                .rect;
            let handle_rect = ctx.content_rect();
            let mini_width =
                (handle_rect.width() - sidebar - side_width - 64.0).clamp(320.0, 668.0);
            let mini_x = (content.center().x - mini_width / 2.0).max(sidebar + 7.0);
            egui::Area::new(Id::new("floating-player"))
                .order(egui::Order::Foreground)
                .fixed_pos(pos2(mini_x, handle_rect.bottom() - 74.0))
                .show(ctx, |ui| {
                    ui.set_width(mini_width);
                    let area = Rect::from_min_size(ui.cursor().min, vec2(mini_width, 55.0));
                    self.classic
                        .glass
                        .draw(ui, area, &a, ui.visuals().window_fill);
                    glass_panel(ui, &a, 29).show(ui, |ui| self.classic_mini(ui));
                });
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

    fn classic_sidebar(&mut self, ui: &mut Ui) {
        let wordmark = ui
            .add(egui::Label::new(RichText::new("wdvx").size(24.0).strong()).sense(Sense::drag()));
        if wordmark.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        ui.add_space(23.0);
        let height = ui.available_height();
        let mut action = None;
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(Rect::from_min_size(
                ui.cursor().min,
                vec2(ui.available_width(), height - 112.0),
            )),
            |ui| {
                ui.set_max_height(height - 112.0);
                ScrollArea::vertical()
                    .id_salt("classic-sidebar")
                    .show(ui, |ui| {
                        self.nav(ui, Page::Search, "Search", glyph::SEARCH);
                        ui.add_space(7.0);
                        ui.label(RichText::new("Library").weak().size(12.0));
                        for (page, label, icon) in [
                            (Page::Recent, "Recently Added", glyph::HISTORY),
                            (Page::Artists, "Artists", glyph::ARTIST),
                            (Page::Albums, "Albums", glyph::ALBUM),
                            (Page::AllSongs, "Songs", glyph::SONG),
                        ] {
                            self.nav(ui, page, label, icon);
                        }
                        ui.add_space(7.0);
                        ui.label(RichText::new("Playlists").weak().size(12.0));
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
                        ui.add_space(10.0);
                        self.nav(ui, Page::History, "History", glyph::HISTORY);
                        self.nav(ui, Page::Charts, "Charts", glyph::CHARTS);
                    });
            },
        );
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            self.nav(ui, Page::Settings, "Settings", glyph::SETTINGS);
            self.nav(ui, Page::Downloads, "Downloads", glyph::DOWNLOAD);
            self.nav(ui, Page::Songs, "Local Music", glyph::FOLDER);
        });
        if let Some(action) = action {
            self.action(action);
        }
    }

    fn nav(&mut self, ui: &mut Ui, page: Page, label: &str, icon: &str) {
        if nav_row(ui, label, icon, page == self.page).clicked() {
            self.go(page);
        }
    }

    fn classic_toolbar(&mut self, ui: &mut Ui, width: f32) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!self.back.is_empty(), egui::Button::new("‹").frame(false))
                .on_hover_text("Back")
                .clicked()
                && let Some(previous) = self.back.pop()
            {
                self.classic
                    .forward
                    .push(std::mem::replace(&mut self.page, previous));
                self.filter.clear();
            }
            if ui
                .add_enabled(
                    !self.classic.forward.is_empty(),
                    egui::Button::new("›").frame(false),
                )
                .on_hover_text("Forward")
                .clicked()
                && let Some(next) = self.classic.forward.pop()
            {
                self.back.push(std::mem::replace(&mut self.page, next));
                self.filter.clear();
            }
            let drag_width = ((width - 895.0) / 2.0).max(14.0);
            let drag_area = ui.allocate_response(vec2(drag_width, 34.0), Sense::drag());
            if drag_area.drag_started() {
                ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
            }
            Frame::new()
                .fill(ui.visuals().extreme_bg_color)
                .corner_radius(24)
                .inner_margin(Margin::symmetric(9, 3))
                .show(ui, |ui| {
                    ui.label(RichText::new(glyph::SEARCH).size(17.0).weak());
                    let size = (ui.available_width() - 155.0 - drag_width).clamp(180.0, 628.0);
                    let search = ui.add(
                        egui::TextEdit::singleline(&mut self.classic.search)
                            .desired_width(size)
                            .frame(false)
                            .hint_text("Search local music"),
                    );
                    if ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, Key::F)) {
                        search.request_focus();
                    }
                    if search.changed() {
                        self.go(Page::Search);
                        self.filter.clone_from(&self.classic.search);
                    }
                    if search.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                        self.submit_search();
                    }
                });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                window_buttons(ui);
                if ui
                    .add_enabled(self.work.is_none(), egui::Button::new("⟳").frame(false))
                    .on_hover_text("Rescan")
                    .clicked()
                {
                    self.scan(self.library.folders.iter().cloned().collect(), false);
                }
            });
        });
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

    fn classic_mini(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            self.transport(ui, true);
            let width = (ui.available_width() - 116.0).max(51.0);
            ui.allocate_ui_with_layout(vec2(width, 40.0), Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let track = self
                    .queue
                    .current
                    .as_ref()
                    .and_then(|path| self.library.tracks.get(path));
                let title = track.map_or("Nothing Playing", |track| &track.title);
                let response = ui.add(
                    egui::Label::new(RichText::new(title).strong())
                        .truncate()
                        .sense(Sense::click()),
                );
                if response.on_hover_text("Expand player").clicked() {
                    self.classic.full = true;
                }
                if let Some(artist) = track.and_then(|track| track.artists.first()) {
                    ui.add(egui::Label::new(RichText::new(artist).weak().size(10.0)).truncate());
                }
                self.seek_bar(ui, width, false);
            });
            self.favorite_button(ui);
            if self.icon(ui, "Lyrics", glyph::LYRICS, None, self.show_lyrics, true) {
                self.show_lyrics = !self.show_lyrics;
                self.show_queue = false;
            }
            if self.icon(
                ui,
                "Queue",
                glyph::QUEUE,
                Some("QUEUE"),
                self.show_queue,
                true,
            ) {
                self.show_queue = !self.show_queue;
                self.show_lyrics = false;
            }
            ui.menu_button(glyph::VOLUME, |ui| {
                self.volume_control(ui);
            })
            .response
            .on_hover_text("Volume");
        });
    }

    fn transport(&mut self, ui: &mut Ui, compact: bool) {
        let has_items = self.queue.current.is_some()
            || !self.queue.manual.is_empty()
            || !self.queue.automatic.is_empty();
        let start = if self.player.playing() {
            ("Pause", "Ⅱ", "PAUSE")
        } else {
            ("Play", "▶", "PLAY")
        };
        if self.icon(
            ui,
            "Shuffle",
            glyph::SHUFFLE,
            Some("SHUFFLE"),
            self.queue.shuffle,
            has_items,
        ) {
            self.queue.toggle_shuffle();
            self.dirty = true;
        }
        if self.icon(
            ui,
            "Previous track",
            "◀◀",
            Some("PREVIOUS"),
            false,
            self.queue.current.is_some(),
        ) {
            self.previous();
        }
        if self.icon(
            ui,
            start.0,
            start.1,
            Some(start.2),
            false,
            has_items && !self.player.loading(),
        ) {
            self.pause(self.player.playing());
        }
        if self.icon(ui, "Next track", "▶▶", Some("NEXT"), false, has_items) {
            self.next(false);
        }
        let label = match self.queue.repeat {
            Repeat::Off => "Repeat off",
            Repeat::All => "Repeat all",
            Repeat::One => "Repeat one",
        };
        if self.icon(
            ui,
            label,
            if self.queue.repeat == Repeat::One {
                glyph::REPEAT_ONE
            } else {
                glyph::REPEAT
            },
            Some("REPEAT"),
            self.queue.repeat != Repeat::Off,
            has_items,
        ) {
            self.queue.repeat = self.queue.repeat.next();
            self.dirty = true;
        }
        if !compact {
            self.volume_control(ui);
        }
    }

    fn volume_control(&mut self, ui: &mut Ui) {
        let volume = self.library.volume;
        if self.icon(
            ui,
            if volume > 0.0 { "Mute" } else { "Unmute" },
            if volume > 0.0 {
                glyph::VOLUME
            } else {
                glyph::MUTE
            },
            Some(if volume > 0.0 { "VOLUME" } else { "MUTE" }),
            false,
            true,
        ) {
            self.library.volume = if volume > 0.0 { 0.0 } else { 0.75 };
        }
        ui.add(egui::Slider::new(&mut self.library.volume, 0.0..=1.0).show_value(false))
            .on_hover_text("Volume");
        if self.library.volume != volume {
            self.player.volume(self.library.volume);
            self.publish_playback(false);
            self.dirty = true;
        }
    }

    fn seek_bar(&mut self, ui: &mut Ui, width: f32, times: bool) {
        let duration = self.player.duration.unwrap_or_default();
        let position = self.player.position().min(duration);
        let mut value = self.seek_preview.unwrap_or(position.as_secs_f64());
        let response = ui
            .scope(|ui| {
                ui.spacing_mut().slider_width = width;
                ui.spacing_mut().slider_rail_height = 3.0;
                ui.spacing_mut().interact_size.y = 10.0;
                ui.add_enabled(
                    !duration.is_zero() && self.player.loaded(),
                    egui::Slider::new(&mut value, 0.0..=duration.as_secs_f64().max(0.1))
                        .show_value(false)
                        .trailing_fill(true),
                )
            })
            .inner
            .on_hover_text("Playback position");
        if response.dragged() {
            self.seek_preview = Some(value);
        } else if response.drag_stopped() || response.changed() {
            self.seek_preview = None;
            self.seek(Duration::from_secs_f64(value));
        }
        if times {
            ui.horizontal(|ui| {
                ui.small(timecode(position));
                ui.add_space((width - 98.0).max(0.0));
                ui.small(timecode(duration));
            });
        }
    }

    fn favorite_button(&mut self, ui: &mut Ui) {
        let path = self.queue.current.clone();
        let selected = path
            .as_ref()
            .is_some_and(|path| self.library.favorite_tracks.contains(path));
        if self.icon(
            ui,
            "Favourite song",
            if selected { "★" } else { glyph::FAVORITE },
            None,
            selected,
            path.is_some(),
        ) && let Some(path) = path
        {
            self.action(Action::Favorite(Entry::Track(path)));
        }
    }

    fn icon(
        &mut self,
        ui: &mut Ui,
        label: &str,
        glyph: &str,
        slot: Option<&str>,
        selected: bool,
        enabled: bool,
    ) -> bool {
        let image = slot
            .and_then(|slot| self.library.offline.player.icons.get(slot))
            .cloned();
        if let Some(image) = image
            && crate::preferences::safe_name(&image.file)
            && let Some(texture) = player_texture(
                &mut self.classic.button_assets,
                ui.ctx(),
                &self.dir.join("player-assets").join(image.file),
            )
        {
            let color = if image.tint {
                ui.visuals().text_color()
            } else {
                Color32::WHITE
            };
            let icon = egui::Image::new(egui::load::SizedTexture::new(texture, Vec2::splat(19.0)))
                .tint(color);
            return ui
                .add_enabled(
                    enabled,
                    egui::Button::image(icon).frame(false).selected(selected),
                )
                .on_hover_text(label)
                .clicked();
        }
        let text = RichText::new(glyph).size(15.0).color(if selected {
            ui.visuals().hyperlink_color
        } else {
            ui.visuals().text_color()
        });
        ui.add_enabled(
            enabled,
            egui::Button::new(text)
                .frame(false)
                .min_size(vec2(22.0, 25.0)),
        )
        .on_hover_text(label)
        .clicked()
    }

    fn player_color(&mut self, fallback: Color32) -> Color32 {
        let cover = self
            .queue
            .current
            .as_ref()
            .and_then(|file| self.library.tracks.get(file))
            .and_then(|song| song.artwork.clone());
        let Some(cover) = cover else {
            return argb(0xff1c1c1e);
        };
        let key = Id::new(("player-colour", &cover));
        self.context.data_mut(|data| {
            if let Some(color) = data.get_temp::<Color32>(key) {
                return color;
            }
            let color = image_color(&cover)
                .unwrap_or(fallback)
                .lerp_to_gamma(Color32::BLACK, 0.58);
            data.insert_temp(key, color);
            color
        })
    }

    fn expanded(&mut self, ui: &mut Ui) {
        let (bounds, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let layout_rect = bounds.shrink2(vec2(18.0, 6.0));
        let wide =
            self.library.offline.player.style == PlayerStyle::Wide && layout_rect.width() > 700.0;
        self.draw_stickers(ui, bounds, wide, false);
        ui.scope_builder(egui::UiBuilder::new().max_rect(layout_rect), |ui| {
            ui.horizontal(|ui| {
                if ui
                    .button(glyph::COLLAPSE)
                    .on_hover_text("Collapse player")
                    .clicked()
                {
                    self.classic.full = false;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    window_buttons(ui);
                    if self.icon(
                        ui,
                        "Queue",
                        glyph::QUEUE,
                        Some("QUEUE"),
                        self.show_queue,
                        true,
                    ) {
                        self.show_queue = !self.show_queue;
                        self.show_lyrics = false;
                    }
                    if self.icon(ui, "Lyrics", glyph::LYRICS, None, self.show_lyrics, true) {
                        self.show_lyrics = !self.show_lyrics;
                        self.show_queue = false;
                    }
                });
            });
            let height = (ui.available_height() - 227.0).max(160.0);
            let cover = if wide {
                (ui.available_width() * 0.44).min(ui.available_height() - 24.0)
            } else {
                height.min(ui.available_width() - 40.0)
            }
            .clamp(140.0, 572.0);
            let order = self.library.offline.player.order.clone();
            let hidden = self.library.offline.player.hidden.clone();
            if wide && !hidden.contains(&Section::AlbumArt) {
                ui.add_space((ui.available_height() - cover).max(0.0) * 0.45);
                ui.horizontal(|ui| {
                    self.player_art(ui, cover);
                    ui.add_space(36.0);
                    ui.vertical(|ui| {
                        for section in order {
                            if section != Section::AlbumArt && !hidden.contains(&section) {
                                self.player_section(ui, section, cover);
                            }
                        }
                    });
                });
            } else {
                ui.vertical_centered(|ui| {
                    ui.add_space(5.0);
                    for section in order {
                        if !hidden.contains(&section) {
                            self.player_section(ui, section, cover);
                        }
                    }
                });
            }
        });
        self.draw_stickers(ui, bounds, wide, true);
    }

    fn player_art(&mut self, ui: &mut Ui, size: f32) {
        let artwork = self
            .queue
            .current
            .as_ref()
            .and_then(|path| self.library.tracks.get(path))
            .and_then(|song| song.artwork.clone())
            .into_iter()
            .collect::<Vec<_>>();
        draw_cover(
            &mut self.artwork,
            ui,
            &artwork,
            size,
            self.library.offline.appearance.artwork_corner_radius,
        );
    }

    fn player_section(&mut self, ui: &mut Ui, section: Section, cover: f32) {
        match section {
            Section::AlbumArt => self.player_art(ui, cover),
            Section::TrackInfo => {
                ui.vertical(|ui| {
                    let (title, artist) = self
                        .queue
                        .current
                        .as_ref()
                        .and_then(|path| self.library.tracks.get(path))
                        .map_or_else(
                            || ("Nothing Playing".to_owned(), String::new()),
                            |track| (track.title.clone(), track.artists.join(", ")),
                        );
                    ui.add(egui::Label::new(RichText::new(title).size(22.0).strong()).truncate());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(artist).weak());
                        self.favorite_button(ui);
                    });
                })
                .inner
            }
            Section::SeekBar => self.seek_bar(ui, cover, true),
            Section::Controls => ui.horizontal(|ui| self.transport(ui, false)).inner,
            Section::ActionRow => {
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(self.library.crossfade_enabled, "Crossfade")
                        .clicked()
                    {
                        self.library.crossfade_enabled = !self.library.crossfade_enabled;
                        self.player.cancel_queued();
                        self.dirty = true;
                    }
                    if ui
                        .selectable_label(self.library.automix_enabled, "AutoMix")
                        .clicked()
                    {
                        self.library.automix_enabled = !self.library.automix_enabled;
                        if self.library.automix_enabled {
                            self.library.crossfade_enabled = true;
                        }
                        self.player.cancel_queued();
                        self.dirty = true;
                    }
                    if ui.button("Equalizer").clicked() {
                        self.classic.equalizer = true;
                    }
                    if ui
                        .selectable_label(
                            self.sleep_until.is_some() || self.sleep_at_end,
                            "Sleep Timer",
                        )
                        .clicked()
                    {
                        self.classic.timer = true;
                    }
                })
                .inner
            }
        }
    }

    fn classic_settings(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().id_salt("classic-settings").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Settings");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("settings-category").selected_text(self.classic.category.label()).show_ui(ui, |ui| {
                        for (choice, label) in Category::ITEMS { ui.selectable_value(&mut self.classic.category, choice, label); }
                    });
                });
            });
            ui.label(RichText::new(self.classic.category.label().to_uppercase()).weak());
            Frame::new().corner_radius(18).inner_margin(Margin::same(16)).fill(ui.visuals().faint_bg_color).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                match self.classic.category {
                    Category::Playback => {
                        self.playback_settings(ui);
                        ui.separator();
                        if ui.button("Equalizer…").clicked() { self.classic.equalizer = true; }
                        if ui.button("Sleep Timer…").clicked() { self.classic.timer = true; }
                    }
                    Category::Lyrics => {
                        ui.label("Embedded lyrics and local .lrc / .txt files.");
                        let settings = &mut self.library.offline;
                        let changed = ui.add(egui::Slider::new(&mut settings.lyrics_font_size, 18.0..=48.0).text("Text size")).changed()
                            | ui.add(egui::Slider::new(&mut settings.lyrics_offset_ms, -5000..=5000).step_by(50.0).text("Timing offset (ms)")).changed();
                        if changed { self.dirty = true; self.save(); }
                    }
                    Category::Appearance => self.appearance_settings(ui),
                    Category::Player => {
                        ui.label("Reorder sections, move stickers, replace control icons and share a preset.");
                        if ui.button("Open editor").clicked() { self.classic.editor = true; self.classic.full = true; }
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
    }

    fn appearance_settings(&mut self, ui: &mut Ui) {
        let a = &mut self.library.offline.appearance;
        let dark = ui.visuals().dark_mode;
        let mut changed = false;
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
        let mut accent = argb(a.accent_argb);
        ui.horizontal(|ui| {
            ui.label("Accent color");
            if ui.color_edit_button_srgba(&mut accent).changed() {
                a.accent_argb = to_argb(accent);
                changed = true;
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
        changed |= color_setting(ui, "Window background", background, ui.visuals().panel_fill);
        changed |= color_setting(ui, "Text color", foreground, ui.visuals().text_color());
        let mut font = a.font_family.clone();
        egui::ComboBox::from_id_salt("font-family")
            .selected_text(&font)
            .show_ui(ui, |ui| {
                for option in ["System", "Monospace"] {
                    ui.selectable_value(&mut font, option.to_owned(), option);
                }
            });
        let mut refresh_font = font != a.font_family;
        if refresh_font {
            a.font_family = font;
            a.custom_font_file = None;
            changed = true;
        }
        let import = ui
            .add_enabled(self.work.is_none(), egui::Button::new("Import font…"))
            .clicked();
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
            changed |= ui
                .add(egui::Slider::new(value, range).text(label))
                .changed();
        }
        ui.separator();
        ui.strong("Glass player");
        changed |= ui.checkbox(&mut a.glass_enabled, "Liquid glass").changed();
        if a.glass_enabled {
            for (value, label, range) in [
                (&mut a.glass_blur_radius, "Blur", 0.0..=40.0),
                (&mut a.glass_lens_amount, "Refraction", 0.0..=40.0),
                (&mut a.glass_opacity, "Tint opacity", 0.1..=0.9),
                (&mut a.glass_saturation, "Saturation", 0.0..=3.0),
            ] {
                changed |= ui
                    .add(egui::Slider::new(value, range).text(label))
                    .changed();
            }
            changed |= ui
                .checkbox(&mut a.glass_chromatic_aberration, "Chromatic edges")
                .changed();
            changed |= ui
                .checkbox(&mut a.glass_depth_effect, "Depth effect")
                .changed();
        }
        changed |= ui
            .checkbox(&mut self.library.offline.reduced_motion, "Reduced motion")
            .changed();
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
                let Some(path) = rfd::FileDialog::new()
                    .add_filter("Fonts", &["ttf", "otf"])
                    .pick_file()
                else {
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
            .collapsible(false)
            .open(&mut open)
            .default_width(555.0)
            .show(ctx, |ui| {
                let profile = &mut self.library.offline.equalizer;
                changed |= ui
                    .checkbox(&mut profile.enabled, "Enable equalizer")
                    .changed();
                ui.horizontal(|ui| {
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
                ui.horizontal(|ui| {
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
        egui::Window::new("Customize player")
            .open(&mut open)
            .default_width(450.0)
            .resizable(true)
            .default_pos(pos2(22.0, 68.0))
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 160.0).max(180.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.button("Import preset").clicked() {
                                archive = Some(false);
                            }
                            if ui.button("Export preset").clicked() {
                                archive = Some(true);
                            }
                        });
                        let player = &mut self.library.offline.player;
                        ui.heading(RichText::new("Layout").size(21.0));
                        for (style, label) in [
                            (PlayerStyle::Stacked, "Stacked"),
                            (PlayerStyle::Wide, "Wide"),
                        ] {
                            changed |= ui
                                .selectable_value(&mut player.style, style, label)
                                .changed();
                        }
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
                                if index + 1 < player.order.len() && ui.small_button("↓").clicked()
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
                        ui.heading(RichText::new("Stickers").size(21.0));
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
                            ui.checkbox(&mut self.classic.wide_sticker, "Edit landscape position");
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
                            changed |= ui.checkbox(&mut item.flip, "Flip horizontally").changed();
                            changed |= ui.checkbox(&mut item.shadow, "Shadow").changed();
                            if ui.button("Remove sticker").clicked() {
                                player.diy.stickers.retain(|item| &item.id != id);
                                self.classic.sticker = None;
                                changed = true;
                            }
                        }
                        ui.separator();
                        ui.heading(RichText::new("Control icons").size(21.0));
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
        if let Some(kind) = asset {
            let dir = self.dir.join("player-assets");
            self.job(move || {
                let Some(path) = rfd::FileDialog::new()
                    .add_filter("Image", &["png", "jpg", "jpeg", "gif", "bmp", "webp"])
                    .pick_file()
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
                let dialog =
                    rfd::FileDialog::new().add_filter("wdvx preset", &["convxpreset", "zip"]);
                if export {
                    let Some(path) = dialog.set_file_name("wdvx.convxpreset").save_file() else {
                        return Ok(Job::Cancelled);
                    };
                    preset::write(&path, &dir, desktop)?;
                    Ok(Job::Notice("Player preset saved.".into()))
                } else {
                    let Some(path) = dialog.pick_file() else {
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

fn image_color(path: &Path) -> Option<Color32> {
    if fs::metadata(path).ok()?.len() > 16 * 1024 * 1024 {
        return None;
    }
    let mut reader = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?;
    reader.limits(library::artwork_limits());
    let rgb = reader.decode().ok()?.thumbnail(1, 1).to_rgb8();
    let data = rgb.as_raw();
    Some(Color32::from_rgb(data[0], data[1], data[2]))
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
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 25.0), Sense::click());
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
    ui.painter().text(
        rect.left_center() + vec2(11.0, 0.0),
        egui::Align2::LEFT_CENTER,
        icon,
        egui::FontId::proportional(17.0),
        ui.visuals().hyperlink_color,
    );
    ui.painter().text(
        rect.left_center() + vec2(37.0, 0.0),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        ui.visuals().text_color(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, label)
    });
    response
}

fn window_buttons(ui: &mut Ui) {
    if ui.small_button("×").on_hover_text("Close").clicked() {
        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
    }
    if ui
        .small_button(glyph::MAXIMIZE)
        .on_hover_text("Maximize / restore")
        .clicked()
    {
        let maximized = ui.input(|input| input.viewport().maximized.unwrap_or(false));
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    }
    if ui.small_button("−").on_hover_text("Minimize").clicked() {
        ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
    }
}

fn color_setting(ui: &mut Ui, label: &str, color: &mut Option<u32>, default: Color32) -> bool {
    let mut color32 = color.map_or(default, argb);
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        if ui.color_edit_button_srgba(&mut color32).changed() {
            *color = Some(to_argb(color32));
            changed = true;
        }
        if ui.small_button("Reset").clicked() {
            *color = None;
            changed = true;
        }
    });
    changed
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
