//! What went wrong once, or nearly.

use crate::world::*;

/// "d0" plays "e" from 100 s, and every Device knows.
fn playing(count: usize) -> World {
    let mut world = World::new(count);
    world.pick(0, item("e", 100.0));
    world.run(2_000);
    assert!(world.plays(0));
    world
}
fn away(world: &mut World) -> f64 {
    world.run(18_000);
    world.network(0, false);
    world.run(1_500_000);
    let far = world.position(0);
    world.pause(0);
    world.run(1_000);
    far
}
fn right(world: &World) {
    assert!(world.wrong.is_empty(), "{}", world.wrong.join("\n"));
}

// The newest place

#[test]
fn after_listening_offline_and_a_relaunch_play_goes_on_there() {
    let mut world = playing(2);
    let far = away(&mut world);
    world.network(0, true);
    world.relaunch(0);
    world.run(50);
    world.play(0);
    world.run(2_000);
    assert!(world.position(0) >= far);
    right(&world);
}

#[test]
fn the_other_device_goes_on_where_the_first_one_got_offline() {
    for button in [true, false] {
        let mut world = playing(2);
        let far = away(&mut world);
        world.network(0, true);
        world.relaunch(0);
        world.run(5_000);
        if button {
            world.choose(1, PlayingChoice::ContinueHere);
        } else {
            world.pick(1, item("e", far));
        }
        world.run(2_000);
        assert!(world.position(1) >= far, "{:?}", world.starts(1));
        right(&world);
    }
}

#[test]
fn a_rewind_or_a_seek_here_is_newer_than_a_pause_elsewhere() {
    let mut world = playing(2);
    world.run(18_000);
    world.pause(0);
    world.run(5_000);
    let mut rewound = world;
    rewound.rewind(1);
    rewound.run(50);
    rewound.pick(1, item("e", 0.0));
    rewound.run(1_000);
    assert!(rewound.position(1) < 10.0, "{:?}", rewound.starts(1));

    let mut world = playing(2);
    world.pause(0);
    world.run(5_000);
    world.devs[1].item = Some(item("e", 102.0));
    let loaded = PlayingEvent::Player {
        item: world.devs[1].item.clone(),
        playing: false,
    };
    world.send(1, loaded);
    world.press(1, PlayingButton::Seek { position: 2_000.0 }, true, false);
    world.play(1);
    world.run(1_000);
    assert!(world.position(1) >= 2_000.0, "{:?}", world.starts(1));
}

// Old presses

#[test]
fn a_command_that_stood_still_does_nothing_later() {
    let mut world = playing(2);
    world.choose(1, PlayingChoice::Control);
    world.pause(1);
    world.run(1_000);
    assert!(!world.plays(0));
    world.devs[1].still = true;
    world.play(1);
    world.run(1_000);
    world.play(1);
    world.run(11_000);
    assert!(matches!(
        world.told(1)[..],
        [PlayingMessage::NoAnswer { .. }, ..]
    ));
    world.devs[1].still = false;
    world.run(20_000);
    assert!(!world.plays(0) && !world.plays(1));
}

#[test]
fn a_takeover_that_stood_still_does_not_stop_a_newer_press() {
    // Also when it arrives within its 5 seconds.
    for wait in [500, 6_000] {
        let mut world = World::new(2);
        world.devs[1].still = true;
        world.pick(1, item("e", 100.0));
        world.run(1_000);
        world.pause(1);
        world.run(1_000);
        world.pick(0, item("f", 5.0));
        world.run(wait);
        world.devs[1].still = false;
        world.run(10_000);
        assert!(world.plays(0) && !world.plays(1), "after {wait}");
        assert_eq!(world.told(0), []);
        right(&world);
    }
}

// Moves

#[test]
fn a_third_device_starts_during_a_move() {
    let third = |world: &mut World| {
        let item = item("g", 0.0);
        world.press(2, PlayingButton::PlayEntry { item }, false, false);
        world.run(10_000);
        assert!(world.plays(2) && !world.plays(1) && !world.plays(0));
        assert_eq!(world.starts(1), []);
        let name = "D2".into();
        assert_eq!(world.told(1), [PlayingMessage::Moved { name }]);
        right(world);
    };
    // While the audio gets ready.
    let mut world = playing(3);
    world.devs[1].prepare_ms = 5_000;
    world.choose(1, PlayingChoice::MoveHere);
    world.run(1_000);
    third(&mut world);
    // While that of the next Episode does.
    let mut world = playing(3);
    world.devs[1].prepare_ms = 3_000;
    world.choose(1, PlayingChoice::MoveHere);
    world.run(1_000);
    world.next_episode(0, "f");
    world.run(2_500);
    assert!(!world.plays(0));
    third(&mut world);
}

