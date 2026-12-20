#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
// Test-only driver for the complete client, with the production session dylib
// rebuilt for isolated storage. Hidden GPUI windows require explicit layout.
use super::verify::wait;
use super::*;
use std::time::{Duration, Instant};

pub async fn run(h: WindowHandle<Client>, cx: &mut AsyncApp, mode: &str) {
    let origin = std::env::var("PODLIST_URL").unwrap();
    assert!(origin.starts_with("http://127.0.0.1:"));
    send("connect", "", &origin, 0.);
    if mode == "scale" {
        return scale(h, cx).await;
    }
    wait(h, cx, "loaded", |c| c.library.total >= 515).await;
    if mode == "return" {
        wait(h, cx, "Electron edit", |c| {
            c.library.items.iter().any(|p| p.name == "Via Electron")
        })
        .await;
        let queue = h
            .read_with(cx, |c, _| {
                c.library
                    .items
                    .iter()
                    .find(|p| p.name == "Via Electron")
                    .unwrap()
                    .key
                    .clone()
            })
            .unwrap();
        send("browse", "playlist", &queue, 0.);
        wait(h, cx, "Mac position", |c| {
            c.library.title == "Via Electron"
                && c.current()
                    .is_some_and(|r| r.cursor && (41.0..=45.0).contains(&r.position))
        })
        .await;
        println!("RETURNED");
        return;
    }
    send("browse", "playlist", "large", 0.);
    wait(h, cx, "playlist", |c| {
        c.library.total == 500 && c.current().is_some_and(|r| r.title == "Long Episode 001")
    })
    .await;
    let first = h
        .read_with(cx, |c, _| c.current().unwrap().id.clone())
        .unwrap();
    if mode == "outbound" {
        send("create", "", "From GPUI", 0.);
        wait(h, cx, "new queue", |c| c.library.title == "From GPUI").await;
        let queue = h.read_with(cx, |c, _| c.library.key.clone()).unwrap();
        send("add", &first, &queue, 0.);
        wait(h, cx, "one entry", |c| c.library.total == 1).await;
        send("play", &first, &queue, 0.);
        wait(h, cx, "play", |c| {
            c.player.playing && c.player.position > 0.1
        })
        .await;
        send("seek", "", "", 23.);
        wait(h, cx, "seek", |c| c.player.position >= 22.).await;
        send("toggle", "", "", 0.);
        wait(h, cx, "pause", |c| {
            !c.player.playing && c.player.position >= 22.
        })
        .await;
        send("sync", "", "", 0.);
        cx.background_executor()
            .timer(Duration::from_millis(1500))
            .await;
        wait(h, cx, "sync", |c| {
            !c.library.busy && c.library.error.is_empty()
        })
        .await;
        println!("OUTBOUND");
        return;
    }
    let win: AnyWindowHandle = h.into();
    let draw = |cx: &mut AsyncApp| {
        win.update(cx, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap()
    };
    draw(cx);
    println!("READY");
    let settle = async |cx: &mut AsyncApp, ms: u64| {
        let mut last = h.read_with(cx, |c, _| c.event_number).unwrap();
        let start = Instant::now();
        while start.elapsed().as_millis() < ms.into() {
            cx.background_executor()
                .timer(Duration::from_millis(100))
                .await;
            let version = h.read_with(cx, |c, _| c.event_number).unwrap();
            if last != version {
                draw(cx);
                last = version;
            }
        }
    };
    settle(cx, 1200).await;
    println!("IDLE");
    settle(cx, 2600).await;
    println!("IDLE_END");
    send("play", &first, "large", 0.);
    wait(h, cx, "playing", |c| {
        c.player.playing && c.player.position > 0.1
    })
    .await;
    settle(cx, 700).await;
    println!("PLAY");
    settle(cx, 3400).await;
    println!("PLAY_END");
    let mut ms = vec![];
    for i in 0..24 {
        cx.background_executor()
            .timer(Duration::from_millis(100))
            .await;
        let event = KeyDownEvent {
            keystroke: Keystroke::parse(if i % 2 == 0 { "down" } else { "up" }).unwrap(),
            is_held: false,
            prefer_character_input: false,
        };
        let elapsed = win
            .update(cx, |_, window, cx| {
                let start = Instant::now();
                window.dispatch_event(event.to_platform_input(), cx);
                window.draw(cx).clear(cx);
                start.elapsed().as_secs_f64() * 1000.
            })
            .unwrap();
        h.read_with(cx, |c, _| {
            assert_eq!(
                c.current().unwrap().title,
                if i % 2 == 0 {
                    "Long Episode 002"
                } else {
                    "Long Episode 001"
                }
            )
        })
        .unwrap();
        if i >= 4 {
            ms.push(elapsed);
        }
    }
    let seconds = h.read_with(cx, |c, _| c.player.position).unwrap();
    println!(
        "RESULT {}",
        serde_json::json!({"ms":ms,"seconds":[seconds]})
    );
}

async fn scale(h: WindowHandle<Client>, cx: &mut AsyncApp) {
    let count: usize = std::env::var("PODLIST_SCALE").unwrap().parse().unwrap();
    wait(h, cx, "catalogue", |c| {
        c.library.total == count && !c.library.busy
    })
    .await;
    send("browse", "view", "bench-catalogue", 0.);
    wait(h, cx, "benchmark view", |c| {
        c.library.key == "bench-catalogue" && c.library.total == count
    })
    .await;
    let win: AnyWindowHandle = h.into();
    let draw = |cx: &mut AsyncApp| {
        win.update(cx, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap()
    };
    draw(cx);
    println!("READY");
    cx.background_executor()
        .timer(Duration::from_millis(1200))
        .await;
    println!("IDLE");
    cx.background_executor()
        .timer(Duration::from_millis(300))
        .await;
    let mut ms = vec![];
    let mut jumps = vec![];
    for index in (1..=24).map(|i| i * 8).chain([200, count / 2, count - 200]) {
        cx.background_executor()
            .timer(Duration::from_millis(80))
            .await;
        if index >= 200 {
            println!(
                "CHECKPOINT {}",
                serde_json::json!({"ms":ms,"jumps":jumps,"request":index})
            );
        }
        let start = Instant::now();
        h.update(cx, |c, _, cx| {
            c.scroll.scroll_to_item_strict(index, ScrollStrategy::Top);
            cx.notify();
        })
        .unwrap();
        draw(cx);
        // Missing ranges initially render placeholders. Include the fetch and
        // the subsequent populated layout in the measurement.
        while h
            .read_with(cx, |c, _| {
                (index..index + 8).any(|i| c.ranges.get(i).is_none())
            })
            .unwrap()
        {
            if start.elapsed().as_secs() >= 90 {
                eprintln!("Unpopulated range at {index}");
                std::process::exit(2);
            }
            cx.background_executor()
                .timer(Duration::from_millis(1))
                .await;
            draw(cx);
        }
        let elapsed = start.elapsed().as_secs_f64() * 1000.;
        h.read_with(cx, |c, _| {
            let state = c.scroll.0.borrow();
            let size = state.last_item_size.unwrap().contents.height / c.library.total as f32;
            let first = f32::from(-state.base_handle.offset().y) / f32::from(size);
            let last = first + f32::from(state.base_handle.bounds().size.height) / f32::from(size);
            let row = index;
            if !(first <= row as f32 + 0.1 && last > (row + 7) as f32) {
                eprintln!("row {row} outside {first}..{last}");
                std::process::exit(2);
            }
            for i in [0, 7] {
                if !c
                    .ranges
                    .get(row + i)
                    .is_some_and(|r| r.title.ends_with(&format!("— Episode {}", index + i + 1)))
                {
                    eprintln!("Wrong episode at {}", index + i);
                    std::process::exit(2);
                }
            }
        })
        .unwrap();
        if index >= 200 {
            jumps.push(elapsed)
        } else if index > 32 {
            ms.push(elapsed)
        }
    }
    println!("IDLE_END");
    // Diagnostic only, after the unmodified run and memory samples. At each
    // position alternate which sidebar goes first. Keep the same range, row
    // count, view, selection and database for both draws.
    // Warm the final range first. Both sidebar variants must render identical rows.
    let mut full = Vec::new();
    let mut limited = Vec::new();
    let podcasts = h
        .read_with(cx, |c, _| {
            c.library
                .items
                .iter()
                .filter(|i| i.scope == "podcast")
                .count()
        })
        .unwrap();
    if podcasts > 29 {
        for i in 0..24 {
            let index = count - 200 + 8 * (i + 1);
            cx.background_executor()
                .timer(Duration::from_millis(80))
                .await;
            // The hidden window doesn't redraw on refresh. Re-request the
            // range if a new Library snapshot replaced it during the pause.
            let start = Instant::now();
            while !h
                .update(cx, |c, _, _| {
                    c.ranges.ensure(index..index + 8, c.selected);
                    (index..index + 8).all(|i| {
                        c.ranges
                            .get(i)
                            .is_some_and(|r| r.title.ends_with(&format!("— Episode {}", i + 1)))
                    })
                })
                .unwrap()
            {
                assert!(
                    start.elapsed() < Duration::from_secs(20),
                    "sidebar at {index}"
                );
                cx.background_executor()
                    .timer(Duration::from_millis(5))
                    .await;
            }
            for limit in [i % 2 == 0, i % 2 != 0] {
                let hidden = h
                    .update(cx, |c, _, _| {
                        let end = c.library.items.len();
                        c.library
                            .items
                            .split_off(if limit { end - (podcasts - 29) } else { end })
                    })
                    .unwrap();
                let start = Instant::now();
                h.update(cx, |c, _, cx| {
                    c.scroll.scroll_to_item_strict(index, ScrollStrategy::Top);
                    cx.notify();
                })
                .unwrap();
                draw(cx);
                let elapsed = start.elapsed().as_secs_f64() * 1000.;
                h.update(cx, |c, _, _| c.library.items.extend(hidden))
                    .unwrap();
                if i >= 4 {
                    if limit {
                        limited.push(elapsed)
                    } else {
                        full.push(elapsed)
                    }
                }
            }
        }
    }
    println!(
        "RESULT {}",
        serde_json::json!({"ms":ms,"jumps":jumps,"sidebar":{"podcasts":podcasts,"full":full,"limited":limited}})
    );
    cx.background_executor()
        .timer(Duration::from_millis(300))
        .await;
}
