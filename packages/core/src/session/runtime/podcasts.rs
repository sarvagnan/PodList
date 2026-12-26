//! Podcast settings and the Library page: per-Podcast Playback overrides and Played
//! threshold, Unsubscribe with Undo, unplayed counts, and Download Rules set for several
//! Podcasts as one undoable step.

use super::{SessionActor, UndoStep, feed_jobs, now_millis};
use crate::domain::edit_history::inverse_changes;
use crate::domain::reducer;
use crate::domain::types::{
    Change, DownloadMode, DownloadRule, PlaybackSettingsOverride, Subscription,
};
use crate::session::ToolPodcastRow;
use crate::storage::database::PodcastCount;
use crate::storage::{EditState, LocalDatabase};
use crate::sync::{HttpTransport, StandaloneError, SyncTransport, unsubscribe_feed};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[derive(Debug, Default)]
pub(super) struct PodcastViews {
    /// Counts by Subscription id, valid while the database revision is unchanged.
    counts: Option<(i64, Arc<HashMap<String, PodcastCount>>)>,
    stale: bool,
    counting: bool,
    resubscribing: Option<Resubscribing>,
}

/// Undo of an Unsubscribe that the server hasn't answered yet. Its step stays in the history
/// until then, as the server may refuse.
#[derive(Debug)]
struct Resubscribing {
    subscription_id: String,
    title: String,
    /// `EditHistory::recorded` when it was asked for.
    recorded: u64,
    /// The `podlist` command that asked.
    reply: Option<async_channel::Sender<Result<Value, String>>>,
}

impl PodcastViews {
    pub(super) fn resubscribing(&self) -> bool {
        self.resubscribing.is_some()
    }

    pub(super) fn answer_later(&mut self, reply: async_channel::Sender<Result<Value, String>>) {
        if let Some(pending) = self.resubscribing.as_mut() {
            pending.reply = Some(reply);
        }
    }

    /// Another connection changed the catalogue (sync, subscribe, OPML import).
    pub(super) fn catalogue_changed(&mut self) {
        self.stale = true;
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Overrides {
    #[serde(default)]
    playback_settings: PlaybackSettingsOverride,
    #[serde(default)]
    played_threshold: Option<f64>,
}

pub(super) fn mode_name(mode: DownloadMode) -> &'static str {
    match mode {
        DownloadMode::Never => "never",
        DownloadMode::OnEntry => "onEntry",
        DownloadMode::AllNew => "allNew",
    }
}

pub(super) fn parse_mode(name: &str) -> DownloadMode {
    match name {
        "onEntry" => DownloadMode::OnEntry,
        "allNew" => DownloadMode::AllNew,
        _ => DownloadMode::Never,
    }
}

/// The name a Download Rule has everywhere (web `ruleNames`).
pub(super) fn mode_label(mode: DownloadMode) -> &'static str {
    match mode {
        DownloadMode::Never => "Stream",
        DownloadMode::OnEntry => "When added to a Playlist",
        DownloadMode::AllNew => "Download every new Episode",
    }
}

/// Keeps Override values to the ranges the Playback Settings allow.
fn tidy(mut o: PlaybackSettingsOverride) -> PlaybackSettingsOverride {
    o.speed = o.speed.filter(|s| s.is_finite()).map(|s| s.clamp(0.5, 3.0));
    o.skip_intro = o.skip_intro.filter(|s| s.is_finite() && *s >= 0.0);
    o.skip_outro = o.skip_outro.filter(|s| s.is_finite() && *s >= 0.0);
    o
}

/// Subscribes again to a Podcast kept here. Changes nothing else, because a feed job or a
/// sync may have saved newer details since the caller read them.
fn resubscribe(db: &mut LocalDatabase, id: &str) -> Result<(), StandaloneError> {
    db.atomically(|db| {
        let kept = db.connection().execute(
            "UPDATE subscription SET unsubscribed_at = NULL WHERE id = ?",
            [id],
        )?;
        if kept == 0 {
            return Err(StandaloneError::NotFound);
        }
        Ok(())
    })
}