#[test]
fn another_episode_is_picked_while_a_move_waits() {
    for cancels in [false, true] {
        let mut world = playing(2);
        world.devs[0].latency = 1_200;
        world.choose(1, PlayingChoice::MoveHere);
        world.run(500);
        if cancels {
            world.choose(1, PlayingChoice::Cancel);
        }
        world.pick(1, item("f", 7.0));
        for _ in 0..100 {
            world.run(50);
            assert!(!(world.plays(0) && world.plays(1)), "both sound");
        }
        assert!(world.plays(1));
        assert_eq!(world.starts(1).len(), 1);
        assert_eq!(world.starts(1)[0].1, item("f", 7.0));
        assert_eq!(world.status().device.unwrap().item.episode_id, "f");
        right(&world);
    }
}

#[test]
fn a_cancelled_move_leaves_the_loaded_episode_alone() {
    let mut world = playing(2);
    world.devs[1].item = Some(item("f", 15.0));
    let loaded = PlayingEvent::Player {
        item: world.devs[1].item.clone(),
        playing: false,
    };
    world.send(1, loaded);
    world.devs[0].latency = 700;
    world.choose(1, PlayingChoice::MoveHere);
    world.run(400);
    world.choose(1, PlayingChoice::Cancel);
    world.run(4_000);
    assert!(!world.plays(0) && !world.plays(1));
    let device = world.status().device.unwrap();
    assert_eq!(
        (device.state, device.item),
        (PlayingState::Paused, item("f", 15.0))
    );
    world.play(1);
    world.run(1_000);
    assert_eq!(world.starts(1)[0].1, item("f", 15.0));
}

#[test]
fn a_move_that_was_cancelled_and_wanted_again_goes_on_from_the_newest_place() {
    let mut world = playing(2);
    world.devs[0].latency = 1_000;
    world.choose(1, PlayingChoice::MoveHere);
    world.run(300);
    world.choose(1, PlayingChoice::Cancel);
    world.pick(1, item("e", 3.0));
    world.run(5_000);
    assert!(
        world.plays(1) && world.position(1) >= 102.0,
        "{:?}",
        world.starts(1)
    );
}

// What the others see

#[test]
fn play_then_pause_before_the_server_knows() {
    // Answered late, or never.
    for (latency, still) in [(300, false), (20, true)] {
        let mut world = World::new(2);
        world.devs[0].latency = latency;
        world.devs[0].still = still;
        world.pick(0, item("e", 100.0));
        world.run(400);
        world.pause(0);
        world.run(if still { 12_000 } else { 1_000 });
        world.devs[0].still = false;
        world.run(9_000);
        let bar = world.view(1).bar;
        assert!(
            !matches!(bar, PlayingBar::PlayingOn { .. } | PlayingBar::Lost { .. }),
            "{bar:?}"
        );
        right(&world);
    }
}

#[test]
fn an_app_that_crashed_and_was_opened_again_is_not_shown_as_playing() {
    let mut world = playing(2);
    world.relaunch(0);
    world.run(1_000);
    assert!(matches!(world.view(1).bar, PlayingBar::PlayingOn { .. }));
    world.run(5_000);
    assert!(matches!(
        world.view(1).bar,
        PlayingBar::RecentlyPlayed { .. }
    ));
    right(&world);
}

#[test]
fn a_browser_that_wants_a_click_says_so_to_who_controls_it() {
    let mut world = playing(2);
    world.choose(1, PlayingChoice::Control);
    world.pause(1);
    world.run(1_000);
    world.devs[0].needs_click = true;
    for _ in 0..2 {
        world.play(1);
        world.run(8_000);
    }
    let name = || PlayingMessage::NeedsClick { name: "D0".into() };
    assert_eq!(world.told(1), [name(), name()]);
}

#[test]
fn a_chapter_there_while_controlling() {
    let mut world = playing(2);
    world.choose(1, PlayingChoice::Control);
    let item = item("e", 900.0);
    world.press(1, PlayingButton::PlayEntry { item }, true, true);
    world.run(1_000);
    assert!(world.position(0) >= 900.0);
    assert_eq!(world.told(1), []);
}

#[test]
fn many_buttons_on_a_slow_line() {
    let mut world = playing(2);
    world.devs[0].latency = 500;
    world.choose(1, PlayingChoice::Control);
    for _ in 0..14 {
        world.press(1, PlayingButton::Skip { seconds: 30.0 }, true, false);
        world.run(150);
    }
    world.run(10_000);
    let skipped = |(_, e): &&(i64, PlayingEffect)| matches!(e, PlayingEffect::Do { .. });
    assert_eq!(world.devs[0].log.iter().filter(skipped).count(), 14);
    assert_eq!(world.told(1), []);
}

// The same Episode in another Playlist

#[test]
fn an_episode_has_a_place_of_its_own_in_every_playlist() {
    let mut world = playing(2);
    world.run(20_000);
    world.pause(0);
    world.run(2_000);
    let there = world.position(0);
    world.pick(1, item("e@walk", 60.0));
    world.run(2_000);
    assert_eq!(world.starts(1)[0].1, item("e@walk", 60.0));
    world.pause(1);
    world.run(2_000);
    // And back in the first Playlist it goes on where that was.
    let listed = world.listed(1, "e");
    world.pick(1, listed);
    world.run(2_000);
    let start = &world.starts(1)[1].1;
    assert!((start.position - there).abs() < 0.1, "{start:?}");
    right(&world);
}

