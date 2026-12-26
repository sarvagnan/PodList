//! Playing across Devices (docs/design/playing-across-devices.md), after the web's
//! `Elsewhere.tsx`: what another Device plays, how to control it or move it here, and the
//! question on Play.

use super::assets::icon;
use super::queue::post;
use super::ui::{column, line, time};
use super::*;
use podlist_core::session::Elsewhere;
use std::time::{SystemTime, UNIX_EPOCH};

/// Keyboard focus for the question and the line. Handles outlive frames, so the button in the
/// same place keeps the focus when the line changes.
#[derive(Default)]
pub(super) struct ElsewhereFocus {
    question: Vec<FocusHandle>,
    bar: Vec<FocusHandle>,
    drawer: Vec<FocusHandle>,
    /// What had the focus when the question came.
    before: Option<FocusHandle>,
    asked: bool,
}

/// A button and the choice it sends.
#[derive(Debug, Clone, PartialEq)]
struct Choice {
    label: String,
    choice: &'static str,
    on: bool,
    main: bool,
}

fn choice(label: impl Into<String>, choice: &'static str) -> Choice {
    Choice {
        label: label.into(),
        choice,
        on: true,
        main: false,
    }
}

fn main_choice(label: impl Into<String>, name: &'static str) -> Choice {
    Choice {
        main: true,
        ..choice(label, name)
    }
}

