//! WebAssembly bridge exposing `podlist-core`'s platform-free domain logic to
//! `@podlist/web` over a minimal, zero-dependency UTF-8 JSON ABI.

use podlist_core::domain::downloads::{EpisodeFacts, RuleFacts, StoredFacts, plan_downloads};
use podlist_core::domain::edit_history::inverse_changes;
use podlist_core::domain::feeds::parse_feed;
use podlist_core::domain::id3_chapters::from_id3;
use podlist_core::domain::links::PodListLink;
use podlist_core::domain::listening;
use podlist_core::domain::mentions;
use podlist_core::domain::opml::{self, OpmlPodcast};
use podlist_core::domain::playlist::is_finished;
use podlist_core::domain::protocol::{PROTOCOL_VERSION, required_version};
use podlist_core::domain::reducer::{apply, resolve_audio_settings};
use podlist_core::domain::types::{
    AudioSettings, Change, ListeningLog, Played, State, ViewFilter, ViewSort,
};
use podlist_core::domain::view_query::{self, CompileOptions, SqlParam, ViewQueryInput};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::alloc::{Layout, alloc, dealloc};
use std::cell::RefCell;

thread_local! {
    static OUTPUT_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Allocate `len` bytes inside linear WASM memory for the host to write inputs.
#[unsafe(no_mangle)]
pub extern "C" fn podlist_alloc(len: usize) -> *mut u8 {
    let size = len.max(1);
    let Ok(layout) = Layout::from_size_align(size, 1) else {
        return std::ptr::null_mut();
    };
    // SAFETY: `size >= 1` and alignment is 1, so `layout` is always valid.
    unsafe { alloc(layout) }
}

/// Free a buffer previously allocated by [`podlist_alloc`].
///
/// # Safety
/// `ptr` must have been allocated by `podlist_alloc(len)` and not already freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn podlist_dealloc(ptr: *mut u8, len: usize) {
    if ptr.is_null() {
        return;
    }
    let size = len.max(1);
    if let Ok(layout) = Layout::from_size_align(size, 1) {
        // SAFETY: Caller upholds matching `ptr` and `len` from `podlist_alloc`.
        unsafe { dealloc(ptr, layout) };
    }
}

/// Pointer to the UTF-8 JSON output buffer populated by the last [`podlist_call`].
#[unsafe(no_mangle)]
pub extern "C" fn podlist_out_ptr() -> *const u8 {
    OUTPUT_BUF.with(|buf| buf.borrow().as_ptr())
}

/// Byte length of the UTF-8 JSON output buffer populated by the last [`podlist_call`].
#[unsafe(no_mangle)]
pub extern "C" fn podlist_out_len() -> usize {
    OUTPUT_BUF.with(|buf| buf.borrow().len())
}

/// Invoke a pure domain operation by name with a UTF-8 JSON payload.
/// Returns `0` on success (output buffer holds result JSON) or `1` on error
/// (output buffer holds `{"error":"..."}`).
///
/// # Safety
/// `(op_ptr, op_len)` and `(req_ptr, req_len)` must point to valid readable bytes
/// in WASM linear memory for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn podlist_call(
    op_ptr: *const u8,
    op_len: usize,
    req_ptr: *const u8,
    req_len: usize,
) -> i32 {
    let op_bytes = if op_len == 0 || op_ptr.is_null() {
        &[]
    } else {
        // SAFETY: Caller provides a valid slice allocated in linear memory.
        unsafe { std::slice::from_raw_parts(op_ptr, op_len) }
    };
    let req_bytes = if req_len == 0 || req_ptr.is_null() {
        &[]
    } else {
        // SAFETY: Caller provides a valid slice allocated in linear memory.
        unsafe { std::slice::from_raw_parts(req_ptr, req_len) }
    };

    let result = match (
        std::str::from_utf8(op_bytes),
        std::str::from_utf8(req_bytes),
    ) {
        (Ok(op), Ok(req)) => dispatch_json(op, req),
        _ => Err("Invalid UTF-8 input".into()),
    };

    match result {
        Ok(json_str) => {
            OUTPUT_BUF.with(|buf| {
                let mut b = buf.borrow_mut();
                b.clear();
                b.extend_from_slice(json_str.as_bytes());
            });
            0
        }
        Err(msg) => {
            let err_json = json!({ "error": msg }).to_string();
            OUTPUT_BUF.with(|buf| {
                let mut b = buf.borrow_mut();
                b.clear();
                b.extend_from_slice(err_json.as_bytes());
            });
            1
        }
    }
}

