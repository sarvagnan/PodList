#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
// Compiled only into the disposable application. Exercise the same event path,
// database, decoder and Metal scene as an interactive launch.
use super::*;
use std::time::Duration;
thread_local! {
    pub static LOCAL_BUTTON: std::cell::Cell<Option<Point<Pixels>>> = const { std::cell::Cell::new(None) };
}

pub(super) async fn wait(
    h: WindowHandle<Client>,
    cx: &AsyncApp,
    label: &str,
    ok: impl Fn(&Client) -> bool,
) {
    for _ in 0..if label == "catalogue" { 36000 } else { 400 } {
        if label == "artwork" {
            let win: AnyWindowHandle = h.into();
            let mut app = cx.clone();
            win.update(&mut app, |_, window, cx| {
                window.draw(cx).clear(cx);
            })
            .unwrap();
        }
        if h.read_with(cx, |c, _| ok(c)).unwrap() {
            println!("OK {label}");
            return;
        }
        cx.background_executor()
            .timer(Duration::from_millis(50))
            .await;
    }
    h.read_with(cx, |c, _| {
        eprintln!(
            "Failed {label} · {} / {} / {} / {} / {} / {} rows, player {} {}s",
            c.message,
            c.library.source,
            c.library.error,
            c.player.error,
            c.library.title,
            c.library.total,
            c.player.playing,
            c.player.position
        )
    })
    .unwrap();
    std::process::exit(1)
}

