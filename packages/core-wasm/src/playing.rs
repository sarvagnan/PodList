//! Handles to [`PlayingRules`], which last as long as their tab.

use podlist_core::domain::playing::device::{PlayingInput, PlayingRules};
use serde::Deserialize;
use serde_json::json;
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Default)]
struct Open {
    last: u32,
    rules: HashMap<u32, PlayingRules>,
}

thread_local! {
    static OPEN: RefCell<Open> = RefCell::default();
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Create {
    device_id: String,
    instance: String,
}

#[derive(Deserialize)]
struct Step {
    handle: u32,
    at: i64,
    input: PlayingInput,
}

#[derive(Deserialize)]
struct Dispose {
    handle: u32,
}

pub fn dispatch(op: &str, payload: &str) -> Result<String, String> {
    let unknown = || "Unknown playing handle".to_owned();
    let wrong = |e: serde_json::Error| e.to_string();
    OPEN.with_borrow_mut(|open| match op {
        "playing_create" => {
            let Create {
                device_id,
                instance,
            } = serde_json::from_str(payload).map_err(wrong)?;
            open.last += 1;
            let rules = PlayingRules::new(device_id, instance);
            open.rules.insert(open.last, rules);
            Ok(json!({ "handle": open.last }).to_string())
        }
        "playing_step" => {
            let Step { handle, at, input } = serde_json::from_str(payload).map_err(wrong)?;
            let rules = open.rules.get_mut(&handle).ok_or_else(unknown)?;
            serde_json::to_string(&rules.step(at, input)).map_err(wrong)
        }
        "playing_dispose" => {
            let Dispose { handle } = serde_json::from_str(payload).map_err(wrong)?;
            open.rules.remove(&handle).ok_or_else(unknown)?;
            Ok("{}".to_owned())
        }
        other => Err(format!("Unknown operation: {other}")),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use serde_json::Value;

    // The rules themselves are tested in podlist-core, and in this form by packages/web.
    #[test]
    fn handles_are_separate_and_end() {
        let call = |op: &str, payload: Value| {
            dispatch(op, &payload.to_string())
                .map(|out| serde_json::from_str::<Value>(&out).unwrap())
        };
        let create = || {
            let who = json!({ "deviceId": "d", "instance": "i" });
            call("playing_create", who).unwrap()["handle"].clone()
        };
        let (one, two) = (create(), create());
        assert_ne!(one, two);
        let shown = json!({ "event": { "_tag": "OnScreen", "visible": true } });
        let hidden = json!({ "event": { "_tag": "OnScreen", "visible": false } });
        let step = |handle: &Value, input: &Value| {
            call(
                "playing_step",
                json!({ "handle": handle, "at": 0, "input": input }),
            )
        };
        assert_eq!(step(&one, &shown).unwrap()["wantsConnection"], true);
        assert_eq!(step(&two, &hidden).unwrap()["wantsConnection"], false);
        assert!(step(&one, &json!({ "event": { "_tag": "Dance" } })).is_err());
        call("playing_dispose", json!({ "handle": one })).unwrap();
        assert!(step(&one, &shown).is_err());
        assert!(step(&two, &shown).is_ok());
    }
}
