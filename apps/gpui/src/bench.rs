// Hidden windows do not get normal display-link ticks. Drive a real GPUI scene
// through dispatch and layout, then optionally render it to a Metal texture.
use super::*;
use std::time::{Duration, Instant};

pub fn run(window: Task<Result<WindowHandle<Player>>>, cx: &mut App) {
    cx.spawn(async move |cx| {
        let handle = window.await.unwrap();
        if let Some(mode) = std::env::args().find(|a| a.starts_with("--verify-")) {
            verify(handle, &mode, cx).await;
            cx.update(|cx| cx.quit());
            return;
        }
        let measured = handle
            .read_with(cx, |player, _| player.measured.clone())
            .unwrap();
        assert_eq!(measured.get(), Some(0));
        handle
            .read_with(cx, |player, _| {
                for (i, row) in player.lists[0].rows.iter().enumerate() {
                    assert_eq!(row.title, format!("Long Episode {:03}", i + 1));
                }
            })
            .unwrap();
        let win: AnyWindowHandle = handle.into();
        let delay = |ms| cx.background_executor().timer(Duration::from_millis(ms));
        let mut app = cx.clone();
        println!("READY");
        let playing = std::env::args().any(|a| a == "--playing");
        if playing {
            act(handle, Action::PlaySelected, &mut app);
            wait(handle, &app, |_, ms, p| p && ms >= 200).await;
        }
        delay(900).await;
        let mut layout = vec![];
        let mut capture = vec![];
        for phase in ["warm", "layout", "capture"] {
            if phase == "layout" {
                println!("BASE");
                delay(400).await;
            }
            if phase == "capture" {
                win.update(&mut app, |_, window, _| {
                    window.render_to_image().unwrap();
                })
                .unwrap();
                println!("GPU");
                delay(400).await;
            }
            let cycles = match phase {
                "warm" => 1,
                "layout" => 10,
                _ => 3,
            };
            for cycle in 0..cycles {
                for (key, expected) in [("cmd-end", 499), ("cmd-home", 0), ("down", 1), ("up", 0)] {
                    delay(65).await;
                    let event = KeyDownEvent {
                        keystroke: Keystroke::parse(key).unwrap(),
                        is_held: false,
                        prefer_character_input: false,
                    };
                    measured.set(None);
                    let elapsed = win
                        .update(&mut app, |_, window, cx| {
                            let start = Instant::now();
                            window.dispatch_event(event.to_platform_input(), cx);
                            window.draw(cx).clear(cx);
                            assert_eq!(measured.get(), Some(expected));
                            if phase == "capture" {
                                let image = window.render_to_image().unwrap();
                                let ms = start.elapsed().as_secs_f64() * 1000.;
                                assert!(image.width() > 0 && image.height() > 0);
                                if cycle == 0 && expected == 499 {
                                    eprintln!(
                                        "GPUI readback {} x {}",
                                        image.width(),
                                        image.height()
                                    );
                                    if let Ok(dir) = std::env::var("PODLIST_BENCH_IMAGES") {
                                        image.save(format!("{dir}/gpui.png")).unwrap();
                                    }
                                }
                                ms
                            } else {
                                start.elapsed().as_secs_f64() * 1000.
                            }
                        })
                        .unwrap();
                    match phase {
                        "layout" => layout.push(elapsed),
                        "capture" => capture.push(elapsed),
                        _ => {}
                    }
                }
            }
            if phase == "layout" {
                println!("END");
                delay(400).await;
            }
        }
        println!("DONE");
        if playing {
            let (_, ms, p) = status(handle, &app);
            assert!(p && ms > 4000);
            eprintln!("GPUI position at end {ms} ms");
        }
        delay(400).await;
        println!(
            "RESULT {}",
            serde_json::json!({"layout":layout,"capture":capture})
        );
        app.update(|cx| cx.quit());
    })
    .detach();
}

fn act(handle: WindowHandle<Player>, action: Action, cx: &mut AsyncApp) {
    handle
        .update(cx, |player, _, cx| player.action(action, cx))
        .unwrap();
}

fn status(handle: WindowHandle<Player>, cx: &AsyncApp) -> (usize, u64, bool) {
    handle
        .read_with(cx, |player, _| {
            assert!(
                player.audio.error.is_none(),
                "Playback failed: {:?}",
                player.audio.error
            );
            let (li, idx) = player
                .audio
                .now
                .as_ref()
                .unwrap()
                .find(&player.lists)
                .unwrap();
            (
                idx,
                player.lists[li].rows[idx].position_ms,
                player.audio.playing,
            )
        })
        .unwrap()
}

async fn wait(
    handle: WindowHandle<Player>,
    cx: &AsyncApp,
    ok: impl Fn(usize, u64, bool) -> bool,
) -> u64 {
    for _ in 0..150 {
        let (index, ms, playing) = status(handle, cx);
        if ok(index, ms, playing) {
            return ms;
        }
        cx.background_executor()
            .timer(Duration::from_millis(40))
            .await;
    }
    panic!("Transport stalled at {:?}", status(handle, cx))
}

async fn verify(handle: WindowHandle<Player>, mode: &str, cx: &mut AsyncApp) {
    if mode == "--verify-write" {
        act(handle, Action::Last, cx);
        act(handle, Action::PlaySelected, cx);
        wait(handle, cx, |idx, ms, p| idx == 499 && p && ms > 400).await;
        act(handle, Action::Previous, cx);
        wait(handle, cx, |idx, ms, p| idx == 498 && p && ms > 100).await;
        act(handle, Action::Next, cx);
        wait(handle, cx, |idx, ms, p| idx == 499 && p && ms > 750).await;
        act(handle, Action::Toggle, cx);
        let paused = wait(handle, cx, |_, _, p| !p).await;
        cx.background_executor()
            .timer(Duration::from_millis(300))
            .await;
        assert_eq!(status(handle, cx).1, paused);
        act(handle, Action::Skip(30000), cx);
        wait(handle, cx, |_, ms, p| !p && ms >= 30000).await;
        act(handle, Action::Skip(-15000), cx);
        let saved = wait(handle, cx, |_, ms, p| !p && (15000..20000).contains(&ms)).await;
        println!("VERIFIED MP3 start, previous, next, pause and +30/-15 seek · {saved} ms");
    } else if mode == "--verify-read" {
        let (idx, ms, p) = status(handle, cx);
        assert_eq!(idx, 499);
        assert!(!p && (15000..20000).contains(&ms));
        handle
            .read_with(cx, |player, _| {
                assert_eq!(player.lists[0].rows[499].title, "Long Episode 001")
            })
            .unwrap();
        act(handle, Action::Toggle, cx);
        let resumed = wait(handle, cx, |_, pos, p| p && pos > ms + 400).await;
        println!("VERIFIED order and paused restart · {ms} ms, resumed to {resumed} ms");
    } else {
        let path = std::env::var_os("PODLIST_GPUI_SAMPLE").unwrap().into();
        let peak = audio::decode("/audio/long-list/", Some(&path))
            .unwrap()
            .take(16000)
            .map(f32::abs)
            .fold(0., f32::max);
        assert!(peak > 0.001);
        act(handle, Action::PlaySelected, cx);
        let ms = wait(handle, cx, |_, ms, p| p && ms > 400).await;
        act(handle, Action::Toggle, cx);
        wait(handle, cx, |_, _, p| !p).await;
        println!("VERIFIED generated WAV · peak {peak} before mute, played {ms} ms");
    }
}
