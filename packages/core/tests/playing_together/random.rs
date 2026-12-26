//! Random people with three Devices, slow networks and apps that crash. Whatever they do: no
//! press acts over 5 seconds later, Play never goes back to an old place, a paused Device isn't
//! shown as playing, and in the end one Device plays at most and the server agrees.
//!
//! `SEEDS=20000 cargo test --release --test playing_together` tries more, `FROM=20001` with it the
//! next as many, `SEED=17` only that one.

use crate::world::*;

struct Dice(u64);
impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) % sides
    }
    fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.roll(all.len() as u64) as usize]
    }
}

fn story(seed: u64) -> Option<String> {
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut world = World::new(3);
    let mut story = vec![];
    let mut seen = [0; 3];
    for d in &mut world.devs {
        d.latency = dice.of(&[5, 20, 150, 700]);
        d.prepare_ms = dice.of(&[50, 400, 2_500]);
    }
    for _ in 0..14 {
        let i = dice.roll(3) as usize;
        let episode = dice.of(&["e", "f", "e@walk"]);
        let ask = dice.roll(3) > 0;
        let what = dice.roll(24);
        let mut person = world.now;
        story.push(format!("{person} d{i} #{what} {episode} ask={ask}"));
        match what {
            0..=2 => {
                let item = world.listed(i, episode);
                world.press(i, PlayingButton::PlayEntry { item }, ask, false);
            }
            3 => {
                let position = world.listed(i, episode).position;
                let item = item(episode, position + dice.roll(15) as f64);
                world.press(i, PlayingButton::PlayEntry { item }, ask, true);
            }
            4 | 5 => world.press(i, PlayingButton::Play {}, ask, false),
            6 | 7 => world.press(i, PlayingButton::Pause {}, ask, false),
            8 => world.press(i, PlayingButton::Skip { seconds: 300.0 }, ask, false),
            9 => world.network(i, false),
            10 | 11 => world.network(i, true),
            12 => world.choose(i, PlayingChoice::Control),
            13 => world.relaunch(i),
            14 if dice.roll(3) == 0 => world.restart_server(),
            15 => world.rewind(i),
            22 => {
                world.rewind_of(i, "walk");
                world.rewind_of(i, dice.of(&["default", "walk"]));
            }
            23 => {
                world.output_lost(i);
                person = world.now;
                world.run(dice.of(&[20, 400]));
                world.devs[i].no_output = false;
            }
            // A call of 3 seconds.
            16 if world.plays(i) => {
                world.interrupt(i);
                world.run(3_000);
                person = world.now;
                let reason = ResumeReason::Interruption;
                world.send(i, PlayingEvent::WantsToResume { reason });
            }
            17 | 18 if world.plays(i) => world.next_episode(i, "g"),
            19 | 20 => world.devs[i].still = true,
            21 => world.choose(i, PlayingChoice::ContinueHere),
            _ => {}
        }
        world.run(dice.of(&[20, 200, 900, 3_000, 15_000]));
        world.check_late(&mut seen, person);
        for d in &mut world.devs {
            d.still &= dice.roll(3) > 0;
        }
        if world.view(i).question.is_some() {
            let choice = dice.of(&[
                PlayingChoice::MoveHere,
                PlayingChoice::PlayHere,
                PlayingChoice::Control,
                PlayingChoice::PlayThere,
                PlayingChoice::Cancel,
            ]);
            story.push(format!("{} d{i} {choice:?}", world.now));
            person = world.now;
            world.choose(i, choice);
            world.run(300);
            world.check_late(&mut seen, person);
        }
    }
    let person = world.now;
    for i in 0..3 {
        world.network(i, true);
    }
    world.run(45_000);
    world.check_late(&mut seen, person);
    settled(&mut world);
    (!world.wrong.is_empty()).then(|| {
        format!(
            "seed {seed}:\n   {}\n   {}\n   {}",
            world.wrong.join("\n   "),
            story.join("\n   "),
            trace(&world)
        )
    })
}

/// What every Device did, when only one story is told.
fn trace(world: &World) -> String {
    if std::env::var("SEED").is_err() {
        return String::new();
    }
    let all = world.devs.iter().flat_map(|d| {
        let id = &d.who.device_id;
        d.log
            .iter()
            .map(move |(at, effect)| (*at, format!("{at} {id} {effect:?}")))
    });
    let mut all: Vec<_> = all.collect();
    all.sort_by_key(|(at, _)| *at);
    all.into_iter()
        .map(|(_, line)| line)
        .collect::<Vec<_>>()
        .join("\n   ")
}

fn settled(world: &mut World) {
    let playing: Vec<usize> = (0..3).filter(|i| world.plays(*i)).collect();
    let device = world.status().device;
    let says = device
        .as_ref()
        .filter(|d| d.state == PlayingState::Playing)
        .map(|d| (d.id.clone(), d.item.clone(), d.item_ago_millis));
    match (&playing[..], says) {
        ([], None) => {}
        ([i], Some((id, item, ago))) => {
            let real = world.place(*i).unwrap();
            let there = item.position + ago as f64 / 1000.0;
            if id != format!("d{i}")
                || !item.same_entry(&real)
                || (there - real.position).abs() > 3.0
            {
                let wrong = format!("d{i} plays {real:?}, the server says {id} {item:?}");
                world.wrong.push(wrong);
            }
        }
        (playing, says) => {
            let wrong = format!("play: {playing:?}, the server says {says:?}");
            world.wrong.push(wrong);
        }
    }
    for i in 0..3 {
        let view = world.view(i);
        if view.moving || !view.available || world.rewinds(i) > 0 {
            world.wrong.push(format!("d{i} hangs: {view:?}"));
        }
    }
}

#[test]
fn whatever_people_do() {
    let number = |name: &str| std::env::var(name).ok().and_then(|n| n.parse::<u64>().ok());
    if let Some(seed) = number("SEED") {
        assert_eq!(story(seed).unwrap_or_default(), "");
        return;
    }
    let seeds = number("SEEDS").unwrap_or(2_000);
    let first = number("FROM").unwrap_or(1);
    let threads = 4;
    let bad: Vec<String> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..threads)
            .map(|t| {
                scope.spawn(move || {
                    let mine = (first..first + seeds).filter(|seed| seed % threads == t);
                    mine.filter_map(story).collect::<Vec<_>>()
                })
            })
            .collect();
        runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
    });
    assert!(
        bad.is_empty(),
        "{} of {seeds} went wrong\n{}",
        bad.len(),
        bad[..bad.len().min(10)].join("\n")
    );
}