impl SessionActor {
    /// Episode and unplayed counts by Subscription id, recounted only after the
    /// database changes.
    pub(super) fn podcast_counts(&mut self) -> Arc<HashMap<String, PodcastCount>> {
        let Some(db) = self.db.as_ref() else {
            return Arc::default();
        };
        let revision = db.revision();
        if let Some((at, counts)) = &self.podcasts.counts
            && *at == revision
            && !self.podcasts.stale
        {
            return counts.clone();
        }
        if db.catalogue_size().is_ok_and(|n| n > super::browse::LARGE) {
            // Counting reads every Episode's state. The last counts stand meanwhile.
            self.count_in_background(revision);
            return self
                .podcasts
                .counts
                .as_ref()
                .map(|(_, counts)| counts.clone())
                .unwrap_or_default();
        }
        let counts = Arc::new(db.count_podcasts().unwrap_or_default());
        self.podcasts.counts = Some((revision, counts.clone()));
        self.podcasts.stale = false;
        counts
    }

    fn count_in_background(&mut self, revision: i64) {
        let Some(path) = self.db_path.clone() else {
            return;
        };
        if std::mem::replace(&mut self.podcasts.counting, true) {
            return;
        }
        self.podcasts.stale = false;
        self.spawn_task(
            "podlist-podcast-counts",
            move || {
                LocalDatabase::open_read_only(path)
                    .ok()
                    .and_then(|db| db.count_podcasts().ok())
            },
            move |actor, counts| {
                actor.podcasts.counting = false;
                // A failure keeps the last counts until the next change.
                let counts = counts.map(Arc::new).or_else(|| {
                    let last = actor.podcasts.counts.as_ref();
                    last.map(|(_, counts)| counts.clone())
                });
                actor.podcasts.counts = Some((revision, counts.unwrap_or_default()));
                actor.republish();
                actor.refresh_active_panel();
            },
        );
    }

    fn find_subscription(&self, id: &str) -> Option<Subscription> {
        self.db
            .as_ref()?
            .list_subscriptions(true)
            .ok()?
            .into_iter()
            .find(|s| s.id == id)
    }

    fn device_rule(&self, subscription_id: &str, device_id: &str) -> Option<&DownloadRule> {
        self.state
            .download_rules
            .iter()
            .find(|r| r.subscription_id == subscription_id && r.device_id == device_id)
    }

    /// Library rows for subscribed Podcasts, with this Device's Download Rule.
    pub(super) fn tool_podcast_rows(&mut self) -> Vec<ToolPodcastRow> {
        let counts = self.podcast_counts();
        let device_id = self.ensure_device_id();
        let subs = self
            .db
            .as_ref()
            .and_then(|db| db.list_subscriptions(false).ok())
            .unwrap_or_default();
        let audio = self.state.audio_settings.as_ref();
        subs.into_iter()
            .map(|s| {
                let rule = self.device_rule(&s.id, &device_id);
                let count = counts.get(&s.id).copied().unwrap_or_default();
                ToolPodcastRow {
                    download_mode: mode_name(rule.map_or(DownloadMode::Never, |r| r.mode)).into(),
                    download_count: rule
                        .and_then(|r| r.keep_at_most)
                        .map_or(0, |n| n.max(0) as usize),
                    artwork_url: s.artwork.map(|a| a.url).unwrap_or_default(),
                    episodes: count.episodes,
                    unplayed: count.unplayed,
                    played_threshold: s.played_threshold,
                    playback: s.playback_settings,
                    audio: audio
                        .and_then(|a| a.subscriptions.get(&s.id))
                        .cloned()
                        .unwrap_or_default(),
                    author: s.author.unwrap_or_default(),
                    feed_url: s.feed_url,
                    title: s.title,
                    id: s.id,
                }
            })
            .collect()
    }