pub fn run(window: Task<Result<WindowHandle<Client>>>, cx: &mut App) {
    cx.spawn(async move |cx| {
        let h = window.await.unwrap();
        let mode = std::env::var("GPUI_CHECK").unwrap();
        wait(h, cx, "startup", |c| !c.library.busy).await;
        if mode == "qualify" {
            let dir =
                std::path::PathBuf::from(std::env::var_os("PODLIST_UI_DATA_DIRECTORY").unwrap());
            let invitation = std::fs::read_to_string(dir.join("invite")).unwrap();
            send("connect", "", invitation.trim(), 0.);
            wait(h, cx, "paired catalogue", |c| {
                c.library
                    .items
                    .iter()
                    .any(|i| i.name == "Qualification seed")
            })
            .await;
            send("create", "", "GPUI qualification", 0.);
            wait(h, cx, "local edit", |c| {
                c.library.title == "GPUI qualification"
            })
            .await;
            send("sync", "", "", 0.);
            wait(h, cx, "peer edit", |c| {
                c.library.items.iter().any(|i| i.name == "GPUI peer")
            })
            .await;
            println!("PASS paired GPUI sync and live update");
            send("quit", "", "", 0.);
            return;
        }
        if matches!(mode.as_str(), "scale" | "full" | "outbound" | "return") {
            super::desktop::run(h, cx, &mode).await;
            send("quit", "", "", 0.);
            return;
        }
        if mode == "local" {
            let window: AnyWindowHandle = h.into();
            window
                .update(cx, |_, window, cx| {
                    window.draw(cx).clear(cx);
                    let position = LOCAL_BUTTON.get().expect("Use this Mac must be laid out");
                    window.dispatch_event(
                        MouseMoveEvent {
                            position,
                            ..Default::default()
                        }
                        .to_platform_input(),
                        cx,
                    );
                    window.dispatch_event(
                        MouseDownEvent {
                            position,
                            button: MouseButton::Left,
                            click_count: 1,
                            modifiers: Default::default(),
                            first_mouse: false,
                        }
                        .to_platform_input(),
                        cx,
                    );
                    window.draw(cx).clear(cx);
                    window.dispatch_event(
                        MouseUpEvent {
                            position,
                            button: MouseButton::Left,
                            click_count: 1,
                            modifiers: Default::default(),
                        }
                        .to_platform_input(),
                        cx,
                    );
                })
                .unwrap();
            wait(h, cx, "standalone", |c| {
                c.library.source == "On this Mac" && !c.library.items.is_empty()
            })
            .await;
            send("create", "", "On my Mac", 0.);
            wait(h, cx, "local edit", |c| c.library.title == "On my Mac").await;
            // Leave the main thread responsive while the parent checks the
            // bundled bridge. Avoid racing the Settings smoke test and quit.
            let ack =
                std::path::PathBuf::from(std::env::var_os("PODLIST_UI_DATA_DIRECTORY").unwrap())
                    .join("automation-checked");
            wait(h, cx, "automation reply", |_| ack.is_file()).await;
            for action in ["settings", "guide", "subscribe", "stats", "tools"] {
                send(action, "views", "", 0.);
                cx.background_executor()
                    .timer(Duration::from_millis(150))
                    .await;
            }
        } else if mode == "reconnected" {
            wait(h, cx, "reconnection", |c| {
                c.library.total >= 500 && !c.library.busy && c.library.error.is_empty()
            })
            .await;
            send("sync", "", "", 0.);
            cx.background_executor()
                .timer(Duration::from_millis(900))
                .await;
            wait(h, cx, "flush", |c| {
                !c.library.busy && c.library.error.is_empty()
            })
            .await;
        } else if mode == "offline" {
            wait(h, cx, "offline cache", |c| {
                c.library.total >= 500
                    && c.library
                        .items
                        .iter()
                        .any(|i| i.name == "Test queue" && i.count == 1)
            })
            .await;
            wait(h, cx, "resume paused", |c| {
                !c.player.playing && c.player.position >= 16.
            })
            .await;
            send("browse", "downloads", "", 0.);
            wait(h, cx, "Downloads", |c| {
                c.library.scope == "downloads" && c.library.total == 1
            })
            .await;
            wait(h, cx, "download persisted", |c| {
                c.current()
                    .is_some_and(|r| r.download == "stored" && r.id == c.player.id)
            })
            .await;
            send("toggle", "", "", 0.);
            wait(h, cx, "download playback", |c| {
                c.player.playing && c.player.position > 18.
            })
            .await;
            send("toggle", "", "", 0.);
            send("create", "", "Offline queue", 0.);
            wait(h, cx, "offline edit", |c| {
                c.library.title == "Offline queue"
            })
            .await;
        } else {
            let origin = std::env::var("GPUI_DEMO").unwrap();
            assert!(origin.starts_with("http://127.0.0.1:"));
            send("connect", "", &origin, 0.);
            wait(h, cx, "connected library", |c| c.library.total >= 500).await;
            let playlist = h
                .read_with(cx, |c, _| {
                    c.library
                        .items
                        .iter()
                        .find(|i| i.scope == "playlist" && i.count == 500)
                        .unwrap()
                        .key
                        .clone()
                })
                .unwrap();
            send("browse", "playlist", &playlist, 0.);
            wait(h, cx, "playlist", |c| {
                c.library.total == 500 && c.current().is_some()
            })
            .await;
            let window: AnyWindowHandle = h.into();
            window
                .update(cx, |_, window, cx| {
                    window.draw(cx).clear(cx);
                    let key = KeyDownEvent {
                        keystroke: Keystroke::parse("down").unwrap(),
                        is_held: false,
                        prefer_character_input: false,
                    };
                    window.dispatch_event(key.to_platform_input(), cx);
                })
                .unwrap();
            wait(h, cx, "keyboard selection", |c| {
                c.selected == Some(1) && c.notes.contains("002")
            })
            .await;
            let second = h
                .read_with(cx, |c, _| c.current().unwrap().id.clone())
                .unwrap();
            send("move", &second, &playlist, -1.);
            wait(h, cx, "reorder", |c| {
                c.selected == Some(0) && c.current().is_some_and(|r| r.id == second)
            })
            .await;
            send("undo", "", "", 0.);
            wait(h, cx, "restore order", |c| c.selected == Some(1)).await;
            let press = |key: &'static str, cx: &mut AsyncApp| {
                window
                    .update(cx, |_, w, cx| {
                        w.draw(cx).clear(cx);
                        w.dispatch_event(
                            KeyDownEvent {
                                keystroke: Keystroke::parse(key).unwrap(),
                                is_held: false,
                                prefer_character_input: false,
                            }
                            .to_platform_input(),
                            cx,
                        );
                        w.draw(cx).clear(cx);
                    })
                    .unwrap();
            };
            window
                .update(cx, |_, w, _| assert!(w.is_a11y_enabled()))
                .unwrap();
            press("tab", cx);
            h.update(cx, |c, w, _| assert!(!c.focus.is_focused(w)))
                .unwrap();
            press("shift-tab", cx);
            h.update(cx, |c, w, _| assert!(c.focus.is_focused(w)))
                .unwrap();
            println!("OK keyboard focus round trip");
            send("selectAll", "", "", 0.);
            wait(h, cx, "menu Select All", |c| c.multi.count() == 500).await;
            // Include rows outside the virtual list cache in the edit.
            h.read_with(cx, |c, _| c.batch().apply("star", "", None))
                .unwrap();
            wait(h, cx, "all pages starred", |c| {
                c.current().is_some_and(|r| r.starred)
            })
            .await;
            press("end", cx);
            wait(h, cx, "last page included", |c| {
                c.selected == Some(499) && c.current().is_some_and(|r| r.starred)
            })
            .await;
            send("undo", "", "", 0.);
            wait(h, cx, "undo all pages", |c| {
                c.selected == Some(499) && c.current().is_some_and(|r| !r.starred)
            })
            .await;
            h.update(cx, |c, _, cx| c.select(1, cx)).unwrap();
            wait(h, cx, "return to second row", |c| c.notes.contains("002")).await;
            press("shift-down", cx);
            wait(h, cx, "range selection", |c| c.multi.count() == 2).await;
            h.read_with(cx, |c, _| c.batch().apply("star", "", None))
                .unwrap();
            wait(h, cx, "bulk star", |c| {
                [1, 2]
                    .iter()
                    .all(|&i| c.ranges.get(i).is_some_and(|r| r.starred))
            })
            .await;
            send("undo", "", "", 0.);
            wait(h, cx, "undo bulk star", |c| {
                [1, 2]
                    .iter()
                    .all(|&i| c.ranges.get(i).is_some_and(|r| !r.starred))
            })
            .await;
            press("escape", cx);
            send("filter", "", "Long Episode 009", 0.);
            wait(h, cx, "scoped search", |c| {
                c.library.total == 1 && c.library.scope == "playlist" && c.notes.contains("009")
            })
            .await;
            send("open", "", &format!("podlist://playlist/{playlist}"), 0.);
            wait(h, cx, "open Playlist link", |c| {
                c.library.total == 500 && c.library.scope == "playlist"
            })
            .await;
            send("back", "", "", 0.);
            wait(h, cx, "back to scoped results", |c| {
                c.library.total == 1 && c.notes.contains("009")
            })
            .await;
            send("forward", "", "", 0.);
            wait(h, cx, "forward to Playlist", |c| c.library.total == 500).await;
            h.update(cx, |c, _, cx| c.select(199, cx)).unwrap();
            press("down", cx);
            wait(h, cx, "continuous keyboard crossing", |c| {
                c.selected == Some(200)
                    && c.current().is_some_and(|r| r.title == "Long Episode 201")
                    && c.notes.contains("201")
            })
            .await;
            press("end", cx);
            wait(h, cx, "last episode", |c| {
                c.selected == Some(499) && c.notes.contains("500")
            })
            .await;
            let last = h
                .read_with(cx, |c, _| c.current().unwrap().id.clone())
                .unwrap();
            send("star", &last, "", 1.);
            wait(h, cx, "retain distant selection after edit", |c| {
                c.selected == Some(499) && c.current().is_some_and(|r| r.id == last && r.starred)
            })
            .await;
            send("star", &last, "", 0.);
            wait(h, cx, "clear last star", |c| {
                c.current().is_some_and(|r| !r.starred)
            })
            .await;
            press("home", cx);
            press("end", cx);
            press("home", cx);
            wait(h, cx, "reverse direction", |c| {
                c.selected == Some(0) && c.notes.contains("001")
            })
            .await;
            h.update(cx, |c, _, cx| c.select(315, cx)).unwrap();
            send("search", "", "Long Episode 015", 0.);
            wait(h, cx, "search and notes", |c| {
                c.library.total == 1 && c.notes.contains("015")
            })
            .await;
            let id = h
                .read_with(cx, |c, _| c.current().unwrap().id.clone())
                .unwrap();
            send("star", &id, "", 1.);
            wait(h, cx, "star", |c| c.current().is_some_and(|r| r.starred)).await;
            let view = h
                .read_with(cx, |c, _| {
                    c.library
                        .items
                        .iter()
                        .find(|i| i.scope == "view" && i.name == "Starred")
                        .unwrap()
                        .key
                        .clone()
                })
                .unwrap();
            send("browse", "view", &view, 0.);
            wait(h, cx, "saved View", |c| {
                c.library.scope == "view" && c.current().is_some_and(|r| r.id == id)
            })
            .await;
            send("create", "", "Test queue", 0.);
            wait(h, cx, "create", |c| c.library.title == "Test queue").await;
            let queue = h.read_with(cx, |c, _| c.library.key.clone()).unwrap();
            send("add", &id, &queue, 0.);
            wait(h, cx, "add", |c| c.library.total == 1).await;
            send("undo", "", "", 0.);
            wait(h, cx, "undo", |c| c.library.total == 0).await;
            send("redo", "", "", 0.);
            wait(h, cx, "redo", |c| c.library.total == 1).await;
            send("activate", &queue, "", 0.);
            wait(h, cx, "active Playlist", |c| {
                c.library.items.iter().any(|i| i.key == queue && i.active)
            })
            .await;
            send("play", &id, &queue, 0.);
            wait(h, cx, "play", |c| {
                c.player.playing && c.player.position > 0.2
            })
            .await;
            send("speed", "", "", 1.25);
            wait(h, cx, "playback rate", |c| c.player.speed == 1.25).await;
            send("sleep", "", "", 15.);
            wait(h, cx, "sleep timer", |c| c.player.sleep).await;
            send("sleep", "", "", 0.);
            wait(h, cx, "cancel timer", |c| !c.player.sleep).await;
            send("seek", "", "", 17.);
            wait(h, cx, "seek", |c| c.player.position >= 16.).await;
            send("toggle", "", "", 0.);
            wait(h, cx, "pause", |c| {
                !c.player.playing && c.player.position >= 16.
            })
            .await;
            send("download", &id, "", 0.);
            wait(h, cx, "download", |c| {
                c.current().is_some_and(|r| r.download == "stored")
            })
            .await;
            send("browse", "playlist", &playlist, 0.);
            wait(h, cx, "return", |c| {
                c.library.total == 500 && !c.notes.is_empty()
            })
            .await;
            wait(h, cx, "artwork", |c| {
                c.covers.borrow().values().any(Option::is_some)
            })
            .await;
            send("sync", "", "", 0.);
            cx.background_executor()
                .timer(Duration::from_millis(750))
                .await;
            wait(h, cx, "refresh", |c| {
                !c.library.busy && c.library.error.is_empty()
            })
            .await;
        }
        let win: AnyWindowHandle = h.into();
        win.update(cx, |_, window, cx| {
            window.draw(cx).clear(cx);
            let image = window.render_to_image().unwrap();
            image.save(std::env::var("GPUI_IMAGE").unwrap()).unwrap();
        })
        .unwrap();
        println!("PASS {mode}");
        send("quit", "", "", 0.);
    })
    .detach();
}
