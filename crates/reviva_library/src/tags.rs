use anyhow::Result;
use lofty::config::WriteOptions;
use lofty::file::AudioFile;
use lofty::prelude::{Accessor, TagExt, TaggedFileExt};
use lofty::tag::Tag;
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct EditableTags {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub year: String,
    pub track_num: String,
    pub comment: String,
}

pub fn read_editable_tags(path: &Path) -> EditableTags {
    let mut out = EditableTags::default();
    if let Ok(tagged) = lofty::read_from_path(path) {
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            out.title = tag.title().map(|s| s.to_string()).unwrap_or_default();
            out.artist = tag.artist().map(|s| s.to_string()).unwrap_or_default();
            out.album = tag.album().map(|s| s.to_string()).unwrap_or_default();
            out.genre = tag.genre().map(|s| s.to_string()).unwrap_or_default();
            out.year = tag.year().map(|y| y.to_string()).unwrap_or_default();
            out.track_num = tag.track().map(|t| t.to_string()).unwrap_or_default();
            out.comment = tag.comment().map(|s| s.to_string()).unwrap_or_default();
        }
    }
    out
}

pub fn write_editable_tags(path: &Path, tags: &EditableTags) -> Result<()> {
    let mut tagged = lofty::read_from_path(path)?;
    let tag_type = tagged.primary_tag_type();
    if tagged.primary_tag().is_none() {
        tagged.insert_tag(Tag::new(tag_type));
    }
    if let Some(tag) = tagged.primary_tag_mut() {
        tag.set_title(tags.title.clone());
        tag.set_artist(tags.artist.clone());
        tag.set_album(tags.album.clone());
        tag.set_genre(tags.genre.clone());
        if let Ok(y) = tags.year.trim().parse::<u32>() {
            tag.set_year(y);
        }
        if let Ok(tr) = tags.track_num.trim().parse::<u32>() {
            tag.set_track(tr);
        }
        tag.set_comment(tags.comment.clone());
    }
    tagged.save_to_path(path, WriteOptions::default())?;
    Ok(())
}
