//! The floating player bar and the Now Playing drawer, after the web's
//! `AppShell` mini player and `NowPlayingDrawer`: a dark rounded bar inset
//! from the window edges, a flexible centre with balanced sides when wide, and a
//! bottom sheet with the Episode on the left and Up next on the right.

use super::assets::icon;
use super::elsewhere::recently_played;
use super::menus::{SLEEP_MINUTES, SPEEDS, speed_label};
use super::ui::{NARROW_WIDTH, Tip, column, line, marked, time};
use super::*;
use std::{cell::Cell, rc::Rc};

/// The chapter playing at `position`, by index.
pub(super) fn chapter_at(chapters: &[session::Chapter], position: f64) -> Option<usize> {
    chapters.iter().rposition(|c| c.start <= position + 0.5)
}

/// "1×", "1.25×".
fn rate_label(speed: f64) -> String {
    speed_label((speed * 100.).round() as u32)
}

/// The current Chapter's own artwork URL, if it has one. The Episode's
/// artwork shows otherwise, as on the web (`playingArtwork`).
pub(super) fn chapter_art(chapters: &[session::Chapter], position: f64) -> Option<&str> {
    chapter_at(chapters, position)
        .map(|i| chapters[i].art.as_str())
        .filter(|art| !art.is_empty())
}

/// Keyboard focus for the Speed and Sleep menus. Handles outlive frames so
/// a menu can take focus as it opens and give it back when it closes.
#[derive(Default)]
pub(super) struct MenuFocus {
    items: Vec<FocusHandle>,
    triggers: Vec<FocusHandle>,
    opener: Option<FocusHandle>,
}

#[derive(Clone, Copy)]
enum MenuSlot {
    Item(usize),
    Trigger(usize),
}

/// Where focus lands as a menu opens.
#[derive(Clone, Copy, Debug, PartialEq)]
enum MenuStart {
    /// Opened with the pointer: focus stays on the pill.
    Pointer,
    First,
    Last,
    Checked,
}

/// The item a key moves to in a menu of `len` items, wrapping at the ends.
fn menu_step(key: &str, current: usize, len: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    match key {
        "down" => Some((current + 1) % len),
        "up" => Some((current + len - 1) % len),
        "home" | "pageup" => Some(0),
        "end" | "pagedown" => Some(len - 1),
        _ => None,
    }
}

/// One row of the Speed menu.
#[derive(Debug, Clone, Copy, PartialEq)]
enum SpeedItem {
    /// What a pick is saved for: this Podcast, or all of them.
    For { podcast: bool },
    /// No speed of its own for this Podcast.
    LikeAll,
    /// In hundredths.
    Rate(u32),
}

/// The Speed menu and the row that is checked besides the choice of what it is for. While
/// another Device is controlled there is no such choice: it does with a speed what a pick
/// there does.
fn speed_items(player: &session::Player, podcast: bool) -> (Vec<SpeedItem>, Option<usize>) {
    let scoped = !player.podcast_id.is_empty() && !player.elsewhere.is_shown();
    let mut items = Vec::new();
    if scoped {
        items.extend([false, true].map(|podcast| SpeedItem::For { podcast }));
        if podcast {
            items.push(SpeedItem::LikeAll);
        }
    }
    items.extend(SPEEDS.map(SpeedItem::Rate));
    let current = match (scoped, podcast) {
        (false, _) => Some(player.speed),
        (true, false) => Some(player.all_speed),
        (true, true) => player.podcast_speed,
    };
    let checked = items.iter().position(|item| match (*item, current) {
        (SpeedItem::Rate(h), Some(speed)) => (h as f64 / 100. - speed).abs() < 0.01,
        (SpeedItem::LikeAll, None) => true,
        _ => false,
    });
    (items, checked)
}

/// What the sleep timer will do, after the web's `sleepLabel`; `short` is
/// the bar's `shortSleepLabel`.
fn sleep_label(player: &session::Player, short: bool) -> String {
    let minutes = (player.sleep_left / 60.).ceil().max(1.) as u32;
    if !player.sleep {
        return if short { "Off" } else { "Sleep" }.into();
    }
    match (player.sleep_mode.as_str(), short) {
        ("timer", true) => format!("{minutes}m"),
        ("timer", false) => format!("{minutes} min left"),
        ("chapter", true) => "Chapter".into(),
        ("chapter", false) => "End of Chapter".into(),
        ("episode", true) => "Episode".into(),
        ("episode", false) => "End of Episode".into(),
        _ => "On".into(),
    }
}

/// One row of the Sleep menu and the `sleep` command it sends.
#[derive(Debug, PartialEq)]
struct SleepChoice {
    label: String,
    value: &'static str,
    number: f64,
}

/// The Sleep menu, as on the web: the timers, the end of this Chapter when
/// there are Chapters, the end of this Episode, and Turn off while on.
fn sleep_choices(player: &session::Player) -> Vec<SleepChoice> {
    let choice = |label: String, value, number| SleepChoice {
        label,
        value,
        number,
    };
    let mut choices = SLEEP_MINUTES
        .iter()
        .map(|&m| choice(format!("In {m} minutes"), "", m as f64))
        .collect::<Vec<_>>();
    if !player.chapter_list.is_empty() {
        choices.push(choice("At the end of this Chapter".into(), "chapter", 0.));
    }
    choices.push(choice("At the end of this Episode".into(), "", -1.));
    if player.sleep {
        choices.push(choice("Turn off".into(), "", 0.));
    }
    choices
}

