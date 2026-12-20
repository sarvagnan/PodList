//! Chapter → Episode → Podcast artwork resolution (`ArtworkRules.ts`).

use super::types::{Artwork, Chapter};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArtworkLevel {
    Chapter,
    Episode,
    Podcast,
}

pub fn chapter_at_position(chapters: &[Chapter], position: Option<f64>) -> Option<&Chapter> {
    let pos = position?;
    chapters.iter().rev().find(|c| c.start <= pos)
}

pub fn resolve_levels<T>(
    chapter: Option<T>,
    episode: Option<T>,
    podcast: Option<T>,
) -> (Option<T>, Option<ArtworkLevel>) {
    if chapter.is_some() {
        return (chapter, Some(ArtworkLevel::Chapter));
    }
    if episode.is_some() {
        return (episode, Some(ArtworkLevel::Episode));
    }
    if podcast.is_some() {
        return (podcast, Some(ArtworkLevel::Podcast));
    }
    (None, None)
}

pub fn resolve<'a>(
    podcast_artwork: Option<&'a Artwork>,
    episode_artwork: Option<&'a Artwork>,
    chapters: &'a [Chapter],
    position: Option<f64>,
) -> (Option<&'a Artwork>, Option<ArtworkLevel>) {
    let chapter_artwork = chapter_at_position(chapters, position).and_then(|c| c.artwork.as_ref());
    resolve_levels(chapter_artwork, episode_artwork, podcast_artwork)
}
