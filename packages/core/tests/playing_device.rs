//! packages/domain/protocol/playing-device.json, for the rules that every client shares.
#![allow(clippy::unwrap_used, clippy::panic)]

use podlist_core::domain::playing::device::PlayingRules;
use serde_json::Value;

#[test]
fn every_case_of_the_shared_fixture() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../domain/protocol/playing-device.json"
    );
    let file: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let id = |key: &str| file["device"][key].as_str().unwrap().to_owned();
    let mut wrong = Vec::new();
    for case in file["cases"].as_array().unwrap() {
        let mut rules = PlayingRules::new(id("deviceId"), id("instance"));
        for (n, step) in case["steps"].as_array().unwrap().iter().enumerate() {
            let at = step["at"].as_i64().unwrap();
            let from = |key: &str| (!step[key].is_null()).then(|| step[key].clone());
            let output = match (from("event"), from("news")) {
                (Some(event), None) => rules.event(at, serde_json::from_value(event).unwrap()),
                (None, Some(news)) => rules.news(at, serde_json::from_value(news).unwrap()),
                _ => panic!("a step is an event or news"),
            };
            let actual = serde_json::to_value(output).unwrap();
            let view = serde_json::to_value(rules.view(at)).unwrap();
            let mut check = |what: &str, actual: &Value, expected: &Value| {
                if !same(actual, expected) {
                    wrong.push(format!(
                        "{} / step {n} ({at} ms) / {what}\n  expected {expected}\n  actual   {actual}",
                        case["name"]
                    ));
                }
            };
            check("effects", &actual["effects"], &step["effects"]);
            check("requests", &actual["requests"], &step["requests"]);
            for (key, expected) in step["view"].as_object().into_iter().flatten() {
                check(key, &view[key], expected);
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// 100 and 100.0 are the same number.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => {
            (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-6
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|b| same(v, b)))
        }
        _ => a == b,
    }
}
