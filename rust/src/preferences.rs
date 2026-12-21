use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Appearance {
    pub accent_argb: u32,
    pub light_background_argb: Option<u32>,
    pub dark_background_argb: Option<u32>,
    pub light_text_argb: Option<u32>,
    pub dark_text_argb: Option<u32>,
    pub follow_system_theme: bool,
    pub font_family: String,
    pub custom_font_file: Option<String>,
    pub font_scale: f32,
    pub sidebar_width: f32,
    pub container_corner_radius: f32,
    pub artwork_corner_radius: f32,
    pub glass_enabled: bool,
    pub glass_blur_radius: f32,
    pub glass_lens_amount: f32,
    pub glass_opacity: f32,
    pub glass_saturation: f32,
    pub glass_chromatic_aberration: bool,
    pub glass_depth_effect: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            accent_argb: 0xfffa233b,
            light_background_argb: None,
            dark_background_argb: None,
            light_text_argb: None,
            dark_text_argb: None,
            follow_system_theme: false,
            font_family: "System".into(),
            custom_font_file: None,
            font_scale: 1.0,
            sidebar_width: 260.0,
            container_corner_radius: 16.0,
            artwork_corner_radius: 14.0,
            glass_enabled: true,
            glass_blur_radius: 16.0,
            glass_lens_amount: 12.0,
            glass_opacity: 0.38,
            glass_saturation: 1.8,
            glass_chromatic_aberration: false,
            glass_depth_effect: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PlayerStyle {
    Wide,
    #[default]
    Stacked,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Section {
    AlbumArt,
    TrackInfo,
    SeekBar,
    Controls,
    ActionRow,
}

impl Section {
    pub const ALL: [Self; 5] = [
        Self::AlbumArt,
        Self::TrackInfo,
        Self::SeekBar,
        Self::Controls,
        Self::ActionRow,
    ];
}

#[derive(Clone, Copy, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StickerKind {
    Image,
    #[default]
    Emoji,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Transform {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub rotation: f32,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            x: 0.5,
            y: 0.5,
            scale: 0.25,
            rotation: 0.0,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Sticker {
    pub id: String,
    pub kind: StickerKind,
    pub source: String,
    pub z: i32,
    pub opacity: f32,
    #[serde(rename = "flipH")]
    pub flip: bool,
    pub corner: f32,
    pub shadow: bool,
    pub portrait: Transform,
    pub landscape: Transform,
}

impl Default for Sticker {
    fn default() -> Self {
        Self {
            id: String::new(),
            kind: StickerKind::Emoji,
            source: "♪".into(),
            z: 1,
            opacity: 1.0,
            flip: false,
            corner: 0.0,
            shadow: false,
            portrait: Transform::default(),
            landscape: Transform::default(),
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub stickers: Vec<Sticker>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Icon {
    pub file: String,
    #[serde(default)]
    pub tint: bool,
}

pub const ICONS: [&str; 9] = [
    "PLAY", "PAUSE", "PREVIOUS", "NEXT", "SHUFFLE", "REPEAT", "QUEUE", "VOLUME", "MUTE",
];

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Customization {
    pub style: PlayerStyle,
    pub order: Vec<Section>,
    pub hidden: BTreeSet<Section>,
    pub diy: Layout,
    pub icons: BTreeMap<String, Icon>,
}

impl Default for Customization {
    fn default() -> Self {
        Self {
            style: PlayerStyle::Stacked,
            order: Section::ALL.into(),
            hidden: BTreeSet::new(),
            diy: Layout::default(),
            icons: BTreeMap::new(),
        }
    }
}

pub fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name != "."
        && !name.contains("..")
        && !name.contains(['/', '\\', ':'])
        && !name.chars().any(char::is_control)
}

impl Customization {
    pub fn normalize(&mut self) {
        let mut seen = BTreeSet::new();
        self.order.retain(|section| seen.insert(*section));
        self.order.extend(
            Section::ALL
                .into_iter()
                .filter(|section| seen.insert(*section)),
        );
        self.hidden.remove(&Section::Controls);
        let mut ids = BTreeSet::new();
        self.diy.stickers.retain_mut(|item| {
            if item.id.is_empty() || !ids.insert(item.id.clone()) || item.source.is_empty() {
                return false;
            }
            item.z = item.z.clamp(-20, 20);
            item.opacity = item.opacity.clamp(0.05, 1.0);
            item.corner = item.corner.clamp(0.0, 0.5);
            for pose in [&mut item.portrait, &mut item.landscape] {
                pose.x = pose.x.clamp(-0.5, 1.5);
                pose.y = pose.y.clamp(-0.5, 1.5);
                pose.scale = pose.scale.clamp(0.03, 2.0);
                pose.rotation = pose.rotation.clamp(-360.0, 360.0);
            }
            match item.kind {
                StickerKind::Image => safe_name(&item.source),
                StickerKind::Emoji => item.source.chars().count() <= 64,
            }
        });
        self.diy.stickers.truncate(10);
        self.icons
            .retain(|slot, icon| ICONS.contains(&slot.as_str()) && safe_name(&icon.file));
    }

    #[cfg(feature = "complete")]
    fn assets(&self) -> BTreeSet<&str> {
        self.diy
            .stickers
            .iter()
            .filter(|item| item.kind == StickerKind::Image)
            .map(|item| item.source.as_str())
            .chain(self.icons.values().map(|icon| icon.file.as_str()))
            .collect()
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Equalizer {
    pub enabled: bool,
    pub preamp: f32,
    pub gains: [f32; 10],
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Offline {
    pub appearance: Appearance,
    pub player: Customization,
    pub equalizer: Equalizer,
    pub reduced_motion: bool,
    pub lyrics_font_size: f32,
    pub lyrics_offset_ms: i64,
    pub record_search_history: bool,
    pub recent_searches: Vec<String>,
}

impl Default for Offline {
    fn default() -> Self {
        Self {
            appearance: Appearance::default(),
            player: Customization::default(),
            equalizer: Equalizer::default(),
            reduced_motion: false,
            lyrics_font_size: 30.0,
            lyrics_offset_ms: 0,
            record_search_history: true,
            recent_searches: Vec::new(),
        }
    }
}

impl Offline {
    pub fn normalize(&mut self) {
        self.player.normalize();
        self.lyrics_font_size = self.lyrics_font_size.clamp(18.0, 48.0);
        self.lyrics_offset_ms = self.lyrics_offset_ms.clamp(-5_000, 5_000);
        self.recent_searches.truncate(50);
        let a = &mut self.appearance;
        a.font_scale = a.font_scale.clamp(0.8, 1.4);
        a.sidebar_width = a.sidebar_width.clamp(200.0, 320.0);
        a.container_corner_radius = a.container_corner_radius.clamp(0.0, 24.0);
        a.artwork_corner_radius = a.artwork_corner_radius.clamp(0.0, 60.0);
        a.glass_blur_radius = a.glass_blur_radius.clamp(0.0, 40.0);
        a.glass_lens_amount = a.glass_lens_amount.clamp(0.0, 40.0);
        a.glass_opacity = a.glass_opacity.clamp(0.1, 0.9);
        a.glass_saturation = a.glass_saturation.clamp(0.0, 3.0);
        a.custom_font_file = a.custom_font_file.take().filter(|name| safe_name(name));
    }
}

#[cfg(feature = "complete")]
pub mod preset {
    use super::{Appearance, Customization, StickerKind, safe_name};
    use crate::library::{Result, artwork_limits};
    use serde::{Deserialize, Serialize};
    use std::{
        collections::BTreeMap,
        fs::{self, File},
        hash::{DefaultHasher, Hash, Hasher},
        io::{Cursor, Read, Write},
        path::Path,
    };
    use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

    const MAX_ASSETS: usize = 8 * 1024 * 1024;
    const MAX_MANIFEST: usize = 512 * 1024;

    #[derive(Clone, Serialize, Deserialize)]
    #[serde(default, rename_all = "camelCase")]
    pub struct Desktop {
        pub appearance: Appearance,
        pub player: Customization,
        pub dark_theme: bool,
        pub lyrics_font_size: f32,
    }

    impl Default for Desktop {
        fn default() -> Self {
            Self {
                appearance: Appearance::default(),
                player: Customization::default(),
                dark_theme: false,
                lyrics_font_size: 30.0,
            }
        }
    }

    #[derive(Serialize, Deserialize)]
    struct Manifest {
        version: u32,
        name: String,
        desktop: Desktop,
    }

    pub fn install(path: &Path, dir: &Path) -> Result<String> {
        store(&read_limited(File::open(path)?, MAX_ASSETS)?, dir)
    }

    fn read_limited(reader: impl Read, max: usize) -> Result<Vec<u8>> {
        let mut data = Vec::new();
        reader.take(max as u64 + 1).read_to_end(&mut data)?;
        if data.len() > max {
            return Err("A preset file exceeds its size limit".into());
        }
        Ok(data)
    }

    fn store(data: &[u8], dir: &Path) -> Result<String> {
        let mut reader = image::ImageReader::new(Cursor::new(data)).with_guessed_format()?;
        reader.limits(artwork_limits());
        let decoded = reader.decode()?.thumbnail(1024, 1024);
        let mut hash = DefaultHasher::new();
        data.hash(&mut hash);
        let name = format!("{:016x}.png", hash.finish());
        fs::create_dir_all(dir)?;
        if !dir.join(&name).is_file() {
            let mut temp = tempfile::NamedTempFile::new_in(dir)?;
            decoded.write_to(&mut temp, image::ImageFormat::Png)?;
            temp.persist(dir.join(&name))?;
        }
        Ok(name)
    }

    pub fn read(path: &Path, dir: &Path) -> Result<Desktop> {
        let file = File::open(path)?;
        if file.metadata()?.len() > 20 * 1024 * 1024 {
            return Err("Choose a preset smaller than 20 MiB".into());
        }
        let mut zip = ZipArchive::new(file)?;
        if zip.len() > 64 {
            return Err("The preset contains too many files".into());
        }
        let manifest: Manifest =
            serde_json::from_slice(&read_limited(zip.by_name("manifest.json")?, MAX_MANIFEST)?)?;
        if manifest.version != 1 {
            return Err("This preset version isn't supported".into());
        }
        let mut desktop = manifest.desktop;
        desktop.appearance.custom_font_file = None;
        desktop.player.normalize();
        let mut total = 0;
        let mut names = BTreeMap::new();
        for name in desktop.player.assets() {
            if !safe_name(name) {
                return Err("Invalid image name in the preset".into());
            }
            let bytes = read_limited(zip.by_name(&format!("assets/{name}"))?, MAX_ASSETS - total)?;
            total += bytes.len();
            names.insert(name.to_owned(), store(&bytes, dir)?);
        }
        for item in &mut desktop.player.diy.stickers {
            if item.kind == StickerKind::Image {
                item.source.clone_from(&names[&item.source]);
            }
        }
        for icon in desktop.player.icons.values_mut() {
            icon.file.clone_from(&names[&icon.file]);
        }
        Ok(desktop)
    }

    pub fn write(path: &Path, dir: &Path, mut desktop: Desktop) -> Result<()> {
        desktop.appearance.custom_font_file = None;
        desktop.player.normalize();
        let manifest = Manifest {
            version: 1,
            name: "wdvx preset".into(),
            desktop,
        };
        let mut temp =
            tempfile::NamedTempFile::new_in(path.parent().unwrap_or_else(|| Path::new(".")))?;
        let mut writer = ZipWriter::new(temp.as_file_mut());
        writer.start_file("manifest.json", SimpleFileOptions::default())?;
        writer.write_all(&serde_json::to_vec(&manifest)?)?;
        let mut total = 0;
        for name in manifest.desktop.player.assets() {
            let bytes = read_limited(File::open(dir.join(name))?, MAX_ASSETS - total)?;
            total += bytes.len();
            writer.start_file(format!("assets/{name}"), SimpleFileOptions::default())?;
            writer.write_all(&bytes)?;
        }
        writer.finish()?;
        temp.persist(path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_keep_transport_visible_and_disallow_unsafe_paths() {
        let mut p = Customization {
            hidden: BTreeSet::from([Section::Controls]),
            order: vec![Section::SeekBar, Section::SeekBar],
            ..Customization::default()
        };
        p.icons.insert(
            "PLAY".into(),
            Icon {
                file: "../cover.png".into(),
                tint: false,
            },
        );
        p.normalize();
        assert!(p.hidden.is_empty() && p.icons.is_empty());
        assert_eq!(p.order.len(), 5);
        assert_eq!(p.order[0], Section::SeekBar);
    }
}
