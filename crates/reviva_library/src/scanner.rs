use lofty::file::AudioFile;
use lofty::prelude::{Accessor, TaggedFileExt};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

use crate::db::{LibraryDb, LibraryTrack};
use nexgen_core::audio::dsd::{is_dsd_extension, parse_dsd_header};

const SUPPORTED_EXTS: &[&str] = &[
    "mp3", "flac", "alac", "wav", "m4a", "aac", "ogg", "opus", "aiff", "aif", "wv", "dsf", "dff",
];

pub fn is_supported_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| SUPPORTED_EXTS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Scans `folder` recursively and inserts discovered tracks into `db`.
pub fn scan_folder_into_db(folder: &Path, db: &LibraryDb) -> usize {
    let mut count = 0usize;
    for entry in WalkDir::new(folder).into_iter().flatten() {
        let path = entry.path();
        if !path.is_file() || !is_supported_audio(path) {
            continue;
        }
        let track = read_track_metadata(path);
        if db.upsert_track(&track).is_ok() {
            count += 1;
        }
    }
    count
}

pub fn read_track_metadata(path: &Path) -> LibraryTrack {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("AUDIO")
        .to_ascii_uppercase();

    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown Track")
        .to_string();

    let mut title = fallback_title;
    let mut artist = "Unknown Artist".to_string();
    let mut album = "Unknown Album".to_string();
    let mut album_artist = String::new();
    let mut genre = String::new();
    let mut year = 0_u32;
    let mut track_num = 0_u32;
    let mut duration_secs = 0.0_f32;
    let mut sample_rate = 44_100_u32;
    let mut bit_depth = 16_u32;
    let mut is_dsd = false;
    let mut format_badge = ext.clone();

    if is_dsd_extension(path) {
        is_dsd = true;
        if let Ok(info) = parse_dsd_header(path) {
            duration_secs = info.duration_secs;
            sample_rate = info.sample_rate_hz;
            bit_depth = 1;
            format_badge = info.rate.short_label().to_string();
        }
    }

    if let Ok(tagged) = lofty::read_from_path(path) {
        let props = tagged.properties();
        if !is_dsd {
            duration_secs = props.duration().as_secs_f32();
            sample_rate = props.sample_rate().unwrap_or(44_100);
            bit_depth = props.bit_depth().unwrap_or(16) as u32;
            format_badge = if bit_depth >= 24 || sample_rate > 48_000 {
                format!("{} {}/{}", ext, bit_depth, sample_rate / 1000)
            } else {
                ext
            };
        }
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            if let Some(t) = tag.title() {
                if !t.is_empty() {
                    title = t.to_string();
                }
            }
            if let Some(a) = tag.artist() {
                if !a.is_empty() {
                    artist = a.to_string();
                }
            }
            if let Some(al) = tag.album() {
                if !al.is_empty() {
                    album = al.to_string();
                }
            }
            if let Some(g) = tag.genre() {
                genre = g.to_string();
            }
            year = tag.year().unwrap_or(0);
            track_num = tag.track().unwrap_or(0);
        }
    }

    if album_artist.is_empty() {
        album_artist = artist.clone();
    }

    LibraryTrack {
        id: 0,
        path: path.to_string_lossy().into_owned(),
        title,
        artist,
        album,
        album_artist,
        genre,
        year,
        track_num,
        duration_secs,
        sample_rate,
        bit_depth,
        format_badge,
        is_dsd,
        play_count: 0,
        is_favorite: false,
        track_rg_db: 0.0,
        album_rg_db: 0.0,
    }
}

/// Finds folder fallback cover art (`cover.jpg`, `folder.png`, `front.jpg`, etc.).
pub fn find_folder_cover(track_path: &Path) -> Option<PathBuf> {
    let parent = track_path.parent()?;
    for name in [
        "cover.jpg",
        "cover.png",
        "folder.jpg",
        "folder.png",
        "front.jpg",
        "front.png",
        "album.jpg",
    ] {
        let p = parent.join(name);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

/// Extracts embedded album artwork bytes via `lofty`, falling back to folder cover art.
pub fn extract_album_art_bytes(track_path: &Path) -> Option<Vec<u8>> {
    if let Ok(tagged) = lofty::read_from_path(track_path) {
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            if let Some(pic) = tag.pictures().first() {
                return Some(pic.data().to_vec());
            }
        }
        for tag in tagged.tags() {
            if let Some(pic) = tag.pictures().first() {
                return Some(pic.data().to_vec());
            }
        }
    }
    if let Some(cover_path) = find_folder_cover(track_path) {
        return std::fs::read(cover_path).ok();
    }
    None
}
