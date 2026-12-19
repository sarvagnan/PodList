// This worker serializes load, play and seek. A paused player blocks on a
// channel and never polls. The UI only receives periodic updates during playback.
use crate::state::Track;
use rodio::{Decoder, OutputStreamBuilder, Sink, Source};
use std::{error::Error, io::Cursor, path::PathBuf, sync::mpsc, time::Duration};

pub enum Command {
    Load(Track, String, u64),
    Toggle,
    Seek(i64),
}
pub struct Progress {
    pub track: Track,
    pub position_ms: u64,
    pub playing: bool,
    pub ended: bool,
    pub error: Option<String>,
}

pub(crate) fn decode(
    url: &str,
    generated: Option<&PathBuf>,
) -> Result<Decoder<Cursor<Vec<u8>>>, Box<dyn Error>> {
    let (bytes, hint) = if let Some(path) = generated.filter(|_| url.contains("/audio/long-list/"))
    {
        (std::fs::read(path)?, "wav")
    } else {
        if !url
            .strip_prefix("http://127.0.0.1:")
            .and_then(|rest| rest.split_once("/audio/"))
            .is_some_and(|(port, _)| port.parse::<u16>().is_ok())
        {
            return Err("Expected local audio fixture".into());
        }
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(5)))
            .build()
            .into();
        let data = agent
            .get(url)
            .call()?
            .body_mut()
            .with_config()
            .limit(8 * 1024 * 1024)
            .read_to_vec()?;
        (data, "mp3")
    };
    Ok(Decoder::builder()
        .with_byte_len(bytes.len() as u64)
        .with_data(Cursor::new(bytes))
        .with_hint(hint)
        .with_seekable(true)
        .build()?)
}

pub fn start(
    muted: bool,
    generated: Option<PathBuf>,
) -> (mpsc::Sender<Command>, async_channel::Receiver<Progress>) {
    let (control, commands) = mpsc::channel();
    let (events, receiver) = async_channel::unbounded();
    std::thread::spawn(move || {
        let mut output = None;
        let mut active: Option<(Track, Sink)> = None;
        loop {
            let command = if active.as_ref().is_some_and(|(_, sink)| !sink.is_paused()) {
                match commands.recv_timeout(Duration::from_millis(200)) {
                    Ok(c) => Some(c),
                    Err(mpsc::RecvTimeoutError::Timeout) => None,
                    Err(_) => break,
                }
            } else if let Ok(c) = commands.recv() {
                Some(c)
            } else {
                break;
            };
            let mut error = None;
            match command {
                Some(Command::Load(track, url, ms)) => {
                    active = None;
                    let mut load = || -> Result<Sink, Box<dyn Error>> {
                        let source = decode(&url, generated.as_ref())?;
                        if output.is_none() {
                            let mut stream = OutputStreamBuilder::open_default_stream()?;
                            stream.log_on_drop(false);
                            output = Some(stream);
                        }
                        let sink = Sink::connect_new(output.as_ref().unwrap().mixer());
                        sink.pause();
                        sink.append(source.amplify(if muted { 0. } else { 1. }));
                        if ms > 0 {
                            sink.try_seek(Duration::from_millis(ms))?;
                        }
                        sink.play();
                        Ok(sink)
                    };
                    match load() {
                        Ok(sink) => active = Some((track, sink)),
                        Err(e) => {
                            let _ = events.send_blocking(Progress {
                                track,
                                position_ms: ms,
                                playing: false,
                                ended: false,
                                error: Some(e.to_string()),
                            });
                            continue;
                        }
                    }
                }
                Some(Command::Toggle) => {
                    if let Some((_, sink)) = &active {
                        if sink.is_paused() {
                            sink.play()
                        } else {
                            sink.pause()
                        }
                    }
                }
                Some(Command::Seek(delta)) => {
                    if let Some((_, sink)) = &active {
                        let target =
                            (sink.get_pos().as_millis() as u64).saturating_add_signed(delta);
                        if let Err(e) = sink.try_seek(Duration::from_millis(target)) {
                            error = Some(e.to_string())
                        }
                    }
                }
                None => {}
            }
            if let Some((track, sink)) = &active {
                let ended = sink.empty();
                let event = Progress {
                    track: track.clone(),
                    position_ms: sink.get_pos().as_millis() as u64,
                    playing: !ended && !sink.is_paused(),
                    ended,
                    error,
                };
                if events.send_blocking(event).is_err() {
                    break;
                }
                if ended {
                    active = None;
                }
            }
        }
    });
    (control, receiver)
}
