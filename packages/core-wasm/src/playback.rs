//! Handles to [`PlaybackContract`], which lasts as long as its transport.

use podlist_core::domain::playback_contract::{PlaybackContract, PlaybackInput, PrefetchInput};
use podlist_core::domain::stream_policy::PrefetchDecision;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Default)]
struct Contracts {
    last: u32,
    open: HashMap<u32, PlaybackContract>,
}

thread_local! {
    static CONTRACTS: RefCell<Contracts> = RefCell::default();
}

#[derive(Deserialize)]
struct Apply {
    handle: u32,
    at: i64,
    input: PlaybackInput,
}

#[derive(Deserialize)]
struct Prefetch {
    handle: u32,
    at: i64,
    input: PrefetchInput,
}

#[derive(Deserialize)]
struct Dispose {
    handle: u32,
}

fn read<T: DeserializeOwned>(payload: &str) -> Result<T, String> {
    serde_json::from_str(payload).map_err(|e| e.to_string())
}

pub fn dispatch(op: &str, payload: &str) -> Result<String, String> {
    CONTRACTS.with_borrow_mut(|contracts| {
        let unknown = || "Unknown playback handle".to_owned();
        let answer = match op {
            "playback_contract_create" => {
                contracts.last += 1;
                contracts
                    .open
                    .insert(contracts.last, PlaybackContract::new());
                json!({ "handle": contracts.last })
            }
            "playback_contract_apply" => {
                let Apply { handle, at, input } = read(payload)?;
                let contract = contracts.open.get_mut(&handle).ok_or_else(unknown)?;
                let effects = contract.apply(at, input);
                json!({ "effects": effects, "status": contract.status() })
            }
            "playback_contract_prefetch" => {
                let Prefetch { handle, at, input } = read(payload)?;
                let contract = contracts.open.get(&handle).ok_or_else(unknown)?;
                json!(match contract.prefetch(at, input) {
                    PrefetchDecision::Fetch => "fetch",
                    PrefetchDecision::Wait => "wait",
                    PrefetchDecision::Cancel => "cancel",
                })
            }
            "playback_contract_dispose" => {
                let Dispose { handle } = read(payload)?;
                contracts.open.remove(&handle).ok_or_else(unknown)?;
                json!({})
            }
            other => return Err(format!("Unknown operation: {other}")),
        };
        Ok(answer.to_string())
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn call(op: &str, payload: Value) -> Result<Value, String> {
        dispatch(op, &payload.to_string()).map(|out| serde_json::from_str(&out).unwrap())
    }

    #[test]
    fn handles_are_separate_and_end() {
        let create = || call("playback_contract_create", json!({})).unwrap()["handle"].clone();
        let (one, two) = (create(), create());
        assert_ne!(one, two);
        let load = json!({
            "_tag": "Load", "episodeId": "a", "playlistId": "q", "position": 20, "speed": 1,
            "duration": null, "playedThreshold": null, "play": true
        });
        let apply = |handle: &Value, input: &Value| {
            let payload = json!({ "handle": handle, "at": 0, "input": input });
            call("playback_contract_apply", payload)
        };
        let answer = apply(&one, &load).unwrap();
        assert_eq!(answer["effects"][0]["_tag"], "Load");
        assert_eq!(answer["status"]["position"], 20.0);
        let answer = apply(&two, &json!({ "_tag": "Play" })).unwrap();
        assert_eq!(answer, json!({ "effects": [], "status": null }));

        assert!(apply(&one, &json!({ "_tag": "Rewind" })).is_err());
        call("playback_contract_dispose", json!({ "handle": one })).unwrap();
        assert!(apply(&one, &load).is_err());
        assert!(call("playback_contract_dispose", json!({ "handle": one })).is_err());
        assert!(apply(&two, &load).is_ok());
    }
}
