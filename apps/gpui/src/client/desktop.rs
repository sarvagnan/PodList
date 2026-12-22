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
    if mode == "cold" {
        return cold(h, cx).await;
    }
    if mode == "scale" || mode == "first" {
        return scale(h, cx).await;
    }
    if mode == "partial" {
        wait(h, cx, "partial catalogue", |c| {
            c.library.busy && c.library.total > 0 && c.library.total < 15
        })
        .await;
        send("playPlaylist", "large", "", 0.);
        wait(h, cx, "stream before second page", |c| {
            c.library.busy
                && c.player.title == "Long Episode 001"
                && c.player.playing
                && c.player.position > 0.1
        })
        .await;
        println!("STREAMING");
        wait(h, cx, "playback through sync", |c| {
            !c.library.busy
                && c.library.total >= 515
                && c.player.playing
                && c.player.title == "Long Episode 001"
                && c.player.position > 0.5
        })
        .await;
        println!("PARTIAL_OK");
        return;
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

/// First use of a paired server's Library (bench/cold.mjs): each step's time in
/// milliseconds from its own start, and `at` from the connect command, while the
/// replica is still being built. Then the same steps once it is complete.
async fn cold(h: WindowHandle<Client>, cx: &mut AsyncApp) {
    let count: usize = std::env::var("PODLIST_SCALE").unwrap().parse().unwrap();
    let limit = Duration::from_secs(
        std::env::var("PODLIST_CATALOGUE_WAIT_SECONDS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1800),
    );
    let win: AnyWindowHandle = h.into();
    let launched = Instant::now();
    let until = async |cx: &mut AsyncApp, step: &str, done: &dyn Fn(&Client) -> bool| {
        let start = Instant::now();
        // Draw as a visible window would: rows are asked for as they're laid out.
        let mut slowest: f64 = 0.;
        loop {
            let drawing = Instant::now();
            win.update(cx, |_, window, cx| window.draw(cx).clear(cx))
                .unwrap();
            slowest = slowest.max(drawing.elapsed().as_secs_f64() * 1000.);
            if h.read_with(cx, |c, _| done(c)).unwrap() {
                break;
            }
            let limit = if step == "replica" {
                limit
            } else {
                Duration::from_secs(120)
            };
            if start.elapsed() > limit {
                h.read_with(cx, |c, _| {
                    eprintln!(
                        "TIMEOUT {step}: total {} busy {} error {:?} message {:?}",
                        c.library.total, c.library.busy, c.library.error, c.message
                    );
                })
                .unwrap();
                std::process::exit(2);
            }
            cx.background_executor()
                .timer(Duration::from_millis(if step == "replica" {
                    50
                } else {
                    4
                }))
                .await;
        }
        let (busy, total, preview, titles) = h
            .read_with(cx, |c, _| {
                (
                    c.library.busy,
                    c.library.total,
                    c.library.search_preview,
                    c.library.title_preview,
                )
            })
            .unwrap();
        println!(
            "STEP {}",
            serde_json::json!({
                "step": step,
                "ms": start.elapsed().as_secs_f64() * 1000.,
                "at": launched.elapsed().as_secs_f64() * 1000.,
                "draw": slowest,
                "syncing": busy,
                "preview": preview,
                "titles": titles,
                "total": total,
            })
        );
    };
    let scroll = |cx: &mut AsyncApp, index: usize| {
        h.update(cx, |c, _, cx| {
            c.scroll.scroll_to_item_strict(index, ScrollStrategy::Top);
            cx.notify();
        })
        .unwrap();
    };
    // Every row is numbered by its place in the list.
    let shown = |c: &Client, index: usize| {
        (index..index + 8).all(|i| {
            c.ranges
                .get(i)
                .is_some_and(|r| r.title.ends_with(&format!("— Episode {}", i + 1)))
        })
    };

    until(cx, "rows", &|c| c.library.total > 0 && shown(c, 0)).await;
    until(cx, "whole", &|c| c.library.total == count).await;
    for (step, index) in [("scroll", 192), ("middle", count / 2), ("end", count - 60)] {
        scroll(cx, index);
        until(cx, step, &|c| shown(c, index)).await;
    }
    let steps = async |cx: &mut AsyncApp, prefix: &str| {
        // One Episode in six matches the first. Every Episode matches a word of the
        // second, and its other word is too short for the text index.
        for (step, query) in [("search", "railways"), ("broad", "episode 77")] {
            send("search", "", query, 0.);
            until(cx, &format!("{prefix}{step}"), &|c| {
                c.library.query == query && c.library.total > 0 && c.ranges.get(0).is_some()
            })
            .await;
            // Do not count a playable first page as a finished search. During
            // initial sync we still exercise replacement of an in-flight query.
            if !prefix.is_empty() || h.read_with(cx, |c, _| c.library.search_preview).unwrap() {
                let first = if step == "search" { 5 } else { 77 };
                let suffix = format!("— Episode {first}");
                let correct_top =
                    |c: &Client| c.ranges.get(0).is_some_and(|r| r.title.ends_with(&suffix));
                assert!(h.read_with(cx, |c, _| correct_top(c)).unwrap());
                if !prefix.is_empty() {
                    h.update(cx, |c, _, cx| {
                        c.select_all();
                        assert_eq!(c.multi.count(), c.library.total);
                        cx.notify();
                    })
                    .unwrap();
                }
                until(cx, &format!("{prefix}{step}-remaining"), &|c| {
                    c.library.query == query
                        && !c.library.search_preview
                        && c.library.total > 0
                        && correct_top(c)
                })
                .await;
                if !prefix.is_empty() {
                    h.read_with(cx, |c, _| {
                        assert_eq!(c.multi.count(), c.library.total);
                        assert!(!c.multi.all_matches);
                    })
                    .unwrap();
                }
            }
        }
        if !prefix.is_empty() && count >= 10_000 {
            for (step, number) in [("older", 3100), ("oldest", count)] {
                let query = number.to_string();
                let suffix = format!("— Episode {number}");
                send("search", "", &query, 0.);
                until(cx, step, &|c| {
                    c.library.query == query
                        && c.ranges.get(0).is_some_and(|r| r.title.ends_with(&suffix))
                })
                .await;
                until(cx, &format!("{step}-remaining"), &|c| {
                    c.library.query == query && !c.library.search_preview && c.library.total > 0
                })
                .await;
                h.read_with(cx, |c, _| assert_eq!(c.multi.count(), 0))
                    .unwrap();
            }
        }
        send("search", "", "", 0.);
        until(cx, &format!("{prefix}clear"), &|c| {
            c.library.query.is_empty() && c.library.total == count && c.ranges.get(0).is_some()
        })
        .await;
    };
    let (episode, title) = h
        .read_with(cx, |c, _| {
            let row = c.ranges.get(count - 55).unwrap();
            (row.id.clone(), row.title.clone())
        })
        .unwrap();
    send("play", &episode, "", 0.);
    until(cx, "play", &|c| {
        c.player.title == title && c.player.playing && c.player.position > 0.1
    })
    .await;
    steps(cx, "").await;
    let place = count / 2;
    scroll(cx, place);
    until(cx, "place", &|c| shown(c, place)).await;
    let top = |cx: &mut AsyncApp| {
        h.read_with(cx, |c, _| {
            f32::from(c.scroll.0.borrow().base_handle.offset().y)
        })
        .unwrap()
    };
    let before = top(cx);
    until(cx, "replica", &|c| {
        !c.library.busy && c.library.error.is_empty()
    })
    .await;
    // Handover left the list where it was, and the Episode playing.
    until(cx, "settled", &|c| shown(c, place)).await;
    assert_eq!(before, top(cx));
    h.read_with(cx, |c, _| {
        assert_eq!(c.library.total, count);
        assert!(c.player.title == title && c.player.playing);
    })
    .unwrap();
    steps(cx, "local-").await;
    println!("COLD_OK");
    if std::env::var_os("PODLIST_WAIT_INDEX").is_some() {
        // bench/cold.mjs watches the profile's own database and ends the process.
        std::future::pending::<()>().await;
    }
}

async fn scale(h: WindowHandle<Client>, cx: &mut AsyncApp) {
    let count: usize = std::env::var("PODLIST_SCALE").unwrap().parse().unwrap();
    let win: AnyWindowHandle = h.into();
    let draw = |cx: &mut AsyncApp| {
        win.update(cx, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap()
    };
    // Time a populated draw after a real scroll, without waiting for sync.
    wait(h, cx, "first rows", |c| {
        c.library.total >= 16 && (0..16).all(|i| c.ranges.get(i).is_some())
    })
    .await;
    h.update(cx, |c, _, cx| {
        c.scroll.scroll_to_item_strict(8, ScrollStrategy::Top);
        cx.notify();
    })
    .unwrap();
    draw(cx);
    if std::env::var("GPUI_CHECK").as_deref() == Ok("first") {
        let (episode, title) = h
            .read_with(cx, |c, _| {
                assert!(c.library.busy);
                // A server that answers list reads shows its whole Library here. Others
                // show the pages that have arrived.
                assert!(c.library.total >= count);
                let state = c.scroll.0.borrow();
                let size = state.last_item_size.unwrap().contents.height / c.library.total as f32;
                let first = f32::from(-state.base_handle.offset().y) / f32::from(size);
                let last =
                    first + f32::from(state.base_handle.bounds().size.height) / f32::from(size);
                assert!((first - 8.).abs() < 0.1 && last > 15.);
                let row = c.ranges.get(8).unwrap();
                assert!(row.title.contains("— Episode "));
                assert!(c.ranges.get(15).unwrap().title.contains("— Episode "));
                (row.id.clone(), row.title.clone())
            })
            .unwrap();
        println!(
            "USABLE {}",
            h.read_with(cx, |c, _| c.library.total).unwrap()
        );
        send("play", &episode, "", 0.);
        wait(h, cx, "first playback", |c| {
            c.library.busy && c.player.title == title && c.player.playing && c.player.position > 0.1
        })
        .await;
        println!("STREAMING");
        return;
    }
    println!(
        "USABLE {}",
        h.read_with(cx, |c, _| c.library.total).unwrap()
    );
    wait(h, cx, "catalogue", |c| {
        c.library.total == count && !c.library.busy
    })
    .await;
    send("browse", "view", "bench-catalogue", 0.);
    wait(h, cx, "benchmark view", |c| {
        c.library.key == "bench-catalogue" && c.library.total == count
    })
    .await;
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
    // pod-apx.42 trace, one record per request including warm-ups. It only
    // reads client state, so the timed path matches the untraced driver.
    let launched = Instant::now();
    let mut trace = vec![];
    let measure = async |cx: &mut AsyncApp, index: usize, trace: &mut Vec<serde_json::Value>| {
        let paused = Instant::now();
        cx.background_executor()
            .timer(Duration::from_millis(80))
            .await;
        let late = paused.elapsed().as_secs_f64() * 1000. - 80.;
        let state = |cx: &mut AsyncApp| {
            h.read_with(cx, |c, _| {
                (c.event_number, c.library.generation, c.library.revision)
            })
            .unwrap()
        };
        let before = state(cx);
        let start = Instant::now();
        h.update(cx, |c, _, cx| {
            c.scroll.scroll_to_item_strict(index, ScrollStrategy::Top);
            cx.notify();
        })
        .unwrap();
        draw(cx);
        let first = start.elapsed().as_secs_f64() * 1000.;
        let missing = h
            .read_with(cx, |c, _| {
                (index..index + 8)
                    .filter(|&i| c.ranges.get(i).is_none())
                    .count()
            })
            .unwrap();
        let mut slowest = first;
        let mut redraws = 0;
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
            let t = Instant::now();
            draw(cx);
            slowest = slowest.max(t.elapsed().as_secs_f64() * 1000.);
            redraws += 1;
        }
        let elapsed = start.elapsed().as_secs_f64() * 1000.;
        let after = state(cx);
        trace.push(serde_json::json!({
            "index": index,
            "at": start.duration_since(launched).as_secs_f64() * 1000.,
            "late": late,
            "first": first,
            "missing": missing,
            "redraws": redraws,
            "slowestDraw": slowest,
            "events": after.0 - before.0,
            "generation": after.1 != before.1,
            "revision": after.2 != before.2,
            "ms": elapsed,
        }));
        elapsed
    };
    for index in (1..=24).map(|i| i * 8).chain([200, count / 2, count - 200]) {
        if index >= 200 {
            println!(
                "CHECKPOINT {}",
                serde_json::json!({"ms":ms,"jumps":jumps,"request":index})
            );
        }
        let elapsed = measure(cx, index, &mut trace).await;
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
    if std::env::var_os("PODLIST_CHECK_IDLE").is_some() {
        let generation = h.read_with(cx, |c, _| c.library.generation).unwrap();
        cx.background_executor()
            .timer(Duration::from_secs(32))
            .await;
        h.read_with(cx, |c, _| {
            assert!(!c.library.busy && c.library.error.is_empty());
            assert_eq!(
                generation, c.library.generation,
                "unchanged heartbeat refreshed the list"
            );
        })
        .unwrap();
        println!("IDLE_VERIFIED");
    }
    // Optional extra eight-row sweeps for pod-apx.42, after the memory sample.
    // Each pass starts in a different uncached part of the list.
    let passes: usize = std::env::var("PODLIST_TRACE_PASSES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut extra = vec![];
    for pass in 0..passes {
        let base = (pass * 7919 * 64 + 4096) % (count - 400) / 64 * 64;
        for step in 0..24 {
            let index = base + step * 8;
            measure(cx, index, &mut extra).await;
            let ok = h
                .read_with(cx, |c, _| {
                    c.ranges
                        .get(index)
                        .is_some_and(|r| r.title.ends_with(&format!("— Episode {}", index + 1)))
                })
                .unwrap();
            if !ok {
                eprintln!("Wrong episode at {index}");
                std::process::exit(2);
            }
        }
    }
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
        serde_json::json!({"ms":ms,"jumps":jumps,"trace":trace,"extra":extra,"sidebar":{"podcasts":podcasts,"full":full,"limited":limited}})
    );
    cx.background_executor()
        .timer(Duration::from_millis(300))
        .await;
}
