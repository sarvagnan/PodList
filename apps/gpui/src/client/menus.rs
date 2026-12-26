//! Cross-platform native application menus, their key bindings and the file
//! picker helpers. The structure and accelerators follow the Electron shell's
//! menu (`packages/desktop/src/main.ts`), using ⌘ on macOS and Ctrl elsewhere.
//! Bindings live in the `Library` key context, which the main window drops
//! while a text field is being edited so typing never triggers a command.

use super::session::send;
use gpui::{Action, App, KeyBinding, Menu, MenuItem, PathPromptOptions, actions};

actions!(
    podlist,
    [
        Quit,
        Minimize,
        ZoomWindow,
        FullScreen,
        CloseWindow,
        Settings,
        GettingStarted,
        KeyboardShortcuts,
        NewPlaylist,
        NewView,
        OpenCreatedView,
        RefreshPodcasts,
        CancelPodcastRefresh,
        AddPodcasts,
        ImportOpml,
        ExportOpml,
        Refresh,
        Undo,
        Redo,
        ShowRestored,
        SelectAll,
        CutText,
        CopyText,
        PasteText,
        UndoText,
        RedoText,
        SelectText,
        CopyLink,
        FindHere,
        SearchLibrary,
        ToggleSidebar,
        ToggleInspector,
        ZoomIn,
        ZoomOut,
        ResetZoom,
        TogglePlayback,
        SkipBack,
        SkipForward,
        PreviousChapter,
        NextChapter,
        StopPlayback,
        NowPlaying,
        ListeningStats,
        LibraryTools,
        OpenTrash,
        GoAll,
        GoDownloads,
        GoActive,
        GoBack,
        GoForward,
        SleepChapter,
        SleepEpisode,
        SleepOff,
    ]
);

/// Playback speed in hundredths, for the Playback Speed submenu.
#[derive(Clone, PartialEq, Debug, Default, gpui::Action)]
#[action(namespace = podlist, no_json)]
pub struct SetSpeed(pub u32);

/// Sleep timer in minutes, for the Sleep Timer submenu.
#[derive(Clone, PartialEq, Debug, Default, gpui::Action)]
#[action(namespace = podlist, no_json)]
pub struct SleepAfter(pub u32);

pub const SPEEDS: [u32; 9] = [50, 75, 100, 125, 150, 175, 200, 250, 300];
pub const SLEEP_MINUTES: [u32; 8] = [5, 10, 15, 30, 45, 60, 90, 120];

pub fn speed_label(hundredths: u32) -> String {
    format!("{}×", hundredths as f64 / 100.)
}

const LIBRARY: Option<&str> = Some("Library");

/// ⌘ on macOS, Ctrl elsewhere. GPUI 0.3's `KeyBinding::new` rejects the
/// `secondary-` alias, so the platform modifier is spelled out here.
const COMMAND: &str = if cfg!(target_os = "macos") {
    "cmd"
} else {
    "ctrl"
};

fn command<A: Action>(keys: &str, action: A, context: Option<&str>) -> KeyBinding {
    // `new` wants a static string; the bindings are built once at launch.
    let keys: &'static str = format!("{COMMAND}-{keys}").leak();
    KeyBinding::new(keys, action, context)
}

fn bindings() -> Vec<KeyBinding> {
    let sidebar = if cfg!(target_os = "macos") {
        "ctrl-cmd-s"
    } else {
        "ctrl-shift-s"
    };
    vec![
        command("q", Quit, None),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "ctrl-cmd-f"
            } else {
                "f11"
            },
            FullScreen,
            None,
        ),
        command("m", Minimize, None),
        command("w", CloseWindow, None),
        command(",", Settings, LIBRARY),
        command("/", KeyboardShortcuts, LIBRARY),
        command("n", NewPlaylist, LIBRARY),
        command("shift-n", NewView, LIBRARY),
        command("shift-a", AddPodcasts, LIBRARY),
        command("r", Refresh, LIBRARY),
        command("x", CutText, Some("Editing")),
        command("c", CopyText, Some("Editing")),
        command("v", PasteText, Some("Editing")),
        command("a", SelectText, Some("Editing")),
        command("z", UndoText, Some("Editing")),
        command("shift-z", RedoText, Some("Editing")),
        command("z", Undo, LIBRARY),
        command("shift-z", Redo, LIBRARY),
        command("c", CopyLink, LIBRARY),
        command("f", FindHere, LIBRARY),
        command("shift-f", SearchLibrary, LIBRARY),
        command("k", SearchLibrary, LIBRARY),
        KeyBinding::new(sidebar, ToggleSidebar, LIBRARY),
        command("alt-i", ToggleInspector, LIBRARY),
        command("=", ZoomIn, LIBRARY),
        command("+", ZoomIn, LIBRARY),
        command("-", ZoomOut, LIBRARY),
        command("0", ResetZoom, LIBRARY),
        command(".", StopPlayback, LIBRARY),
        command("left", SkipBack, LIBRARY),
        command("right", SkipForward, LIBRARY),
        command("alt-left", PreviousChapter, LIBRARY),
        command("alt-right", NextChapter, LIBRARY),
        command("1", GoAll, LIBRARY),
        command("2", GoDownloads, LIBRARY),
        command("3", GoActive, LIBRARY),
        command("[", GoBack, LIBRARY),
        command("]", GoForward, LIBRARY),
    ]
}

