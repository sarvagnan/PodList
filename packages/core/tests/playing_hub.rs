//! Which Device plays, as the server decides it: the Cases table of
//! docs/design/playing-across-devices.md.
#![allow(clippy::unwrap_used, clippy::panic)]

use podlist_core::domain::playing::hub::{Hub, TakeResult, Taking, Who};
use podlist_core::domain::playing::wire::*;
use podlist_core::domain::types::DeviceKind;

const START: i64 = 1_800_000_000_000;

fn who(id: &str) -> Who {
    Who {
        device_id: id.into(),
        instance: "one".into(),
    }
}

fn item(episode: &str, position: f64) -> PlayingItem {
    PlayingItem {
        episode_id: episode.into(),
        playlist_id: Some("default".into()),
        position,
        duration: Some(3600.0),
        speed: 1.0,
        sleep: None,
    }
}

struct Server(Hub);
impl Server {
    /// A Mac, a Pixel and an iPhone are connected.
    fn new() -> Self {
        let mut hub = Hub::new(START);
        for id in ["mac", "pixel", "phone"] {
            hub.name(id, id.to_uppercase(), DeviceKind::Desktop);
            hub.connected(&who(id), 0);
        }
        Self(hub)
    }
    fn act(&mut self, id: &str, action: PlayingAction, now: i64) -> PlayingAnswer {
        self.0.act(&who(id), id, action, now).unwrap()
    }
    fn announce(
        &mut self,
        id: &str,
        takeover: Option<i64>,
        item: PlayingItem,
        playing: bool,
        pressed_ago: i64,
        now: i64,
    ) -> PlayingStatus {
        let since = takeover.is_none();
        self.announce_press(id, takeover, item, playing, (pressed_ago, since), now)
    }
    fn announce_press(
        &mut self,
        id: &str,
        takeover: Option<i64>,
        item: PlayingItem,
        playing: bool,
        (pressed_ago, pressed_since): (i64, bool),
        now: i64,
    ) -> PlayingStatus {
        let action = PlayingAction::Announce {
            takeover,
            item: Some(item),
            playing,
            pressed_at: Some(START + now - pressed_ago),
            pressed_since,
            problem: None,
            handled: vec![],
        };
        self.act(id, action, now).status().clone()
    }
    fn take(&mut self, id: &str, item: PlayingItem, continues: bool, now: i64) -> i64 {
        self.take_at(id, item, continues, None, (now, now), now)
            .unwrap()
    }
    fn take_at(
        &mut self,
        id: &str,
        item: PlayingItem,
        continues: bool,
        from: Option<i64>,
        (pressed, asked): (i64, i64),
        now: i64,
    ) -> Result<i64, Box<PlayingAnswer>> {
        let taking = Taking {
            item,
            playing: true,
            continues,
            from,
            pressed_at: START + pressed,
            asked_at: START + asked,
        };
        self.0.take(&who(id), id, taking, now)
    }
    fn plays(&mut self, id: &str, item: PlayingItem, now: i64) -> i64 {
        let number = self.take(id, item, false, now);
        assert!(matches!(self.taken(id, number, now), Some((_, _))));
        number
    }
    /// The place and whether it is exact, once there is an answer.
    fn taken(&mut self, id: &str, number: i64, now: i64) -> Option<(PlayingItem, bool)> {
        match self.0.taken(&who(id), number, now) {
            TakeResult::Wait(_) => None,
            TakeResult::Answer(PlayingAnswer::Taken { item, exact, .. }) => Some((item, exact)),
            other => panic!("{other:?}"),
        }
    }
    fn stop(&mut self, id: &str, takeover: i64, item: PlayingItem, now: i64) {
        self.act(id, PlayingAction::Yield { takeover, item }, now);
    }
    fn status(&mut self, id: &str, now: i64) -> PlayingStatus {
        self.0.status(&who(id), now)
    }
    fn device(&mut self, now: i64) -> PlayingDevice {
        self.status("tv", now).device.unwrap()
    }
    fn press(&mut self, number: i64, episode: &str, id: &str, now: i64) -> PlayingAnswer {
        let action = PlayingAction::Command {
            takeover: number,
            episode_id: episode.into(),
            id: id.into(),
            pressed_at: START + now,
            button: PlayingButton::Pause {},
        };
        self.act("phone", action, now)
    }
    fn claim(&mut self, id: &str, now: i64) -> Vec<String> {
        match self.act(id, PlayingAction::Claim {}, now) {
            PlayingAnswer::Commands { commands, .. } => {
                commands.into_iter().map(|c| c.id).collect()
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_slow_answer_does_not_make_an_old_press_newer() {
    let mut server = Server::new();
    let mac = server.plays("mac", item("e", 100.0), 0);
    server.0.disconnected(&who("mac"), 0);
    let pixel = server.plays("pixel", item("e", 101.0), 1_000);
    // It took 3 seconds to get here, so it looks as if Play was pressed at 3,000.
    let status = server.announce("mac", Some(mac), item("e", 105.0), true, 2_000, 5_000);
    assert_eq!(status.device.unwrap().takeover, pixel);
    // Another press is another matter.
    let since = (2_000, true);
    let status = server.announce_press("mac", Some(mac), item("e", 105.0), true, since, 5_001);
    assert!(status.device.unwrap().here);
}

#[test]
fn a_move_waits_for_the_exact_place() {
    let mut server = Server::new();
    let mac = server.plays("mac", item("e", 100.0), 0);
    let pixel = server.take("pixel", item("e", 90.0), true, 10_000);
    assert!(pixel > mac);
    assert_eq!(
        server.0.taken(&who("pixel"), pixel, 10_100),
        TakeResult::Wait(13_000)
    );
    assert!(!server.status("mac", 10_100).device.unwrap().here);
    let mut there = item("e", 110.4);
    there.speed = 1.5;
    there.sleep = Some(PlayingSleep::After {
        remaining_seconds: 60.0,
    });
    server.stop("mac", mac, there.clone(), 10_300);
    assert_eq!(server.taken("pixel", pixel, 10_300), Some((there, true)));
    assert_eq!(server.device(10_300).id, "pixel");
}

#[test]
fn without_an_answer_in_three_seconds_it_starts_from_the_last_known_place() {
    let mut server = Server::new();
    let mac = server.plays("mac", item("e", 100.0), 0);
    let pixel = server.take("pixel", item("e", 90.0), true, 10_000);
    assert_eq!(server.taken("pixel", pixel, 12_999), None);
    // The Mac was at 110 by then. That may repeat, but never skip.
    assert_eq!(
        server.taken("pixel", pixel, 13_000),
        Some((item("e", 100.0), false))
    );
    server.stop("mac", mac, item("e", 113.0), 14_000);
    assert_eq!(server.device(14_000).id, "pixel");
}

#[test]
fn a_device_that_is_gone_or_paused_is_not_waited_for() {
    let mut server = Server::new();
    server.plays("mac", item("e", 100.0), 0);
    server.0.disconnected(&who("mac"), 0);
    let pixel = server.take("pixel", item("e", 90.0), true, 1_000);
    assert_eq!(
        server.taken("pixel", pixel, 1_000),
        Some((item("e", 100.0), false))
    );
    server.announce("pixel", Some(pixel), item("e", 120.0), false, 0, 21_000);
    let phone = server.take("phone", item("e", 0.0), true, 22_000);
    assert_eq!(
        server.taken("phone", phone, 22_000),
        Some((item("e", 120.0), true))
    );
}

#[test]
fn the_later_of_two_takeovers_plays_and_gets_the_place() {
    let mut server = Server::new();
    let mac = server.plays("mac", item("e", 100.0), 0);
    let pixel = server.take("pixel", item("e", 90.0), true, 10_000);
    let phone = server.take("phone", item("e", 90.0), true, 10_050);
    assert!(matches!(
        server.0.taken(&who("pixel"), pixel, 10_060),
        TakeResult::Answer(PlayingAnswer::Superseded { .. })
    ));
    assert_eq!(server.taken("phone", phone, 10_060), None);
    server.stop("mac", mac, item("e", 110.0), 10_400);
    assert_eq!(
        server.taken("phone", phone, 10_400),
        Some((item("e", 110.0), true))
    );
}

#[test]
fn another_episode_keeps_its_own_place() {
    let mut server = Server::new();
    let mac = server.plays("mac", item("e", 100.0), 0);
    let pixel = server.take("pixel", item("other", 5.0), false, 1_000);
    assert_eq!(server.taken("pixel", pixel, 1_000), None);
    server.stop("mac", mac, item("e", 101.0), 1_100);
    assert_eq!(
        server.taken("pixel", pixel, 1_100),
        Some((item("other", 5.0), true))
    );
}

#[test]
fn after_playing_offline_the_latest_press_wins_and_the_other_place_is_offered() {
    let mut server = Server::new();
    server.plays("mac", item("e", 100.0), 1_000_000);
    server.0.disconnected(&who("pixel"), 0);
    // The Pixel played on by itself since before the Mac started.
    let status = server.announce("pixel", None, item("e", 700.0), true, 600_000, 1_010_000);
    assert!(!status.device.unwrap().here);
    let offer = server.status("mac", 1_010_000).offer.unwrap();
    assert_eq!((offer.name.as_str(), offer.position), ("PIXEL", 700.0));
    assert_eq!(server.status("pixel", 1_010_000).offer, None);

    // The iPhone's Play was pressed after the Mac's.
    server.0.heard(&who("mac"), 1_020_000);
    let status = server.announce("phone", None, item("e", 300.0), true, 5_000, 1_020_000);
    assert!(status.device.unwrap().here);
    assert_eq!(status.offer.unwrap().position, 120.0);
    // Less than a minute apart, or another Episode: nothing to offer.
    let status = server.announce("pixel", None, item("e", 320.0), true, 0, 1_021_000);
    assert_eq!((status.device.unwrap().here, status.offer), (true, None));
    let status = server.announce("mac", None, item("x", 900.0), true, 0, 1_022_000);
    assert_eq!((status.device.unwrap().here, status.offer), (true, None));
}

#[test]
fn a_device_that_missed_a_takeover_stops_even_when_the_other_has_paused_since() {
    let mut server = Server::new();
    let mac = server.plays("mac", item("e", 100.0), 0);
    let pixel = server.plays("pixel", item("e", 100.0), 40_000);
    server.announce(
        "pixel",
        Some(pixel),
        item("e", 130.0),
        false,
        30_000,
        70_000,
    );
    let status = server.announce("mac", Some(mac), item("e", 180.0), true, 80_000, 80_000);
    assert_eq!(status.device.unwrap().id, "pixel");
    // Pressing Play again there is another matter.
    let again = (0, true);
    let status = server.announce_press("mac", Some(mac), item("e", 180.0), true, again, 90_000);
    assert_eq!(status.device.unwrap().id, "mac");
}

#[test]
fn after_a_restart_devices_announce_themselves_and_numbers_go_on_rising() {
    let mut server = Server::new();
    // Paused ones come back too, the latest of them if there are two.
    server.announce("phone", Some(START - 9), item("p", 1.0), false, 0, 0);
    server.announce("pixel", Some(START - 5), item("p", 2.0), false, 0, 1);
    server.announce("phone", Some(START - 9), item("p", 1.0), false, 0, 2);
    assert_eq!(server.device(2).id, "pixel");
    let status = server.announce("mac", Some(START - 2), item("e", 3.0), true, 900_000, 3);
    let mac = status.device.unwrap();
    assert!(mac.here && mac.takeover > START);
    // A Device that never held playback isn't one that paused.
    let mut empty = Hub::new(START);
    let action = PlayingAction::Announce {
        takeover: None,
        item: Some(item("e", 1.0)),
        playing: false,
        pressed_at: None,
        pressed_since: true,
        problem: None,
        handled: vec![],
    };
    let answer = empty.act(&who("mac"), "mac", action, 0).unwrap();
    assert_eq!(answer.status().device, None);
}

#[test]
fn a_playing_device_is_lost_after_thirty_seconds() {
    let mut server = Server::new();
    server.plays("mac", item("e", 100.0), 0);
    assert_eq!(server.0.changes_at(0), Some(30_000));
    server.0.heard(&who("mac"), 10_000);
    assert_eq!(server.device(40_000).state, PlayingState::Playing);
    let lost = server.device(40_001);
    assert_eq!((lost.state, lost.reachable), (PlayingState::Lost, false));
    assert_eq!(server.0.changes_at(40_001), None);
    // Any Device that plays may have it now, whoever pressed later.
    let status = server.announce("pixel", None, item("x", 1.0), true, 500_000, 41_000);
    assert!(status.device.unwrap().here);
}

#[test]
fn commands_live_five_seconds_and_only_for_what_the_person_saw() {
    let mut server = Server::new();
    assert!(matches!(
        server.press(START, "e", "0", 0),
        PlayingAnswer::Refused {
            reason: PlayingRefusal::Nobody,
            ..
        }
    ));
    let mac = server.plays("mac", item("e", 100.0), 0);
    let reason = |answer: PlayingAnswer| match answer {
        PlayingAnswer::Refused { reason, .. } => Some(reason),
        _ => None,
    };
    assert_eq!(reason(server.press(mac, "e", "a", 0)), None);
    assert_eq!(server.status("mac", 0).commands, 1);
    assert_eq!(server.status("phone", 0).commands, 0);
    assert_eq!(reason(server.press(mac, "e", "a", 10)), None);
    assert_eq!(reason(server.press(mac, "e", "b", 1_000)), None);
    assert_eq!(server.claim("phone", 1_000), Vec::<String>::new());
    assert_eq!(server.claim("mac", 4_999), ["a", "b"]);
    assert_eq!(server.claim("mac", 4_999), Vec::<String>::new());
    server.press(mac, "e", "c", 5_000);
    assert_eq!(server.claim("mac", 10_000), Vec::<String>::new());

    assert_eq!(
        reason(server.press(mac - 1, "e", "d", 10_000)),
        Some(PlayingRefusal::Moved)
    );
    assert_eq!(
        reason(server.press(mac, "x", "d", 10_000)),
        Some(PlayingRefusal::Episode)
    );
    for n in 0..16 {
        assert_eq!(
            reason(server.press(mac, "e", &format!("n{n}"), 10_000)),
            None
        );
    }
    assert_eq!(
        reason(server.press(mac, "e", "d", 10_000)),
        Some(PlayingRefusal::Busy)
    );
    // They belong to that takeover.
    let pixel = server.plays("mac", item("e", 100.0), 10_001);
    assert_eq!(server.claim("mac", 10_001), Vec::<String>::new());
    server.0.disconnected(&who("mac"), 0);
    assert_eq!(
        reason(server.press(pixel, "e", "z", 10_002)),
        Some(PlayingRefusal::Unreachable)
    );
}

#[test]
fn a_removed_device_vanishes_and_nobody_waits_for_it() {
    let mut server = Server::new();
    server.plays("mac", item("e", 100.0), 0);
    let revision = server.0.revision();
    server.0.revoked("pixel");
    assert_eq!(server.0.revision(), revision);
    server.0.revoked("mac");
    assert!(server.0.revision() > revision);
    assert_eq!(server.status("phone", 1).device, None);

    server.plays("mac", item("e", 100.0), 2);
    let phone = server.take("phone", item("e", 0.0), true, 3);
    assert_eq!(server.taken("phone", phone, 4), None);
    server.0.disconnected(&who("mac"), 0);
    assert_eq!(
        server.taken("phone", phone, 5),
        Some((item("e", 100.0), false))
    );
}

#[test]
fn an_old_client_shows_up_as_recent_until_something_newer_plays() {
    let mut server = Server::new();
    let report = |server: &mut Server, id: &str, ago, now| {
        server.0.reported(id, "e", "default", 50.0, ago, now);
    };
    report(&mut server, "tablet", 7_200_000, 10_000_000);
    report(&mut server, "mac", 0, 10_000_000);
    assert_eq!(server.status("phone", 10_000_000).recent, None);
    server
        .0
        .name("tablet", "Tablet".into(), DeviceKind::Android);
    report(&mut server, "tablet", 60_000, 10_000_000);
    let recent = server.status("phone", 10_060_000).recent.unwrap();
    assert_eq!(
        (recent.name.as_str(), recent.ago_millis),
        ("Tablet", 120_000)
    );
    assert_eq!(server.status("phone", 13_600_001).recent, None);
    server.plays("mac", item("e", 60.0), 10_061_000);
    assert_eq!(server.status("phone", 10_061_000).recent, None);
}

#[test]
fn several_tabs_of_one_browser_are_told_apart() {
    let mut server = Server::new();
    let mac = server.plays("mac", item("e", 100.0), 0);
    let tab = Who {
        device_id: "mac".into(),
        instance: "two".into(),
    };
    server.0.connected(&tab, 0);
    let status = server.0.status(&tab, 0).device.unwrap();
    assert_eq!((status.id.as_str(), status.here), ("mac", false));
    let number = server
        .0
        .take(
            &tab,
            "mac",
            Taking {
                item: item("e", 0.0),
                playing: true,
                continues: true,
                from: None,
                pressed_at: START + 1_000,
                asked_at: START + 1_000,
            },
            1_000,
        )
        .unwrap();
    server.stop("mac", mac, item("e", 101.0), 1_050);
    assert!(matches!(
        server.0.taken(&tab, number, 1_050),
        TakeResult::Answer(PlayingAnswer::Taken { exact: true, .. })
    ));
}

#[test]
fn a_press_is_as_old_as_it_is_however_long_it_waited() {
    let mut server = Server::new();
    let mac = server.plays("mac", item("e", 100.0), 0);
    let command = |id: &str, pressed: i64| PlayingAction::Command {
        takeover: mac,
        episode_id: "e".into(),
        id: id.into(),
        pressed_at: START + pressed,
        button: PlayingButton::Play {},
    };
    let late = |answer: PlayingAnswer| {
        let late = PlayingRefusal::Late;
        matches!(answer, PlayingAnswer::Refused { reason, .. } if reason == late)
    };
    assert!(late(server.act("phone", command("old", 5_000), 10_000)));
    assert!(!late(server.act("phone", command("new", 7_000), 10_000)));
    // A clock that is wrong can't make a press live longer.
    assert!(!late(server.act("phone", command("odd", 90_000), 10_000)));
    let PlayingAnswer::Commands { commands, .. } =
        server.act("mac", PlayingAction::Claim {}, 11_999)
    else {
        panic!("no commands")
    };
    let ages: Vec<_> = commands.iter().map(|c| c.ago_millis).collect();
    assert_eq!(ages, [4_999, 1_999]);
    // A takeover too, by when it was asked: the audio may have taken its time before.
    let seen = server.device(20_000).press;
    let mut take = |asked: i64| {
        let from = Some(seen);
        server.take_at("phone", item("e", 0.0), true, from, (0, asked), 20_000)
    };
    assert!(late(*take(15_000).unwrap_err()));
    assert!(take(15_001).is_ok());
}

#[test]
fn of_two_presses_the_later_one_wins_in_whatever_order_they_arrive() {
    let mut server = Server::new();
    let mac = server.plays("mac", item("e", 100.0), 3_000);
    let seen = server.device(3_000).press;
    let mut take = |from: Option<i64>, pressed: i64| {
        server.take_at(
            "phone",
            item("f", 0.0),
            false,
            from,
            (pressed, pressed),
            4_000,
        )
    };
    let answer = *take(None, 2_000).unwrap_err();
    let PlayingAnswer::Superseded { takeover, status } = answer else {
        panic!("{answer:?}")
    };
    assert!(takeover < mac);
    assert_eq!(status.device.unwrap().takeover, mac);
    // It saw that one play, so its time is only a rough guess.
    assert!(take(Some(seen), 2_000).is_ok());
    // Nothing plays over there: then nobody is stopped by an old press.
    let mut server = Server::new();
    let mac = server.plays("mac", item("e", 100.0), 3_000);
    server.stop("mac", mac, item("e", 101.0), 3_500);
    let old = server.take_at("phone", item("f", 0.0), false, None, (2_000, 2_000), 4_000);
    assert!(old.is_ok());
}

/// The Mac plays, and the iPhone gets a move ready that began at 1,000 ms.
fn a_move_from_the_mac() -> (Server, i64, i64) {
    let mut server = Server::new();
    let mac = server.plays("mac", item("e", 100.0), 0);
    let seen = server.device(1_000).press;
    (server, mac, seen)
}
fn finish_move(server: &mut Server, seen: i64) -> Result<i64, Box<PlayingAnswer>> {
    let times = (1_000, 2_000);
    server.take_at("phone", item("e", 100.0), true, Some(seen), times, 2_000)
}

#[test]
fn a_press_on_the_playing_device_during_a_move_is_later_than_the_move() {
    let (mut server, mac, seen) = a_move_from_the_mac();
    // Somebody picks another Episode there.
    server.announce_press("mac", Some(mac), item("f", 0.0), true, (50, true), 1_500);
    let answer = *finish_move(&mut server, seen).unwrap_err();
    assert!(
        matches!(answer, PlayingAnswer::Superseded { .. }),
        "{answer:?}"
    );
    let device = server.device(2_000);
    assert_eq!((device.id.as_str(), device.takeover), ("mac", mac));
    // What a controlling Device had sent before is still for this one.
    let sent = server.press(mac, "f", "a", 2_000);
    assert!(matches!(sent, PlayingAnswer::Accepted { .. }), "{sent:?}");
}

#[test]
fn a_move_that_began_after_the_press_there_wins_whatever_the_times_say() {
    let (mut server, mac, _) = a_move_from_the_mac();
    server.announce_press("mac", Some(mac), item("f", 0.0), true, (0, true), 1_500);
    // The iPhone has seen that. Its slow network makes its own press look older.
    let seen = server.device(1_600).press;
    assert!(finish_move(&mut server, seen).is_ok());
}

#[test]
fn the_next_episode_during_a_move_is_no_press() {
    let (mut server, mac, seen) = a_move_from_the_mac();
    server.announce_press(
        "mac",
        Some(mac),
        item("f", 0.0),
        true,
        (1_500, false),
        1_500,
    );
    let phone = finish_move(&mut server, seen).unwrap();
    server.stop("mac", mac, item("f", 0.5), 2_050);
    assert_eq!(
        server.taken("phone", phone, 2_050),
        Some((item("f", 0.5), true))
    );
}

#[test]
fn a_place_is_only_offered_in_the_same_playlist() {
    let walk = |position| PlayingItem {
        playlist_id: Some("walk".into()),
        ..item("e", position)
    };
    // Both played offline from each other, and the iPhone was pressed last.
    let both = |there: PlayingItem| {
        let mut server = Server::new();
        server.plays("mac", there, 0);
        let here = item("e", 100.0);
        server.announce_press("phone", None, here, true, (0, true), 10_000)
    };
    let offer = both(item("e", 900.0)).offer.unwrap();
    assert_eq!(offer.playlist_id.as_deref(), Some("default"));
    assert_eq!(both(walk(900.0)).offer, None);
    // One that was offered ends when the same Episode is played from another Playlist.
    let mut server = Server::new();
    server.plays("mac", item("e", 900.0), 0);
    let first = item("e", 100.0);
    let status = server.announce_press("phone", None, first, true, (0, true), 10_000);
    let held = status.device.unwrap().takeover;
    let status = server.announce_press("phone", Some(held), walk(5.0), true, (0, true), 11_000);
    assert_eq!(status.offer, None);
}

#[test]
fn positions_that_were_heard_offline_are_newer_than_the_last_word() {
    let mut server = Server::new();
    let mac = server.plays("mac", item("e", 100.0), 0);
    let report = |server: &mut Server, position: f64, ago: i64, now: i64| {
        server
            .0
            .reported("pixel", "e", "default", position, ago, now);
        server.device(now).item.position
    };
    // It plays: what others heard before says nothing.
    assert_eq!(report(&mut server, 900.0, 0, 5_000), 100.0);
    server.stop("mac", mac, item("e", 150.0), 50_000);
    assert_eq!(report(&mut server, 900.0, 60_000, 100_000), 150.0, "older");
    assert_eq!(report(&mut server, 900.0, 10_000, 100_000), 900.0);
    assert_eq!(server.device(100_000).item_ago_millis, 10_000);
    server.0.reported("pixel", "f", "default", 7.0, 0, 100_000);
    assert_eq!(
        server.device(100_000).item.position,
        900.0,
        "another Episode"
    );
    server.0.reported("pixel", "e", "walk", 7.0, 0, 100_000);
    assert_eq!(
        server.device(100_000).item.position,
        900.0,
        "another Playlist"
    );
    // An app that was closed while it played had saved more than it had said.
    let mut closed = Server::new();
    closed.plays("mac", item("e", 100.0), 0);
    closed.0.disconnected(&who("mac"), 9_000);
    assert_eq!(report(&mut closed, 900.0, 500, 9_500), 100.0, "elsewhere");
    let saved = |server: &mut Server| {
        server
            .0
            .reported("mac", "e", "default", 108.0, 1_000, 10_000);
        server.device(10_000).item.position
    };
    assert_eq!(saved(&mut closed), 108.0);
    // After a Rewind the Library knows best.
    server.0.rewound("default", 110_000);
    assert!(server.device(110_000).item_ago_millis > 86_400_000);
}

#[test]
fn an_app_that_was_closed_and_opened_again_is_paused_after_five_seconds() {
    let mut server = Server::new();
    server.plays("mac", item("e", 100.0), 0);
    server.0.disconnected(&who("mac"), 1_000);
    let again = Who {
        device_id: "mac".into(),
        instance: "two".into(),
    };
    // Only broken, for all that is known.
    assert_eq!(server.0.changes_at(1_500), Some(30_000));
    server.0.connected(&again, 2_000);
    assert_eq!(server.0.changes_at(2_000), Some(6_000));
    assert_eq!(server.device(5_999).state, PlayingState::Playing);
    assert_eq!(server.device(6_000).state, PlayingState::Paused);
    assert_eq!(server.0.changes_at(6_000), None);
    // A connection that broke and came back is another matter.
    let mut server = Server::new();
    server.plays("mac", item("e", 100.0), 0);
    server.0.connected(&again, 500);
    server.0.disconnected(&who("mac"), 1_000);
    server.0.connected(&who("mac"), 3_000);
    assert_eq!(server.device(20_000).state, PlayingState::Playing);
}
