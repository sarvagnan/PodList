use super::*;
use std::{path::PathBuf, sync::mpsc::Sender, time::Instant};

pub struct Transport {
    pub now: Option<Track>,
    pub playing: bool,
    loaded: bool,
    commands: Sender<audio::Command>,
    state_file: PathBuf,
    last_save: Instant,
    pub error: Option<String>,
}

impl Transport {
    pub fn new(
        now: Option<Track>,
        state_file: PathBuf,
        muted: bool,
        cx: &mut Context<Player>,
    ) -> Self {
        let generated = std::env::var_os("PODLIST_GPUI_SAMPLE").map(PathBuf::from);
        let (commands, events) = audio::start(muted, generated);
        cx.spawn(async move |this, cx| {
            while let Ok(event) = events.recv().await {
                if this
                    .update(cx, |player, cx| player.progress(event, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        cx.on_release(|player, _| player.save()).detach();
        cx.on_app_quit(|player, _| {
            player.save();
            async {}
        })
        .detach();
        Self {
            now,
            playing: false,
            loaded: false,
            commands,
            state_file,
            last_save: Instant::now(),
            error: None,
        }
    }
}

impl Player {
    pub fn save(&mut self) {
        if let Err(e) = state::save(&self.audio.state_file, &self.lists, self.audio.now.clone()) {
            eprintln!("Could not save local playlist state: {e}");
            self.audio.error = Some(format!("Could not save changes · {e}"));
        } else {
            self.audio.last_save = Instant::now()
        }
    }
    fn active(&self) -> Option<(usize, usize)> {
        self.audio.now.as_ref()?.find(&self.lists)
    }
    fn start_track(&mut self, li: usize, index: usize) {
        let list = &self.lists[li];
        let track = Track::at(list, index);
        let row = &list.rows[index];
        let ms = if row.position_ms >= u64::from(row.duration) * 1000 {
            0
        } else {
            row.position_ms
        };
        self.audio.now = Some(track.clone());
        self.audio.loaded = true;
        self.audio.error = None;
        self.audio.playing = true;
        self.send(audio::Command::Load(track, row.audio_url.clone(), ms));
        self.save();
    }
    fn send(&mut self, command: audio::Command) {
        if self.audio.commands.send(command).is_err() {
            self.audio.error = Some("Playback thread stopped".into());
            self.audio.playing = false;
        }
    }
    fn step(&mut self, delta: isize) {
        if let Some((li, index)) = self.active()
            && let Some(i) = index.checked_add_signed(delta)
            && i < self.lists[li].rows.len()
        {
            self.start_track(li, i)
        }
    }
    pub fn transport(&mut self, action: Action) {
        match action {
            Action::PlaySelected => {
                let list = &self.lists[self.current];
                if let Some(&index) = list.visible.get(list.selected) {
                    if self.active() == Some((self.current, index)) && self.audio.loaded {
                        self.send(audio::Command::Toggle)
                    } else {
                        self.start_track(self.current, index)
                    }
                }
            }
            Action::Toggle => {
                if self.audio.loaded {
                    self.send(audio::Command::Toggle)
                } else if let Some((li, index)) = self.active() {
                    self.start_track(li, index)
                } else {
                    self.transport(Action::PlaySelected)
                }
            }
            Action::Next => self.step(1),
            Action::Previous => self.step(-1),
            Action::Skip(delta) => {
                if let Some((li, index)) = self.active() {
                    let row = &mut self.lists[li].rows[index];
                    if self.audio.loaded {
                        self.send(audio::Command::Seek(delta))
                    } else {
                        row.position_ms = row
                            .position_ms
                            .saturating_add_signed(delta)
                            .min(u64::from(row.duration) * 1000);
                        self.save();
                    }
                }
            }
            _ => unreachable!(),
        }
    }
    fn progress(&mut self, event: audio::Progress, cx: &mut Context<Self>) {
        if self.audio.now.as_ref() != Some(&event.track) {
            return;
        }
        let Some((li, index)) = self.active() else {
            return;
        };
        let row = &mut self.lists[li].rows[index];
        let old = row.position_ms;
        let duration = u64::from(row.duration) * 1000;
        row.position_ms = if event.ended {
            duration
        } else {
            event.position_ms.min(duration)
        };
        let should_save = !event.playing
            || old.abs_diff(row.position_ms) > 1500
            || self.audio.last_save.elapsed().as_secs() >= 10;
        self.audio.playing = event.playing;
        if let Some(error) = event.error {
            self.audio.error = Some(error);
            self.audio.loaded = false;
        }
        if event.ended {
            self.audio.loaded = false;
            self.step(1);
        }
        if should_save {
            self.save()
        }
        cx.notify();
    }

    pub fn bar(&self, cx: &Context<Self>) -> Div {
        let active = self.active();
        let current = active.map(|(li, index)| &self.lists[li].rows[index]);
        let mut bar = div()
            .flex()
            .items_center()
            .gap_3()
            .px_5()
            .h(px(78.))
            .flex_none()
            .bg(rgb(0x1b2935))
            .text_color(rgb(0xffffff));
        if let Some(error) = &self.audio.error {
            bar = bar.child(div().flex_1().truncate().child(error.clone()))
        } else if let Some(row) = current {
            let pos = (row.position_ms / 1000) as u32;
            let ratio = (pos as f32 / row.duration.max(1) as f32).clamp(0., 1.);
            bar = bar.child(artwork(row, 46.)).child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(row.title.clone()),
                    )
                    .child(div().text_color(rgb(0xd5e4ff)).child(format!(
                        "{}   ·   {} / {}",
                        row.podcast,
                        length(pos),
                        length(row.duration)
                    )))
                    .child(
                        div()
                            .h(px(3.))
                            .w_full()
                            .bg(rgb(0x536676))
                            .child(div().h_full().bg(rgb(0xaecaff)).w(relative(ratio))),
                    ),
            )
        } else {
            bar = bar.child(
                div()
                    .flex_1()
                    .child("Select an episode to play   ·   Space"),
            )
        }
        if let Some((li, index)) = active {
            if index > 0 {
                bar = bar.child(self.button("Previous", Action::Previous, cx))
            }
            bar = bar
                .child(self.button("−15 s", Action::Skip(-15000), cx))
                .child(self.button(
                    if self.audio.playing {
                        "Pause"
                    } else {
                        "Resume"
                    },
                    Action::Toggle,
                    cx,
                ))
                .child(self.button("+30 s", Action::Skip(30000), cx));
            if index + 1 < self.lists[li].rows.len() {
                bar = bar.child(self.button("Next", Action::Next, cx))
            }
        }
        let list = &self.lists[self.current];
        if let Some(&index) = list.visible.get(list.selected)
            && active != Some((self.current, index))
        {
            bar = bar.child(self.button("Play selected", Action::PlaySelected, cx))
        }
        bar
    }
}
