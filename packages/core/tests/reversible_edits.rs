#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Steps of several edits, in Libraries that a native client lent, both paired and standalone.
#![cfg(feature = "sync")]
use podlist_core::domain::types::{Change, Operation, State, Subscription};
use podlist_core::storage::LocalDatabase;
use podlist_core::sync::{Edit, EditError, Edited, HttpTransport, SyncClient};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

const DEVICE: &str = "Installation-1";
type Client = SyncClient<HttpTransport>;

struct Library {
    dir: PathBuf,
    db: LocalDatabase,
    standalone: bool,
}

impl Drop for Library {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Library {
    fn new(standalone: bool) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("podlist-step-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("library.sqlite");
        let mut db = LocalDatabase::open(&path).unwrap();
        let podcast: Subscription = serde_json::from_value(json!({
            "id": "science", "feedUrl": "https://example.test/science", "title": "Science", "author": null,
            "description": null, "artwork": null, "subscribedAt": 1, "unsubscribedAt": null,
            "playedThreshold": 20.0, "playbackSettings": {"speed": 1.4}
        }))
        .unwrap();
        db.upsert_subscriptions(&[podcast]).unwrap();
        db.connection()
            .execute_batch(&format!(
                "CREATE TABLE local_operation (seq INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE, operation TEXT NOT NULL);
                 INSERT OR REPLACE INTO sync_meta VALUES
                   ('deviceId', '{DEVICE}'), ('serverProtocolVersion', '12'), ('nativeProfile', '{}');",
                if standalone { "standalone" } else { "paired" }
            ))
            .unwrap();
        drop(db);
        // A connection keeps to the owner it found when it opened.
        let db = LocalDatabase::open(&path).unwrap();
        let mut library = Self {
            dir,
            db,
            standalone,
        };
        let setup = [
            json!({"_tag": "CreatePlaylist", "playlistId": "morning", "name": "Morning", "clearOnPlayed": true}),
            add("morning", "a"),
            add("morning", "b"),
            add("morning", "c"),
            json!({"_tag": "SetCursor", "playlistId": "morning", "episodeId": "b"}),
            position("b", 40.0, 10),
        ];
        library.record(setup.map(edit).into(), 10).unwrap();
        library
    }

    fn record(&mut self, edits: Vec<Edit>, at: i64) -> Result<Edited, EditError> {
        Client::record_reversible(&mut self.db, DEVICE, edits, at, self.standalone)
    }

    fn undo(&mut self, edited: Edited, at: i64) -> Result<Edited, EditError> {
        let edits = edited.undo.into_iter();
        let edits = edits.map(|(change, at)| Edit {
            change,
            id: None,
            at,
        });
        Client::undo_reversible(&mut self.db, DEVICE, edits.collect(), at, self.standalone)
    }

    fn state(&self) -> State {
        self.db.load_state().unwrap()
    }

    fn recorded(&self) -> Vec<Operation> {
        let queue = if self.standalone {
            "local_operation"
        } else {
            "outbox"
        };
        let raw = self.rows(&format!("SELECT operation FROM {queue} ORDER BY seq"));
        raw.iter()
            .map(|r| serde_json::from_str(r).unwrap())
            .collect()
    }