pub fn install(cx: &mut App) {
    cx.bind_keys(bindings());
    // App-wide commands. Window-local ones (selection, panes, text size,
    // Now Playing, shortcuts) are handled by the main view in main.rs.
    cx.on_action(|_: &Quit, _| send("quit", "", "", 0.));
    cx.on_action(|_: &Settings, _| send("settings", "", "", 0.));
    cx.on_action(|_: &super::devices::ManageDevices, _| send("devices", "open", "", 0.));
    cx.on_action(|_: &GettingStarted, _| send("guide", "", "", 0.));
    cx.on_action(|_: &NewPlaylist, _| send("prompt", "create", "", 0.));
    cx.on_action(|_: &AddPodcasts, _| send("subscribe", "", "", 0.));
    cx.on_action(|_: &ImportOpml, cx| prompt_import_opml(cx));
    cx.on_action(|_: &ExportOpml, cx| prompt_export_opml(cx));
    cx.on_action(|_: &Refresh, _| send("sync", "", "", 0.));
    cx.on_action(|_: &RefreshPodcasts, _| send("refreshFeeds", "", "", 0.));
    cx.on_action(|_: &CancelPodcastRefresh, _| send("cancelFeedRefresh", "", "", 0.));
    cx.on_action(|_: &Undo, _| send("undo", "", "", 0.));
    cx.on_action(|_: &Redo, _| send("redo", "", "", 0.));
    cx.on_action(|_: &SelectAll, _| send("selectAll", "", "", 0.));
    cx.on_action(|_: &SearchLibrary, _| send("prompt", "search", "", 0.));
    cx.on_action(|_: &ToggleSidebar, _| send("sidebar", "", "", 0.));
    cx.on_action(|_: &ToggleInspector, _| send("inspector", "", "", 0.));
    cx.on_action(|_: &TogglePlayback, _| send("toggle", "", "", 0.));
    cx.on_action(|_: &SkipBack, _| send("skip", "", "", -15.));
    cx.on_action(|_: &SkipForward, _| send("skip", "", "", 30.));
    cx.on_action(|_: &PreviousChapter, _| send("chapter", "", "", -1.));
    cx.on_action(|_: &NextChapter, _| send("chapter", "", "", 1.));
    cx.on_action(|_: &StopPlayback, _| send("stop", "", "", 0.));
    // For whichever speed plays now: this menu can't ask whether it is for all podcasts.
    cx.on_action(|a: &SetSpeed, _| send("speed", "playing", "", a.0 as f64 / 100.));
    cx.on_action(|a: &SleepAfter, _| send("sleep", "", "", a.0 as f64));
    cx.on_action(|_: &SleepChapter, _| send("sleep", "", "chapter", 0.));
    cx.on_action(|_: &SleepEpisode, _| send("sleep", "", "", -1.));
    cx.on_action(|_: &SleepOff, _| send("sleep", "", "", 0.));
    cx.on_action(|_: &ListeningStats, _| send("stats", "", "", 0.));
    cx.on_action(|_: &LibraryTools, _| send("tools", "podcasts", "", 0.));
    cx.on_action(|_: &OpenTrash, _| send("tools", "trash", "", 0.));
    cx.on_action(|_: &GoAll, _| send("browse", "all", "", 0.));
    cx.on_action(|_: &GoDownloads, _| send("browse", "downloads", "", 0.));
    cx.on_action(|_: &GoBack, _| send("back", "", "", 0.));
    cx.on_action(|_: &GoForward, _| send("forward", "", "", 0.));

    update(
        cx,
        &super::Library::default(),
        &super::Player::default(),
        false,
        false,
        false,
        false,
    );
}

