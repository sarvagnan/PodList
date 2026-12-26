use super::*;
use axum::{
    Extension,
    extract::{
        ConnectInfo, Query, WebSocketUpgrade,
        ws::{CloseFrame, Message, WebSocket},
    },
    response::IntoResponse,
};
use podlist_core::domain::{playing::hub::Who, protocol::PLAYING_VERSION};
use tokio::time::{interval, timeout};
use tokio_util::sync::CancellationToken;

// A wake-up is a hint. Every receiver re-reads committed cursors, so
// overlapping writes coalesce without an unbounded queue per client.
static CHANGED: LazyLock<tokio::sync::watch::Sender<()>> =
    LazyLock::new(|| tokio::sync::watch::channel(()).0);
pub fn notify() {
    CHANGED.send_replace(());
}

// Only announcements are held during a sweep. Catalogue pages and signed
// continuation checks always use the committed high-water mark.
#[derive(Clone, Default)]
pub struct Announcements(Arc<Mutex<Option<(usize, i64)>>>);
pub struct Sweep(Announcements);
impl Announcements {
    pub fn begin(&self, db: &Connection) -> Result<Sweep> {
        let mut hold = self.0.lock().map_err(internal)?;
        let entry = hold.get_or_insert((0, cursors(db)?.library));
        entry.0 += 1;
        Ok(Sweep(self.clone()))
    }
    pub fn visible(&self, mut real: Cursors) -> Cursors {
        if let Ok(hold) = self.0.lock()
            && let Some((_, ceiling)) = *hold
        {
            real.library = real.library.min(ceiling);
        }
        real
    }
    pub fn publish(&self, db: &Connection) -> Result<()> {
        if let Some((_, ceiling)) = self.0.lock().map_err(internal)?.as_mut() {
            *ceiling = cursors(db)?.library;
        }
        Ok(())
    }
}
impl Drop for Sweep {
    fn drop(&mut self) {
        if let Ok(mut hold) = self.0.0.lock()
            && let Some((count, _)) = hold.as_mut()
        {
            *count -= 1;
            if *count == 0 {
                *hold = None;
                notify();
            }
        }
    }
}

static SLOTS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
struct Slot(String, String);
impl Drop for Slot {
    fn drop(&mut self) {
        if let Ok(mut slots) = SLOTS.lock()
            && let Some(i) = slots
                .iter()
                .position(|(peer, profile)| peer == &self.0 && profile == &self.1)
        {
            slots.swap_remove(i);
        }
    }
}