/// Local time of day.
fn clock(at: i64) -> String {
    jiff::Timestamp::from_millisecond(at)
        .map(|t| {
            t.to_zoned(jiff::tz::TimeZone::system())
                .strftime("%H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

pub(super) fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// "Played on Pixel 2 minutes ago", for a Device whose app is too old to say more.
pub(super) fn recently_played(e: &Elsewhere, now: i64) -> Option<String> {
    (e.status == "recent").then(|| {
        let ago = match (now - e.at).max(0) / 60_000 {
            0 => "just now".into(),
            1 => "1 minute ago".into(),
            minutes => format!("{minutes} minutes ago"),
        };
        format!("Played on {} {ago}", e.name)
    })
}

/// The words of the line about the other Device and what can be done. Nothing while this one
/// plays alone.
fn line_of(e: &Elsewhere) -> Option<(String, Vec<Choice>)> {
    let name = &e.name;
    if e.moving {
        return Some((
            "Moving playback here…".into(),
            vec![choice("Cancel", "cancel")],
        ));
    }
    Some(match e.status.as_str() {
        "playing" | "paused" if e.controlling => (
            match e.waiting {
                true => format!("Asking {name}…"),
                false => format!("Controlling {name}"),
            },
            vec![
                choice("Stop controlling", "releaseControl"),
                choice("Move here", "moveHere"),
            ],
        ),
        "playing" | "paused" => (
            format!("Playing on {name}"),
            vec![
                Choice {
                    on: e.can_control,
                    ..choice("Control", "control")
                },
                main_choice("Move here", "moveHere"),
            ],
        ),
        "lost" => (
            format!("{name} stopped answering at {}", clock(e.at)),
            vec![main_choice("Continue here", "continueHere")],
        ),
        _ => {
            let offer = e.offer.as_ref()?;
            let at = time(offer.position);
            (
                format!("{} was at {at}", offer.name),
                vec![
                    choice(format!("Jump to {at}"), "jump"),
                    choice("Dismiss", "dismissJump"),
                ],
            )
        }
    })
}

/// The title, text and buttons of the question on Play. The last button is Cancel.
fn question_of(e: &Elsewhere, title_there: &str) -> Option<(String, String, [Choice; 3])> {
    let question = e.question.as_ref()?;
    let name = &question.name;
    let (title, text, here, there) = if question.same_episode {
        (
            format!("Playing on {name}"),
            title_there.to_owned(),
            main_choice("Move here", "moveHere"),
            choice("Control", "control"),
        )
    } else {
        (
            format!("{name} is playing"),
            match question.title.as_str() {
                "" => "Where should this Episode play?".into(),
                title => format!("Where should “{title}” play?"),
            },
            main_choice("Play here", "playHere"),
            choice(format!("Play on {name}"), "playThere"),
        )
    };
    let there = Choice {
        on: e.can_control,
        ..there
    };
    Some((title, text, [here, there, choice("Cancel", "cancel")]))
}

fn handle(handles: &mut Vec<FocusHandle>, i: usize, cx: &mut App) -> FocusHandle {
    while handles.len() <= i {
        handles.push(cx.focus_handle().tab_index(0).tab_stop(true));
    }
    handles[i].clone()
}

impl Client {
    /// Whether what the player shows also plays, or can be paused, from here.
    pub(super) fn plays(&self) -> bool {
        self.player.playing && self.player.elsewhere.is_worked()
    }

    pub(super) fn is_asked(&self) -> bool {
        self.player.elsewhere.question.is_some()
    }

    /// Moves the keyboard into the question as it opens, and back once it is settled.
    pub(super) fn settle_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let asked = self.is_asked();
        let mut focus = self.elsewhere_focus.borrow_mut();
        if asked == focus.asked {
            return;
        }
        focus.asked = asked;
        if asked {
            focus.before = window.focused(cx);
            handle(&mut focus.question, 0, cx).focus(window, cx);
        } else {
            let before = focus.before.take();
            before.unwrap_or(self.focus.clone()).focus(window, cx);
        }
    }

    /// Keys while the question is open: Escape cancels, Tab stays inside. Return and Space
    /// belong to the button that has the focus.
    pub(super) fn question_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.is_asked() {
            return false;
        }
        let back = match event.keystroke.key.as_str() {
            "escape" => {
                post("choose", "", "cancel", 0.);
                return true;
            }
            "tab" => event.keystroke.modifiers.shift,
            "up" => true,
            "down" => false,
            _ => return true,
        };
        let there = self.player.elsewhere.can_control;
        let mut focus = self.elsewhere_focus.borrow_mut();
        let stops: Vec<_> = [0, 1, 2]
            .into_iter()
            .filter(|&i| i != 1 || there)
            .map(|i| handle(&mut focus.question, i, cx))
            .collect();
        let at = stops.iter().position(|h| h.is_focused(window));
        let next = match (at, back) {
            (None, _) => 0,
            (Some(i), true) => (i + stops.len() - 1) % stops.len(),
            (Some(i), false) => (i + 1) % stops.len(),
        };
        stops[next].focus(window, cx);
        cx.notify();
        true
    }

    /// The line about the other Device, for the bar or the drawer (`prefix` "np").
    pub(super) fn elsewhere_line(
        &self,
        prefix: &'static str,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let p = self.colors;
        let e = &self.player.elsewhere;
        let (text, choices) = line_of(e)?;
        let drawer = prefix == "np";
        let device = (e.is_shown() && !e.moving).then_some(match (e.phone, e.tablet) {
            (true, _) => "smartphone",
            (_, true) => "tablet",
            _ => "laptop",
        });
        let count = choices.len();
        let mut focus = self.elsewhere_focus.borrow_mut();
        let handles = match drawer {
            true => &mut focus.drawer,
            false => &mut focus.bar,
        };
        let buttons = choices.into_iter().enumerate().map(|(i, c)| {
            // The last button has one place, so what follows a press of it takes the focus.
            let slot = usize::from(i + 1 == count);
            let id = (if drawer { "np-elsewhere" } else { "elsewhere" }, slot);
            let send_choice = c.choice;
            if send_choice == "dismissJump" {
                return p
                    .round_base(id, "x", c.label, 32., p.player_muted)
                    .track_focus(&handle(handles, slot, cx))
                    .hover(move |s| s.bg(rgb(p.player_track)))
                    .on_click(move |_, _, _| post("choose", "", send_choice, 0.));
            }
            let (fill, ink) = match c.main {
                true => (p.player_fg, p.player),
                false => (p.player_track, p.player_fg),
            };
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(c.label.clone())
                .flex()
                .flex_none()
                .items_center()
                .h(px(32. * p.zoom.max(1.)))
                .px_3()
                .rounded_full()
                .bg(rgb(fill))
                .text_color(rgb(ink))
                .text_size(p.small())
                .font_weight(FontWeight::SEMIBOLD)
                .map(|s| match c.on {
                    true => s
                        .track_focus(&handle(handles, slot, cx))
                        .focus_visible(move |s| s.border_2().border_color(rgb(p.progress)))
                        .cursor_pointer()
                        .hover(|s| s.opacity(0.85))
                        .on_click(move |_, _, _| post("choose", "", send_choice, 0.)),
                    false => s.opacity(0.5).aria_description("Not available now"),
                })
                .child(c.label)
        });
        let buttons: Vec<_> = buttons.collect();
        Some(
            line()
                .flex_wrap()
                .justify_end()
                .gap_x_3()
                .gap_y_1()
                .w_full()
                .child(
                    div()
                        .id(if drawer {
                            "np-elsewhere-says"
                        } else {
                            "elsewhere-says"
                        })
                        .role(Role::Status)
                        .aria_label(text.clone())
                        .flex()
                        .flex_1()
                        .flex_basis(px(132. * p.zoom.max(1.)))
                        .min_w_0()
                        .items_center()
                        .gap_2()
                        .text_size(p.small())
                        .font_weight(FontWeight::MEDIUM)
                        .children(device.map(|name| icon(name, 16., p.player_fg)))
                        .child(div().min_w_0().line_clamp(2).child(text)),
                )
                .child(line().flex_none().gap_2().children(buttons)),
        )
    }

    /// Asked only when Play is pressed here while another Device plays.
    pub(super) fn question(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let p = self.colors;
        let e = &self.player.elsewhere;
        let there = if e.is_shown() { &self.player.title } else { "" };
        let (title, text, choices) = question_of(e, there)?;
        let mut focus = self.elsewhere_focus.borrow_mut();
        let buttons: Vec<_> = choices
            .into_iter()
            .enumerate()
            .map(|(i, c)| {
                let send_choice = c.choice;
                let (fill, ink) = match (c.main, i) {
                    (true, _) => (p.accent, p.on_accent),
                    (_, 2) => (p.bg, p.secondary),
                    _ => (p.rail, p.ink),
                };
                div()
                    .id(("question", i))
                    .role(Role::Button)
                    .aria_label(c.label.clone())
                    .flex()
                    .items_center()
                    .justify_center()
                    .min_h(px(40.))
                    .w_full()
                    .px_4()
                    .py_1()
                    .rounded_full()
                    .border_2()
                    .border_color(rgb(fill))
                    .bg(rgb(fill))
                    .text_color(rgb(ink))
                    .text_center()
                    .font_weight(FontWeight::SEMIBOLD)
                    .map(|s| match c.on {
                        true => s
                            .track_focus(&handle(&mut focus.question, i, cx))
                            .focus_visible(move |s| s.border_color(rgb(p.ink)))
                            .cursor_pointer()
                            .hover(|s| s.opacity(0.9))
                            .on_click(move |_, _, _| post("choose", "", send_choice, 0.)),
                        false => s.opacity(0.5).aria_description("Not available now"),
                    })
                    .child(c.label)
            })
            .collect();
        Some(
            div()
                .id("question-backdrop")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x00000078))
                .occlude()
                .child(
                    column()
                        .id("question")
                        .role(Role::AlertDialog)
                        .aria_label(title.clone())
                        .aria_description(text.clone())
                        .w(px(352. * p.zoom.max(1.)))
                        .max_w(relative(0.92))
                        .p_5()
                        .rounded_2xl()
                        .border_1()
                        .border_color(rgb(p.rule))
                        .bg(rgb(p.bg))
                        .text_color(rgb(p.ink))
                        .shadow_lg()
                        .child(
                            div()
                                .text_size(px(18. * p.zoom))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(
                            div()
                                .mt_1()
                                .text_size(p.row_text())
                                .text_color(rgb(p.secondary))
                                .line_clamp(4)
                                .child(text),
                        )
                        .child(column().mt_4().gap_2().children(buttons)),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // `gpui::*` brings its own `test` attribute; these are plain unit tests.
    use core::prelude::v1::test;
    use podlist_core::session::{PlaceOffer, PlayQuestion};

    fn playing() -> Elsewhere {
        Elsewhere {
            status: "playing".into(),
            name: "Pixel".into(),
            phone: true,
            can_control: true,
            ..Default::default()
        }
    }

    fn sent(e: &Elsewhere) -> (String, Vec<&'static str>) {
        let (text, choices) = line_of(e).unwrap_or_default();
        (text, choices.iter().map(|c| c.choice).collect())
    }

    #[test]
    fn the_line_says_who_plays_and_what_can_be_done() {
        assert_eq!(line_of(&Elsewhere::default()), None);
        let mut e = playing();
        assert_eq!(
            sent(&e),
            ("Playing on Pixel".into(), vec!["control", "moveHere"])
        );
        e.controlling = true;
        assert_eq!(
            sent(&e),
            (
                "Controlling Pixel".into(),
                vec!["releaseControl", "moveHere"]
            )
        );
        e.waiting = true;
        assert_eq!(sent(&e).0, "Asking Pixel…");
        e.moving = true;
        assert_eq!(sent(&e), ("Moving playback here…".into(), vec!["cancel"]));
        let offer = Elsewhere {
            offer: Some(PlaceOffer {
                name: "Pixel".into(),
                position: 2050.,
            }),
            ..Default::default()
        };
        assert_eq!(
            sent(&offer),
            ("Pixel was at 34:10".into(), vec!["jump", "dismissJump"])
        );
        let lost = Elsewhere {
            status: "lost".into(),
            ..playing()
        };
        let (text, choices) = sent(&lost);
        assert!(text.starts_with("Pixel stopped answering at "), "{text}");
        assert_eq!(choices, ["continueHere"]);
    }

    #[test]
    fn control_is_off_for_a_device_that_cannot_be_reached() {
        let e = Elsewhere {
            can_control: false,
            question: Some(PlayQuestion::default()),
            ..playing()
        };
        let (_, choices) = line_of(&e).unwrap_or_default();
        assert_eq!(
            choices.iter().map(|c| c.on).collect::<Vec<_>>(),
            [false, true]
        );
        let asked = question_of(&e, "").map(|(_, _, choices)| choices.map(|c| c.on));
        assert_eq!(asked, Some([true, false, true]));
    }

    #[test]
    fn the_question_depends_on_the_episode() {
        let mut e = playing();
        assert_eq!(question_of(&e, "There"), None);
        let ask = |e: &Elsewhere| {
            let (title, text, choices) = question_of(e, "There")?;
            Some((title, text, choices.map(|c| c.choice)))
        };
        e.question = Some(PlayQuestion {
            name: "Pixel".into(),
            same_episode: true,
            ..Default::default()
        });
        assert_eq!(
            ask(&e),
            Some((
                "Playing on Pixel".into(),
                "There".into(),
                ["moveHere", "control", "cancel"]
            ))
        );
        e.question = Some(PlayQuestion {
            name: "Pixel".into(),
            same_episode: false,
            title: "Here".into(),
        });
        assert_eq!(
            ask(&e),
            Some((
                "Pixel is playing".into(),
                "Where should “Here” play?".into(),
                ["playHere", "playThere", "cancel"]
            ))
        );
    }

    #[test]
    fn an_old_app_is_mentioned_quietly() {
        let e = Elsewhere {
            status: "recent".into(),
            name: "Pixel".into(),
            at: 1_000_000,
            ..Default::default()
        };
        let says = |after: i64| recently_played(&e, e.at + after);
        assert_eq!(says(59_000).as_deref(), Some("Played on Pixel just now"));
        assert_eq!(
            says(60_000).as_deref(),
            Some("Played on Pixel 1 minute ago")
        );
        assert_eq!(
            says(150_000).as_deref(),
            Some("Played on Pixel 2 minutes ago")
        );
        assert_eq!(recently_played(&playing(), 0), None);
        // It isn't a line of its own.
        assert_eq!(line_of(&e), None);
    }
}