    fn rows(&self, sql: &str) -> Vec<String> {
        let mut stmt = self.db.connection().prepare(sql).unwrap();
        let rows = stmt.query_map([], |r| r.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    }

    /// Everything an edit can write.
    fn contents(&self) -> Vec<Vec<String>> {
        [
            "SELECT key || '=' || value FROM sync_meta ORDER BY key",
            "SELECT seq || operation FROM outbox ORDER BY seq",
            "SELECT seq || operation FROM local_operation ORDER BY seq",
            "SELECT doc FROM playlist ORDER BY ordinal",
            "SELECT quote(episode_id) || quote(played_at) || quote(starred) FROM episode_state ORDER BY 1",
            "SELECT id || playback_settings || quote(played_threshold) FROM subscription ORDER BY id",
        ]
        .map(|sql| self.rows(sql))
        .into()
    }

    /// The step must fail for this reason and write nothing.
    fn refuses(&mut self, edits: Vec<Edit>, reason: &str) {
        let before = self.contents();
        let error = self.record(edits, 100).unwrap_err().to_string();
        assert!(error.contains(reason), "{error}");
        assert_eq!(self.contents(), before, "{reason}");
    }
}

fn edit(change: Value) -> Edit {
    serde_json::from_value::<Change>(change).unwrap().into()
}

fn named(change: Value, id: &str) -> Edit {
    Edit {
        id: Some(id.into()),
        ..edit(change)
    }
}

fn add(playlist: &str, episode: &str) -> Value {
    json!({"_tag": "AddEntry", "playlistId": playlist, "episodeId": episode, "placement": "last"})
}

fn position(episode: &str, position: f64, at: i64) -> Value {
    json!({"_tag": "ReportPosition", "playlistId": "morning", "episodeId": episode, "position": position, "listenedAt": at})
}

fn star(episode: &str) -> Value {
    json!({"_tag": "SetStar", "episodeId": episode, "starred": true})
}

fn played(episode: &str) -> Value {
    json!({"_tag": "MarkPlayed", "episodeId": episode, "source": {"_tag": "User"}})
}

fn create(id: &str, name: &str) -> Value {
    json!({"_tag": "CreatePlaylist", "playlistId": id, "name": name, "clearOnPlayed": false})
}

fn delete(id: &str) -> Value {
    json!({"_tag": "DeletePlaylist", "playlistId": id})
}

/// What a person sees. Undo is an edit too, so the times differ.
fn visible(state: &State) -> Vec<String> {
    let playlists = state.playlists.iter().map(|p| {
        let entries: Vec<_> = p
            .entries
            .iter()
            .map(|e| (&e.episode_id, e.position))
            .collect();
        format!("{} {} {:?} {entries:?}", p.id, p.name, p.cursor)
    });
    let facts = state
        .episode_states
        .values()
        .filter(|s| s.starred || s.played.is_some());
    let facts = facts.map(|s| {
        format!(
            "{} {} {:?}",
            s.episode_id,
            s.starred,
            s.played.as_ref().map(|p| p.at)
        )
    });
    let active = [state.active_playlist_id.clone()];
    playlists.chain(facts).chain(active).collect()
}

fn both(check: impl Fn(Library)) {
    for standalone in [false, true] {
        check(Library::new(standalone));
    }
}

#[test]
fn a_step_is_recorded_in_order_with_the_callers_ids() {
    both(|mut library| {
        let before = library.recorded().len();
        let edits = vec![
            named(star("a"), "one"),
            edit(star("b")),
            named(played("c"), "three"),
        ];
        let edited = library.record(edits, 100).unwrap();
        let recorded = library.recorded().split_off(before);
        assert_eq!(recorded, edited.operations);
        assert_eq!(
            (recorded[0].id.as_str(), recorded[2].id.as_str()),
            ("one", "three")
        );
        assert_eq!(recorded[1].id.len(), 36);
        let sequences: Vec<_> = recorded.iter().map(|op| op.sequence).collect();
        assert_eq!(sequences, [6, 7, 8]);
    });
}

#[test]
fn a_step_that_fails_writes_nothing() {
    both(|mut library| {
        library.refuses(
            vec![edit(star("a")), edit(create("new", " morning "))],
            "already exists",
        );
        library.refuses(
            vec![edit(create("new", "New")), edit(create("newer", "new"))],
            "already exists",
        );
        let restore = json!({"_tag": "RestorePlaylist", "playlistId": "gone"});
        library.refuses(vec![edit(star("a")), edit(restore)], "no longer in Trash");

        library.record(vec![named(star("z"), "used")], 90).unwrap();
        library.refuses(vec![edit(star("a")), named(star("b"), "used")], "UNIQUE");
        library.refuses(
            vec![named(star("a"), "same"), named(star("b"), "same")],
            "id of its own",
        );
        library.refuses(vec![edit(star("a")), named(star("b"), "")], "id of its own");

        // The last row of the step can't be written.
        let queue = if library.standalone {
            "local_operation"
        } else {
            "outbox"
        };
        library
            .db
            .connection()
            .execute_batch(&format!(
                "CREATE TEMP TRIGGER broken BEFORE INSERT ON {queue} WHEN new.id = 'last'
                 BEGIN SELECT RAISE(ABORT, 'disk trouble'); END"
            ))
            .unwrap();
        library.refuses(
            vec![edit(star("a")), edit(played("b")), named(star("b"), "last")],
            "disk trouble",
        );
        library
            .db
            .connection()
            .execute_batch("DROP TRIGGER broken")
            .unwrap();

        // Neither the ids nor the sequences of a step that failed are used up.
        let edited = library.record(
            vec![named(star("a"), "same"), named(star("b"), "last")],
            100,
        );
        let sequences: Vec<_> = edited
            .unwrap()
            .operations
            .iter()
            .map(|op| op.sequence)
            .collect();
        assert_eq!(sequences, [7, 8]);
    });
}

#[test]
fn an_undo_that_fails_writes_nothing() {
    both(|mut library| {
        // The Star goes back first, and then the name that is taken by now.
        let rename = json!({"_tag": "RenamePlaylist", "playlistId": "morning", "name": "Evening"});
        let edited = library
            .record(vec![edit(rename), edit(star("a"))], 100)
            .unwrap();
        library
            .record(vec![edit(create("other", "Morning"))], 110)
            .unwrap();
        let before = library.contents();
        let error = library.undo(edited.clone(), 120).unwrap_err().to_string();
        assert!(error.contains("already exists"), "{error}");
        assert_eq!(library.contents(), before);
        library.record(vec![edit(delete("other"))], 130).unwrap();
        library.undo(edited, 140).unwrap();
        let state = library.state();
        assert!(state.playlists.iter().any(|p| p.name == "Morning"));
        assert!(!state.episode_states.get("a").is_some_and(|s| s.starred));
    });
}

#[test]
fn a_step_is_undone_and_redone_as_a_whole() {
    both(|mut library| {
        library.record(vec![edit(played("x"))], 50).unwrap();
        let before = library.state();
        let step = vec![
            edit(star("a")),
            // Each of these replaces what an earlier one in the step left.
            edit(position("b", 55.0, 100)),
            edit(played("b")),
            edit(json!({"_tag": "MarkUnplayed", "episodeId": "x"})),
            edit(add("morning", "x")),
            edit(
                json!({"_tag": "MoveEntry", "playlistId": "morning", "episodeId": "x", "after": null}),
            ),
            edit(create("new", "New")),
            edit(json!({"_tag": "SetActivePlaylist", "playlistId": "new"})),
            edit(add("new", "a")),
            edit(delete("morning")),
        ];
        let done = library.record(step, 100).unwrap();
        let after = library.state();
        assert_ne!(visible(&after), visible(&before));
        let undone = library.undo(done, 110).unwrap();
        // Also when `x` was Played.
        assert_eq!(visible(&library.state()), visible(&before));
        let redone = library.undo(undone, 120).unwrap();
        let times = |lines: Vec<String>| {
            lines
                .into_iter()
                .map(|l| l.replace("Some(120)", "Some(100)"))
                .collect::<Vec<_>>()
        };
        assert_eq!(times(visible(&library.state())), visible(&after));
        library.undo(redone, 130).unwrap();
        assert_eq!(visible(&library.state()), visible(&before));
    });
}

#[test]
fn a_rewind_is_undone_with_the_episodes_it_brought_back() {
    both(|mut library| {
        library.db.set_meta("serverProtocolVersion", "14").unwrap();
        let finished = json!({"_tag": "MarkPlayed", "episodeId": "b", "source": {"_tag": "Playback", "playlistId": "morning"}});
        library
            .record(vec![edit(position("b", 60.0, 20))], 20)
            .unwrap();
        library.record(vec![edit(finished)], 40).unwrap();
        let before = library.state();
        let rewind = json!({"_tag": "Rewind", "playlistId": "morning", "to": 25});
        let done = library
            .record(vec![edit(star("c")), edit(rewind)], 100)
            .unwrap();
        assert!(
            library
                .state()
                .episode_states
                .get("b")
                .is_none_or(|s| s.played.is_none())
        );
        let undone = library.undo(done, 110).unwrap();
        assert!(undone.operations.iter().any(|op| matches!(
            &op.change,
            Change::FinishEntry { episode_id, playlist_id }
                if episode_id == "b" && playlist_id == "morning"
        )));
        let state = library.state();
        assert_eq!(visible(&state), visible(&before));
        let history = |s: &State| {
            s.playlists
                .iter()
                .find(|p| p.id == "morning")
                .unwrap()
                .history
                .clone()
        };
        assert_eq!(history(&state), history(&before));
    });
}

#[test]
fn a_playlist_comes_back_under_a_free_name_with_a_derived_id() {
    both(|mut library| {
        let done = library
            .record(
                vec![edit(delete("morning")), edit(create("other", "Morning"))],
                100,
            )
            .unwrap();
        library
            .record(vec![edit(create("third", "Morning 2"))], 105)
            .unwrap();
        // Undo only the deletion, with an id of the caller's.
        let restore = json!({"_tag": "RestorePlaylist", "playlistId": "morning"});
        let restored = library
            .record(vec![named(restore.clone(), "back")], 110)
            .unwrap();
        let ids: Vec<_> = restored
            .operations
            .iter()
            .map(|op| op.id.as_str())
            .collect();
        assert_eq!(ids, ["back", "back:name"]);
        let name = |library: &Library| {
            let state = library.state();
            state
                .playlists
                .iter()
                .find(|p| p.id == "morning")
                .map(|p| p.name.clone())
        };
        assert_eq!(name(&library).as_deref(), Some("Morning 3"));

        // The rest of the first step still undoes, and its redo deletes both again.
        let undone = library.undo(done, 120).unwrap();
        assert_eq!(undone.operations.len(), 1);
        library.undo(undone, 130).unwrap();
        assert_eq!(name(&library), None);

        // Undoing a restore passes through the old name, which is taken.
        library
            .record(vec![edit(create("fourth", "Morning"))], 135)
            .unwrap_err();
        let again = library.record(vec![edit(restore)], 140).unwrap();
        library.undo(again, 150).unwrap();
        assert_eq!(name(&library), None);
    });
}

#[test]
fn podcast_settings_go_back_to_what_they_were_before_the_step() {
    let mut library = Library::new(true);
    let settings = |speed: f64| {
        edit(
            json!({"_tag": "SetSubscriptionOverrides", "subscriptionId": "science",
            "playbackSettings": {"speed": speed}, "playedThreshold": null}),
        )
    };
    let read = |library: &Library| {
        let podcast = library.db.list_subscriptions(true).unwrap().remove(0);
        (podcast.playback_settings.speed, podcast.played_threshold)
    };
    let done = library
        .record(vec![settings(2.0), settings(3.0)], 100)
        .unwrap();
    assert_eq!(read(&library), (Some(3.0), None));
    let undone = library.undo(done, 110).unwrap();
    assert_eq!(read(&library), (Some(1.4), Some(20.0)));
    library.undo(undone, 120).unwrap();
    assert_eq!(read(&library), (Some(3.0), None));
}

#[test]
fn a_server_too_old_for_one_edit_gets_none_of_the_step() {
    let mut library = Library::new(false);
    library.db.set_meta("serverProtocolVersion", "11").unwrap();
    let audio = json!({"_tag": "SetAudioSettings", "subscriptionId": null, "settings": {}});
    library.refuses(vec![edit(star("a")), edit(audio)], "server");
    library.record(vec![edit(star("a"))], 100).unwrap();

    library.db.set_meta("serverProtocolVersion", "12").unwrap();
    let choice =
        json!({"_tag": "SetPlayChoices", "choices": {"playPlacement": "top"}, "ifUnset": false});
    library.refuses(vec![edit(choice)], "server");
}

#[test]
fn a_shared_play_choice_goes_back_to_what_it_was_or_to_its_default() {
    let mut library = Library::new(true);
    let choices = |library: &Library| {
        serde_json::to_value(library.db.load_state().unwrap().play_choices).unwrap()
    };
    let set = |choices: Value| {
        edit(json!({"_tag": "SetPlayChoices", "choices": choices, "ifUnset": false}))
    };
    library
        .record(vec![set(json!({"playPlacement": "top"}))], 100)
        .unwrap();
    let done = library
        .record(
            vec![set(
                json!({"playPlacement": "beforeCurrent", "playlistPlay": "top"}),
            )],
            110,
        )
        .unwrap();
    library.undo(done, 120).unwrap();
    // The default is now a choice: no Device carries its own over it later.
    assert_eq!(
        choices(&library),
        json!({"playPlacement": "top", "playlistPlay": "keep"})
    );
}