fn history_item(verb: &str, title: Option<&str>, action: impl Action) -> MenuItem {
    let label = match title {
        Some(name) => format!("{verb} “{name}”"),
        None => verb.to_owned(),
    };
    MenuItem::action(label, action).disabled(title.is_none())
}

fn controls(player: &super::Player) -> Menu {
    // While another Device is only watched, these would work what is loaded behind its Episode.
    let watching = !player.elsewhere.is_worked();
    Menu {
        name: "Controls".into(),
        disabled: false,
        items: vec![
            MenuItem::action("Play/Pause", TogglePlayback),
            // It ends a move too.
            MenuItem::action("Stop", StopPlayback).disabled(watching && !player.elsewhere.moving),
            MenuItem::separator(),
            MenuItem::action("Back 15 Seconds", SkipBack).disabled(watching),
            MenuItem::action("Forward 30 Seconds", SkipForward).disabled(watching),
            MenuItem::separator(),
            MenuItem::action("Previous Chapter", PreviousChapter).disabled(watching),
            MenuItem::action("Next Chapter", NextChapter).disabled(watching),
            MenuItem::separator(),
            MenuItem::submenu(Menu {
                name: "Playback Speed".into(),
                disabled: watching,
                items: SPEEDS
                    .iter()
                    .map(|&s| {
                        MenuItem::action(speed_label(s), SetSpeed(s))
                            .checked((player.speed * 100.).round() == f64::from(s))
                    })
                    .collect(),
            }),
            MenuItem::submenu(Menu {
                name: "Sleep Timer".into(),
                disabled: watching,
                items: SLEEP_MINUTES
                    .iter()
                    .map(|&m| MenuItem::action(format!("In {m} Minutes"), SleepAfter(m)))
                    .chain([
                        MenuItem::separator(),
                        MenuItem::action("End of Chapter", SleepChapter)
                            .checked(player.sleep_mode == "chapter")
                            .disabled(player.chapter_list.is_empty()),
                        MenuItem::action("End of Episode", SleepEpisode)
                            .checked(player.sleep_mode == "episode"),
                        MenuItem::action("Turn Off", SleepOff).disabled(!player.sleep),
                    ])
                    .collect(),
            }),
            MenuItem::action("Now Playing", NowPlaying),
        ],
    }
}

pub(super) fn update(
    cx: &mut App,
    library: &super::Library,
    player: &super::Player,
    created: bool,
    refreshing: bool,
    restored: bool,
    editing: bool,
) {
    let mut app_menu = vec![
        MenuItem::action("Settings…", Settings),
        MenuItem::action("Devices…", super::devices::ManageDevices),
        MenuItem::separator(),
    ];
    if cfg!(target_os = "macos") {
        app_menu.push(MenuItem::os_submenu(
            "Services",
            gpui::SystemMenuType::Services,
        ));
        app_menu.push(MenuItem::separator());
    }
    app_menu.push(MenuItem::action("Quit PodList", Quit));

    cx.set_menus(vec![
        Menu {
            name: "PodList".into(),
            disabled: false,
            items: app_menu,
        },
        Menu {
            name: "File".into(),
            disabled: false,
            items: vec![
                MenuItem::action("New Playlist…", NewPlaylist),
                MenuItem::action("New View", NewView),
                MenuItem::action("Add Podcasts…", AddPodcasts),
                MenuItem::separator(),
                MenuItem::action("Import OPML…", ImportOpml),
                MenuItem::action("Export OPML…", ExportOpml),
                MenuItem::separator(),
                MenuItem::action("Refresh Library", Refresh),
            ],
        },
        Menu {
            name: "Edit".into(),
            disabled: false,
            items: vec![
                if editing {
                    MenuItem::action("Undo", UndoText)
                } else {
                    history_item("Undo", library.undo_title.as_deref(), Undo)
                },
                if editing {
                    MenuItem::action("Redo", RedoText)
                } else {
                    history_item("Redo", library.redo_title.as_deref(), Redo)
                },
                MenuItem::separator(),
                MenuItem::action("Show Restored Entries", ShowRestored).disabled(!restored),
                MenuItem::separator(),
                MenuItem::action("Cut", CutText).disabled(!editing),
                MenuItem::action("Copy", CopyText).disabled(!editing),
                MenuItem::action("Paste", PasteText).disabled(!editing),
                if editing {
                    MenuItem::action("Select All", SelectText)
                } else {
                    MenuItem::action("Select All", SelectAll)
                },
                MenuItem::action("Copy Episode Link", CopyLink).disabled(editing),
                MenuItem::separator(),
                MenuItem::action("Find…", FindHere),
                MenuItem::action("Search Library…", SearchLibrary),
            ],
        },
        Menu {
            name: "View".into(),
            disabled: false,
            items: vec![
                MenuItem::action("Toggle Sidebar", ToggleSidebar),
                MenuItem::action("Toggle Inspector", ToggleInspector),
                MenuItem::separator(),
                MenuItem::action("Listening Stats", ListeningStats),
                MenuItem::action("Manage Library…", LibraryTools),
                MenuItem::action("Trash", OpenTrash),
                MenuItem::separator(),
                MenuItem::action("Actual Size", ResetZoom),
                MenuItem::action("Zoom In", ZoomIn),
                MenuItem::action("Zoom Out", ZoomOut),
                MenuItem::separator(),
                MenuItem::action("Toggle Full Screen", FullScreen),
            ],
        },
        Menu {
            name: "Saved Views".into(),
            disabled: false,
            items: vec![
                MenuItem::action("New View…", NewView),
                MenuItem::action("Open Created View", OpenCreatedView).disabled(!created),
            ],
        },
        Menu {
            name: "Podcast".into(),
            disabled: false,
            items: vec![
                MenuItem::action("Refresh All Feeds", RefreshPodcasts).disabled(refreshing),
                MenuItem::action("Cancel Feed Refresh", CancelPodcastRefresh).disabled(!refreshing),
            ],
        },
        controls(player),
        Menu {
            name: "Go".into(),
            disabled: false,
            items: vec![
                MenuItem::action("All Episodes", GoAll),
                MenuItem::action("Downloads", GoDownloads),
                MenuItem::action("Active Playlist", GoActive),
                MenuItem::action("Search", SearchLibrary),
                MenuItem::separator(),
                MenuItem::action("Back", GoBack),
                MenuItem::action("Forward", GoForward),
            ],
        },
        Menu {
            name: "Window".into(),
            disabled: false,
            items: vec![
                MenuItem::action("Minimize", Minimize),
                MenuItem::action("Zoom", ZoomWindow),
                MenuItem::action("Close Window", CloseWindow),
            ],
        },
        Menu {
            name: "Help".into(),
            disabled: false,
            items: vec![
                MenuItem::action("Getting Started", GettingStarted),
                MenuItem::action("Keyboard Shortcuts", KeyboardShortcuts),
            ],
        },
    ]);
}

