//! The chapters and the cover of an Episode, looked up when it plays or once its download is there.
//! Never before: a lookup can reach its publisher.

use super::transport::SyncTransport;
use crate::domain::id3_chapters::{
    MAX_TAG_BYTES, id3_tag_byte_length, lookup_counts, lookup_time, parse_json_chapters,
    picture_in_audio, read_tag,
};
use crate::domain::types::Chapter;
use crate::storage::LocalDatabase;
use std::fs::File;
use std::io::{self, Read};
use std::ops::Range;
use std::path::Path;
use std::time::Duration;
use ureq::Agent;

/// Looks up what isn't known yet, and saves it. Says whether anything was. An error is for the
/// next play or download to try again: nothing found then never counts as an answer.
///
/// With `server` that one asks the publisher, once for every Device. A download at `stored`
/// answers for the audio everywhere.
pub fn look_up_chapters(
    db: &mut LocalDatabase,
    episode_id: &str,
    server: Option<&dyn SyncTransport>,
    stored: Option<&Path>,
) -> Result<bool, String> {
    let Some(known) = db.chapter_lookup(episode_id).map_err(text)? else {
        // It plays from the server while its row is still on the way.
        return Err("The Episode isn't here yet".into());
    };
    let settled = lookup_counts(known.fetched_at);
    // A later download can still have chapters that weren't found without it.
    if settled && (!known.chapters.is_empty() || stored.is_none()) {
        return Ok(false);
    }
    let server = server.filter(|_| !settled);
    let mut failure = None;
    let mut chapters = Vec::new();
    if server.is_some() {
        // The server's own, with links and pictures that the audio doesn't have.
        if known.chapters.iter().any(from_feed) {
            chapters.clone_from(&known.chapters);
        }
    } else if let Some(url) = known.chapters_url.as_ref().filter(|_| !settled) {
        match get(url, None, 2 * 1024 * 1024) {
            Ok(json) => chapters = parse_json_chapters(&String::from_utf8_lossy(&json)),
            Err(error) => failure = Some(error.to_string()),
        }
    }
    let mut artwork = None;
    let needed = chapters.is_empty() || !known.has_artwork;
    let audio = match stored {
        Some(path) if needed => Some(File::open(path).and_then(tag)),
        None if needed && server.is_none() => Some(publisher_tag(&known.audio_url)),
        _ => None,
    };
    match audio.map(|bytes| bytes.map(|b| read_tag(&b, &known.audio_url))) {
        Some(Ok(Some(tag))) => {
            artwork = tag.artwork;
            if chapters.is_empty() {
                chapters = tag.chapters;
            }
        }
        Some(Ok(None)) => failure = Some("The audio ends inside its tag".into()),
        Some(Err(error)) => failure = Some(error.to_string()),
        None => {}
    }
    if settled && chapters.is_empty() && artwork.is_none() {
        return Ok(false);
    }
    if chapters.is_empty()
        && let Some(server) = server
    {
        let id: String = url::form_urlencoded::byte_serialize(episode_id.as_bytes()).collect();
        let path = format!("/api/episodes/{id}/chapters");
        let answer = server.request("GET", &path, None).map_err(text)?;
        chapters = serde_json::from_str(&answer).map_err(text)?;
        // None from it doesn't say that a file it can't see has none.
        if !chapters.is_empty() {
            failure = None;
        }
    }
    if let Some(failure) = &failure
        && chapters.is_empty()
    {
        if artwork.is_none() {
            return Err(failure.clone());
        }
        chapters = known.chapters;
    }
    db.save_fetched_chapters(
        episode_id,
        &chapters,
        artwork.as_ref(),
        failure
            .is_none()
            .then(|| lookup_time(super::standalone::now_millis())),
        known.chapters_url.as_deref(),
        &known.audio_url,
    )
    .map_err(text)
}

fn text(error: impl ToString) -> String {
    error.to_string()
}

/// Whether a chapter says more than a tag does.
fn from_feed(chapter: &Chapter) -> bool {
    let picture = chapter.artwork.as_ref().map(|a| &a.url);
    chapter.url.is_some() || picture.is_some_and(|url| picture_in_audio(url).is_none())
}

/// The bytes of a picture inside the audio at `audio_url`, from its download if there is one.
pub(super) fn picture_bytes(
    audio_url: &str,
    range: Range<usize>,
    stored: Option<&Path>,
) -> Option<Vec<u8>> {
    if let Some(bytes) = stored.and_then(|path| tag(File::open(path).ok()?).ok()) {
        return Some(bytes.get(range)?.to_vec());
    }
    let wanted = range.len();
    let bytes = get(audio_url, Some(range), wanted as u64).ok()?;
    (bytes.len() == wanted).then_some(bytes)
}

/// The start of some audio, up to the end of its tag.
fn tag(mut audio: impl Read) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    audio.by_ref().take(10).read_to_end(&mut bytes)?;
    let size = id3_tag_byte_length(&bytes).unwrap_or(0);
    if size > MAX_TAG_BYTES {
        return Err(io::Error::other("The tag is too long"));
    }
    let rest = size.saturating_sub(bytes.len()) as u64;
    audio.take(rest).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// One request: it is read up to the tag's own end, and then dropped.
fn publisher_tag(url: &str) -> io::Result<Vec<u8>> {
    tag(answer(url, &(0..MAX_TAG_BYTES))?.0)
}

fn get(url: &str, range: Option<Range<usize>>, most: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let whole = range.is_none();
    let range = range.unwrap_or(0..most as usize);
    let (mut body, partial) = answer(url, &range)?;
    if !partial && !whole {
        // A host that doesn't know ranges starts at the beginning.
        io::copy(&mut body.by_ref().take(range.start as u64), &mut io::sink())?;
    }
    body.take(most).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The body of an answer for these bytes, and whether it holds only them.
fn answer(url: &str, range: &Range<usize>) -> io::Result<(impl Read, bool)> {
    let agent: Agent = Agent::config_builder()
        .tls_config(crate::http::tls_config())
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .into();
    let response = agent
        .get(url)
        .header("User-Agent", "PodList Desktop")
        .header("Accept-Encoding", "identity")
        .header("Range", format!("bytes={}-{}", range.start, range.end - 1))
        .call()
        .map_err(ureq::Error::into_io)?;
    let partial = response.status().as_u16() == 206;
    Ok((response.into_body().into_reader(), partial))
}
