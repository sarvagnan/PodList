//! The thread that decodes one opened source. It is the only one that waits for a
//! host, so the player always takes its next command at once, and can leave this
//! thread behind when it no longer wants what the thread waits for.

use super::Message;
use crate::domain::types::ResolvedAudioSettings;
use crate::playback::demux::Clock;
use crate::playback::stream::{AudioInput, HttpRangeSource, StreamReader};
use crate::playback::{AudioDecoder, DecoderError, SourceSpan};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

/// What to open, and how to play it.
pub(super) struct Opening {
    pub input: AudioInput,
    pub output_rate: u32,
    pub speed: f64,
    pub settings: ResolvedAudioSettings,
    /// Where to start, or None for the start of the audio.
    pub at: Option<f64>,
}

enum Job {
    Seek(f64),
    /// Decode until this many frames came out, the audio ends or it is interrupted.
    Decode(usize),
    Speed(f64),
    Settings(ResolvedAudioSettings),
}

pub(super) enum Outcome {
    /// The audio is open. `Landed` follows.
    Opened(Clock),
    /// Where the opening or a seek went. After an error the source is still open.
    Landed(Result<f64, DecoderError>, Clock),
    /// More is known about how long the audio is.
    Learned(Clock),
    Audio {
        samples: Vec<f32>,
        spans: Vec<SourceSpan>,
        /// Where speech began in what was decoded for it.
        onsets: Vec<f64>,
    },
    /// The last request for audio is done.
    Decoded { ended: bool },
    /// The source is closed.
    Failed(DecoderError),
}

/// The player's side of the thread. Dropping it ends the thread, and what it waits for.
pub(super) struct Worker {
    pub id: u64,
    jobs: Sender<Job>,
    interrupted: Arc<AtomicBool>,
    /// How it reads from a host, if it does.
    reader: Option<StreamReader>,
    /// When the job it is on began or last got further. One at a time, so that a
    /// newer wish never waits behind an older one.
    busy: Option<Instant>,
}

impl Worker {
    /// `alive` is held for as long as the thread runs.
    pub fn open(
        id: u64,
        opening: Opening,
        reader: Option<StreamReader>,
        player: Sender<Message>,
        alive: Arc<()>,
    ) -> std::io::Result<Self> {
        let (jobs, queue) = channel();
        let interrupted = Arc::new(AtomicBool::new(false));
        let stop = interrupted.clone();
        thread::Builder::new()
            .name("podlist-decode".into())
            .spawn(move || {
                let _alive = alive;
                let report = Report { id, player };
                if let Err(error) = run(opening, &queue, &stop, &report) {
                    report.say(Outcome::Failed(error));
                }
            })?;
        Ok(Self {
            id,
            jobs,
            interrupted,
            reader,
            busy: Some(Instant::now()),
        })
    }

    pub fn is_idle(&self) -> bool {
        self.busy.is_none()
    }

    /// Whether its job got no further for this long.
    pub fn stuck_for(&self, limit: Duration) -> bool {
        self.busy.is_some_and(|since| since.elapsed() >= limit)
    }

    pub fn progressed(&mut self) {
        self.busy = Some(Instant::now());
    }

    pub fn finished(&mut self) {
        self.busy = None;
    }

    /// Don't decode more than the packet it is on, nor go to where it was opened for. Only
    /// for a listener who wants to be elsewhere.
    pub fn interrupt(&self) {
        self.interrupted.store(true, Ordering::Relaxed);
    }

    /// What the next worker can go on with, when opening it again would lose that.
    pub fn hand_over(&self) -> Option<HttpRangeSource> {
        self.reader.as_ref()?.hand_over()
    }

    pub fn seek(&mut self, seconds: f64) {
        self.start(Job::Seek(seconds));
    }

    pub fn decode(&mut self, frames: usize) {
        self.start(Job::Decode(frames));
    }

    fn start(&mut self, job: Job) {
        self.interrupted.store(false, Ordering::Relaxed);
        self.busy = Some(Instant::now());
        let _ = self.jobs.send(job);
    }

    /// Takes effect after the job it is on.
    pub fn set_speed(&self, speed: f64) {
        let _ = self.jobs.send(Job::Speed(speed));
    }

    /// As [`Self::set_speed`].
    pub fn set_audio_settings(&self, settings: ResolvedAudioSettings) {
        let _ = self.jobs.send(Job::Settings(settings));
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.interrupt();
        if let Some(reader) = &self.reader {
            reader.end();
        }
    }
}

struct Report {
    id: u64,
    player: Sender<Message>,
}

impl Report {
    fn say(&self, outcome: Outcome) {
        let _ = self.player.send(Message::Worker(self.id, outcome));
    }
}

/// A demuxer that panics on a malformed file must not leave the player waiting.
impl Drop for Report {
    fn drop(&mut self) {
        if thread::panicking() {
            let error = std::io::Error::other("The audio could not be decoded");
            self.say(Outcome::Failed(DecoderError::Io(error)));
        }
    }
}

/// Returns when the player has left. The source is closed by then.
fn run(
    opening: Opening,
    jobs: &Receiver<Job>,
    interrupted: &AtomicBool,
    report: &Report,
) -> Result<(), DecoderError> {
    let mut decoder = AudioDecoder::open(
        opening.input,
        opening.output_rate,
        opening.speed,
        &opening.settings,
    )?;
    report.say(Outcome::Opened(decoder.clock()));
    // Getting there can take another request, which is of no use to a listener who already
    // wants to be elsewhere.
    let at = opening.at.filter(|_| !interrupted.load(Ordering::Relaxed));
    let landed = match at {
        Some(at) => decoder.seek(at),
        None => Ok(decoder.position_seconds()),
    };
    report.say(Outcome::Landed(landed, decoder.clock()));
    while let Ok(job) = jobs.recv() {
        match job {
            Job::Seek(seconds) => {
                let landed = decoder.seek(seconds);
                report.say(Outcome::Landed(landed, decoder.clock()));
            }
            Job::Speed(speed) => decoder.set_speed(speed),
            Job::Settings(settings) => decoder.set_audio_settings(&settings),
            Job::Decode(wanted) => {
                let (mut frames, mut ended) = (0, false);
                while frames < wanted && !ended && !interrupted.load(Ordering::Relaxed) {
                    let mut samples = Vec::new();
                    ended = !decoder.decode_next_into(&mut samples)?;
                    frames += samples.len() / 2;
                    if !ended {
                        let spans = decoder.source_spans().to_vec();
                        report.say(Outcome::Audio {
                            samples,
                            spans,
                            onsets: decoder.take_speech(),
                        });
                    }
                }
                if decoder.learn_duration() {
                    report.say(Outcome::Learned(decoder.clock()));
                }
                report.say(Outcome::Decoded { ended });
            }
        }
    }
    Ok(())
}