pub async fn socket(
    State(app): State<Shared>,
    Extension(cancel): Extension<CancellationToken>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
    upgrade: std::result::Result<
        WebSocketUpgrade,
        axum::extract::ws::rejection::WebSocketUpgradeRejection,
    >,
) -> Result<Response> {
    let proto = match header(&headers, "x-forwarded-proto") {
        "" | "http" => "http",
        "https" => "https",
        _ => return Ok(StatusCode::FORBIDDEN.into_response()),
    };
    let origin = header(&headers, "origin");
    // An app has no origin, and was let in by its device token instead of a cookie.
    let app_token =
        !headers.contains_key("origin") && header(&headers, "authorization").starts_with("Bearer ");
    if !app_token
        && (origin != format!("{proto}://{}", header(&headers, "host"))
            || reqwest::Url::parse(origin)
                .map_or(true, |url| url.origin().ascii_serialization() != origin))
    {
        return Ok(StatusCode::FORBIDDEN.into_response());
    }
    let parse = |key: &str| -> Result<i64> {
        let Some(raw) = q.get(key) else { return Ok(0) };
        if !raw.bytes().all(|b| b.is_ascii_digit()) {
            return Err(bad());
        }
        raw.parse::<i64>()
            .ok()
            .filter(|v| *v <= 9007199254740991)
            .ok_or(bad())
    };
    let last = Cursors {
        state: parse("state")?,
        library: parse("library")?,
    };
    let Ok(upgrade) = upgrade else {
        return Ok(StatusCode::UPGRADE_REQUIRED.into_response());
    };
    let peer = addr.ip().to_string();
    let profile = match q.get("deviceId") {
        Some(id) if (1..=128).contains(&id.encode_utf16().count()) => format!("device:{id}"),
        Some(_) => return Err(bad()),
        None => format!("peer:{peer}"),
    };
    let who = match (q.get("deviceId"), q.get("instance"), q.get("protocol")) {
        (Some(device), Some(instance), Some(protocol))
            if protocol.parse::<i64>().is_ok_and(|v| v >= PLAYING_VERSION) =>
        {
            if !(1..=64).contains(&instance.encode_utf16().count()) {
                return Err(bad());
            }
            Some(Who {
                device_id: device.clone(),
                instance: instance.clone(),
            })
        }
        _ => None,
    };
    let mut slots = SLOTS.lock().map_err(internal)?;
    if slots.len() >= 64
        || slots.iter().filter(|x| x.0 == peer).count() >= 32
        || slots.iter().filter(|x| x.1 == profile).count() >= 8
    {
        return Ok(StatusCode::TOO_MANY_REQUESTS.into_response());
    }
    slots.push((peer.clone(), profile.clone()));
    let slot = Slot(peer, profile);
    Ok(upgrade
        .max_frame_size(1024)
        .max_message_size(1024)
        .write_buffer_size(0)
        .max_write_buffer_size(16384)
        .on_upgrade(move |ws| async move {
            let _slot = slot;
            tokio::select! {_=cancel.cancelled()=>{},_=session(app,ws,last,who)=>{}}
        }))
}
async fn send(ws: &mut WebSocket, m: Message) -> bool {
    matches!(
        timeout(Duration::from_secs(5), ws.send(m)).await,
        Ok(Ok(()))
    )
}
async fn tell(ws: &mut WebSocket, playing: &mut Option<playing::Listener>, again: bool) -> bool {
    let Some(listener) = playing else {
        return true;
    };
    match listener.message(again) {
        Ok(Some(message)) => send(ws, Message::Text(message.into())).await,
        Ok(None) => true,
        Err(_) => false,
    }
}
async fn session(app: Shared, mut ws: WebSocket, mut last: Cursors, who: Option<Who>) {
    let mut playing = match who {
        Some(who) => match playing::Listener::new(&app, who).await {
            Ok(listener) => Some(listener),
            Err(_) => return,
        },
        None => None,
    };
    let mut updates = CHANGED.subscribe();
    let mut tick = interval(Duration::from_secs(15));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut initial = true;
    let mut pong = true;
    loop {
        let heartbeat = tokio::select! {
            _ = tick.tick() => true,
            _ = updates.changed() => false,
            // The cursors come first on a new connection.
            _ = async {
                match playing.as_mut() {
                    Some(p) if !initial => p.wait().await,
                    _ => std::future::pending().await,
                }
            } => {
                if !tell(&mut ws, &mut playing, false).await {
                    break;
                }
                continue
            },
            message = ws.recv() => {
                match message {
                    Some(Ok(Message::Pong(_))) => {
                        pong = true;
                        if let Some(p) = &playing {
                            p.heard();
                        }
                    }
                    Some(Ok(Message::Ping(_))) => {},
                    Some(Ok(Message::Text(_) | Message::Binary(_))) | Some(Err(_)) => {
                        let code = if matches!(message, Some(Err(_))) { 1009 } else { 1008 };
                        let frame = CloseFrame { code, reason: "read only".into() };
                        send(&mut ws, Message::Close(Some(frame))).await;
                        break
                    }
                    _ => break
                }
                continue
            }
        };
        if heartbeat && !initial {
            if !pong || !send(&mut ws, Message::Ping(Default::default())).await {
                break;
            }
            pong = false;
        }
        let Ok((real, mut next)) = query(app.clone(), |s| {
            let real = cursors(&s.db)?;
            Ok((real, s.announcements.visible(real)))
        })
        .await
        else {
            break;
        };
        let reset = real.state < last.state || real.library < last.library;
        if real.library >= last.library {
            next.library = next.library.max(last.library)
        }
        if initial || heartbeat || reset || next.state != last.state || next.library != last.library
        {
            let data = json!({"state":next.state,"library":next.library,"reset":reset});
            if !send(&mut ws, Message::Text(data.to_string().into())).await {
                break;
            }
            last = next;
            if (initial || heartbeat) && !tell(&mut ws, &mut playing, true).await {
                break;
            }
            initial = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_sweeps_hold_only_background_changes() {
        let db = db::open(":memory:").unwrap();
        let notice = Announcements::default();
        let first = notice.begin(&db).unwrap();
        let insert = |id: &str| {
            db.execute(
                "INSERT INTO subscription(id,feed_url,title,subscribed_at) VALUES(?1,?1,?1,0)",
                [id],
            )
            .unwrap();
        };
        let visible = || notice.visible(cursors(&db).unwrap()).library;
        insert("one");
        let second = notice.begin(&db).unwrap();
        assert_eq!(visible(), 0);
        notice.publish(&db).unwrap();
        assert_eq!(visible(), 1);
        insert("two");
        drop(first);
        assert_eq!(visible(), 1);
        drop(second);
        assert_eq!(visible(), 2);
    }
}
