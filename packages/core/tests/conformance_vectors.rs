#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use base64::prelude::*;
use jiff::civil::DateTime;
use podlist_core::domain::{
    artwork, downloads, edit_history, episode_identity, feeds, id3_chapters, listening, opml,
    play_choices::{self, PlayChoices},
    playback_session, protocol, reducer, types,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::PathBuf;

fn protocol_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../domain/protocol")
}

fn read_json<T: for<'de> Deserialize<'de>>(relative: &str) -> T {
    let path = protocol_dir().join(relative);
    let raw = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("failed to parse {}: {e}", path.display()))
}

#[derive(Deserialize)]
struct StateVector {
    name: String,
    initial: types::State,
    operations: Vec<types::Operation>,
    expected: types::State,
}

#[test]
fn all_state_operation_vectors_match_exactly() {
    fn keys(change: &Value) -> HashSet<&String> {
        change.as_object().unwrap().keys().collect()
    }

    let dir = protocol_dir().join("vectors");
    let mut entries: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("read vectors dir")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    entries.sort();
    assert_eq!(entries.len(), 27, "expected all state merge vectors");

    for path in entries {
        let raw = fs::read_to_string(&path).unwrap();
        let vector: StateVector =
            serde_json::from_str(&raw).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
        // Check emitted wire keys too. Numeric values may be written as 1.0 for 1.
        let wire: Value = serde_json::from_str(&raw).unwrap();
        for (index, operation) in vector.operations.iter().enumerate() {
            let original = &wire["operations"][index]["change"];
            let encoded = serde_json::to_value(&operation.change).unwrap();
            assert_eq!(keys(&encoded), keys(original), "{}", operation.id);
            assert_eq!(encoded["_tag"], original["_tag"], "{}", operation.id);
        }
        let replayed = reducer::apply_operations(&vector.initial, &vector.operations, None);
        assert_eq!(
            replayed.state, vector.expected,
            "state mismatch in vector '{}'",
            vector.name
        );
    }
}

#[test]
fn audio_settings_resolution_rules() {
    let vector: StateVector = read_json("vectors/audio-settings-inheritance.json");
    let state = reducer::apply_operations(&vector.initial, &vector.operations, None).state;
    // Subscription "s" was cleared -> inherits defaults (trim: aggressive, speech: light, mono: true, normalize: false)
    let resolved_s = reducer::resolve_audio_settings(
        state.audio_settings.as_ref(),
        "s",
        state.playback_settings.volume_boost,
    );
    assert_eq!(resolved_s.trim_silence, types::TrimSilence::Aggressive);
    assert!(!resolved_s.normalize_volume);
    assert_eq!(resolved_s.enhance_speech, types::EnhanceSpeech::Light);
    assert!(resolved_s.mono_audio);
    assert!(resolved_s.volume_boost);

    // Subscription "other" overrides only trimSilence = gentle.
    let resolved_other = reducer::resolve_audio_settings(
        state.audio_settings.as_ref(),
        "other",
        state.playback_settings.volume_boost,
    );
    assert_eq!(resolved_other.trim_silence, types::TrimSilence::Gentle);
    assert_eq!(resolved_other.enhance_speech, types::EnhanceSpeech::Light);
}

#[test]
fn play_choices_vectors() {
    #[derive(Deserialize)]
    struct Case {
        name: String,
        shared: Option<PlayChoices>,
        own: PlayChoices,
        expected: Value,
    }
    #[derive(Deserialize)]
    struct File {
        defaults: PlayChoices,
        cases: Vec<Case>,
    }
    let file: File = read_json("play-choices.json");
    assert_eq!(
        file.defaults,
        play_choices::resolve(None, &PlayChoices::default())
    );
    for case in file.cases {
        let settled = play_choices::settle(case.shared.as_ref(), &case.own);
        assert_eq!(
            serde_json::to_value(settled).unwrap(),
            case.expected,
            "{}",
            case.name
        );
    }
}

