//! What assistive technology receives, read from the AccessKit tree GPUI built
//! for the last frame (`Window::debug_a11y_tree_json`), driven by the same
//! simulated mouse and keyboard input as the other interaction tests.
//!
//! These check the semantics PodList hands to AccessKit. They do not show
//! what VoiceOver, Narrator, NVDA or Orca speak; `A11Y.md` in this crate
//! lists the platform checks that remain manual.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use super::interaction::*;
use super::settings::SettingsGroup;
use super::*;
use core::prelude::v1::test;
use serde_json::Value;

/// The tree GPUI sent to AccessKit for the last frame.
struct Tree(Value);

impl Tree {
    fn of(ui: &mut Ui) -> Self {
        let json = ui
            .cx
            .update(|w, _| w.debug_a11y_tree_json())
            .expect("accessibility is active");
        Self(serde_json::from_str(&json).expect("the tree is JSON"))
    }

    fn nodes(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.0["nodes"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, v)| (k.as_str(), v))
    }

    fn key_of(&self, element: &str) -> Option<&str> {
        let wanted = format!("Name({element:?})");
        self.nodes()
            .find(|(_, n)| {
                n["element_id"]
                    .as_str()
                    .is_some_and(|e| e == wanted || e == element)
            })
            .map(|(k, _)| k)
    }

    /// The node made by the element with this id, as `Name("x")` or
    /// `NamedInteger("x", 0)`.
    fn get(&self, element: &str) -> &Value {
        let key = self
            .key_of(element)
            .unwrap_or_else(|| panic!("{element} is in the tree"));
        &self.0["nodes"][key]
    }

    fn has(&self, element: &str) -> bool {
        self.key_of(element).is_some()
    }

    fn children(&self, element: &str) -> Vec<&Value> {
        self.get(element)["children"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|k| k.as_str())
            .map(|k| &self.0["nodes"][k])
            .collect()
    }

    /// The node the platform is told has focus: an active descendant
    /// overrides GPUI's focused element.
    fn focus(&self) -> &Value {
        let key = self.0["active_descendant_focus"]
            .as_str()
            .or(self.0["gpui_focus"].as_str())
            .unwrap_or_default();
        &self.0["nodes"][key]
    }
}

fn role(n: &Value) -> &str {
    n["aria"]["role"].as_str().unwrap_or_default()
}

fn label(n: &Value) -> &str {
    n["aria"]["label"].as_str().unwrap_or_default()
}

fn actions(n: &Value) -> Vec<&str> {
    n["aria"]["on_action"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a.as_str())
        .collect()
}

/// Every control and heading has a name, and an element that can take the
/// keyboard says so.
fn audit(tree: &Tree, state: &str) {
    const NAMED: &[&str] = &[
        "Button",
        "Link",
        "RadioButton",
        "CheckBox",
        "Switch",
        "TextInput",
        "Slider",
        "SpinButton",
        "ListBoxOption",
        "ListItem",
        "MenuItem",
        "Tab",
        "Heading",
        "Dialog",
        "AlertDialog",
        "ListBox",
        "List",
        "RadioGroup",
    ];
    let unnamed: Vec<String> = tree
        .nodes()
        .filter(|(_, n)| NAMED.contains(&role(n)) && label(n).trim().is_empty())
        .map(|(_, n)| format!("{} {}", role(n), n["element_id"]))
        .collect();
    assert!(unnamed.is_empty(), "{state}: unnamed nodes {unnamed:?}");
}

fn activated(cx: &mut TestAppContext) -> Ui {
    let mut ui = Ui::new(cx);
    ui.cx.simulate_accessibility_activation();
    ui.frame();
    ui
}

fn prompt(kind: &str, title: &str, value: &str) -> Event {
    Event::Prompt {
        prompt: kind.into(),
        title: title.into(),
        value: value.into(),
        target_id: String::new(),
    }
}

