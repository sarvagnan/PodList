//! Cross-platform native application menus and file picker helpers using GPUI.

use super::session::send;
use gpui::{App, Menu, MenuItem, PathPromptOptions, actions};

actions!(
    podlist,
    [
        Quit,
        Settings,
        GettingStarted,
        NewPlaylist,
        AddPodcasts,
        ImportOpml,
        ExportOpml,
        Refresh,
        Undo,
        Redo,
        SelectAll,
        FindHere,
        SearchLibrary,
        ToggleSidebar,
        ToggleInspector,
        TogglePlayback,
        SkipBack,
        SkipForward,
        StopPlayback,
        ListeningStats,
        LibraryTools,
        GoBack,
        GoForward,
    ]
);

pub fn install(cx: &mut App) {
    cx.on_action(|_: &Quit, _| send("quit", "", "", 0.));
    cx.on_action(|_: &Settings, _| send("settings", "", "", 0.));
    cx.on_action(|_: &GettingStarted, _| send("guide", "", "", 0.));
    cx.on_action(|_: &NewPlaylist, _| send("prompt", "create", "", 0.));
    cx.on_action(|_: &AddPodcasts, _| send("subscribe", "", "", 0.));
    cx.on_action(|_: &ImportOpml, cx| prompt_import_opml(cx));
    cx.on_action(|_: &ExportOpml, cx| prompt_export_opml(cx));
    cx.on_action(|_: &Refresh, _| send("sync", "", "", 0.));
    cx.on_action(|_: &Undo, _| send("undo", "", "", 0.));
    cx.on_action(|_: &Redo, _| send("redo", "", "", 0.));
    cx.on_action(|_: &SelectAll, _| send("selectAll", "", "", 0.));
    cx.on_action(|_: &FindHere, _| send("prompt", "filter", "", 0.));
    cx.on_action(|_: &SearchLibrary, _| send("prompt", "search", "", 0.));
    cx.on_action(|_: &ToggleSidebar, _| send("sidebar", "", "", 0.));
    cx.on_action(|_: &ToggleInspector, _| send("inspector", "", "", 0.));
    cx.on_action(|_: &TogglePlayback, _| send("toggle", "", "", 0.));
    cx.on_action(|_: &SkipBack, _| send("skip", "", "", -15.));
    cx.on_action(|_: &SkipForward, _| send("skip", "", "", 30.));
    cx.on_action(|_: &StopPlayback, _| send("stop", "", "", 0.));
    cx.on_action(|_: &ListeningStats, _| send("stats", "", "", 0.));
    cx.on_action(|_: &LibraryTools, _| send("tools", "views", "", 0.));
    cx.on_action(|_: &GoBack, _| send("back", "", "", 0.));
    cx.on_action(|_: &GoForward, _| send("forward", "", "", 0.));

    cx.set_menus(vec![
        Menu {
            name: "PodList".into(),
            disabled: false,
            items: vec![
                MenuItem::action("Settings…", Settings),
                MenuItem::action("Getting Started", GettingStarted),
                MenuItem::separator(),
                MenuItem::action("Quit PodList", Quit),
            ],
        },
        Menu {
            name: "File".into(),
            disabled: false,
            items: vec![
                MenuItem::action("New Playlist…", NewPlaylist),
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
                MenuItem::action("Undo", Undo),
                MenuItem::action("Redo", Redo),
                MenuItem::separator(),
                MenuItem::action("Select All", SelectAll),
                MenuItem::separator(),
                MenuItem::action("Find in Current List…", FindHere),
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
                MenuItem::action("Back", GoBack),
                MenuItem::action("Forward", GoForward),
            ],
        },
        Menu {
            name: "Playback".into(),
            disabled: false,
            items: vec![
                MenuItem::action("Play / Pause", TogglePlayback),
                MenuItem::action("Skip Back 15s", SkipBack),
                MenuItem::action("Skip Forward 30s", SkipForward),
                MenuItem::action("Stop", StopPlayback),
            ],
        },
        Menu {
            name: "Library".into(),
            disabled: false,
            items: vec![
                MenuItem::action("Listening Stats", ListeningStats),
                MenuItem::action("Manage Library…", LibraryTools),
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
