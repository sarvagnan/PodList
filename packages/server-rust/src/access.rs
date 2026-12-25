//! The pairing store deliberately lives outside the library and its backups.
use super::*;
use axum::{
    extract::{ConnectInfo, Request},
    http::header,
    middleware::Next,
};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use rusqlite::{OptionalExtension, params};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::Write,
    net::SocketAddr,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

pub type Gate = Arc<Mutex<Access>>;
/// The pairing a request came in with.
#[derive(Clone)]
pub struct Paired(pub String);
struct Panel {
    id: String,
    origin: String,
    expires: i64,
}
pub struct Access {
    db: Connection,
    setup: String,
    origin: Option<String>,
    owner: Option<String>,
    manage: bool,
    target: String,
    failures: Vec<i64>,
    panels: HashMap<String, Panel>,
    streams: HashMap<String, CancellationToken>,
}
fn digest(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}
fn random<const N: usize>() -> Result<[u8; N]> {
    let mut b = [0; N];
    getrandom::fill(&mut b).map_err(internal)?;
    Ok(b)
}
fn secret() -> Result<String> {
    Ok(URL_SAFE_NO_PAD.encode(random::<32>()?))
}
fn code() -> Result<String> {
    Ok(random::<12>()?
        .iter()
        .map(|x| b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ"[(x & 31) as usize] as char)
        .collect())
}
fn grouped(raw: &str) -> String {
    raw.as_bytes()
        .chunks(4)
        .map(|b| String::from_utf8_lossy(b))
        .collect::<Vec<_>>()
        .join("-")
}
fn device(r: &rusqlite::Row) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": r.get::<_,String>(0)?,
        "name": r.get::<_,String>(1)?,
        "admin": r.get::<_,i64>(2)?,
        "seen": r.get::<_,i64>(3)?
    }))
}
fn error(status: u16, msg: &'static str) -> Fault {
    Fault(StatusCode::from_u16(status).unwrap(), msg)
}
fn private(mut r: Response) -> Response {
    for (k, v) in [
        ("cache-control", "no-store"),
        ("referrer-policy", "no-referrer"),
        ("x-content-type-options", "nosniff"),
        (
            "content-security-policy",
            "default-src 'none'; frame-ancestors 'none'; script-src 'self'; style-src 'self'; img-src data:; connect-src 'self'; form-action 'self'; base-uri 'none'",
        ),
    ] {
        r.headers_mut().insert(k, v.parse().unwrap());
    }
    r
}
fn deny(f: Fault) -> Response {
    private((f.0, Json(json!({"error":if f.0.is_server_error() && f.0!=StatusCode::SERVICE_UNAVAILABLE{"Could not update access."}else{f.1}}))).into_response())
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn reply(v: Value) -> Response {
    Json(v).into_response()
}
fn get(db: &Connection, key: &str) -> Result<String> {
    Ok(db
        .query_row("SELECT value FROM config WHERE id=?", [key], |r| r.get(0))
        .optional()?
        .unwrap_or_default())
}
fn put(db: &Connection, key: &str, v: &str) -> Result<()> {
    db.execute("INSERT OR REPLACE INTO config VALUES(?,?)", [key, v])?;
    Ok(())
}
fn claimed(db: &Connection) -> Result<bool> {
    Ok(db.query_row("SELECT EXISTS(SELECT 1 FROM device)", [], |r| r.get(0))?)
}
impl Access {
    pub fn open(file: &str, host: &str, port: u16) -> Result<Gate> {
        let origin = env("PODLIST_ORIGIN");
        let owner = env("PODLIST_TAILSCALE_OWNER");
        if let Some(url) = &origin {
            let parsed = reqwest::Url::parse(url).map_err(internal)?;
            if parsed.scheme() != "https" || parsed.origin().ascii_serialization() != *url {
                return Err(internal("invalid PODLIST_ORIGIN"));
            }
        }
        if owner.is_some()
            && (host != "127.0.0.1"
                || !origin
                    .as_ref()
                    .is_some_and(|u| u.split(':').nth(1).is_some_and(|h| h.ends_with(".ts.net"))))
        {
            return Err(internal(
                "owner requires 127.0.0.1 and Tailscale HTTPS origin",
            ));
        }
        let path = format!("{file}.access");
        let setup = format!("{path}.setup");
        let db = Connection::open(&path)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).map_err(internal)?;
        db.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;
 CREATE TABLE IF NOT EXISTS config(id TEXT PRIMARY KEY,value TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS device(id TEXT PRIMARY KEY,token TEXT UNIQUE NOT NULL,name TEXT NOT NULL,admin INTEGER NOT NULL,seen INTEGER NOT NULL);
 CREATE TABLE IF NOT EXISTS invitation(id TEXT PRIMARY KEY,code TEXT UNIQUE NOT NULL,admin INTEGER NOT NULL,issuer TEXT NOT NULL REFERENCES device(id) ON DELETE CASCADE,expires INTEGER NOT NULL,origin TEXT NOT NULL);",
        )?;
        db.execute(
            "INSERT OR IGNORE INTO config VALUES('id',?)",
            [Uuid::new_v4().to_string()],
        )?;
        if !claimed(&db)? {
            if !std::path::Path::new(&setup)
                .try_exists()
                .map_err(internal)?
            {
                let mut f = fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(&setup)
                    .map_err(internal)?;
                writeln!(f, "{}{}", code()?, code()?).map_err(internal)?;
                f.sync_all().map_err(internal)?;
            }
            fs::set_permissions(&setup, fs::Permissions::from_mode(0o600)).map_err(internal)?;
            let raw = fs::read_to_string(&setup).map_err(internal)?;
            if raw.trim().len() != 24 {
                return Err(internal("invalid setup file"));
            }
            put(&db, "setup", &digest(raw.trim()))?;
            eprintln!("Locked. Private setup file: {setup}");
        }
        Ok(Arc::new(Mutex::new(Self {
            db,
            setup,
            origin,
            owner,
            manage: host == "127.0.0.1" && env("PODLIST_MANAGE_TAILSCALE").as_deref() == Some("1"),
            target: format!("http://127.0.0.1:{port}"),
            failures: vec![],
            panels: HashMap::new(),
            streams: HashMap::new(),
        })))
    }
    fn auth(&self, token: &str) -> Result<Value> {
        if token.is_empty() {
            return Ok(Value::Null);
        }
        let d = self
            .db
            .query_row(
                "SELECT id,name,admin,seen FROM device WHERE token=?",
                [digest(token)],
                device,
            )
            .optional()?
            .unwrap_or_default();
        if d["seen"].as_i64().is_some_and(|t| t < now_ms() - 60000) {
            self.db.execute(
                "UPDATE device SET seen=? WHERE id=?",
                params![now_ms(), text(&d["id"])],
            )?;
        }
        Ok(d)
    }
    fn revoke(&mut self, id: &str) {
        if let Some(t) = self.streams.remove(id) {
            t.cancel()
        }
        self.panels.retain(|_, p| p.id != id);
        playing::revoked(Some(id));
    }
    fn action(&mut self, b: Value, c: &Context) -> Result<Response> {
        let now = now_ms();
        self.panels.retain(|_, p| p.expires > now);
        let panel = self.panels.get(&c.token).filter(|p| p.origin == c.origin);
        let d = if let Some(p) = panel {
            self.db
                .query_row(
                    "SELECT id,name,admin,seen FROM device WHERE id=?",
                    [&p.id],
                    device,
                )
                .optional()?
                .unwrap_or_default()
        } else {
            self.auth(&c.token)?
        };
        let actor = text(&d["id"]);
        let admin = d["admin"] == 1;
        let owner = c.local
            && self.origin.as_ref() == Some(&c.origin)
            && self
                .owner
                .as_ref()
                .is_some_and(|v| Some(v) == c.login.as_ref());
        let action = text(&b["action"]);
        let id = text(&b["id"]);
        let name: String = text(&b["name"]).trim().chars().take(64).collect();
        let server_id = get(&self.db, "id")?;
        let claimed = claimed(&self.db)?;
        self.db
            .execute("DELETE FROM invitation WHERE expires<=?", [now])?;
        if action == "status" {
            let name = get(&self.db, "name")?;
            let mut out = json!({"serverId":server_id,"name":if name.is_empty(){"PodList"}else{&name},"claimed":claimed,"canClaim":!claimed&&owner,"device":d});
            if admin {
                out["devices"] = Value::Array(
                    self.db
                        .prepare("SELECT id,name,admin,seen FROM device ORDER BY seen DESC")?
                        .query_map([], device)?
                        .collect::<rusqlite::Result<_>>()?,
                );
                out["invitations"] = Value::Array(
                    self.db
                        .prepare("SELECT id,admin,expires,issuer FROM invitation ORDER BY expires")?
                        .query_map([], |r| {
                            Ok(json!({
                                "id": r.get::<_,String>(0)?,
                                "admin": r.get::<_,i64>(1)?,
                                "expires": r.get::<_,i64>(2)?,
                                "issuer": r.get::<_,String>(3)?
                            }))
                        })?
                        .collect::<rusqlite::Result<_>>()?,
                );
                out["sharing"] = self.sharing();
            }
            return Ok(reply(out));
        }
        if matches!(action, "claim" | "pair" | "recover") {
            let claim = action == "claim";
            let recover = action == "recover";
            if claim && (!owner || !c.has_origin || !c.same_origin) {
                return Err(error(403, "Use the setup code on the server."));
            }
            if recover && b["confirm"] != true {
                return Err(error(400, "Confirm recovery first."));
            }
            if !text(&b["serverId"]).is_empty() && b["serverId"] != server_id {
                return Err(error(409, "This link is for a different server."));
            }
            if !d.is_null() && !recover {
                return Err(error(409, "Already paired. Use another device."));
            }
            if !claim {
                self.failures.retain(|t| *t > now - 60000);
                if self.failures.len() >= 12 {
                    return Err(error(429, "Too many attempts. Wait one minute and retry."));
                }
                self.failures.push(now);
            }
            let hash = digest(
                &text(&b["code"])
                    .trim()
                    .replace([' ', '-'], "")
                    .to_uppercase(),
            );
            let bad = || error(403, "The code is incorrect, expired or already used.");
            let tx = self
                .db
                .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            let mut role = 1i64;
            if recover {
                if hash != get(&tx, "recovery")? {
                    return Err(bad());
                }
                tx.execute_batch("DELETE FROM device;DELETE FROM config WHERE id='recovery';")?;
            } else if !claimed {
                if !claim && hash != get(&tx, "setup")? {
                    return Err(bad());
                }
                tx.execute("DELETE FROM config WHERE id='setup'", [])?;
            } else {
                if claim {
                    return Err(bad());
                }
                role = tx
                    .query_row(
                        "DELETE FROM invitation WHERE code=? AND expires>? AND origin=? AND issuer IN(SELECT id
            FROM device WHERE admin=1) RETURNING admin",
                        params![hash, now, c.origin],
                        |r| r.get(0),
                    )
                    .optional()?
                    .ok_or_else(bad)?;
            }
            let token = secret()?;
            let id = Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO device VALUES(?,?,?,?,?)",
                params![
                    id,
                    digest(&token),
                    if name.is_empty() { "Device" } else { &name },
                    role,
                    now
                ],
            )?;
            tx.commit()?;
            if !claim {
                self.failures.pop();
            }
            if recover {
                self.panels.clear();
                for (_, t) in self.streams.drain() {
                    t.cancel()
                }
                playing::revoked(None);
            }
            if !claimed {
                let _ = fs::remove_file(&self.setup);
            }
            if b["native"] == true && !c.has_origin {
                return Ok(reply(json!({"token":token,"id":id,"serverId":server_id})));
            }
            return Ok(c.cookie(&token));
        }
        if d.is_null() {
            return Err(error(401, "Pair this device to continue."));
        }
        if action != "logout" && !admin {
            return Err(error(403, "Administrator access required."));
        }
        let role = b["admin"] == true;
        match action {
            "panel" if c.bearer && panel.is_none() => {
                if self.panels.len() >= 128 {
                    return Err(error(429, "Too many management windows."));
                }
                let ticket = secret()?;
                self.panels.insert(
                    ticket.clone(),
                    Panel {
                        id: actor.into(),
                        origin: c.origin.clone(),
                        expires: now + 600000,
                    },
                );
                return Ok(reply(json!({"ticket":ticket})));
            }
            "invite" => {
                if self
                    .db
                    .query_row("SELECT count(*) FROM invitation", [], |r| {
                        r.get::<_, i64>(0)
                    })?
                    >= 20
                {
                    return Err(error(429, "Cancel an unused link first."));
                }
                let target = self.origin.as_ref().unwrap_or(&c.origin);
                let raw = code()?;
                let id = Uuid::new_v4().to_string();
                let expires = now + 300000;
                let link = format!("{target}/devices#pair={}&server={server_id}", grouped(&raw));
                let svg = qrcode::QrCode::new(&link)
                    .map_err(internal)?
                    .render::<qrcode::render::svg::Color>()
                    .module_dimensions(6, 6)
                    .build();
                let qr = format!("data:image/svg+xml;base64,{}", STANDARD.encode(svg));
                self.db.execute(
                    "INSERT INTO invitation VALUES(?,?,?,?,?,?)",
                    params![id, digest(&raw), role, actor, expires, target],
                )?;
                return Ok(reply(
                    json!({"code":grouped(&raw),"id":id,"expires":expires,"link":link,"qr":qr}),
                ));
            }
            "role" if role => {
                self.db
                    .execute("UPDATE device SET admin=1 WHERE id=?", [id])?;
            }
            "revoke" | "role" | "logout" => {
                let id = if action == "logout" { actor } else { id };
                let tx = self.db.transaction()?;
                if tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM device WHERE admin=1 AND id=?1) AND NOT EXISTS(SELECT 1
            FROM device WHERE admin=1 AND id<>?1)",
                    [id],
                    |r| r.get::<_, bool>(0),
                )? {
                    return Err(error(409, "Add another administrator before removing the last one."));
                }
                if action == "role" {
                    tx.execute("UPDATE device SET admin=0 WHERE id=?", [id])?;
                    tx.execute("DELETE FROM invitation WHERE issuer=?", [id])?;
                } else {
                    tx.execute("DELETE FROM device WHERE id=?", [id])?;
                }
                tx.commit()?;
                if action != "role" {
                    self.revoke(id);
                }
                if action == "logout" {
                    return Ok(c.cookie(""));
                }
            }
            "cancel" => {
                self.db.execute("DELETE FROM invitation WHERE id=?", [id])?;
            }
            "rename" => {
                if name.is_empty() {
                    return Err(error(400, "Enter a server name."));
                }
                put(&self.db, "name", &name)?;
            }
            "recovery" => {
                let raw = format!("{}{}{}", code()?, code()?, code()?);
                put(&self.db, "recovery", &digest(&raw))?;
                return Ok(reply(json!({"code":grouped(&raw)})));
            }
            "sharing" => {
                let enabled = b["enable"] == true;
                let status = self.sharing();
                if status["canChange"] != true
                    || status["state"] != if enabled { "Off" } else { "Tailnet only" }
                {
                    return Err(error(409, "Check the server's Tailscale configuration."));
                }
                let args = if enabled {
                    ["serve", "--bg", "--https=443", &self.target]
                } else {
                    ["serve", "--https=443", "--set-path=/", "off"]
                };
                tailscale(&args).ok_or(error(
                    503,
                    "Tailscale did not accept this change. Check operator access.",
                ))?;
            }
            _ => return Err(error(400, "Unknown request.")),
        }
        Ok(reply(json!({"ok":true})))
    }
    fn sharing(&self) -> Value {
        let status =
            |state: &str, change: bool| json!({"state":state,"canChange":change&&self.manage});
        let unknown = status("Unavailable", false);
        let Some(url) = self.origin.as_ref().filter(|u| u.ends_with(".ts.net")) else {
            return unknown;
        };
        let host = &url[8..];
        let key = format!("{host}:443");
        let Some(config) = tailscale(&["serve", "status", "--json"])
            .and_then(|v| serde_json::from_slice::<Value>(&v).ok())
        else {
            return unknown;
        };
        if config["AllowFunnel"][&key] == true {
            return status("Public Funnel enabled. Check Tailscale.", false);
        }
        let mapping = &config["Web"][&key]["Handlers"]["/"];
        if mapping["Proxy"] == self.target {
            return status("Tailnet only", true);
        }
        if !mapping.is_null() || !config["TCP"]["443"].is_null() {
            return status("HTTPS port already in use", false);
        }
        let Some(me) =
            tailscale(&["status", "--json"]).and_then(|v| serde_json::from_slice::<Value>(&v).ok())
        else {
            return unknown;
        };
        status(
            "Off",
            text(&me["Self"]["DNSName"]).trim_end_matches('.') == host,
        )
    }
}
fn tailscale(args: &[&str]) -> Option<Vec<u8>> {
    tokio::runtime::Handle::current().block_on(async {
        let out = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            tokio::process::Command::new("tailscale")
                .args(args)
                .kill_on_drop(true)
                .output(),
        )
        .await
        .ok()?
        .ok()?;
        (out.status.success() && out.stdout.len() <= 1048576).then_some(out.stdout)
    })
}
struct Context {
    origin: String,
    token: String,
    bearer: bool,
    has_origin: bool,
    same_origin: bool,
    local: bool,
    direct: bool,
    login: Option<String>,
}
impl Context {
    fn cookie(&self, token: &str) -> Response {
        let mut r = reply(json!({"ok":true}));
        let cookie = format!(
            "{}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}{}",
            if self.direct {
                "podlist-local"
            } else {
                "__Host-podlist"
            },
            if token.is_empty() { 0 } else { 31536000 },
            if self.direct { "" } else { "; Secure" }
        );
        r.headers_mut()
            .insert(header::SET_COOKIE, cookie.parse().unwrap());
        r
    }
}
fn page(path: &str) -> Option<Response> {
    let (mime, data) = match path {
        "/devices" => ("text/html", include_str!("../../server/devices/index.html")),
        "/devices.js" => (
            "text/javascript",
            include_str!("../../server/devices/devices.js"),
        ),
        "/devices.css" => ("text/css", include_str!("../../server/devices/devices.css")),
        _ => return None,
    };
    Some(private(
        (
            [(header::CONTENT_TYPE, format!("{mime}; charset=utf-8"))],
            data,
        )
            .into_response(),
    ))
}
pub async fn check(
    State(gate): State<Gate>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    mut req: Request,
    next: Next,
) -> Response {
    let h = req.headers();
    let path = req.uri().path();
    let method = req.method().as_str();
    let host = header(h, "host");
    let name = host
        .rsplit_once(':')
        .filter(|(_, port)| !port.is_empty() && port.bytes().all(|x| x.is_ascii_digit()))
        .map_or(host, |(name, _)| name);
    if name.is_empty()
        || (name != "[::1]"
            && !name
                .bytes()
                .all(|x| x.is_ascii_alphanumeric() || b".-".contains(&x)))
    {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let local =
        peer.ip().is_loopback() && matches!(peer.ip().to_string().as_str(), "127.0.0.1" | "::1");
    let direct = local && matches!(name, "127.0.0.1" | "localhost" | "[::1]");
    let origin = format!("{}://{host}", if direct { "http" } else { "https" });
    if !direct && env("PODLIST_ORIGIN").is_some_and(|v| v != origin) {
        return StatusCode::MISDIRECTED_REQUEST.into_response();
    }
    if method == "GET"
        && let Some(r) = page(path)
    {
        return r;
    }
    let auth = header(h, "authorization");
    let bearer = auth.strip_prefix("Bearer ").unwrap_or_default();
    let key = if direct {
        "podlist-local="
    } else {
        "__Host-podlist="
    };
    let cookie = header(h, "cookie")
        .split(';')
        .find_map(|p| p.trim().strip_prefix(key))
        .unwrap_or_default();
    let c = Context {
        token: if auth.is_empty() { cookie } else { bearer }.into(),
        bearer: !bearer.is_empty(),
        local,
        direct,
        has_origin: h.contains_key("origin"),
        same_origin: header(h, "origin") == origin,
        origin,
        login: h
            .get("tailscale-user-login")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned),
    };
    let health = method == "GET" && path == "/api/health";
    let write = !matches!(method, "GET" | "HEAD");
    if !health
        && !c.bearer
        && ((c.has_origin && !c.same_origin)
            || (write
                && ((h.contains_key("sec-fetch-site")
                    && header(h, "sec-fetch-site") != "same-origin")
                    || (!cookie.is_empty() && !c.has_origin))))
    {
        return deny(error(403, "Use the server's own address."));
    }
    if method == "POST" && path == "/api/access" {
        if !header(h, "content-type")
            .split(';')
            .next()
            .unwrap_or("")
            .eq_ignore_ascii_case("application/json")
        {
            return deny(error(415, "JSON required."));
        }
        let Some(body) = axum::body::to_bytes(req.into_body(), 4096)
            .await
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .filter(Value::is_object)
        else {
            return deny(error(400, "Invalid request."));
        };
        return private(
            tokio::task::spawn_blocking(move || gate.lock().map_err(internal)?.action(body, &c))
                .await
                .map_err(internal)
                .and_then(|r| r)
                .unwrap_or_else(deny),
        );
    }
    let redirect = method == "GET"
        && !path.starts_with("/api/")
        && !h.contains_key("upgrade")
        && header(h, "accept").contains("text/html");
    let active =
        tokio::task::spawn_blocking(move || -> Result<Option<(Paired, CancellationToken)>> {
            let mut g = gate.lock().map_err(internal)?;
            let d = g.auth(&c.token)?;
            Ok(d["id"].as_str().map(|id| {
                let cancel = g.streams.entry(id.into()).or_default().clone();
                (Paired(id.into()), cancel)
            }))
        })
        .await;
    let Ok(Ok(active)) = active else {
        return deny(internal("access unavailable"));
    };
    if health {
        let mut r = next.run(req).await;
        r.headers_mut().insert(
            "x-podlist-pairing",
            if active.is_some() {
                "paired"
            } else {
                "required"
            }
            .parse()
            .unwrap(),
        );
        r.headers_mut()
            .insert("cache-control", "no-store".parse().unwrap());
        return r;
    }
    let Some((paired, cancel)) = active else {
        if redirect {
            return private(axum::response::Redirect::to("/devices").into_response());
        }
        return deny(error(401, "Pair this device at /devices."));
    };
    let api = path.starts_with("/api/");
    req.extensions_mut().insert(paired);
    req.extensions_mut().insert(cancel);
    let mut r = next.run(req).await;
    if api {
        r.headers_mut()
            .insert("cache-control", "private, no-store".parse().unwrap());
    }
    r
}