#[gpui::test]
fn episode_list_box_holds_only_its_options(cx: &mut TestAppContext) {
    let mut ui = activated(cx);
    let tree = Tree::of(&mut ui);
    audit(&tree, "Library");

    let list = tree.get("episodes-list");
    assert_eq!(role(list), "ListBox");
    assert_eq!(label(list), "Fixture");
    assert_eq!(list["aria"]["size_of_set"], 3);
    let options = tree.children("episodes-list");
    assert_eq!(options.len(), 3);
    assert!(options.iter().all(|o| role(o) == "ListBoxOption"));
    assert_eq!(role(tree.get("episodes-panel")), "Group");
    let title = tree.get("list-title");
    assert_eq!((role(title), label(title)), ("Heading", "Fixture"));

    // The keyboard is on the list; the platform hears the selected Episode.
    let focus = tree.focus();
    assert_eq!(focus["element_id"], r#"NamedInteger("row", 0)"#);
    assert_eq!(label(focus), "Row 0, Fixture Podcast, unplayed");
    assert_eq!(focus["aria"]["position_in_set"], 1);
}

#[gpui::test]
fn what_is_not_synced_yet_is_not_announced_as_unplayed(cx: &mut TestAppContext) {
    let mut ui = activated(cx);
    let mut library = library("view", "v", 0, true);
    library.unverified = true;
    library.rows[0].played_unknown = true;
    library.rows[0].starred_unknown = true;
    library.rows[1].starred_unknown = true;
    ui.event(Event::Library(library));
    let tree = Tree::of(&mut ui);
    audit(&tree, "first sync");
    let options = tree.children("episodes-list");
    let labels: Vec<_> = options.iter().map(|o| label(o)).collect();
    assert_eq!(
        labels,
        [
            "Row 0, Fixture Podcast, Played not synced yet, Star not synced yet",
            "Row 1, Fixture Podcast, unplayed, Star not synced yet",
            "Row 2, Fixture Podcast, unplayed",
        ]
    );
    assert_eq!(role(tree.get("list-unverified")), "Status");
}

/// A seek in audio that doesn't say where its times are.
#[gpui::test]
fn a_guessed_position_is_announced_as_one(cx: &mut TestAppContext) {
    let mut ui = activated(cx);
    let player = |position: bool, rest: bool| podlist_core::session::Player {
        id: "ep-1".into(),
        title: "Fixture".into(),
        duration: 3600.,
        position: 754.,
        position_approximate: position,
        duration_approximate: rest,
        remaining_approximate: rest,
        ..Default::default()
    };
    for (position, rest, heard) in [
        (false, false, "12:34 of 1:00:00"),
        (false, true, "12:34 of about 1:00:00"),
        (true, true, "about 12:34 of about 1:00:00"),
        (true, false, "about 12:34 of 1:00:00"),
        // The next Episode starts without it.
        (false, false, "12:34 of 1:00:00"),
    ] {
        ui.event(Event::Player(player(position, rest)));
        let tree = Tree::of(&mut ui);
        audit(&tree, "guessed position");
        assert_eq!(tree.get("seek")["aria"]["value"], heard);
    }
    assert_eq!(super::ui::marked(true, "12:34".into()), "~12:34");
    assert_eq!(super::ui::marked(false, "12:34".into()), "12:34");
}

#[gpui::test]
fn every_tab_stop_is_announced_as_itself(cx: &mut TestAppContext) {
    let mut ui = activated(cx);
    let stops = Tree::of(&mut ui).0["frame"]["tab_stop_count"]
        .as_u64()
        .unwrap_or_default();
    assert!(stops > 10, "the window has tab stops");
    let mut heard = Vec::new();
    for _ in 0..stops {
        ui.cx.simulate_keystrokes("tab");
        ui.frame();
        let tree = Tree::of(&mut ui);
        let focus = tree.focus();
        assert!(
            !matches!(role(focus), "Window" | "Application" | ""),
            "Tab stop {} after {heard:?} is not exposed to assistive technology",
            heard.len() + 1,
        );
        assert!(
            !label(focus).is_empty(),
            "{} has a name",
            focus["element_id"]
        );
        // The selected Episode is an active descendant of the focused list.
        assert!(
            actions(focus).contains(&"Focus") || role(focus) == "ListBoxOption",
            "{} accepts focus",
            focus["element_id"]
        );
        heard.push(format!("{}: {}", role(focus), label(focus)));
    }
    // The walk covers the sidebar, the list and Up next.
    let walk = heard.join("\n");
    for expected in [
        "Link: All Episodes",
        "Button: Hide Sidebar",
        "Button: Move Entry 2",
        "Button: Remove Entry 3 from Commute",
        "Slider: Inspector width",
    ] {
        assert!(walk.contains(expected), "{expected} in\n{walk}");
    }
}

#[gpui::test]
fn dialogs_take_the_keyboard_from_controls_behind_them(cx: &mut TestAppContext) {
    let mut ui = activated(cx);
    // An Up next handle has the keyboard when a search prompt opens.
    ui.click("queue-target-move-1");
    assert_eq!(label(Tree::of(&mut ui).focus()), "Move Entry 2");
    ui.event(prompt("search", "Search", "abc"));
    let tree = Tree::of(&mut ui);
    audit(&tree, "Search prompt");
    let focus = tree.focus();
    assert_eq!(
        (role(focus), label(focus)),
        ("TextInput", "Search"),
        "the platform hears the field, not the handle behind the dialog"
    );
    assert_eq!(focus["aria"]["value"], "abc");

    // Up and Down stay in the field instead of moving the Entry.
    sent();
    ui.cx.simulate_keystrokes("down up");
    ui.frame();
    assert!(sent().is_empty(), "nothing moved behind the dialog");
    ui.cx.simulate_input("x");
    ui.frame();
    // Up moved the caret to the start of the field.
    assert_eq!(Tree::of(&mut ui).focus()["aria"]["value"], "xabc");

    // Escape closes it and the list is heard again.
    ui.cx.simulate_keystrokes("escape");
    ui.frame();
    let tree = Tree::of(&mut ui);
    assert!(!tree.has("field-prompt"));
    assert_eq!(role(tree.focus()), "ListBoxOption");

    // A dialog without a field: the handle no longer hears the arrows either.
    ui.click("queue-target-move-1");
    ui.update(|c| c.shortcuts = true);
    sent();
    ui.cx.simulate_keystrokes("down");
    ui.frame();
    assert!(sent().is_empty(), "Shortcuts keeps Up next still");
    // Tab still reaches the dialog's own controls once it is open.
    ui.cx.simulate_keystrokes("tab");
    ui.frame();
    assert!(!matches!(
        role(Tree::of(&mut ui).focus()),
        "Application" | "Window"
    ));
}

#[gpui::test]
fn edited_fields_are_the_focused_node(cx: &mut TestAppContext) {
    let mut ui = activated(cx);
    // Activating a focused field from the keyboard starts editing; the
    // window root takes the keys but the field stays the focused node.
    ui.event(prompt("filter", "Filter", "news"));
    let tree = Tree::of(&mut ui);
    let field = tree.focus();
    assert_eq!(field["element_id"], r#"Name("field-prompt")"#);
    assert_eq!(
        field["aria"]["placeholder"],
        "Filter episodes in this list…"
    );
    assert!(
        ui.read(|c| c.editing == Some("prompt")),
        "the prompt field is edited"
    );
    // Composition: the field reports the committed text, not the marked text.
    ui.window
        .update(&mut ui.cx, |c, w, cx| {
            use gpui::EntityInputHandler;
            c.replace_and_mark_text_in_range(None, "とうきょう", Some(5..5), w, cx);
            c.replace_text_in_range(None, "東京", w, cx);
        })
        .unwrap();
    ui.frame();
    assert_eq!(Tree::of(&mut ui).focus()["aria"]["value"], "東京");
    // The text is a run inside the field, which is what gives AT-SPI a Text
    // interface and UI Automation a text pattern.
    let tree = Tree::of(&mut ui);
    let runs = tree.children("field-prompt");
    assert_eq!(runs.len(), 1);
    assert_eq!(role(runs[0]), "TextRun");
    assert_eq!(runs[0]["aria"]["value"], "東京");
    // Return submits (the filter goes to the session, which these tests do
    // not record) and the list is heard again.
    ui.cx.simulate_keystrokes("enter");
    ui.frame();
    assert!(ui.read(|c| c.prompt.is_none() && c.editing.is_none()));
    assert_eq!(role(Tree::of(&mut ui).focus()), "ListBoxOption");
}

#[gpui::test]
fn up_next_and_its_picker_describe_their_state(cx: &mut TestAppContext) {
    let mut ui = activated(cx);
    let tree = Tree::of(&mut ui);
    let panel = tree.get("queue-target");
    assert_eq!(
        (role(panel), label(panel)),
        ("Complementary", "Up next in Commute")
    );
    let rows = tree.children("queue-target-list");
    assert_eq!(rows.len(), 4, "now playing and three Entries");
    assert!(rows.iter().all(|r| role(r) == "ListItem"));
    assert_eq!(label(rows[0]), "Now: Entry 0");

    // Unavailable moves say so and offer no action.
    let buttons: Vec<(String, Vec<String>, String)> = tree
        .nodes()
        .filter(|(_, n)| role(n) == "Button" && label(n).starts_with("Move Entry"))
        .map(|(_, n)| {
            (
                label(n).to_owned(),
                actions(n).into_iter().map(str::to_owned).collect(),
                n["aria"]["description"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            )
        })
        .collect();
    let find = |l: &str| {
        buttons
            .iter()
            .find(|b| b.0 == l)
            .unwrap_or_else(|| panic!("{l} in {buttons:?}"))
    };
    assert_eq!(find("Move Entry 1 up").2, "Unavailable");
    assert!(!find("Move Entry 1 up").1.iter().any(|a| a == "Click"));
    assert!(find("Move Entry 1 down").1.iter().any(|a| a == "Click"));
    assert_eq!(find("Move Entry 3 down").2, "Unavailable");
    assert_eq!(
        find("Move Entry 2").2,
        "Up and down arrows move it one place"
    );

    ui.click("queue-switch");
    let tree = Tree::of(&mut ui);
    audit(&tree, "Switch picker");
    assert_eq!(tree.get("queue-switch")["aria"]["expanded"], true);
    let picker = tree.get("queue-picker");
    assert_eq!(role(picker), "RadioGroup");
    let radios = tree.children("queue-picker");
    let states: Vec<(&str, &str)> = radios
        .iter()
        .map(|r| (label(r), r["aria"]["toggled"].as_str().unwrap_or_default()))
        .collect();
    assert_eq!(states, vec![("Commute", "True"), ("Later", "False")]);
    assert!(radios.iter().all(|r| role(r) == "RadioButton"));
}

#[gpui::test]
fn settings_has_a_tab_for_each_shared_group(cx: &mut TestAppContext) {
    let mut ui = activated(cx);
    ui.update(|c| c.panel = session::PanelState::Settings(Default::default()));
    let tree = Tree::of(&mut ui);
    let tabs = tree.children("settings-tabs");
    let names: Vec<&str> = tabs.iter().map(|t| label(t)).collect();
    assert_eq!(
        names,
        [
            "Playback",
            "Playlists and Podcasts",
            "Appearance",
            "Server",
            "Automation",
            "Help"
        ]
    );
    // Where each group's own controls are, and that no other tab shows them.
    let owned = [
        (SettingsGroup::Playback, "play-placement"),
        (SettingsGroup::Playback, "playlist-play"),
        (SettingsGroup::Playback, "volume-boost"),
        (SettingsGroup::Playlists, "keep-deleted-playlists"),
        (SettingsGroup::Playlists, "check-feeds"),
        (SettingsGroup::Appearance, "appearance"),
        (SettingsGroup::Automation, "Command-line tool"),
    ];
    for group in SettingsGroup::ALL {
        ui.update(move |c| c.prefs.settings_group = group);
        let tree = Tree::of(&mut ui);
        audit(&tree, group.label());
        for (owner, id) in owned {
            assert_eq!(tree.has(id), owner == group, "{id} in {}", group.label());
        }
    }
}

#[gpui::test]
fn panels_and_pages_name_their_controls(cx: &mut TestAppContext) {
    let mut ui = activated(cx);
    type Open = fn(&mut Client);
    let states: [(&str, Open); 4] = [
        ("Settings", |c| {
            c.panel = session::PanelState::Settings(Default::default())
        }),
        ("Stats", |c| {
            c.panel = session::PanelState::Stats(Default::default())
        }),
        ("Getting Started", |c| c.panel = session::PanelState::Guide),
        ("Shortcuts", |c| c.shortcuts = true),
    ];
    let mut shortcuts = Vec::new();
    for (name, open) in states {
        ui.update(open);
        let tree = Tree::of(&mut ui);
        audit(&tree, name);
        assert!(tree.has("modal"), "{name} is a dialog");
        if name == "Shortcuts" {
            shortcuts = tree
                .nodes()
                .filter(|(_, n)| role(n) == "ListItem")
                .map(|(_, n)| label(n).to_owned())
                .collect();
        }
        ui.update(|c| {
            c.panel = session::PanelState::None;
            c.shortcuts = false;
        });
    }
    // Shortcuts are read as items, not left as unlabelled text.
    let modifier = if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl+"
    };
    assert!(
        shortcuts.contains(&format!(
            "Find in the current View, Playlist or Podcast: {modifier}F"
        )),
        "{shortcuts:?}"
    );
    // The Playlist's Listening Timeline and its Rewind buttons.
    ui.event(Event::Library(library("playlist", "p", 0, true)));
    ui.update(|c| c.timeline_tab = true);
    audit(&Tree::of(&mut ui), "Timeline");
}

#[gpui::test]
fn the_keyboard_survives_its_control_disappearing(cx: &mut TestAppContext) {
    let mut ui = activated(cx);
    // The first launch asks where the Library lives.
    ui.event(Event::Library(Library::default()));
    let choice = session::local_action_label();
    for _ in 0..6 {
        if label(Tree::of(&mut ui).focus()) == choice {
            break;
        }
        ui.cx.simulate_keystrokes("tab");
        ui.frame();
    }
    assert_eq!(label(Tree::of(&mut ui).focus()), choice);
    // Choosing it from the keyboard replaces the screen, button included.
    ui.cx.simulate_keystrokes("enter");
    ui.frame();
    ui.event(Event::Library(library("all", "", 0, true)));
    ui.frame();
    let focus = Tree::of(&mut ui).focus().clone();
    assert_eq!(
        role(&focus),
        "ListBoxOption",
        "the keyboard returns to the Library, not to nothing"
    );
    // Keys still reach PodList's bindings.
    ui.cx.simulate_keystrokes("tab");
    ui.frame();
    let focus = Tree::of(&mut ui).focus().clone();
    assert!(
        !matches!(role(&focus), "Window" | "Application" | ""),
        "Tab moves to a control: {focus}"
    );
}