/// Runs a shared Play rule for every choice in its file.
fn check_play_vectors<Choice>(
    file: &str,
    rule: fn(&types::Playlist, &str, Choice) -> Vec<types::Change>,
) where
    Choice: Copy + Default + PartialEq + std::fmt::Debug + Serialize + for<'de> Deserialize<'de>,
{
    #[derive(Deserialize)]
    struct Row {
        #[serde(rename = "episodeId")]
        episode_id: String,
        position: f64,
    }
    #[derive(Deserialize)]
    struct Before {
        cursor: Option<String>,
        entries: Vec<Row>,
    }
    #[derive(Deserialize)]
    struct After {
        changes: Vec<types::Change>,
        cursor: Option<String>,
        entries: Vec<Row>,
    }
    #[derive(Deserialize)]
    struct Case {
        name: String,
        episode: String,
        playlist: Before,
        expected: BTreeMap<String, After>,
    }
    #[derive(Deserialize)]
    struct File<Choice> {
        choices: Vec<Choice>,
        default: Choice,
        cases: Vec<Case>,
    }
    let file: File<Choice> = read_json(file);
    assert_eq!(file.default, Choice::default());
    let rows = |rows: &[Row]| -> Vec<(String, f64)> {
        rows.iter()
            .map(|r| (r.episode_id.clone(), r.position))
            .collect()
    };
    for case in file.cases {
        for choice in &file.choices {
            let key = serde_json::to_value(choice).unwrap();
            let key = key.as_str().unwrap();
            let expected = &case.expected[key];
            let mut state = types::State::initial(Default::default());
            let playlist = &mut state.playlists[0];
            let id = playlist.id.clone();
            playlist.cursor.clone_from(&case.playlist.cursor);
            playlist.entries = rows(&case.playlist.entries)
                .into_iter()
                .map(|(episode_id, position)| types::Entry {
                    episode_id,
                    position,
                    position_at: 0,
                })
                .collect();
            let changes = rule(playlist, &case.episode, *choice);
            assert_eq!(changes, expected.changes, "{} {key}", case.name);
            for change in &changes {
                state = reducer::apply(&state, change, 1);
            }
            let after = state.playlists.iter().find(|p| p.id == id).unwrap();
            let entries: Vec<_> = after
                .entries
                .iter()
                .map(|e| (e.episode_id.clone(), e.position))
                .collect();
            assert_eq!(after.cursor, expected.cursor, "{} {key}", case.name);
            assert_eq!(entries, rows(&expected.entries), "{} {key}", case.name);
        }
    }
}

#[test]
fn play_placement_vectors_match() {
    check_play_vectors("play-placement.json", edit_history::play_changes);
}

#[test]
fn playlist_play_vectors_match() {
    check_play_vectors("playlist-play.json", edit_history::row_play_changes);
}

#[test]
fn artwork_vectors_match() {
    #[derive(Deserialize)]
    struct Case {
        name: String,
        position: Option<f64>,
        episode: Option<String>,
        podcast: Option<String>,
        expected: Option<String>,
        level: Option<artwork::ArtworkLevel>,
    }
    #[derive(Deserialize)]
    struct File {
        chapters: Vec<types::Chapter>,
        cases: Vec<Case>,
    }
    let file: File = read_json("artwork.json");
    assert!(!file.cases.is_empty());
    for case in file.cases {
        let ep_art = case.episode.map(|url| types::Artwork { url });
        let pod_art = case.podcast.map(|url| types::Artwork { url });
        let (art, level) = artwork::resolve(
            pod_art.as_ref(),
            ep_art.as_ref(),
            &file.chapters,
            case.position,
        );
        assert_eq!(
            art.map(|a| a.url.as_str()),
            case.expected.as_deref(),
            "artwork url mismatch in '{}'",
            case.name
        );
        assert_eq!(
            level, case.level,
            "artwork level mismatch in '{}'",
            case.name
        );
    }
}

#[test]
fn devices_vectors_deserialize() {
    #[derive(Deserialize)]
    struct File {
        #[serde(rename = "protocolVersion")]
        protocol_version: i64,
        devices: Vec<types::Device>,
    }
    let file: File = read_json("devices.json");
    assert_eq!(file.protocol_version, protocol::PROTOCOL_VERSION);
    assert_eq!(file.devices.len(), 4);
}