/// Pure-Rust JSON dispatcher shared by the WASM export and native tests.
pub fn dispatch_json(op: &str, payload: &str) -> Result<String, String> {
    match op {
        "version" => Ok(json!({
            "protocolVersion": PROTOCOL_VERSION,
            "crateVersion": env!("CARGO_PKG_VERSION"),
        })
        .to_string()),
        "apply_change" => {
            #[derive(Deserialize)]
            struct Req {
                state: State,
                change: Change,
                at: i64,
            }
            let req: Req = serde_json::from_str(payload).map_err(|e| e.to_string())?;
            let next = apply(&req.state, &req.change, req.at);
            serde_json::to_string(&next).map_err(|e| e.to_string())
        }
        "inverse_changes" => {
            #[derive(Deserialize)]
            struct Req {
                before: State,
                change: Change,
                at: i64,
            }
            let req: Req = serde_json::from_str(payload).map_err(|e| e.to_string())?;
            let inv = inverse_changes(&req.before, &req.change, req.at);
            serde_json::to_string(&inv).map_err(|e| e.to_string())
        }
        "apply_operations" => {
            #[derive(Deserialize)]
            struct Req {
                state: State,
                operations: Vec<podlist_core::domain::types::Operation>,
            }
            let req: Req = serde_json::from_str(payload).map_err(|e| e.to_string())?;
            let replayed =
                podlist_core::domain::reducer::apply_operations(&req.state, &req.operations, None);
            serde_json::to_string(&replayed.state).map_err(|e| e.to_string())
        }
        "fold_mentions" => {
            #[derive(Deserialize)]
            struct Req {
                text: String,
            }
            let req: Req = serde_json::from_str(payload).map_err(|e| e.to_string())?;
            Ok(json!({ "folded": mentions::fold(&req.text) }).to_string())
        }
        "compile_view" | "compile_view_count" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct Req {
                filter: ViewFilter,
                sort: ViewSort,
                limit: Option<i64>,
                now: i64,
                #[serde(default)]
                use_fts5: bool,
                #[serde(default)]
                all_subscribed: bool,
            }
            let req: Req = serde_json::from_str(payload).map_err(|e| e.to_string())?;
            let input = ViewQueryInput {
                filter: req.filter,
                sort: req.sort,
                limit: req.limit,
            };
            let opts = CompileOptions {
                use_fts5: req.use_fts5,
                all_subscribed: req.all_subscribed,
            };
            let compiled = if op == "compile_view_count" {
                view_query::compile_count(&input, req.now, &opts)
            } else {
                view_query::compile(&input, req.now, &opts)
            };
            let params: Vec<Value> = compiled
                .params
                .into_iter()
                .map(|p| match p {
                    SqlParam::Text(s) => Value::String(s),
                    SqlParam::Int(i) => json!(i),
                    SqlParam::Float(f) => json!(f),
                })
                .collect();
            Ok(json!({ "sql": compiled.sql, "params": params }).to_string())
        }
        "parse_feed" => {
            #[derive(Deserialize)]
            struct Req {
                xml: String,
            }
            let req: Req = serde_json::from_str(payload).map_err(|e| e.to_string())?;
            let parsed = parse_feed(&req.xml).map_err(|e| e.to_string())?;
            serde_json::to_string(&parsed).map_err(|e| e.to_string())
        }
        "parse_opml" => {
            #[derive(Deserialize)]
            struct Req {
                xml: Option<String>,
                bytes: Option<Vec<u8>>,
            }
            let req: Req = serde_json::from_str(payload).map_err(|e| e.to_string())?;
            let xml = if let Some(raw) = req.bytes {
                opml::decode(&raw)?
            } else if let Some(s) = req.xml {
                s
            } else {
                return Err("Supply either xml or bytes".into());
            };
            let podcasts = opml::read(&xml)?;
            serde_json::to_string(&podcasts).map_err(|e| e.to_string())
        }
        "write_opml" => {
            #[derive(Deserialize)]
            struct Req {
                podcasts: Vec<OpmlPodcast>,
            }
            let req: Req = serde_json::from_str(payload).map_err(|e| e.to_string())?;
            Ok(json!({ "xml": opml::write(&req.podcasts) }).to_string())
        }
        "parse_id3_chapters" => {
            #[derive(Deserialize)]
            struct Req {
                bytes: Vec<u8>,
            }
            let req: Req = serde_json::from_str(payload).map_err(|e| e.to_string())?;
            let chapters = from_id3(&req.bytes);
            serde_json::to_string(&chapters).map_err(|e| e.to_string())
        }
        "listening_stats" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct Req {
                log: ListeningLog,
                played: Vec<Played>,
                local_now: String,
                offset_minutes: i64,
            }
            #[derive(Serialize)]
            struct StatsOut {
                totals: Vec<Value>,
                days: Vec<Value>,
                streak: usize,
                podcasts: Vec<(String, f64)>,
            }
            let req: Req = serde_json::from_str(payload).map_err(|e| e.to_string())?;
            let dt: jiff::civil::DateTime = req
                .local_now
                .parse()
                .map_err(|e: jiff::Error| e.to_string())?;
            let stats = listening::stats(&req.log, &req.played, dt, req.offset_minutes);
            let out = StatsOut {
                totals: stats
                    .totals
                    .into_iter()
                    .map(|t| json!({ "seconds": t.seconds, "finished": t.finished }))
                    .collect(),
                days: stats
                    .days
                    .into_iter()
                    .map(|d| json!({ "day": d.day, "seconds": d.seconds }))
                    .collect(),
                streak: stats.streak,
                podcasts: stats.podcasts,
            };
            serde_json::to_string(&out).map_err(|e| e.to_string())
        }
        "resolve_audio_settings" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct Req {
                current: Option<AudioSettings>,
                subscription_id: String,
                #[serde(default)]
                legacy_boost: bool,
            }
            let req: Req = serde_json::from_str(payload).map_err(|e| e.to_string())?;
            let resolved = resolve_audio_settings(
                req.current.as_ref(),
                &req.subscription_id,
                req.legacy_boost,
            );
            serde_json::to_string(&resolved).map_err(|e| e.to_string())
        }
        "parse_podlist_link" => {
            #[derive(Deserialize)]
            struct Req {
                raw: String,
            }
            let req: Req = serde_json::from_str(payload).map_err(|e| e.to_string())?;
            let out = PodListLink::parse(&req.raw).map(|link| match link {
                PodListLink::Episode(id) => json!({ "kind": "episode", "id": id }),
                PodListLink::View(id) => json!({ "kind": "view", "id": id }),
                PodListLink::Playlist(id) => json!({ "kind": "playlist", "id": id }),
                PodListLink::Podcast(feed) => json!({ "kind": "podcast", "feedUrl": feed }),
            });
            serde_json::to_string(&out).map_err(|e| e.to_string())
        }
        "plan_downloads" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct Req {
                rules: Vec<RuleFacts>,
                episodes: Vec<EpisodeFacts>,
                stored: Vec<StoredFacts>,
            }
            let req: Req = serde_json::from_str(payload).map_err(|e| e.to_string())?;
            let plan = plan_downloads(&req.rules, &req.episodes, &req.stored);
            serde_json::to_string(&plan).map_err(|e| e.to_string())
        }
        "required_protocol_version" => {
            #[derive(Deserialize)]
            struct Req {
                tags: Vec<String>,
            }
            let req: Req = serde_json::from_str(payload).map_err(|e| e.to_string())?;
            let refs: Vec<&str> = req.tags.iter().map(String::as_str).collect();
            Ok(json!({ "version": required_version(&refs) }).to_string())
        }
        "is_finished" => {
            #[derive(Deserialize)]
            struct Req {
                position: f64,
                duration: Option<f64>,
                threshold: Option<f64>,
            }
            let req: Req = serde_json::from_str(payload).map_err(|e| e.to_string())?;
            Ok(
                json!({ "finished": is_finished(req.position, req.duration, req.threshold) })
                    .to_string(),
            )
        }
        other => Err(format!("Unknown operation: {other}")),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn dispatch_covers_core_domain_operations() {
        let ver: Value = serde_json::from_str(&dispatch_json("version", "{}").unwrap()).unwrap();
        assert_eq!(ver["protocolVersion"], 12);

        let folded: Value = serde_json::from_str(
            &dispatch_json("fold_mentions", r#"{"text":"Café Résumé"}"#).unwrap(),
        )
        .unwrap();
        assert_eq!(folded["folded"], "cafe resume");

        let link: Value = serde_json::from_str(
            &dispatch_json("parse_podlist_link", r#"{"raw":"podlist://playlist/abc"}"#).unwrap(),
        )
        .unwrap();
        assert_eq!(link["kind"], "playlist");
        assert_eq!(link["id"], "abc");

        let fin: Value = serde_json::from_str(
            &dispatch_json(
                "is_finished",
                r#"{"position":95,"duration":100,"threshold":10}"#,
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(fin["finished"], true);
    }
}