pub fn prompt_import_opml(cx: &mut App) {
    let rx = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some("Import OPML".into()),
    });
    cx.spawn(async move |_| {
        if let Ok(Ok(Some(paths))) = rx.await
            && let Some(path) = paths.first()
            && let Some(text) = path.to_str()
        {
            send("importOpml", "", text, 0.);
        }
    })
    .detach();
}

pub fn prompt_export_opml(cx: &mut App) {
    let dir = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let rx = cx.prompt_for_new_path(&dir, Some("podlist-subscriptions.opml"));
    cx.spawn(async move |_| {
        if let Ok(Ok(Some(path))) = rx.await
            && let Some(text) = path.to_str()
        {
            send("exportOpml", "", text, 0.);
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_binding_parses_and_speeds_match_the_core_range() {
        assert!(super::bindings().len() > 20);
        assert!(super::SPEEDS.iter().all(|s| (50..=300).contains(s)));
        assert_eq!(super::speed_label(125), "1.25×");
        assert_eq!(super::speed_label(100), "1×");
    }

    #[test]
    fn a_menu_works_another_device_only_while_it_is_controlled() {
        use podlist_core::session::Elsewhere;
        let on = |elsewhere: Elsewhere| -> Vec<String> {
            let player = super::super::Player {
                elsewhere,
                ..Default::default()
            };
            let items = super::controls(&player).items.into_iter();
            items
                .filter_map(|item| match item {
                    gpui::MenuItem::Action { name, disabled, .. } => (!disabled).then_some(name),
                    gpui::MenuItem::Submenu(menu) => (!menu.disabled).then_some(menu.name),
                    _ => None,
                })
                .map(|name| name.to_string())
                .collect()
        };
        let there = Elsewhere {
            status: "playing".into(),
            ..Default::default()
        };
        assert_eq!(on(there.clone()), ["Play/Pause", "Now Playing"]);
        let moving = Elsewhere {
            moving: true,
            ..there.clone()
        };
        assert_eq!(on(moving), ["Play/Pause", "Stop", "Now Playing"]);
        let all = on(Elsewhere::default());
        assert_eq!(all.len(), 9);
        let controlling = Elsewhere {
            controlling: true,
            ..there
        };
        assert_eq!(on(controlling), all);
    }
}