#[test]
fn directory_search_vectors_match() {
    #[derive(Deserialize)]
    struct Response {
        results: Vec<Value>,
    }
    #[derive(Deserialize)]
    struct Case {
        name: String,
        response: Response,
        standalone: Vec<feeds::AppleDirectoryResult>,
        server: Vec<feeds::AppleDirectoryResult>,
    }
    #[derive(Deserialize)]
    struct File {
        cases: Vec<Case>,
    }
    let file: File = read_json("directory-search.json");
    for case in file.cases {
        assert_eq!(
            feeds::normalize_apple_directory_results(
                &case.response.results,
                feeds::DirectoryPolicy::Standalone
            ),
            case.standalone,
            "standalone mismatch in '{}'",
            case.name
        );
        assert_eq!(
            feeds::normalize_apple_directory_results(
                &case.response.results,
                feeds::DirectoryPolicy::Server
            ),
            case.server,
            "server mismatch in '{}'",
            case.name
        );
    }
}

#[test]
fn downloads_vectors_match() {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct EpisodeRow {
        id: String,
        subscription_id: String,
        published: i64,
        played: bool,
        starred: bool,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct StoredRow {
        episode_id: String,
        manual: bool,
    }
    #[derive(Deserialize)]
    struct Expected {
        fetch: Vec<String>,
        discard: Vec<String>,
    }
    #[derive(Deserialize)]
    struct Case {
        name: String,
        rule: types::DownloadRule,
        expected: Expected,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct File {
        device_id: String,
        state: types::State,
        episodes: Vec<EpisodeRow>,
        stored: Vec<StoredRow>,
        cases: Vec<Case>,
    }
    let file: File = read_json("downloads.json");
    let entries = downloads::active_entries(&file.state);
    let ep_facts: Vec<downloads::EpisodeFacts> = file
        .episodes
        .iter()
        .map(|e| downloads::EpisodeFacts {
            id: e.id.clone(),
            subscription_id: e.subscription_id.clone(),
            published: e.published,
            played: e.played,
            starred: e.starred,
            entry: entries.contains(&e.id),
        })
        .collect();
    let stored_facts: Vec<downloads::StoredFacts> = file
        .stored
        .iter()
        .map(|s| downloads::StoredFacts {
            episode_id: s.episode_id.clone(),
            manual: s.manual,
        })
        .collect();

    for case in file.cases {
        let rules: Vec<downloads::RuleFacts> = if case.rule.device_id == file.device_id {
            vec![downloads::RuleFacts {
                subscription_id: case.rule.subscription_id,
                mode: case.rule.mode,
                keep_at_most: case.rule.keep_at_most,
                since: case.rule.since.unwrap_or(0),
            }]
        } else {
            Vec::new()
        };
        let plan = downloads::plan_downloads(&rules, &ep_facts, &stored_facts);
        assert_eq!(
            plan.fetch, case.expected.fetch,
            "fetch mismatch in '{}'",
            case.name
        );
        assert_eq!(
            plan.discard, case.expected.discard,
            "discard mismatch in '{}'",
            case.name
        );
    }
}

#[test]
fn episode_identity_poll_vectors_match() {
    #[derive(Deserialize)]
    struct MatchRow {
        guid: String,
        previous: Option<String>,
    }
    #[derive(Deserialize)]
    struct Poll {
        first: String,
        next: String,
        matches: Vec<MatchRow>,
    }
    #[derive(Deserialize)]
    struct File {
        poll: Poll,
    }
    let file: File = read_json("episode-identity.json");
    let first = feeds::parse_feed(&file.poll.first).unwrap();
    let next = feeds::parse_feed(&file.poll.next).unwrap();

    let mut stored: Vec<episode_identity::EpisodeIdentity> = first
        .episodes
        .iter()
        .map(|e| episode_identity::EpisodeIdentity {
            guid: e.guid.clone(),
            audio_url: e.audio_url.clone(),
            title: e.title.clone(),
            published: e.published,
        })
        .collect();
    let incoming_guids: HashSet<String> = next.episodes.iter().map(|e| e.guid.clone()).collect();
    let mut claimed: HashSet<String> = HashSet::new();

    for (ep, expected) in next.episodes.iter().zip(&file.poll.matches) {
        assert_eq!(ep.guid, expected.guid);
        let probe = episode_identity::EpisodeIdentity {
            guid: ep.guid.clone(),
            audio_url: ep.audio_url.clone(),
            title: ep.title.clone(),
            published: ep.published,
        };
        let available: Vec<&episode_identity::EpisodeIdentity> = stored
            .iter()
            .filter(|s| !claimed.contains(&s.guid))
            .collect();
        let matched = episode_identity::match_episode(&probe, available, Some(&incoming_guids));
        let prev_guid = matched.map(|m| m.guid.clone());
        assert_eq!(
            prev_guid, expected.previous,
            "identity mismatch for {}",
            ep.guid
        );
        if let Some(prev) = prev_guid {
            claimed.insert(prev);
        } else {
            stored.push(probe);
        }
    }
}

#[test]
fn feed_polling_vectors_match() {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct DecisionCase {
        name: String,
        checked_at: Option<i64>,
        failures: i64,
        now: i64,
        interval_minutes: i64,
        due: bool,
        next_check_at: Option<i64>,
    }
    #[derive(Deserialize)]
    struct File {
        decisions: Vec<DecisionCase>,
    }
    let file: File = read_json("feed-polling.json");
    for case in file.decisions {
        let got = feeds::feed_poll_decision(
            case.checked_at,
            case.failures,
            case.now,
            case.interval_minutes * 60_000,
        );
        assert_eq!(got.due, case.due, "due mismatch in '{}'", case.name);
        assert_eq!(
            got.next_check_at, case.next_check_at,
            "nextCheckAt mismatch in '{}'",
            case.name
        );
    }
}

#[test]
fn feeds_vectors_match() {
    #[derive(Deserialize)]
    struct FeedCase {
        name: String,
        xml: String,
        expected: Option<feeds::ParsedFeed>,
        #[serde(default)]
        reject: bool,
    }
    #[derive(Deserialize)]
    struct File {
        feeds: Vec<FeedCase>,
    }
    let file: File = read_json("feeds.json");
    assert!(!file.feeds.is_empty());
    for case in file.feeds {
        let parsed = feeds::parse_feed(&case.xml);
        if !case.reject
            && let Some(expected) = case.expected
        {
            let got = parsed.unwrap_or_else(|e| panic!("feed '{}' failed: {e}", case.name));
            assert_eq!(got, expected, "mismatch in feed '{}'", case.name);
        } else {
            assert!(
                parsed.is_err(),
                "expected rejection for feed '{}', got {:?}",
                case.name,
                parsed
            );
        }
    }
}

#[test]
fn id3_chapters_vectors_match() {
    #[derive(Deserialize)]
    struct Case {
        name: String,
        base64: String,
        chapters: Vec<types::Chapter>,
    }
    #[derive(Deserialize)]
    struct File {
        cases: Vec<Case>,
    }
    let file: File = read_json("id3-chapters.json");
    for case in file.cases {
        let bytes = BASE64_STANDARD.decode(&case.base64).unwrap();
        let got = id3_chapters::from_id3(&bytes);
        assert_eq!(got, case.chapters, "ID3 mismatch in '{}'", case.name);
    }
}

#[test]
fn listening_sample_vectors_match() {
    #[derive(Deserialize)]
    struct RawSample {
        at: i64,
        position: f64,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct SampleCase {
        name: String,
        before: Option<RawSample>,
        after: RawSample,
        speed: f64,
        offset_minutes: i64,
        subscription_id: String,
        expected: Vec<types::ListeningAmount>,
    }
    #[derive(Deserialize)]
    struct File {
        samples: Vec<SampleCase>,
    }
    let file: File = read_json("listening.json");
    for case in file.samples {
        let got = listening::sample(
            case.before.map(|s| listening::Sample {
                at: s.at,
                position: s.position,
            }),
            listening::Sample {
                at: case.after.at,
                position: case.after.position,
            },
            case.speed,
            case.offset_minutes,
        );
        assert_eq!(
            got.len(),
            case.expected.len(),
            "len mismatch in '{}'",
            case.name
        );
        for (a, b) in got.iter().zip(&case.expected) {
            assert_eq!(a.day, b.day, "day mismatch in '{}'", case.name);
            assert_eq!(case.subscription_id, b.subscription_id);
            assert!(
                (a.seconds - b.seconds).abs() < 1e-6,
                "seconds mismatch in '{}': {} vs {}",
                case.name,
                a.seconds,
                b.seconds
            );
        }
    }
}

#[test]
fn listening_stats_vectors_match() {
    #[derive(Deserialize)]
    struct EpRow {
        id: String,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct FactRow {
        episode_id: String,
        offset_millis: i64,
        source: types::PlayedSource,
    }
    #[derive(Deserialize)]
    struct ExpectedTotal {
        seconds: f64,
        finished: usize,
    }
    #[derive(Deserialize)]
    struct ExpectedDay {
        day: String,
        seconds: f64,
    }
    #[derive(Deserialize)]
    struct ExpectedStats {
        totals: [ExpectedTotal; 3],
        days: Vec<ExpectedDay>,
        streak: usize,
        podcasts: Vec<(String, f64)>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Case {
        local_now: String,
        expected: ExpectedStats,
    }
    #[derive(Deserialize)]
    struct File {
        episodes: Vec<EpRow>,
        log: types::ListeningLog,
        facts: Vec<FactRow>,
        cases: Vec<Case>,
    }
    let file: File = read_json("listening-stats.json");
    let stored: HashSet<String> = file.episodes.iter().map(|e| e.id.clone()).collect();

    for case in file.cases {
        let local_now: DateTime = case.local_now.parse().expect("parse localNow");
        let now_ms = jiff::tz::TimeZone::UTC
            .to_timestamp(local_now)
            .unwrap()
            .as_millisecond();
        let played: Vec<types::Played> = file
            .facts
            .iter()
            .filter(|f| stored.contains(&f.episode_id))
            .map(|f| types::Played {
                at: now_ms + f.offset_millis,
                source: f.source.clone(),
            })
            .collect();
        let got = listening::stats(&file.log, &played, local_now, 0);
        for i in 0..3 {
            assert!(
                (got.totals[i].seconds - case.expected.totals[i].seconds).abs() < 1e-6,
                "total[{i}].seconds mismatch for {}",
                case.local_now
            );
            assert_eq!(
                got.totals[i].finished, case.expected.totals[i].finished,
                "total[{i}].finished mismatch for {}",
                case.local_now
            );
        }
        assert_eq!(
            got.streak, case.expected.streak,
            "streak mismatch for {}",
            case.local_now
        );
        assert_eq!(got.days.len(), case.expected.days.len());
        for (a, b) in got.days.iter().zip(&case.expected.days) {
            assert_eq!(a.day, b.day);
            assert!((a.seconds - b.seconds).abs() < 1e-6);
        }
        assert_eq!(got.podcasts, case.expected.podcasts);
    }
}

#[test]
fn opml_vectors_match() {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Case {
        name: String,
        xml: Option<String>,
        bytes: Option<String>,
        text: Option<String>,
        feed_urls: Option<Vec<String>>,
        rejection: Option<String>,
    }
    #[derive(Deserialize)]
    struct File {
        cases: Vec<Case>,
    }
    let file: File = read_json("opml.json");
    for case in file.cases {
        let xml = if let Some(b64) = case.bytes {
            let raw = BASE64_STANDARD.decode(&b64).unwrap();
            match opml::decode(&raw) {
                Ok(decoded) => {
                    if let Some(expected_text) = case.text {
                        assert_eq!(
                            decoded, expected_text,
                            "decoded text mismatch in '{}'",
                            case.name
                        );
                    }
                    decoded
                }
                Err(err) => {
                    assert_eq!(
                        Some(err),
                        case.rejection,
                        "decode rejection mismatch in '{}'",
                        case.name
                    );
                    continue;
                }
            }
        } else {
            case.xml.expect("xml or bytes")
        };

        match opml::read(&xml) {
            Ok(podcasts) => {
                let urls: Vec<String> = podcasts.into_iter().map(|p| p.feed_url).collect();
                assert_eq!(
                    Some(urls),
                    case.feed_urls,
                    "feedUrls mismatch in '{}'",
                    case.name
                );
            }
            Err(err) => {
                assert_eq!(
                    Some(err),
                    case.rejection,
                    "read rejection mismatch in '{}'",
                    case.name
                );
            }
        }
    }
}

#[test]
fn playback_session_vectors_match() {
    #[derive(Deserialize)]
    struct Initial {
        position: f64,
        speed: f64,
        duration: Option<f64>,
    }
    #[derive(Deserialize)]
    struct Step {
        at: i64,
        action: String,
        position: Option<f64>,
        reports: Vec<String>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct SessionCase {
        name: String,
        end_action: Option<String>,
        steps: Vec<Step>,
    }
    #[derive(Deserialize)]
    struct RawCandidate {
        url: String,
        boost: bool,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct SourceCase {
        stored: Option<String>,
        host: Option<String>,
        proxy: Option<String>,
        web_with_volume_boost: Vec<RawCandidate>,
        expected: Vec<String>,
    }
    #[derive(Deserialize)]
    struct File {
        initial: Initial,
        sessions: Vec<SessionCase>,
        sources: Vec<SourceCase>,
    }
    let file: File = read_json("playback-sessions.json");
    for case in file.sessions {
        let mut tracker = playback_session::PlaybackSessionTracker::new(
            file.initial.position,
            file.initial.speed,
            file.initial.duration,
            None,
        );
        let mut has_next = false;
        let mut sleep_at_end = false;
        for (i, step) in case.steps.iter().enumerate() {
            let emitted = match step.action.as_str() {
                "play" => tracker.play(step.at),
                "position" => tracker.position_update(step.at, step.position.unwrap()),
                "pause" | "exit" | "changeEntry" => tracker.pause(step.at),
                "hidden" => tracker.report(step.at),
                "seek" => tracker.seek(step.at, step.position.unwrap()),
                "speed" => tracker.set_speed(step.at, step.position.unwrap_or(tracker.speed)),
                "cursor" => {
                    has_next = true;
                    Vec::new()
                }
                "sleep" => {
                    sleep_at_end = true;
                    Vec::new()
                }
                "end" | "ended" => tracker.end(step.at),
                other => panic!("unknown step action '{other}'"),
            };
            let names: Vec<&str> = emitted
                .iter()
                .map(|r| match r {
                    playback_session::SessionReport::ReportPosition => "ReportPosition",
                    playback_session::SessionReport::RecordListening => "RecordListening",
                    playback_session::SessionReport::MarkPlayed => "MarkPlayed",
                })
                .collect();
            assert_eq!(names, step.reports, "mismatch in '{}' step {i}", case.name);
        }
        if let Some(expected_end) = case.end_action {
            let got = match playback_session::at_audio_end(sleep_at_end, has_next) {
                playback_session::AudioEndAction::Sleep => "sleep",
                playback_session::AudioEndAction::Advance => "advance",
                playback_session::AudioEndAction::Stop => "stop",
            };
            assert_eq!(got, expected_end, "endAction mismatch in '{}'", case.name);
        }
    }

    for source in file.sources {
        let primary = source
            .stored
            .as_deref()
            .or(source.host.as_deref())
            .or(source.proxy.as_deref())
            .unwrap();
        let with_boost =
            playback_session::source_candidates(primary, source.proxy.as_deref(), true);
        let got_boost: Vec<(String, bool)> =
            with_boost.into_iter().map(|c| (c.url, c.boost)).collect();
        let want_boost: Vec<(String, bool)> = source
            .web_with_volume_boost
            .into_iter()
            .map(|c| (c.url, c.boost))
            .collect();
        assert_eq!(got_boost, want_boost);

        let no_boost = playback_session::source_candidates(primary, source.proxy.as_deref(), false);
        let got_urls: Vec<String> = no_boost.into_iter().map(|c| c.url).collect();
        assert_eq!(got_urls, source.expected);
    }
}

#[test]
fn sync_compatibility_vectors_match() {
    #[derive(Deserialize)]
    struct VersionEntry {
        version: i64,
        operations: Vec<String>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct File {
        protocol_version: i64,
        versions: Vec<VersionEntry>,
    }
    let file: File = read_json("sync-compatibility.json");
    assert_eq!(file.protocol_version, protocol::PROTOCOL_VERSION);

    let mut seen: BTreeMap<String, i64> = BTreeMap::new();
    for entry in &file.versions {
        for op in &entry.operations {
            seen.entry(op.clone()).or_insert(entry.version);
        }
    }
    for (op, expected_min) in seen {
        assert_eq!(
            protocol::minimum_version(&op),
            Some(expected_min),
            "minimum_version mismatch for '{op}'"
        );
    }
    assert_eq!(protocol::minimum_version("FutureOp"), None);
    assert_eq!(
        protocol::required_version(&["FutureOp"]),
        protocol::PROTOCOL_VERSION + 1
    );
}
