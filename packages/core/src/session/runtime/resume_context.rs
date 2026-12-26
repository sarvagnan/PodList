//! Resume with Context: after a longer pause, play again from a little earlier.
//!
//! All Devices share the choice (`play_choices`). How far to go back is the shared
//! policy in `podlist-audio`. A pause belongs to the loaded Entry and is forgotten
//! by a seek, another load or the end, so only what was just heard is replayed.

use super::{SessionActor, now_millis};
use crate::playback::PlaybackCommand;

#[derive(Default)]
pub(super) struct ResumeContext {
    on: bool,
    /// Audio played since the last pause, seek or load.
    heard: bool,
    /// When playback stopped, and where. By the wall clock, which goes on while the
    /// computer sleeps.
    paused: Option<(i64, f64)>,
    /// Where the last replay began to be new again. Pausing before that must not
    /// go back further each time.
    replay_until: f64,
    /// Where speech began lately, in source time.
    speech: Vec<f64>,
}

impl ResumeContext {
    pub fn is_on(&self) -> bool {
        self.on
    }

    pub fn set(&mut self, on: bool) {
        self.on = on;
        if !on {
            self.clear();
        }
    }

    /// The next audio has nothing to do with what was heard.
    pub fn clear(&mut self) {
        *self = Self {
            on: self.on,
            ..Self::default()
        };
    }

    /// What the engine said. A stop counts whoever asked for it, the sleep timer too.
    pub fn observe(&mut self, at: i64, position: f64, playing: bool, speech: Vec<f64>) {
        if !self.on {
            return;
        }
        self.speech = speech;
        if !playing && self.heard && position > self.replay_until {
            self.paused = Some((at, position));
        }
        self.heard = playing;
    }

    /// Where to play from instead of `position`, no earlier than `floor`.
    fn consume(&mut self, at: i64, position: f64, floor: f64) -> Option<f64> {
        let (since, paused) = self.paused.take()?;
        let away = at.saturating_sub(since) as f64 / 1000.0;
        let target = podlist_audio::resume(away, paused, position, floor, &self.speech)?;
        self.replay_until = position;
        Some(target)
    }

    /// As if playback had stopped this much earlier.
    #[cfg(test)]
    pub fn wait(&mut self, millis: i64) {
        if let Some((since, _)) = self.paused.as_mut() {
            *since -= millis;
        }
    }

    /// Playing what was heard before.
    pub fn is_replaying(&self, position: f64) -> bool {
        position < self.replay_until
    }
}

impl SessionActor {
    /// Before Play is sent for the loaded Episode.
    pub(super) fn replay_context(&mut self) {
        let Some(session) = self.session.as_mut() else {
            return;
        };
        let position = session.position();
        let intro = self
            .db
            .as_ref()
            .and_then(|db| db.episode_detail(&self.player.id).ok().flatten())
            .and_then(|detail| detail.playback_settings.skip_intro)
            .unwrap_or(self.state.playback_settings.skip_intro);
        let chapters = self.player.chapter_list.iter().map(|c| c.start);
        let floor = chapters
            .filter(|&start| start <= position)
            .fold(intro, f64::max);
        let now = now_millis();
        let Some(target) = self.context.consume(now, position, floor) else {
            return;
        };
        session.replay(now, target);
        session.seek_sent(self.playback.send(PlaybackCommand::Seek(target)));
        self.player.position = target;
        self.emit_player();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: i64 = 60_000;

    fn on() -> ResumeContext {
        let mut context = ResumeContext::default();
        context.set(true);
        context
    }

    /// Heard up to `position`, where playback stops at `at`.
    fn stop(context: &mut ResumeContext, at: i64, position: f64) {
        context.observe(at - 200, position - 0.2, true, Vec::new());
        context.observe(at, position, false, Vec::new());
    }

    #[test]
    fn a_longer_pause_goes_further_back_and_a_short_one_does_not() {
        for (away, target) in [
            (9_999, None),
            (10_000, Some(98.0)),
            (MINUTE, Some(95.0)),
            (10 * MINUTE, Some(90.0)),
            (-MINUTE, None),
        ] {
            let mut context = on();
            stop(&mut context, 0, 100.0);
            // Said again while paused, for a new speed.
            context.observe(5_000, 100.0, false, Vec::new());
            assert_eq!(context.consume(away, 100.0, 0.0), target, "{away}");
            assert_eq!(context.consume(away * 2, 100.0, 0.0), None, "Only once");
        }
    }

    #[test]
    fn a_seek_or_another_load_forgets_the_pause() {
        let mut context = on();
        stop(&mut context, 0, 100.0);
        context.clear();
        // The engine says where the seek went, still paused.
        context.observe(1_000, 300.0, false, Vec::new());
        assert_eq!(context.consume(10 * MINUTE, 300.0, 0.0), None);
        stop(&mut context, 20 * MINUTE, 310.0);
        assert_eq!(context.consume(30 * MINUTE, 310.0, 0.0), Some(300.0));
    }

    #[test]
    fn pausing_again_while_replaying_does_not_go_back_further() {
        let mut context = on();
        stop(&mut context, 0, 100.0);
        assert_eq!(context.consume(10 * MINUTE, 100.0, 0.0), Some(90.0));
        assert!(context.is_replaying(99.0) && !context.is_replaying(100.0));
        stop(&mut context, 11 * MINUTE, 93.0);
        assert_eq!(context.consume(30 * MINUTE, 93.0, 0.0), None);
        stop(&mut context, 31 * MINUTE, 101.0);
        assert_eq!(context.consume(32 * MINUTE, 101.0, 0.0), Some(96.0));
    }

    #[test]
    fn it_stays_after_the_start_of_the_chapter() {
        for (floor, target) in [(80.0, Some(90.0)), (97.0, Some(97.0)), (99.8, None)] {
            let mut context = on();
            stop(&mut context, 0, 100.0);
            assert_eq!(context.consume(10 * MINUTE, 100.0, floor), target);
        }
    }

    #[test]
    fn it_prefers_the_start_of_speech_nearby() {
        let mut context = on();
        context.observe(0, 99.8, true, Vec::new());
        context.observe(200, 100.0, false, vec![70.0, 94.2, 97.0, 100.1]);
        assert_eq!(context.consume(2 * MINUTE, 100.0, 0.0), Some(94.2));
    }

    #[test]
    fn turned_off_it_remembers_nothing() {
        let mut context = ResumeContext::default();
        stop(&mut context, 0, 100.0);
        context.set(true);
        assert_eq!(context.consume(10 * MINUTE, 100.0, 0.0), None);
        stop(&mut context, 0, 100.0);
        context.set(false);
        context.set(true);
        assert_eq!(context.consume(10 * MINUTE, 100.0, 0.0), None);
    }
}