#[test]
fn two_playlists_rewound_offline_both_play_from_there() {
    for entry in ["e", "e@walk"] {
        let mut world = World::new(2);
        world.pick(0, item(entry, 0.0));
        world.run(20_000);
        world.network(1, false);
        world.run(15_000);
        world.rewind_of(1, "default");
        world.rewind_of(1, "walk");
        world.run(500);
        let listed = world.listed(1, entry);
        world.pick(1, listed);
        assert_eq!(world.starts(1)[0].1, item(entry, 0.0));
    }
}

#[test]
fn a_place_from_the_library_during_a_move_is_newer_than_the_one_seen_there() {
    let mut world = playing(2);
    world.devs[1].item = Some(item("e", 0.0));
    world.run(12_000);
    // The one that plays there is cut off, so it never says where it stopped.
    world.choose(1, PlayingChoice::MoveHere);
    let loaded = |position| PlayingEvent::Player {
        item: Some(item("e", position)),
        playing: false,
    };
    world.send(1, loaded(5.0));
    world.network(0, false);
    world.send(1, loaded(90.0));
    world.run(6_000);
    assert_eq!(world.starts(1)[0].1.position, 90.0);
}

// The latest press wins

#[test]
fn an_episode_picked_there_during_a_move_stays_there() {
    let mut world = playing(2);
    world.devs[1].prepare_ms = 3_000;
    world.choose(1, PlayingChoice::MoveHere);
    world.run(1_000);
    world.pick(0, item("f", 7.0));
    for _ in 0..200 {
        world.run(50);
        assert!(world.plays(0) && !world.plays(1));
    }
    assert_eq!(world.starts(1), []);
    let name = "D0".into();
    assert_eq!(world.told(1), [PlayingMessage::Moved { name }]);
    // Without a press of anybody the move follows.
    let mut world = playing(2);
    world.devs[1].prepare_ms = 3_000;
    world.choose(1, PlayingChoice::MoveHere);
    world.run(1_000);
    world.next_episode(0, "f");
    world.run(10_000);
    assert!(!world.plays(0) && world.plays(1));
    assert_eq!(world.starts(1)[0].1.episode_id, "f");
    right(&world);
}

#[test]
fn a_press_there_just_as_playback_moves_away_wins() {
    for after in (5..800).step_by(5) {
        let mut world = playing(2);
        world.choose(1, PlayingChoice::MoveHere);
        world.run(after);
        let button = PlayingButton::PlayEntry {
            item: item("f", 7.0),
        };
        world.press(0, button, false, false);
        world.run(10_000);
        // It is the later press, wherever playback was by then.
        assert!(world.plays(0) && !world.plays(1), "{after} ms after it");
        right(&world);
    }
}

#[test]
fn of_three_that_press_together_again_and_again_one_plays() {
    for (seed, latency) in [[5, 5, 5], [5, 20, 60], [60, 5, 20], [20, 200, 5], [1, 2, 3]]
        .into_iter()
        .enumerate()
    {
        let mut world = World::new(3);
        for (d, latency) in world.devs.iter_mut().zip(latency) {
            d.latency = latency;
        }
        for round in 0..30 {
            for i in 0..3 {
                let item = item("e", 5.0);
                world.press(
                    (i + round) % 3,
                    PlayingButton::PlayEntry { item },
                    false,
                    false,
                );
                world.run(5 * ((seed + round) % 4) as i64);
            }
            world.run(8_000);
            let plays: Vec<_> = (0..3).filter(|i| world.plays(*i)).collect();
            assert_eq!(plays.len(), 1, "{latency:?}, round {round}");
            for i in (0..3).filter(|i| !plays.contains(i)) {
                let bar = world.view(i).bar;
                assert!(matches!(bar, PlayingBar::PlayingOn { .. }), "{bar:?}");
            }
            right(&world);
        }
    }
}

// Headphones

#[test]
fn headphones_pulled_out_after_a_call_leave_it_silent() {
    for pulled in [false, true] {
        let mut world = playing(2);
        world.interrupt(0);
        world.run(5_000);
        world.devs[0].still = true;
        let reason = ResumeReason::Interruption;
        world.send(0, PlayingEvent::WantsToResume { reason });
        world.run(500);
        if pulled {
            world.output_lost(0);
        }
        world.devs[0].still = false;
        world.run(10_000);
        assert_eq!(world.plays(0), !pulled);
        right(&world);
    }
}

#[test]
fn headphones_pulled_out_end_a_move_and_leave_what_is_controlled_alone() {
    let mut world = playing(2);
    world.devs[0].latency = 1_000;
    world.choose(1, PlayingChoice::MoveHere);
    world.run(500);
    world.output_lost(1);
    world.run(10_000);
    assert!(!world.plays(1));
    right(&world);
    let mut world = playing(2);
    world.choose(1, PlayingChoice::Control);
    world.run(500);
    world.output_lost(1);
    world.run(5_000);
    assert!(world.plays(0));
    right(&world);
}