    /// `setSubscriptionOverrides`: `value` is `{"playbackSettings": {...},
    /// "playedThreshold": seconds | null}` and replaces both for the Podcast `id`.
    pub(super) fn handle_set_subscription_overrides(&mut self, id: &str, json: &str) {
        let Ok(overrides) = serde_json::from_str::<Overrides>(json) else {
            return;
        };
        let Some(sub) = self.find_subscription(id) else {
            return;
        };
        let playback = tidy(overrides.playback_settings);
        let threshold = overrides
            .played_threshold
            .filter(|t| t.is_finite() && *t >= 0.0);
        if sub.playback_settings == playback && sub.played_threshold == threshold {
            return;
        }
        // Saved with the Change. A server applies the same Change to its catalogue and the
        // next sync confirms it.
        let speed_changed = sub.playback_settings.speed != playback.speed;
        if !self.try_record_changes(vec![Change::SetSubscriptionOverrides {
            subscription_id: id.to_owned(),
            playback_settings: playback,
            played_threshold: threshold,
        }]) {
            return;
        }
        self.across.forget_podcast();
        if self.playing_subscription_id() == id {
            self.apply_current_preferences(speed_changed);
        }
        self.refresh_active_panel();
    }

    /// Match web Mark all Played across the whole Podcast, not the current page or filter.
    pub(super) fn mark_podcast_played(&mut self, id: &str) {
        let Some(sub) = self.find_subscription(id) else {
            return;
        };
        // Without the server's State this can't leave out Episodes that are Played already,
        // so it would replace when they were. Refused before anything is recorded. What the
        // server said of single rows isn't enough: it doesn't cover the whole Podcast. A
        // batch of selected Episodes is allowed, as each one undoes to what the merge finds.
        if !self.catalogue_complete() || self.unmerged() {
            self.emit_error(
                "This Podcast is still syncing. Mark all Played when it finishes.".into(),
            );
            return;
        }
        let Some(db) = self.db.as_ref() else { return };
        let Ok(mut ids) = db.list_episode_ids(&super::EpisodeListQuery::Podcast {
            subscription_id: sub.id,
            search: String::new(),
        }) else {
            self.emit_error("Could not read every Episode of this Podcast.".into());
            return;
        };
        ids.retain(|key| {
            self.state
                .episode_states
                .get(key)
                .is_none_or(|s| s.played.is_none())
        });
        if ids.is_empty() {
            return;
        }
        let changes =
            crate::domain::edit_history::undo_played_changes(&self.state, &ids, now_millis());
        let edits = ids
            .into_iter()
            .map(|episode_id| Change::MarkPlayed {
                episode_id,
                source: crate::domain::types::PlayedSource::User {},
            })
            .collect();
        if self.try_record_changes(edits) {
            self.record_step(format!("Mark all Played in “{}”", sub.title), changes);
            self.emit_library();
            self.refresh_active_panel();
        }
    }

    /// `unsubscribe`, as one step that Undo reverses by subscribing again. The server and
    /// the local Library keep the Podcast's settings, states and Entries under its id.
    pub(super) fn handle_unsubscribe(&mut self, id: &str) {
        let Some(sub) = self.find_subscription(id) else {
            return;
        };
        // A sync can show the Podcast again before the answer to its Undo arrives.
        let pending = self.podcasts.resubscribing.as_ref();
        if pending.is_some_and(|p| p.subscription_id == id) {
            self.still_resubscribing();
            return;
        }
        if sub.unsubscribed_at.is_some() || !self.set_subscribed(&sub, true) {
            return;
        }
        self.history.record(
            UndoStep {
                title: format!("Unsubscribe from “{}”", sub.title),
                unsubscribe: Some(sub.id),
                ..Default::default()
            },
            None,
        );
        // The Library also supplies the Edit menu. Publish after recording the step.
        self.emit_library();
        self.refresh_active_panel();
    }