impl Client {
    /// The artwork to show for the playing position: the Chapter's own once
    /// it has loaded, else the Episode's, so a missing or slow Chapter image
    /// never blanks the player. Chapter images are only fetched while
    /// something plays, never for a paused Episode restored at launch.
    fn playing_art(&self) -> &str {
        let player = &self.player;
        let Some(url) = chapter_art(&player.chapter_list, player.position) else {
            return &player.art;
        };
        let mut covers = self.covers.borrow_mut();
        let loaded = covers.get(url).map(Option::is_some);
        match loaded {
            Some(true) => url,
            Some(false) => &player.art,
            None if player.playing || player.buffering => {
                covers.insert(url.to_owned(), None);
                send("cover", url, "", 0.);
                &player.art
            }
            None => &player.art,
        }
    }

    /// The Playlist the player is in, with its Entry count, for Up next.
    fn playing_list(&self) -> Option<(&str, usize)> {
        self.library
            .items
            .iter()
            .find(|i| i.scope == "playlist" && i.key == self.player.key)
            .map(|i| (i.name.as_str(), i.count))
    }

    /// One of the times beside the seek bar. A guess says so, and why.
    fn scrubber_time(&self, id: (&'static str, usize), text: String, guess: bool) -> Stateful<Div> {
        div()
            .id(id)
            .min_w(px(56.))
            .flex()
            .child(marked(guess, text))
            .when(guess, |d| {
                d.tooltip(|_, cx| {
                    cx.new(|_| {
                        Tip(
                            "Approximate. This audio file doesn’t say exactly where its times are."
                                .into(),
                        )
                    })
                    .into()
                })
            })
    }

    /// What a screen reader says of the seek bar.
    pub(super) fn position_label(&self) -> String {
        let player = &self.player;
        let say = |guess: bool, seconds: f64| {
            let about = if guess { "about " } else { "" };
            format!("{about}{}", time(seconds))
        };
        format!(
            "{} of {}",
            say(player.position_approximate, player.position),
            say(player.duration_approximate, player.duration)
        )
    }

    /// The seek bar: elapsed time, a 4 px track with chapter ticks and a
    /// thumb, then time remaining. Click or arrow keys seek.
    fn scrubber(&self, id: &'static str) -> Div {
        let p = self.colors;
        let player = &self.player;
        // Another Device's Position only shows, until that one is controlled.
        let worked = player.elsewhere.is_worked();
        let duration = player.duration;
        let progress = (player.position / duration.max(1.)).clamp(0., 1.) as f32;
        let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let measured = bounds.clone();
        let remaining = (duration - player.position).max(0.);
        let ticks = player
            .chapter_list
            .iter()
            .filter(|c| c.start > 0. && duration > 0.)
            .map(|c| {
                div()
                    .absolute()
                    .left(relative((c.start / duration).clamp(0., 1.) as f32))
                    .w(px(2.))
                    .h(px(10.))
                    .rounded_full()
                    .bg(rgb(p.player_muted))
            })
            .collect::<Vec<_>>();
        line()
            .gap_2()
            .text_size(p.small())
            .text_color(rgb(p.player_muted))
            .child(
                self.scrubber_time((id, 0), time(player.position), player.position_approximate)
                    .justify_end(),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .on_children_prepainted(move |items, _, _| {
                        if let Some(b) = items.first() {
                            measured.set(*b)
                        }
                    })
                    .child(
                        div()
                            .id(id)
                            .role(match worked {
                                true => Role::Slider,
                                false => Role::ProgressIndicator,
                            })
                            .aria_label("Playback position")
                            .aria_min_numeric_value(0.)
                            .aria_max_numeric_value(duration)
                            .aria_numeric_value(player.position)
                            .aria_value(self.position_label())
                            .relative()
                            .flex()
                            .items_center()
                            .h(px(24.))
                            .w_full()
                            .when(worked, |s| {
                                s.tab_index(0)
                                    .aria_numeric_value_step(15.)
                                    .on_key_down(move |event, _, cx| {
                                        match event.keystroke.key.as_str() {
                                            "left" | "down" => send("skip", "", "", -15.),
                                            "right" | "up" => send("skip", "", "", 15.),
                                            "home" => send("seek", "", "", 0.),
                                            "end" if duration > 0. => {
                                                send("seek", "", "", duration)
                                            }
                                            _ => return,
                                        }
                                        cx.stop_propagation();
                                    })
                                    .on_a11y_action(AccessibleAction::Increment, |_, _, _| {
                                        send("skip", "", "", 15.)
                                    })
                                    .on_a11y_action(AccessibleAction::Decrement, |_, _, _| {
                                        send("skip", "", "", -15.)
                                    })
                                    .focus_visible(move |s| {
                                        s.border_1().border_color(rgb(p.player_fg))
                                    })
                                    .rounded_md()
                                    .cursor_pointer()
                                    .on_click(move |e, _, _| {
                                        if matches!(e, ClickEvent::Keyboard(_)) {
                                            return;
                                        }
                                        let b = bounds.get();
                                        if b.size.width > px(0.) && duration > 0. {
                                            let fraction = ((e.position().x - b.origin.x)
                                                / b.size.width)
                                                .clamp(0., 1.);
                                            send("seek", "", "", fraction as f64 * duration);
                                        }
                                    })
                            })
                            .child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .right_0()
                                    .h(px(4.))
                                    .rounded_full()
                                    .bg(rgb(p.player_track)),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .w(relative(progress))
                                    .h(px(4.))
                                    .rounded_full()
                                    .bg(rgb(p.progress)),
                            )
                            .children(ticks)
                            .children(worked.then(|| {
                                div()
                                    .absolute()
                                    .left(relative(progress))
                                    .ml(px(-6.))
                                    .size(px(12.))
                                    .rounded_full()
                                    .bg(rgb(p.player_fg))
                            })),
                    ),
            )
            .child(self.scrubber_time(
                (id, 1),
                format!("−{}", time(remaining)),
                player.remaining_approximate,
            ))
    }

