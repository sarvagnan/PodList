//! Which Device plays (docs/design/playing-across-devices.md). The rules are in podlist-core;
//! this locks, waits, and tells the connections. Nothing here is written to the database.
use super::*;
use axum::Extension;
use podlist_core::domain::{
    playing::{
        hub::{Hub, TakeResult, Taking, Who},
        wire::{PlayingAction, PlayingRequest, PlayingStatus},
    },
    types::DeviceKind,
};
use rusqlite::OptionalExtension;
use tokio::{sync::watch, time::Instant};

pub const BODY_BYTES: usize = 4096;
/// A Device name may be longer than a message can hold.
const NAME: usize = 100;

static BEGAN: LazyLock<Instant> = LazyLock::new(Instant::now);
static HUB: LazyLock<Mutex<Hub>> = LazyLock::new(|| Mutex::new(Hub::new(now_ms())));
static CHANGED: LazyLock<watch::Sender<()>> = LazyLock::new(|| watch::channel(()).0);

fn now() -> i64 {
    BEGAN.elapsed().as_millis() as i64
}
fn at(ms: i64) -> Instant {
    *BEGAN + Duration::from_millis(ms.max(0) as u64)
}

/// Runs a rule, and wakes every connection when it changed something.
fn hub<T>(rule: impl FnOnce(&mut Hub, i64) -> T) -> Result<T> {
    let mut hub = HUB.lock().map_err(internal)?;
    let before = hub.revision();
    let result = rule(&mut hub, now());
    if hub.revision() != before {
        CHANGED.send_replace(());
    }
    Ok(result)
}

/// The names come from the Devices of the Library, which clients register with every sync.
fn named(db: &Connection, id: &str) -> Result<()> {
    let row = db
        .prepare_cached("SELECT name, kind FROM device WHERE id=?")?
        .query_row([id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .optional()?;
    if let Some((name, kind)) = row {
        let kind = serde_json::from_value::<DeviceKind>(kind.into())?;
        hub(|h, _| h.name(id, name.chars().take(NAME).collect(), kind))?;
    }
    Ok(())
}
pub fn renamed(db: &Connection, id: &str) -> Result<()> {
    match hub(|h, _| h.knows(id))? {
        true => named(db, id),
        false => Ok(()),
    }
}
async fn know(app: &Shared, id: &str) -> Result<()> {
    if hub(|h, _| h.knows(id))? {
        return Ok(());
    }
    let id = id.to_owned();
    query(app.clone(), move |s| named(&s.db, &id)).await
}

/// A pairing was removed, or all of them.
pub fn revoked(access: Option<&str>) {
    let _ = hub(|h, _| match access {
        Some(id) => h.revoked(id),
        None => h.revoked_all(),
    });
}

/// The Positions of clients from before version 13 are all that is known of them.
pub fn reported(
    db: &Connection,
    device: &str,
    episode: &str,
    playlist: &str,
    position: f64,
    listened_at: i64,
) -> Result<()> {
    if !hub(|h, _| h.knows(device))? {
        named(db, device)?;
    }
    let ago = now_ms() - listened_at;
    hub(|h, now| h.reported(device, episode, playlist, position, ago, now))
}

pub fn rewound(playlist: &str) -> Result<()> {
    hub(|h, now| h.rewound(playlist, now))
}

pub async fn act(
    State(app): State<Shared>,
    Extension(access::Paired(paired)): Extension<access::Paired>,
    Json(body): Json<Value>,
) -> Result<Response> {
    let request: PlayingRequest = decode("playing", body)?;
    let who = Who {
        device_id: request.device_id,
        instance: request.instance,
    };
    know(&app, &who.device_id).await?;
    let PlayingAction::Take {
        item,
        playing,
        continues,
        from,
        pressed_at,
        asked_at,
    } = request.action
    else {
        let answer = hub(|h, now| h.act(&who, &paired, request.action, now))?;
        return Ok(Json(answer).into_response());
    };
    let mut changed = CHANGED.subscribe();
    let taking = Taking {
        item,
        playing,
        continues,
        from,
        pressed_at,
        asked_at,
    };
    let number = match hub(|h, now| h.take(&who, &paired, taking, now))? {
        Ok(number) => number,
        Err(answer) => return Ok(Json(*answer).into_response()),
    };
    loop {
        changed.mark_unchanged();
        match hub(|h, now| h.taken(&who, number, now))? {
            TakeResult::Answer(answer) => return Ok(Json(answer).into_response()),
            TakeResult::Wait(until) => tokio::select! {
                _ = changed.changed() => {}
                _ = tokio::time::sleep_until(at(until)) => {}
            },
        }
    }
}

/// What one connection was told, and what it should hear next.
pub struct Listener {
    who: Who,
    changed: watch::Receiver<()>,
    told: Option<PlayingStatus>,
}
impl Listener {
    pub async fn new(app: &Shared, who: Who) -> Result<Self> {
        know(app, &who.device_id).await?;
        let changed = CHANGED.subscribe();
        hub(|h, now| h.connected(&who, now))?;
        Ok(Self {
            who,
            changed,
            told: None,
        })
    }
    pub fn heard(&self) {
        let _ = hub(|h, now| h.heard(&self.who, now));
    }
    /// Returns when there may be something to tell.
    pub async fn wait(&mut self) {
        let lost = hub(|h, now| h.changes_at(now)).ok().flatten();
        tokio::select! {
            _ = self.changed.changed() => {}
            _ = async {
                match lost {
                    Some(ms) => tokio::time::sleep_until(at(ms + 1)).await,
                    None => std::future::pending().await,
                }
            } => {}
        }
    }
    /// `again` also when nothing happened, for the server's clock.
    pub fn message(&mut self, again: bool) -> Result<Option<String>> {
        self.changed.mark_unchanged();
        let status = hub(|h, now| h.status(&self.who, now))?;
        let same = |a: &PlayingStatus, b: &PlayingStatus| {
            let state = |s: &PlayingStatus| s.device.as_ref().map(|d| (d.state, d.reachable));
            a.revision == b.revision && state(a) == state(b)
        };
        if !again && self.told.as_ref().is_some_and(|told| same(told, &status)) {
            return Ok(None);
        }
        let mut message = serde_json::to_value(&status)?;
        message["_tag"] = "Playing".into();
        self.told = Some(status);
        Ok(Some(message.to_string()))
    }
}
impl Drop for Listener {
    fn drop(&mut self) {
        let _ = hub(|h, now| h.disconnected(&self.who, now));
    }
}