    /// Undo or Redo of an Unsubscribe step. Returns false when the next step is another kind.
    pub(super) fn undo_unsubscribe(&mut self, redo: bool) -> bool {
        // What comes next isn't known until the server answers, except for newer edits.
        if let Some(pending) = &self.podcasts.resubscribing
            && match redo {
                true => pending.recorded == self.history.recorded(),
                false => (self.history.undo_step()).is_some_and(|s| s.unsubscribe.is_some()),
            }
        {
            self.still_resubscribing();
            return true;
        }
        let step = if redo {
            self.history.redo_step()
        } else {
            self.history.undo_step()
        };
        let Some(step) = step.filter(|s| s.changes.is_empty()).cloned() else {
            return false;
        };
        let Some(id) = step.unsubscribe.as_deref() else {
            return false;
        };
        let Some(sub) = self.find_subscription(id) else {
            self.emit_error("Could not find this Podcast in the Library.".into());
            return true;
        };
        if !redo && self.server.is_some() {
            self.resubscribe_on_server(sub, step.title);
        } else if self.set_subscribed(&sub, redo) {
            self.history.complete_reverse(step, redo);
            self.emit_library();
            self.refresh_active_panel();
        }
        true
    }

    fn still_resubscribing(&self) {
        self.emit_notice(
            "Still waiting for the server to subscribe again. Try again in a moment.".into(),
        );
    }

    /// Posting the feed again finds the retained Subscription on the server.
    fn resubscribe_on_server(&mut self, sub: Subscription, title: String) {
        let Some(addr) = self.server.clone() else {
            return;
        };
        self.podcasts.resubscribing = Some(Resubscribing {
            subscription_id: sub.id.clone(),
            title,
            recorded: self.history.recorded(),
            reply: None,
        });
        self.busy = true;
        self.emit_library();
        let transport = HttpTransport::new(addr, self.access.clone());
        let feed_url = sub.feed_url.clone();
        self.spawn_task(
            "podlist-resubscribe",
            move || feed_jobs::subscribe_connected(&transport, &feed_url),
            move |actor, result| actor.server_resubscribed(&sub, result),
        );
    }

    /// The server's answer to Undo of an Unsubscribe. One for a profile that has since been
    /// left never gets here.
    fn server_resubscribed(&mut self, sub: &Subscription, result: Result<String, String>) {
        let Some(pending) = self.podcasts.resubscribing.take() else {
            return;
        };
        let answer = match result {
            Ok(name) => {
                // The server has subscribed whatever happens here, so the step is undone and
                // the sync that follows can still show the Podcast.
                let stored = self.store_subscribed(&sub.id, true);
                self.finish_undo_unsubscribe(&pending);
                self.trigger_sync();
                self.emit_library();
                match stored {
                    Ok(()) => self.emit_notice(format!("Subscribed to “{name}”")),
                    Err(err) => self.emit_error(format!(
                        "Subscribed on the server, but could not update this Library: {err}"
                    )),
                }
                Ok(json!({ "reversed": "undo", "title": pending.title }))
            }
            Err(err) => {
                self.busy = self.sync_in_flight;
                self.emit_library();
                let message = format!(
                    "Could not subscribe to “{}” again. You can retry Undo. {err}",
                    sub.title
                );
                self.emit_error(message.clone());
                Err(message)
            }
        };
        if let Some(reply) = pending.reply {
            let _ = reply.try_send(answer);
        }
        self.refresh_active_panel();
    }

    fn finish_undo_unsubscribe(&mut self, pending: &Resubscribing) {
        if pending.recorded == self.history.recorded() {
            if let Some(step) = self.history.undo_step().cloned() {
                self.history.complete_reverse(step, false);
            }
        } else {
            // A newer edit has replaced what could be redone, as it does after any Undo.
            let id = Some(&pending.subscription_id);
            self.history.remove_last(|s| s.unsubscribe.as_ref() == id);
        }
    }