    /// A round control on the dark bar.
    fn player_round(
        &self,
        id: &'static str,
        name: &'static str,
        label: impl Into<SharedString>,
        side: f32,
    ) -> Stateful<Div> {
        let p = self.colors;
        p.round_base(id, name, label, side, p.player_fg)
            .hover(move |s| s.bg(rgb(p.player_track)))
    }

    /// −15, Play or Pause, +30.
    fn transport_buttons(&self, side: f32, toggle: f32, prefix: &'static str) -> Div {
        let p = self.colors;
        let player = &self.player;
        let (back, play, forward) = match prefix {
            "np" => ("np-back", "np-toggle", "np-forward"),
            _ => ("skip-back", "play-pause", "skip-forward"),
        };
        let label = if player.buffering {
            "Loading"
        } else if player.playing {
            "Pause"
        } else {
            "Play"
        };
        line()
            .gap_1()
            .child(
                self.player_round(back, "rotate-ccw", "Back 15 seconds", side)
                    .on_click(|_, _, _| send("skip", "", "", -15.)),
            )
            .child(
                div()
                    .id(play)
                    .role(Role::Button)
                    .aria_label(label)
                    .aria_keyshortcuts("Space")
                    .tab_index(0)
                    .focus_visible(move |s| s.border_2().border_color(rgb(p.progress)))
                    .tooltip(move |_, cx| cx.new(|_| super::ui::Tip(label.into())).into())
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(toggle))
                    .rounded_full()
                    .cursor_pointer()
                    .bg(rgb(p.player_fg))
                    .hover(|s| s.opacity(0.9))
                    .on_click(|_, _, _| send("toggle", "", "", 0.))
                    .child(icon(
                        if player.buffering {
                            "loader-circle"
                        } else if player.playing {
                            "pause-fill"
                        } else {
                            "play-fill"
                        },
                        (toggle * 0.45).round(),
                        p.player,
                    )),
            )
            .child(
                self.player_round(forward, "rotate-cw", "Forward 30 seconds", side)
                    .on_click(|_, _, _| send("skip", "", "", 30.)),
            )
    }

    /// A focus handle that lasts across frames: menu item `i`, or the pill
    /// `trigger`. Created on first use.
    fn menu_handle(&self, slot: MenuSlot, cx: &mut App) -> FocusHandle {
        let mut focus = self.player_focus.borrow_mut();
        let list = match slot {
            MenuSlot::Item(_) => &mut focus.items,
            MenuSlot::Trigger(_) => &mut focus.triggers,
        };
        let i = match slot {
            MenuSlot::Item(i) | MenuSlot::Trigger(i) => i,
        };
        while list.len() <= i {
            list.push(cx.focus_handle().tab_index(0).tab_stop(true));
        }
        list[i].clone()
    }

    /// Open the speed (`speed`) or sleep menu from pill `trigger`, moving
    /// keyboard focus into it as the web's menus do.
    fn open_player_menu(
        &mut self,
        speed: bool,
        trigger: usize,
        start: MenuStart,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.speed_menu = speed;
        self.timer = !speed;
        self.speed_for_podcast = false;
        let (items, checked) = speed_items(&self.player, false);
        let len = if speed {
            items.len()
        } else {
            sleep_choices(&self.player).len()
        };
        let target = match start {
            MenuStart::Pointer => None,
            MenuStart::First => Some(0),
            MenuStart::Last => len.checked_sub(1),
            MenuStart::Checked => checked.or(Some(0)),
        };
        let opener = self.menu_handle(MenuSlot::Trigger(trigger), cx);
        self.player_focus.borrow_mut().opener = Some(opener);
        if let Some(i) = target {
            self.menu_handle(MenuSlot::Item(i), cx).focus(window, cx);
        }
        cx.notify();
    }

    #[cfg(all(test, feature = "capture", debug_assertions))]
    pub(super) fn open_speed_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_player_menu(true, 0, MenuStart::Checked, window, cx);
    }

    /// Close the player menus and give focus back to the pill that opened them.
    fn close_player_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.speed_menu = false;
        self.timer = false;
        if let Some(opener) = self.player_focus.borrow_mut().opener.take() {
            opener.focus(window, cx);
        }
        cx.notify();
    }

    /// The speed and sleep pills; their menus open above the bar. The bar
    /// (`prefix` "bar") uses the web's short sleep labels.
    fn player_menus(&self, prefix: &'static str, cx: &mut Context<Self>) -> Div {
        let p = self.colors;
        let player = &self.player;
        let short = prefix != "np";
        let pill = move |id: &'static str| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_description("Opens a menu")
                .focus_visible(move |s| s.border_2().border_color(rgb(p.progress)))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .gap_1p5()
                .h(px(44.))
                .px_3()
                .rounded_full()
                .cursor_pointer()
                .bg(rgb(p.player_track))
                .text_color(rgb(p.player_fg))
                .text_size(p.row_text())
                .font_weight(FontWeight::MEDIUM)
                .hover(|s| s.opacity(0.85))
        };
        // Pills 0 and 1 are the bar's, 2 and 3 the drawer's.
        let (speed_id, sleep_id, first) = match prefix {
            "np" => ("np-speed", "np-sleep", 2),
            _ => ("speed", "sleep", 0),
        };
        let open = move |speed: bool| {
            let trigger = first + usize::from(!speed);
            move |this: &mut Self, e: &ClickEvent, window: &mut Window, cx: &mut Context<Self>| {
                if (speed && this.speed_menu) || (!speed && this.timer) {
                    this.close_player_menu(window, cx);
                } else {
                    // Speed always lands on the checked rate, like the web.
                    let start = match (e, speed) {
                        (_, true) => MenuStart::Checked,
                        (ClickEvent::Keyboard(_), false) => MenuStart::First,
                        _ => MenuStart::Pointer,
                    };
                    this.open_player_menu(speed, trigger, start, window, cx);
                }
            }
        };
        let arrows = move |speed: bool| {
            let trigger = first + usize::from(!speed);
            move |this: &mut Self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>| {
                let start = match e.keystroke.key.as_str() {
                    "down" => MenuStart::First,
                    "up" => MenuStart::Last,
                    _ => return,
                };
                this.open_player_menu(speed, trigger, start, window, cx);
                cx.stop_propagation();
            }
        };
        let sleep_text = sleep_label(player, short);
        let moon = !short || !player.sleep || player.sleep_mode == "timer";
        line()
            .gap_2()
            .child(
                pill(speed_id)
                    .track_focus(&self.menu_handle(MenuSlot::Trigger(first), cx))
                    .aria_label(format!("Speed: {}", rate_label(player.speed)))
                    .aria_expanded(self.speed_menu)
                    .min_w(px(56.))
                    .on_click(cx.listener(open(true)))
                    .on_key_down(cx.listener(arrows(true)))
                    .child(rate_label(player.speed)),
            )
            .child(
                pill(sleep_id)
                    .track_focus(&self.menu_handle(MenuSlot::Trigger(first + 1), cx))
                    .aria_label(if player.sleep {
                        format!("Sleep timer: {}", sleep_label(player, false))
                    } else {
                        "Sleep timer".to_owned()
                    })
                    .aria_expanded(self.timer)
                    .min_w(px(80.))
                    .on_click(cx.listener(open(false)))
                    .on_key_down(cx.listener(arrows(false)))
                    .when(moon, |s| {
                        s.child(icon(
                            "moon",
                            16.,
                            if player.sleep {
                                p.progress
                            } else {
                                p.player_fg
                            },
                        ))
                    })
                    .child(sleep_text),
            )
    }

    /// The open speed or sleep menu, as a dark popup. ↑ ↓ Home End move
    /// between items, Return or Space chooses, Escape or Tab closes, and
    /// focus goes back to the pill.
    fn player_popup(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let p = self.colors;
        if !self.speed_menu && !self.timer {
            return None;
        }
        let (speeds, chosen) = speed_items(&self.player, self.speed_for_podcast);
        let len = if self.speed_menu {
            speeds.len()
        } else {
            sleep_choices(&self.player).len()
        };
        let handles = (0..len)
            .map(|i| self.menu_handle(MenuSlot::Item(i), cx))
            .collect::<Vec<_>>();
        let item = |i: usize, id: SharedString, label: String, checked: Option<bool>| {
            div()
                .id(id)
                .track_focus(&handles[i])
                .role(if checked.is_some() {
                    Role::MenuItemRadio
                } else {
                    Role::MenuItem
                })
                .when_some(checked, |s, on| {
                    s.aria_toggled(if on { Toggled::True } else { Toggled::False })
                })
                .aria_label(label.clone())
                .aria_position_in_set(i + 1)
                .aria_size_of_set(len)
                .flex()
                .flex_none()
                .items_center()
                .gap_2()
                .h(px(36.))
                .px_3()
                .rounded_lg()
                .cursor_pointer()
                .hover(move |s| s.bg(rgb(p.player_track)))
                .focus(move |s| s.bg(rgb(p.player_track)))
                .child(div().w(px(16.)).when(checked == Some(true), |s| {
                    s.child(icon("check", 16., p.player_fg))
                }))
                .child(label)
        };
        let keys = handles.clone();
        let popup = |label: String| {
            div()
                .id("player-menu")
                .role(Role::Menu)
                .aria_label(label)
                .absolute()
                .bottom(px(100.))
                .right(px(28.))
                .w(px(256. * p.zoom.max(1.)))
                .max_h(relative(0.78))
                .overflow_y_scroll()
                .p_1()
                .flex()
                .flex_col()
                .rounded_xl()
                .border_1()
                .border_color(rgb(p.player_track))
                .bg(rgb(p.player))
                .text_color(rgb(p.player_fg))
                .text_size(p.row_text())
                .shadow_lg()
                .occlude()
                .on_key_down(cx.listener(move |this, e: &KeyDownEvent, window, cx| {
                    let key = e.keystroke.key.as_str();
                    if matches!(key, "escape" | "tab") {
                        this.close_player_menu(window, cx);
                        cx.stop_propagation();
                        return;
                    }
                    let current = keys.iter().position(|h| h.is_focused(window));
                    let next = match current {
                        Some(i) => menu_step(key, i, keys.len()),
                        None if matches!(key, "down" | "home") => Some(0),
                        None if matches!(key, "up" | "end") => keys.len().checked_sub(1),
                        None => None,
                    };
                    if let Some(next) = next {
                        keys[next].focus(window, cx);
                        cx.stop_propagation();
                    }
                }))
        };
        if self.speed_menu {
            let podcast = self.speed_for_podcast;
            let own = self.player.podcast_speed.filter(|_| !podcast);
            let (scopes, rest): (Vec<_>, Vec<_>) = speeds
                .into_iter()
                .enumerate()
                .partition(|(_, s)| matches!(s, SpeedItem::For { .. }));
            let scoped = !scopes.is_empty();
            let scopes = scopes.into_iter().map(|(i, s)| {
                let this = s == SpeedItem::For { podcast: true };
                let on = this == podcast;
                let (id, label) = match this {
                    true => ("speed-podcast", "This podcast"),
                    false => ("speed-all", "All podcasts"),
                };
                div()
                    .id(id)
                    .track_focus(&handles[i])
                    .role(Role::MenuItemRadio)
                    .aria_toggled(if on { Toggled::True } else { Toggled::False })
                    .aria_label(format!("For {}", label.to_lowercase()))
                    .aria_position_in_set(i + 1)
                    .aria_size_of_set(len)
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .h(px(32.))
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(if on { p.player } else { p.player_track }))
                    .cursor_pointer()
                    .text_size(p.small())
                    .whitespace_nowrap()
                    .text_color(rgb(if on { p.player_fg } else { p.player_muted }))
                    .when(on, |s| {
                        s.bg(rgb(p.player)).font_weight(FontWeight::SEMIBOLD)
                    })
                    .focus_visible(move |s| s.border_color(rgb(p.player_fg)))
                    .on_click(cx.listener(move |client, _, _, cx| {
                        client.speed_for_podcast = this;
                        cx.notify();
                    }))
                    .child(label)
            });
            let scopes: Vec<_> = scopes.collect();
            let rates = rest.into_iter().map(|(i, s)| {
                let (id, label, rate) = match s {
                    SpeedItem::Rate(h) => (format!("speed-{h}"), speed_label(h), h as f64 / 100.),
                    _ => (
                        "speed-like-all".into(),
                        format!(
                            "Same as all podcasts ({})",
                            rate_label(self.player.all_speed)
                        ),
                        0.,
                    ),
                };
                let scope = match (s, podcast) {
                    (SpeedItem::LikeAll, _) => "likeAll",
                    (_, true) => "podcast",
                    (_, false) => "",
                };
                item(i, id.into(), label, Some(chosen == Some(i))).on_click(cx.listener(
                    move |this, _, window, cx| {
                        super::queue::post("speed", scope, "", rate);
                        this.close_player_menu(window, cx);
                    },
                ))
            });
            return Some(
                popup("Playback speed".into())
                    .when(scoped, |s| {
                        s.child(
                            line()
                                .flex_none()
                                .gap_1()
                                .p_1()
                                .mb_1()
                                .rounded_lg()
                                .bg(rgb(p.player_track))
                                .children(scopes),
                        )
                        .children(own.map(|speed| {
                            let text =
                                format!("This podcast uses its own speed ({})", rate_label(speed));
                            div()
                                .id("speed-own")
                                .role(Role::Note)
                                .aria_label(text.clone())
                                .flex_none()
                                .px_3()
                                .py_1()
                                .text_size(p.small())
                                .text_color(rgb(p.player_muted))
                                .child(text)
                        }))
                    })
                    .children(rates),
            );
        }
        let title = if self.player.sleep {
            format!("Sleep timer: {}", sleep_label(&self.player, false))
        } else {
            "Sleep timer".to_owned()
        };
        Some(
            popup(title).children(sleep_choices(&self.player).into_iter().enumerate().map(
                |(i, choice)| {
                    let SleepChoice {
                        label,
                        value,
                        number,
                    } = choice;
                    let off = value.is_empty() && number == 0.;
                    item(i, SharedString::from(format!("sleep-{i}")), label, None)
                        .when(off, |s| s.text_color(rgb(p.warning)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            send("sleep", "", value, number);
                            this.close_player_menu(window, cx);
                        }))
                },
            )),
        )
    }

    /// The chapter line: previous, the chapter title, next.
    fn chapter_line(&self, prefix: &'static str) -> Option<Div> {
        let p = self.colors;
        let player = &self.player;
        if player.chapter_list.is_empty() {
            return None;
        }
        let title = chapter_at(&player.chapter_list, player.position)
            .map(|i| player.chapter_list[i].title.clone())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "Chapters".into());
        let (prev, next) = match prefix {
            "np" => ("np-chapter-prev", "np-chapter-next"),
            _ => ("chapter-prev", "chapter-next"),
        };
        let worked = player.elsewhere.is_worked();
        let small = |id: &'static str, name: &'static str, label: &'static str, n: f64| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .tab_index(0)
                .tooltip(move |_, cx| cx.new(|_| super::ui::Tip(label.into())).into())
                .flex()
                .items_center()
                .justify_center()
                .size(px(24.))
                .rounded_md()
                .cursor_pointer()
                .hover(move |s| s.bg(rgb(p.player_track)))
                .on_click(move |_, _, _| send("chapter", "", "", n))
                .child(icon(name, 14., p.progress))
        };
        Some(
            line()
                .justify_center()
                .gap_1()
                .h(px(24. * p.zoom.max(1.)))
                .text_size(p.small())
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(p.progress))
                .children(worked.then(|| small(prev, "skip-back-fill", "Previous Chapter", -1.)))
                .child(div().min_w_0().truncate().child(title))
                .children(worked.then(|| small(next, "skip-forward-fill", "Next Chapter", 1.))),
        )
    }

    /// The floating player bar, or nothing until something plays.
    pub(super) fn transport(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let p = self.colors;
        let player = &self.player;
        if player.id.is_empty() {
            return None;
        }
        let worked = player.elsewhere.is_worked();
        let under = recently_played(&player.elsewhere, super::elsewhere::now())
            .unwrap_or_else(|| player.podcast.clone());
        let scale = p.zoom.max(1.);
        let side = 282. * scale;
        let wide = self.width() - 28. >= (NARROW_WIDTH + 96.) * scale;
        let artwork = div()
            .id("now-playing")
            .role(Role::Button)
            .aria_label(format!("Open Now Playing: {}", player.title))
            .aria_expanded(self.expanded)
            .tab_index(0)
            .rounded_xl()
            .cursor_pointer()
            .focus_visible(move |s| s.border_2().border_color(rgb(p.progress)))
            .on_click(cx.listener(|this, _, _, cx| this.toggle_now_playing(cx)))
            .child(self.cover(&player.podcast, self.playing_art(), 56.));
        let left = line()
            .gap_1()
            .when(wide, |s| s.w(px(side)).flex_none())
            .child(artwork)
            .children(worked.then(|| self.transport_buttons(44., 44., "bar")));
        let title = div()
            .id("now-title")
            .role(Role::Button)
            .aria_label(format!("{}, {under}", player.title))
            .cursor_pointer()
            .min_w_0()
            .flex()
            .flex_col()
            .items_center()
            .on_click(cx.listener(|this, _, _, cx| this.toggle_now_playing(cx)))
            .child(
                div()
                    .max_w_full()
                    .truncate()
                    .text_size(p.row_text())
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(player.title.clone()),
            )
            .child(
                div()
                    .max_w_full()
                    .truncate()
                    .text_size(p.small())
                    .text_color(rgb(p.player_muted))
                    .child(under),
            );
        let centre = column()
            .flex_1()
            .min_w_0()
            .child(
                column()
                    .min_h(px(60. * scale))
                    .flex_none()
                    .justify_center()
                    .min_w_0()
                    .children(self.chapter_line("bar"))
                    .child(title),
            )
            .child(self.scrubber("seek"));
        let up_next = self.playing_list().map(|(name, count)| {
            let label = format!("Up next: {count} in {name}");
            div()
                .id("up-next")
                .role(Role::Button)
                .aria_label(label.clone())
                .tab_index(0)
                .tooltip(move |_, cx| cx.new(|_| super::ui::Tip(label.clone().into())).into())
                .flex()
                .items_center()
                .gap_1p5()
                .min_h(px(44.))
                .min_w_0()
                .px_1()
                .rounded_lg()
                .cursor_pointer()
                .hover(move |s| s.bg(rgb(p.player_track)))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.expanded = true;
                    cx.notify()
                }))
                .child(icon("list-music", 16., p.player_fg))
                .child(
                    column()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .text_size(p.row_text())
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(name.to_owned()),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(p.small())
                                .text_color(rgb(p.player_muted))
                                .child(format!("{count} in Playlist")),
                        ),
                )
        });
        let right = line()
            .gap_2()
            .justify_end()
            .min_w_0()
            .when(wide, |s| s.w(px(side)).flex_none())
            .children(worked.then(|| self.player_menus("bar", cx).flex_none()))
            .children(up_next);
        let bar = div()
            .id("player")
            .role(Role::Region)
            .aria_label("Now playing")
            .flex_none()
            .mx(px(14.))
            .mb(px(12.))
            .mt_1()
            .px(px(14.))
            .py_2()
            .rounded_2xl()
            .border_1()
            .border_color(rgb(p.player_track))
            .bg(rgb(p.player))
            .text_color(rgb(p.player_fg))
            .shadow_lg()
            .children(self.elsewhere_line("bar", cx).map(|line| line.pb_1p5()));
        Some(if wide {
            bar.child(line().gap_3().child(left).child(centre).child(right))
        } else {
            bar.child(
                column()
                    .gap_1()
                    .child(line().gap_3().child(left).child(centre))
                    .child(right),
            )
        })
    }

    /// The menus' popup, drawn above everything else in the window.
    pub(super) fn transport_popup(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        (!self.player.id.is_empty())
            .then(|| self.player_popup(cx))
            .flatten()
    }

    /// Now Playing: a dark bottom sheet over a dimmed window. Wide windows
    /// show the Episode and Up next side by side, like the web drawer.
    pub(super) fn drawer(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let player = &self.player;
        let worked = player.elsewhere.is_worked();
        let under = recently_played(&player.elsewhere, super::elsewhere::now())
            .unwrap_or_else(|| player.podcast.clone());
        let wide = self.width() >= NARROW_WIDTH;
        let side = (self.width() * 0.3).clamp(160., 320.);
        let status = if player.buffering {
            Some("Loading…".to_owned())
        } else if player.sleep {
            Some(format!("Sleep timer: {}", sleep_label(player, false)))
        } else {
            None
        };
        let episode = column()
            .flex_none()
            .items_center()
            .gap_5()
            .px_6()
            .pb_8()
            .w_full()
            .max_w(px(448.))
            .child(self.cover(&player.podcast, self.playing_art(), side))
            .children(self.chapter_line("np").map(|l| l.w_full()))
            .child(
                column()
                    .w_full()
                    .items_center()
                    .child(
                        div()
                            .id("np-title")
                            .role(Role::Heading)
                            .text_size(px(20. * p.zoom))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_center()
                            .child(player.title.clone()),
                    )
                    .child(
                        div()
                            .mt_1()
                            .max_w_full()
                            .truncate()
                            .text_size(p.small())
                            .text_color(rgb(p.player_muted))
                            .child(under),
                    ),
            )
            .child(div().w_full().child(self.scrubber("np-seek")))
            .children(self.elsewhere_line("np", cx).map(|line| {
                line.pl(px(14.))
                    .pr_2()
                    .py_2()
                    .rounded_2xl()
                    .border_1()
                    .border_color(rgb(p.player_track))
            }))
            .when_some(status, |s, text| {
                s.child(
                    div()
                        .id("np-status")
                        .role(Role::Status)
                        .text_size(p.small())
                        .text_color(rgb(p.player_muted))
                        .child(text),
                )
            })
            .children(worked.then(|| self.transport_buttons(56., 72., "np").gap_6()))
            .children(worked.then(|| self.player_menus("np", cx)))
            .child(
                line()
                    .flex_wrap()
                    .justify_center()
                    .gap_2()
                    .children((!player.elsewhere.is_shown()).then(|| {
                        self.player_round("np-stop", "square-fill", "Stop", 44.)
                            .bg(rgb(p.player_track))
                            .on_click(|_, _, _| send("stop", "", "", 0.))
                    }))
                    .child({
                        let id = player.id.clone();
                        self.player_round("np-copy", "link", "Copy Episode link", 44.)
                            .bg(rgb(p.player_track))
                            .on_click(move |_, _, _| send("copy", &id, "", 0.))
                    }),
            )
            .when(!player.chapter_list.is_empty(), |s| {
                let playing = chapter_at(&player.chapter_list, player.position);
                s.child(
                    div()
                        .id("np-chapters")
                        .role(Role::List)
                        .aria_label("Chapters")
                        .w_full()
                        .flex()
                        .flex_col()
                        .children(player.chapter_list.iter().enumerate().map(|(i, c)| {
                            let current = Some(i) == playing;
                            let start = c.start;
                            div()
                                .id(("np-chapter", i))
                                .role(Role::ListItem)
                                .aria_label(format!("{} {}", time(c.start), c.title))
                                .aria_selected(current)
                                .flex()
                                .items_center()
                                .gap_3()
                                .min_h(px(48.))
                                .px_3()
                                .rounded_xl()
                                .when(current, |s| s.bg(rgb(p.player_track)))
                                .when(worked, |s| {
                                    s.tab_index(0)
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(rgb(p.player_track)))
                                        .on_click(move |_, _, _| send("seek", "", "", start))
                                })
                                .child(
                                    div()
                                        .min_w(px(56.))
                                        .text_size(p.small())
                                        .text_color(rgb(p.player_muted))
                                        .child(time(c.start)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .text_size(p.row_text())
                                        .when(current, |s| s.font_weight(FontWeight::SEMIBOLD))
                                        .child(c.title.clone()),
                                )
                        })),
                )
            })
            // Show notes on a card surface, so the notes' own text and link
            // colours keep their contrast inside the dark drawer.
            .when(!player.notes.trim().is_empty(), |s| {
                s.child(
                    column()
                        .w_full()
                        .gap_2()
                        .p_4()
                        .rounded_2xl()
                        .bg(rgb(p.card))
                        .text_color(rgb(p.ink))
                        .child(
                            div()
                                .id("np-notes-heading")
                                .role(Role::Heading)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("Show notes"),
                        )
                        .child(self.notes_body(&player.notes, &player.id, player.duration)),
                )
            });
        let queue = div()
            .flex()
            .flex_col()
            .min_h(px(320.))
            .w_full()
            .max_w(px(448.))
            .when(wide, |s| s.h_full())
            .when(!wide, |s| s.flex_none().h(px(380.)))
            .child(self.up_next(cx));
        let content = if wide {
            line()
                .items_start()
                .justify_center()
                .gap_12()
                .px_6()
                .size_full()
                .child(
                    div()
                        .id("np-episode-scroll")
                        .flex()
                        .flex_col()
                        .items_center()
                        .flex_1()
                        .max_w(px(448.))
                        .h_full()
                        .overflow_y_scroll()
                        .child(episode),
                )
                .child(queue)
                .into_any_element()
        } else {
            div()
                .id("np-scroll")
                .flex()
                .flex_col()
                .items_center()
                .size_full()
                .overflow_y_scroll()
                .child(episode)
                .child(queue)
                .into_any_element()
        };
        let close = cx.listener(|this: &mut Self, _: &ClickEvent, window: &mut Window, cx| {
            this.expanded = false;
            this.speed_menu = false;
            this.timer = false;
            this.focus.focus(window, cx);
            cx.notify();
        });
        div()
            .id("now-playing-drawer")
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .justify_end()
            .bg(gpui::black().opacity(0.5))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .id("now-playing-sheet")
                    .role(Role::Dialog)
                    .aria_label("Now Playing")
                    .flex()
                    .flex_col()
                    .h(relative(0.94))
                    .w_full()
                    .rounded_t_3xl()
                    .bg(rgb(p.player))
                    .text_color(rgb(p.player_fg))
                    .shadow_lg()
                    .child(
                        line()
                            .flex_none()
                            .justify_between()
                            .px_4()
                            .pt_3()
                            .pb_2()
                            .child(
                                self.player_round(
                                    "np-close",
                                    "chevron-down",
                                    "Close Now Playing",
                                    44.,
                                )
                                .on_click(close),
                            )
                            .child(
                                div()
                                    .text_size(p.row_text())
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Now Playing"),
                            )
                            .child(div().size(px(44.))),
                    )
                    .child(div().flex_1().min_h_0().child(content)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // `gpui::*` brings its own `test` attribute; these are plain unit tests.
    use core::prelude::v1::test;

    #[test]
    fn chapter_at_finds_the_last_started_chapter() {
        let chapters = [0., 60., 120.].map(|start| session::Chapter {
            start,
            ..Default::default()
        });
        assert_eq!(chapter_at(&chapters, 0.), Some(0));
        assert_eq!(chapter_at(&chapters, 59.), Some(0));
        assert_eq!(chapter_at(&chapters, 59.6), Some(1));
        assert_eq!(chapter_at(&chapters, 500.), Some(2));
        assert_eq!(chapter_at(&[], 5.), None);
    }

    #[test]
    fn rates_read_like_the_speed_menu() {
        assert_eq!(rate_label(1.), speed_label(100));
        assert_eq!(rate_label(1.25), speed_label(125));
    }

    #[test]
    fn chapter_art_is_the_playing_chapters_own_or_none() {
        let chapters = [
            (0., "https://example.org/a.jpg"),
            (60., ""),
            (120., "https://example.org/c.jpg"),
        ]
        .map(|(start, art)| session::Chapter {
            start,
            art: art.into(),
            ..Default::default()
        });
        assert_eq!(
            chapter_art(&chapters, 10.),
            Some("https://example.org/a.jpg")
        );
        // A Chapter without artwork falls back to the Episode's, not the last Chapter's.
        assert_eq!(chapter_art(&chapters, 90.), None);
        assert_eq!(
            chapter_art(&chapters, 130.),
            Some("https://example.org/c.jpg")
        );
        assert_eq!(chapter_art(&[], 10.), None);
    }

    #[test]
    fn menu_keys_wrap_and_jump() {
        assert_eq!(menu_step("down", 0, 3), Some(1));
        assert_eq!(menu_step("down", 2, 3), Some(0));
        assert_eq!(menu_step("up", 0, 3), Some(2));
        assert_eq!(menu_step("home", 2, 3), Some(0));
        assert_eq!(menu_step("end", 0, 3), Some(2));
        assert_eq!(menu_step("left", 1, 3), None);
        assert_eq!(menu_step("down", 0, 0), None);
    }

    #[test]
    fn sleep_labels_match_the_web() {
        let mut player = session::Player::default();
        assert_eq!(sleep_label(&player, false), "Sleep");
        assert_eq!(sleep_label(&player, true), "Off");
        player.sleep = true;
        player.sleep_mode = "timer".into();
        player.sleep_left = 61.;
        assert_eq!(sleep_label(&player, false), "2 min left");
        assert_eq!(sleep_label(&player, true), "2m");
        player.sleep_left = 0.;
        assert_eq!(sleep_label(&player, true), "1m");
        player.sleep_mode = "chapter".into();
        assert_eq!(sleep_label(&player, false), "End of Chapter");
        assert_eq!(sleep_label(&player, true), "Chapter");
        player.sleep_mode = "episode".into();
        assert_eq!(sleep_label(&player, false), "End of Episode");
        assert_eq!(sleep_label(&player, true), "Episode");
    }

    #[test]
    fn sleep_menu_offers_end_of_chapter_only_with_chapters() {
        let mut player = session::Player::default();
        let labels = |p: &session::Player| {
            sleep_choices(p)
                .into_iter()
                .map(|c| c.label)
                .collect::<Vec<_>>()
        };
        let plain = labels(&player);
        assert_eq!(plain.len(), SLEEP_MINUTES.len() + 1);
        assert_eq!(
            plain.last().map(String::as_str),
            Some("At the end of this Episode")
        );

        player.chapter_list = vec![session::Chapter::default()];
        player.sleep = true;
        let choices = sleep_choices(&player);
        let chapter = choices
            .iter()
            .find(|c| c.label == "At the end of this Chapter");
        assert_eq!(chapter.map(|c| (c.value, c.number)), Some(("chapter", 0.)));
        let off = choices.last();
        assert_eq!(
            off.map(|c| (c.label.as_str(), c.value, c.number)),
            Some(("Turn off", "", 0.))
        );
        assert_eq!(choices.len(), SLEEP_MINUTES.len() + 3);
    }
}
