use podlist_core::domain::{
    listening, reducer,
    types::{
        Change, DEFAULT_PLAYLIST_ID, Entry, ListeningAmount, ListeningLog, Operation, State,
        TimelinePoint,
    },
};
use std::collections::{BTreeMap, HashSet};

fn amount(day: &str, subscription_id: &str, seconds: f64) -> ListeningAmount {
    ListeningAmount {
        day: day.into(),
        subscription_id: subscription_id.into(),
        seconds,
    }
}

fn operation(id: &str, change: Change) -> Operation {
    Operation {
        id: id.into(),
        device_id: "device".into(),
        sequence: 1,
        recorded_at: 200,
        change,
    }
}

fn report(episode_id: &str, listening: Option<Vec<ListeningAmount>>) -> Change {
    Change::ReportPosition {
        playlist_id: DEFAULT_PLAYLIST_ID.into(),
        episode_id: episode_id.into(),
        position: 5.0,
        listened_at: 100,
        listening,
    }
}

#[test]
fn listening_counts_once_even_for_stale_positions_and_missing_entries() {
    let day = "2026-09-21";
    let mut initial = State {
        listening_log: Some(ListeningLog::from([(
            day.into(),
            BTreeMap::from([("a".into(), 10.0), ("b".into(), 20.0)]),
        )])),
        ..State::default()
    };
    initial.playlists[0].entries.push(Entry {
        episode_id: "episode".into(),
        position: 12.0,
        position_at: 150,
    });
    let record = operation(
        "record",
        Change::RecordListening {
            amounts: vec![amount(day, "a", 1.0), amount(day, "a", 0.5)],
        },
    );
    let stale = operation(
        "stale",
        report("episode", Some(vec![amount(day, "a", 2.0)])),
    );
    let missing = operation("missing", report("gone", Some(vec![amount(day, "c", 3.0)])));
    let ops = [record.clone(), stale.clone(), record, missing, stale];

    let mut expected = initial.clone();
    expected.listening_log = Some(ListeningLog::from([(
        day.into(),
        BTreeMap::from([("a".into(), 13.5), ("b".into(), 20.0), ("c".into(), 3.0)]),
    )]));
    expected.playlists[0].timeline.push(TimelinePoint {
        episode_id: "episode".into(),
        at: 100,
        position: 5.0,
    });
    let replay = reducer::apply_operations(&initial, &ops, None);
    assert_eq!(replay.state, expected);
    assert_eq!(
        replay.applied,
        HashSet::from(["record".into(), "stale".into(), "missing".into()])
    );
    let retry = reducer::apply_operations(&replay.state, &ops, Some(&replay.applied));
    assert_eq!(retry.state, expected);
    assert_eq!(retry.applied, replay.applied);
}

#[test]
fn empty_listening_preserves_absent_and_present_logs() {
    for listening_log in [None, Some(ListeningLog::new())] {
        let state = State {
            listening_log,
            ..State::default()
        };
        for change in [
            Change::RecordListening { amounts: vec![] },
            report("gone", None),
            report("gone", Some(vec![])),
        ] {
            assert_eq!(reducer::apply(&state, &change, 200), state);
        }
    }
}

#[test]
fn malformed_keys_and_signed_amounts_keep_the_immutable_add_semantics() {
    let amounts = vec![amount("bad-date", "", -1.5), amount("", "show", 0.0)];
    let log = ListeningLog::new();
    let expected = ListeningLog::from([
        ("bad-date".into(), BTreeMap::from([("".into(), -1.5)])),
        ("".into(), BTreeMap::from([("show".into(), 0.0)])),
    ]);
    assert_eq!(listening::add(&log, &amounts), expected);
    assert!(log.is_empty());
    for change in [
        report("gone", Some(amounts.clone())),
        Change::RecordListening { amounts },
    ] {
        let state = reducer::apply(&State::default(), &change, 200);
        assert_eq!(state.listening_log.as_ref(), Some(&expected));
    }
}