    /// Unsubscribes, or with `unsubscribed == false` subscribes again in a standalone
    /// Library. Returns false when the change could not be made.
    fn set_subscribed(&mut self, sub: &Subscription, unsubscribed: bool) -> bool {
        if let Some(addr) = self.server.clone() {
            let transport = HttpTransport::new(addr, self.access.clone());
            if let Err(err) =
                transport.request("DELETE", &format!("/api/subscriptions/{}", sub.id), None)
            {
                self.emit_error(format!("Could not unsubscribe: {err}"));
                return false;
            }
            // Shown at once; the sync that follows confirms it. The server has unsubscribed
            // whatever happens here, so the step stands and Undo can reverse it.
            if let Err(err) = self.store_subscribed(&sub.id, false) {
                self.emit_error(format!(
                    "Unsubscribed on the server, but could not update this Library: {err}"
                ));
            }
            self.trigger_sync();
            return true;
        }
        if let Err(err) = self.store_subscribed(&sub.id, !unsubscribed) {
            let what = if unsubscribed {
                "unsubscribe"
            } else {
                "subscribe again"
            };
            self.emit_error(format!("Could not {what}: {err}"));
            return false;
        }
        if !unsubscribed {
            self.emit_notice(format!("Subscribed to {}", sub.title));
        }
        true
    }

    fn store_subscribed(&mut self, id: &str, subscribed: bool) -> Result<(), StandaloneError> {
        let db = self.db.as_mut().ok_or(StandaloneError::NotFound)?;
        if subscribed {
            resubscribe(db, id)
        } else {
            unsubscribe_feed(db, id)
        }
    }

    /// `setDownloadRules`: `id` is the mode and `value` a JSON array of Subscription ids.
    /// Several Podcasts change as one step with Undo; each keeps its own Keep at most
    /// under `allNew`.
    pub(super) fn handle_set_download_rules(&mut self, mode: &str, ids_json: &str) {
        let Ok(mut ids) = serde_json::from_str::<Vec<String>>(ids_json) else {
            return;
        };
        let mut seen = HashSet::new();
        ids.retain(|id| seen.insert(id.clone()));
        if ids.is_empty() {
            return;
        }
        let mode = parse_mode(mode);
        let device_id = self.ensure_device_id();
        let changes: Vec<Change> = ids
            .iter()
            .map(|id| Change::SetDownloadRule {
                rule: DownloadRule {
                    subscription_id: id.clone(),
                    device_id: device_id.clone(),
                    mode,
                    keep_at_most: (mode == DownloadMode::AllNew)
                        .then(|| self.device_rule(id, &device_id)?.keep_at_most)
                        .flatten(),
                    since: None,
                },
            })
            .collect();
        let now = now_millis();
        let mut before = EditState::copy(&self.state, &changes);
        let mut undo = Vec::new();
        for change in &changes {
            undo.extend(inverse_changes(&before, change, now));
            before = reducer::apply(&before, change, now);
        }
        undo.reverse();
        self.record_changes(changes);
        if ids.len() > 1 {
            let title = format!(
                "Set Downloads to “{}” for {} Podcasts",
                mode_label(mode),
                ids.len()
            );
            self.record_step(title, undo);
        }
        self.emit_library();
        self.refresh_active_panel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overrides_stay_in_range() {
        let o = tidy(PlaybackSettingsOverride {
            speed: Some(9.0),
            skip_intro: Some(-5.0),
            skip_outro: Some(f64::NAN),
            volume_boost: Some(true),
        });
        assert_eq!(o.speed, Some(3.0));
        assert_eq!(o.skip_intro, None);
        assert_eq!(o.skip_outro, None);
        assert_eq!(o.volume_boost, Some(true));
    }

    #[test]
    fn modes_round_trip() {
        for mode in [
            DownloadMode::Never,
            DownloadMode::OnEntry,
            DownloadMode::AllNew,
        ] {
            assert_eq!(parse_mode(mode_name(mode)), mode);
        }
        assert_eq!(parse_mode("bogus"), DownloadMode::Never);
    }
}
