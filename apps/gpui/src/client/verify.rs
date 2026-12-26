#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
// Compiled only into the disposable application. Exercise the same event path,
// database, decoder and Metal scene as an interactive launch.
use super::settings::SettingsGroup;
use super::*;
use std::time::Duration;
thread_local! {
    pub static LOCAL_BUTTON: std::cell::Cell<Option<Point<Pixels>>> = const { std::cell::Cell::new(None) };
    /// Layout width for the render check where the window cannot be resized.
    pub static WIDTH: std::cell::Cell<Option<f32>> = const { std::cell::Cell::new(None) };
}

pub(super) async fn wait(
    h: WindowHandle<Client>,
    cx: &AsyncApp,
    label: &str,
    ok: impl Fn(&Client) -> bool,
) {
    // PODLIST_CATALOGUE_WAIT_SECONDS extends the fresh large-library sync (default 30 min).
    let catalogue = std::env::var("PODLIST_CATALOGUE_WAIT_SECONDS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(1800)
        * 20;
    for _ in 0..if label == "catalogue" { catalogue } else { 400 } {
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
        if matches!(
            mode.as_str(),
            "scale" | "full" | "outbound" | "return" | "partial" | "first" | "cold"
        ) {
            super::desktop::run(h, cx, &mode).await;
            send("quit", "", "", 0.);
            return;
        }
        if mode == "render" || mode == "devices" {
            if mode == "render" {
                render_states(h, cx).await;
            }
            render_elsewhere(h, cx).await;
            println!("PASS {mode}");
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
                // "On this Mac", or "On this computer" off macOS.
                c.library.source.starts_with("On this ") && !c.library.items.is_empty()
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
            // The local launch created a Playlist. Connecting now offers to
            // merge it into the server. Keep the two fixture Libraries separate.
            wait(h, cx, "Bring Over preview", |c| {
                c.connection.bring_over.open
            })
            .await;
            send("bringOver", "decline", "", 0.);
            wait(h, cx, "keep local Library separate", |c| {
                !c.connection_modal()
            })
            .await;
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
            wait(h, cx, "restore order", |c| {
                c.selected == Some(1)
                    && c.library.redo_title.is_some()
                    && c.current().is_some_and(|r| r.id == second)
            })
            .await;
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
            press("right", cx);
            h.update(cx, |c, w, _| {
                assert!(c.keys.actions.iter().any(|handle| handle.is_focused(w)))
            })
            .unwrap();
            press("left", cx);
            h.update(cx, |c, w, _| assert!(c.focus.is_focused(w)))
                .unwrap();
            for letter in [
                "l", "o", "n", "g", "space", "e", "p", "i", "s", "o", "d", "e", "space", "4", "6",
                "9",
            ] {
                press(letter, cx);
            }
            wait(h, cx, "title jump across pages", |c| {
                c.selected == Some(468) && c.notes.contains("469")
            })
            .await;
            h.update(cx, |c, _, cx| {
                c.keys.clear();
                c.select(1, cx);
            })
            .unwrap();
            wait(h, cx, "return from title jump", |c| {
                c.selected == Some(1) && c.notes.contains("002")
            })
            .await;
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
            send("playPlaylist", &queue, "", 0.);
            wait(h, cx, "active Playlist", |c| {
                c.library.items.iter().any(|i| i.key == queue && i.active)
            })
            .await;
            wait(h, cx, "play", |c| {
                c.player.id == id && c.player.playing && c.player.position > 0.2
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
            // Readback is Metal-only in GPUI 0.3; other platforms skip it.
            match window.render_to_image() {
                Ok(image) => image.save(std::env::var("GPUI_IMAGE").unwrap()).unwrap(),
                Err(error) if !cfg!(target_os = "macos") => println!("SKIP readback: {error}"),
                Err(error) => panic!("readback failed: {error}"),
            }
        })
        .unwrap();
        println!("PASS {mode}");
        send("quit", "", "", 0.);
    })
    .detach();
}

/// Fixture rows, a playing Episode with chapters and section snapshots,
/// fed straight into the client: no session, server or audio involved.
fn fixture_library(scope: &str, key: &str) -> Library {
    let item = |scope: &str, key: &str, name: &str, count: usize, active: bool| {
        podlist_core::session::Item {
            scope: scope.into(),
            key: key.into(),
            name: name.into(),
            count,
            active,
        }
    };
    let rows: Vec<session::Episode> = (0..if scope == "playlist" { 12 } else { 40 })
        .map(|i| session::Episode {
            id: format!("ep-{i}"),
            title: format!("Fixture Episode {i:02} with a title long enough to truncate in a row"),
            podcast: format!("Fixture Podcast {}", i % 4),
            date: "21 Dec 2026".into(),
            duration: 1800. + i as f64 * 60.,
            position: if i % 3 == 0 { 300. } else { 0. },
            played: i % 5 == 0,
            starred: i % 4 == 0,
            cursor: i == 1,
            art: String::new(),
            download: ["", "stored", "queued", "failed"][i % 4].into(),
            url: "https://example.invalid/episode".into(),
            ..Default::default()
        })
        .collect();
    Library {
        revision: 1,
        editable: true,
        generation: 1,
        block: 40,
        selection: 0,
        items: vec![
            item("view", "v1", "Starred", 10, false),
            item("playlist", "p1", "Fixture queue", 12, true),
            item("playlist", "p2", "Later", 3, false),
            item("podcast", "s1", "Fixture Podcast 0", 10, false),
            item("podcast", "s2", "Fixture Podcast 1", 10, false),
        ],
        total: rows.len(),
        rows,
        scope: scope.into(),
        key: key.into(),
        title: "Fixture".into(),
        source: "Fixture Library".into(),
        ..Default::default()
    }
}

/// Changes the client, waits for the frame to reach the screen, then, when
/// `GPUI_SHOTS` names a directory, saves a Metal readback on macOS or the X display elsewhere.
async fn step(
    h: WindowHandle<Client>,
    cx: &AsyncApp,
    label: &str,
    change: impl FnOnce(&mut Client, &mut Context<Client>),
) {
    let mut app = cx.clone();
    h.update(&mut app, |c, _, cx| {
        change(c, cx);
        cx.notify();
    })
    .unwrap();
    // Hidden check windows get no frame callbacks: lay out and paint here.
    let window: AnyWindowHandle = h.into();
    window
        .update(&mut app, |_, window, cx| window.draw(cx).clear(cx))
        .unwrap();
    cx.background_executor()
        .timer(Duration::from_millis(150))
        .await;
    if let Some(dir) = std::env::var_os("GPUI_SHOTS") {
        let file = std::path::Path::new(&dir).join(format!("{}.png", label.replace(' ', "-")));
        #[cfg(target_os = "macos")]
        window
            .update(&mut app, |_, window, cx| {
                window.draw(cx).clear(cx);
                window.render_to_image().unwrap().save(file).unwrap();
            })
            .unwrap();
        #[cfg(not(target_os = "macos"))]
        let _ = std::process::Command::new("import")
            .args(["-window", "root"])
            .arg(file)
            .status();
    }
    println!("OK render {label}");
}

/// Resizes the window and makes the breakpoints use the requested width.
async fn resize(h: WindowHandle<Client>, cx: &AsyncApp, width: f32, height: f32) {
    let mut app = cx.clone();
    h.update(&mut app, |_, window, _| {
        window.resize(size(px(width), px(height)))
    })
    .unwrap();
    // Xvfb has no window manager to apply the resize; lay out at the width anyway.
    WIDTH.with(|w| w.set(Some(width)));
    cx.background_executor()
        .timer(Duration::from_millis(500))
        .await;
}

async fn render_states(h: WindowHandle<Client>, cx: &AsyncApp) {
    for (width, height) in [(1440., 900.), (900., 760.), (520., 760.)] {
        resize(h, cx, width, height).await;
        let w = width as u32;
        step(
            h,
            cx,
            &format!("{w} 01 browse with target Playlist"),
            |c, cx| {
                c.update_library(fixture_library("all", ""), cx);
                use podlist_core::session::{QueueEntry, QueueSnapshot, QueuePlaylist};
                let entry = |i: usize| QueueEntry {
                    id: format!("ep-{i}"), title: format!("Fixture Episode {i:02} with a long title"),
                    podcast: format!("Fixture Podcast {}", i%4), duration: 1800., available: true, ..Default::default()
                };
                for role in [queue::TARGET, queue::PLAYING] {
                    c.queue_event(Event::Queue(QueueSnapshot {
                        role: role.into(), generation: 1, playlist_id:"p1".into(), name:"Fixture queue".into(),
                        active: true, block: 64, upcoming: 10, current: Some(entry(1)), rows:(2..12).map(entry).collect(),
                        playlists: vec![QueuePlaylist {id:"p1".into(), name:"Fixture queue".into(), active:true, count:12},
                        QueuePlaylist {id:"p2".into(),name:"Later".into(),active:false,count:3}],
                        ..Default::default()
                    }), cx);
                }
                c.player = session::Player {
                    id: "ep-1".into(),
                    key: "p1".into(),
                    title: "Fixture Episode 01".into(),
                    podcast: "Fixture Podcast 1".into(),
                    speed: 1.25,
                    playing: true,
                    duration: 3600.,
                    position: 650.,
                    sleep: true,
                    sleep_mode: "chapter".into(),
                    chapters: 3,
                    chapter_list: [(0., "Intro"), (600., "Interview"), (3000., "")]
                        .map(|(start, title)| session::Chapter {
                            title: title.into(),
                            start,
                            ..Default::default()
                        })
                        .to_vec(),
                    notes: "<p>Fixture <b>show notes</b> with <a href=\"https://example.org\">a link</a>.</p>".into(),
                    ..Default::default()
                };
            },
        )
        .await;
        let viewport = h.read_with(cx, |c, _| c.viewport.get()).unwrap();
        assert_eq!(viewport, width, "layout width");
        step(h, cx, &format!("{w} 02 opened Episode"), |c, cx| {
            c.select(1, cx);
            c.notes = "<p>Meet the <strong>guest</strong> and explore the <a href='https://example.org/'>transcript</a>.</p><ul><li>Introduction</li><li>Interview</li></ul>".into();
            c.opened = true;
        })
        .await;
        if w == 1440 {
            for (width, expected) in [(180., 260.), (550., 440.), (400., 400.)] {
                step(h, cx, &format!("{w} inspector {expected}"), |c, cx| {
                    c.set_panel_width(width, cx);
                    assert_eq!(c.prefs.panel_width, expected);
                    assert_eq!(prefs::Prefs::load().panel_width, expected);
                })
                .await;
            }
        }
        step(h, cx, &format!("{w} 03 Add to Playlist chooser"), |c, _| {
            c.chooser = true
        })
        .await;
        step(h, cx, &format!("{w} 04 bulk selection"), |c, _| {
            c.chooser = false;
            c.multi = selection::Selection::single(1);
            c.multi.extend(4, 1);
        })
        .await;
        step(h, cx, &format!("{w} 05 Playlist"), |c, cx| {
            c.multi = selection::Selection::default();
            c.update_library(fixture_library("playlist", "p1"), cx);
        })
        .await;
        step(h, cx, &format!("{w} 06 Listening Timeline"), |c, cx| {
            use podlist_core::session::{TimelineRow, TimelineSnapshot};
            c.queue_event(
                Event::Timeline(TimelineSnapshot {
                    playlist_id: "p1".into(),
                    name: "Fixture queue".into(),
                    rows: vec![
                        TimelineRow {
                            kind: "day".into(),
                            label: "Today".into(),
                            ..Default::default()
                        },
                        TimelineRow {
                            kind: "listened".into(),
                            episode_id: "ep-1".into(),
                            title: "Fixture Episode 01".into(),
                            label: "09:10".into(),
                            end_label: "09:20".into(),
                            to: 600.,
                            at: 1,
                            end: 600001,
                            ..Default::default()
                        },
                    ],
                }),
                cx,
            );
            c.timeline_tab = true
        })
        .await;
        step(h, cx, &format!("{w} 07 speed menu"), |c, _| {
            c.timeline_tab = false;
            c.speed_menu = true;
        })
        .await;
        step(h, cx, &format!("{w} 08 sleep menu"), |c, _| {
            c.speed_menu = false;
            c.timer = true;
        })
        .await;
        step(h, cx, &format!("{w} 09 Now Playing drawer"), |c, _| {
            c.timer = false;
            c.expanded = true;
        })
        .await;
        for (n, page) in ["library", "trash", "views", "playlists"]
            .into_iter()
            .enumerate()
        {
            step(h, cx, &format!("{w} 1{n} {page} page"), |c, _| {
                c.expanded = false;
                c.page = Some(page);
                c.panel = PanelState::Tools(session::ToolsSnapshot {
                    tab: panels::page_tab(page).into(),
                    views: vec![session::ToolViewRow {
                        id: "v1".into(),
                        name: "Starred".into(),
                        count: 10,
                        ..Default::default()
                    }],
                    playlists: vec![session::ToolPlaylistRow {
                        id: "p1".into(),
                        name: "Fixture queue".into(),
                        count: 12,
                        active: true,
                        ..Default::default()
                    }],
                    podcasts: ["The weekly discussion", "Recipes from the field"]
                        .into_iter()
                        .enumerate()
                        .map(|(i, name)| session::ToolPodcastRow {
                            id: format!("s{i}"),
                            title: name.into(),
                            episodes: 20,
                            unplayed: 9,
                            download_mode: if i == 0 { "never" } else { "allNew" }.into(),
                            ..Default::default()
                        })
                        .collect(),
                    trash: vec![podlist_core::session::ToolTrashRow {
                        id: "p3".into(),
                        name: "Old favourites".into(),
                        count: 5,
                        deleted_at: 1_798_000_000_000,
                    }],
                    ..Default::default()
                });
            })
            .await;
        }
        step(h, cx, &format!("{w} 14 sidebar sheet"), |c, _| {
            c.page = None;
            c.panel = PanelState::None;
            c.sidebar_sheet = true;
        })
        .await;
        for group in SettingsGroup::ALL {
            step(h, cx, &format!("{w} 15 settings {group:?}"), |c, _| {
                c.sidebar_sheet = false;
                c.prefs.settings_group = group;
                c.panel = PanelState::Settings(Default::default());
            })
            .await;
        }
        step(h, cx, &format!("{w} 16 stats"), |c, _| {
            c.panel = PanelState::Stats(Default::default())
        })
        .await;
        step(h, cx, &format!("{w} 17 guide"), |c, _| {
            c.panel = PanelState::Guide
        })
        .await;
        step(h, cx, &format!("{w} 18 shortcuts and toast"), |c, _| {
            c.panel = PanelState::None;
            c.shortcuts = true;
            c.show_toast("Removed 2 Entries".into(), true);
        })
        .await;
        step(h, cx, &format!("{w} 19 confirm"), |c, _| {
            c.shortcuts = false;
            c.ask(editors::Confirm {
                title: "Delete the View?".into(),
                detail: "Undo brings it back.".into(),
                button: "Delete View",
                action: "deleteView",
                id: "v1".into(),
                value: String::new(),
                number: 0.,
                done: "Deleted View".into(),
                undoable: true,
            });
        })
        .await;
        step(h, cx, &format!("{w} 20 reset"), |c, _| {
            c.confirm = None;
            c.toast = None;
        })
        .await;
        use podlist_core::session::{
            BringOverPreview, BringOverSnapshot, DeviceRow, DevicesSnapshot, FeedRefreshStatus,
            PodcastPreview, PreviewEpisode,
        };
        step(h, cx, &format!("{w} 21 Devices"), |c, _| {
            let me = DeviceRow {
                id: "this".into(),
                name: "Desktop".into(),
                admin: true,
                current: true,
                ..Default::default()
            };
            c.connection.devices = DevicesSnapshot {
                open: true,
                origin: "https://podlist.example.org".into(),
                server_name: "Test Library".into(),
                device: Some(me.clone()),
                devices: vec![
                    me,
                    DeviceRow {
                        id: "phone".into(),
                        name: "Phone".into(),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            };
        })
        .await;
        step(h, cx, &format!("{w} 22 Bring Over"), |c, _| {
            c.connection.devices = Default::default();
            c.connection.bring_over = BringOverSnapshot {
                open: true,
                status: "offer".into(),
                address: "https://podlist.example.org".into(),
                preview: BringOverPreview {
                    added_subscriptions: 4,
                    merged_subscriptions: 2,
                    added_episodes: 31,
                    positions: 3,
                    playlists: 2,
                    entries: 8,
                    downloads: 1,
                    ..Default::default()
                },
                ..Default::default()
            };
        })
        .await;
        step(h, cx, &format!("{w} 23 Podcast preview"), |c, _| {
            c.connection.bring_over = Default::default();
            c.panel = PanelState::Subscribe {
                query: "weekly".into(),
                busy: false,
                error: String::new(),
                results: vec![],
                preview: Some(PodcastPreview {
                    phase: "loaded".into(),
                    title: "The Weekly Discussion".into(),
                    author: "Fixture Network".into(),
                    feed_url: "https://example.org/feed.xml".into(),
                    description: "A round-up of this week’s stories.".into(),
                    episodes: vec![PreviewEpisode {
                        title: "The cost of staying connected".into(),
                        duration: 2240.,
                        date: "Dec 18, 2026".into(),
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
            };
        })
        .await;
        step(h, cx, &format!("{w} 24 View editor"), |c, cx| {
            c.update_library(fixture_library("view", "v1"), cx);
            c.open_dock("views", "v1");
            c.panel = PanelState::Tools(session::ToolsSnapshot {
                tab: "views".into(),
                focus_key: "v1".into(),
                views: vec![session::ToolViewRow {
                    id: "v1".into(),
                    name: "Starred".into(),
                    count: 10,
                    ..Default::default()
                }],
                ..Default::default()
            });
        })
        .await;
        step(h, cx, &format!("{w} 25 Refresh high contrast"), |c, cx| {
            c.close_dock();
            c.update_library(fixture_library("all", ""), cx);
            c.prefs.high_contrast = true;
            c.zoom = 1.5;
            c.accept_feed_refresh(
                FeedRefreshStatus {
                    kind: "running".into(),
                    checked: 4,
                    total: 12,
                    ..Default::default()
                },
                cx,
            );
        })
        .await;
        h.update(&mut cx.clone(), |c, _, cx| {
            c.accept_feed_refresh(Default::default(), cx);
            c.prefs.high_contrast = false;
            c.zoom = 1.;
        })
        .unwrap();
    }
}

/// Playing across Devices: every state of the bar, the question, Now Playing and the Speed menu,
/// light and dark.
async fn render_elsewhere(h: WindowHandle<Client>, cx: &AsyncApp) {
    use podlist_core::session::{Elsewhere, PlaceOffer, PlayQuestion};
    let there = |status: &str| Elsewhere {
        status: status.into(),
        name: "Pixel".into(),
        phone: true,
        can_control: true,
        at: elsewhere::now() - 125_000,
        ..Default::default()
    };
    let states = [
        ("none", there("")),
        ("playing on", there("playing")),
        (
            "playing on an old one",
            Elsewhere {
                can_control: false,
                name: "The old laptop in the kitchen".into(),
                phone: false,
                ..there("playing")
            },
        ),
        (
            "controlling",
            Elsewhere {
                controlling: true,
                ..there("playing")
            },
        ),
        (
            "playing on an iPad",
            Elsewhere {
                name: "Sam’s iPad".into(),
                phone: false,
                tablet: true,
                ..there("playing")
            },
        ),
        (
            "asking",
            Elsewhere {
                controlling: true,
                waiting: true,
                ..there("paused")
            },
        ),
        ("lost", there("lost")),
        ("recently played", there("recent")),
        (
            "moving",
            Elsewhere {
                moving: true,
                ..there("playing")
            },
        ),
        (
            "offer",
            Elsewhere {
                offer: Some(PlaceOffer {
                    name: "Pixel".into(),
                    position: 2050.,
                }),
                ..there("")
            },
        ),
        (
            "question same",
            Elsewhere {
                question: Some(PlayQuestion {
                    name: "Pixel".into(),
                    same_episode: true,
                    ..Default::default()
                }),
                ..there("playing")
            },
        ),
        (
            "question other",
            Elsewhere {
                question: Some(PlayQuestion {
                    name: "Pixel".into(),
                    same_episode: false,
                    title: "The cost of staying connected".into(),
                }),
                ..there("playing")
            },
        ),
    ];
    let player = |elsewhere: &Elsewhere| session::Player {
        id: "ep-1".into(),
        key: "p1".into(),
        title: "Fixture Episode 01 with a longer title".into(),
        podcast: "Fixture Podcast 1".into(),
        podcast_id: "s2".into(),
        podcast_speed: Some(1.5),
        all_speed: 1.25,
        speed: 1.5,
        playing: !matches!(elsewhere.status.as_str(), "paused" | "lost" | "" | "recent"),
        duration: 3600.,
        position: 650.,
        chapters: 2,
        chapter_list: [(0., "Intro"), (600., "Interview")]
            .map(|(start, title)| session::Chapter {
                title: title.into(),
                start,
                ..Default::default()
            })
            .to_vec(),
        elsewhere: elsewhere.clone(),
        ..Default::default()
    };
    for (width, height, dark) in [
        (1440., 900., false),
        (520., 760., false),
        (1440., 900., true),
        (520., 760., true),
    ] {
        resize(h, cx, width, height).await;
        let look = format!("{width} {}", if dark { "dark" } else { "light" });
        for (n, (name, state)) in states.iter().enumerate() {
            step(h, cx, &format!("{look} {n:02} {name}"), |c, cx| {
                c.prefs.appearance = if dark {
                    prefs::Appearance::Dark
                } else {
                    prefs::Appearance::Light
                };
                if c.library.title != "Fixture" || c.library.scope != "playlist" {
                    c.update_library(fixture_library("playlist", "p1"), cx);
                }
                c.player = player(state);
            })
            .await;
        }
        for (name, state) in [&states[1], &states[3], &states[9]] {
            step(h, cx, &format!("{look} 20 Now Playing {name}"), |c, _| {
                c.player = player(state);
                c.expanded = true;
            })
            .await;
        }
        step(h, cx, &format!("{look} 21 speed for all"), |c, _| {
            c.player = player(&states[0].1);
            c.expanded = false;
            c.speed_menu = true;
        })
        .await;
        step(h, cx, &format!("{look} 22 speed for this"), |c, _| {
            c.speed_for_podcast = true;
        })
        .await;
        step(h, cx, &format!("{look} 23 controlling speed"), |c, _| {
            c.player = player(&states[3].1);
        })
        .await;
        for shared in [true, false] {
            let name = if shared { "shared" } else { "old server" };
            step(h, cx, &format!("{look} 24 settings {name}"), |c, _| {
                c.speed_menu = false;
                c.speed_for_podcast = false;
                c.prefs.settings_group = SettingsGroup::Playback;
                c.panel = PanelState::Settings(session::SettingsSnapshot {
                    play_shared: shared,
                    ..Default::default()
                });
            })
            .await;
        }
        step(h, cx, &format!("{look} 25 message"), |c, _| {
            c.panel = PanelState::None;
            c.player = player(&states[1].1);
            c.show_toast("Now playing on Pixel".into(), false);
        })
        .await;
        step(h, cx, &format!("{look} 26 larger text"), |c, _| {
            c.toast = None;
            c.zoom = 1.5;
        })
        .await;
        h.update(&mut cx.clone(), |c, _, _| c.zoom = 1.).unwrap();
    }
}
