//! The Devices window for the connected server: list Devices and unused pairing
//! links, create and cancel links, change roles, revoke, rename the server,
//! recovery codes and Tailscale sharing (web `/devices`, Electron **Devices…**).
//!
//! Electron opens the server's page in a browser with a ten-minute management
//! ticket. Here every request goes to `POST /api/access` through
//! [`HttpTransport`], which attaches this computer's stored Bearer credential
//! for the server's own origin only, so no token or ticket reaches the shell, a
//! browser or a URL. Server error text is not shown; statuses map to fixed
//! messages.

use super::{Command, InternalMsg, SessionActor};
use crate::session::{DeviceInvitation, DeviceInvite, DeviceRow, DevicesSnapshot, Event};
use crate::sync::{HttpTransport, SyncError, SyncTransport};
use base64::prelude::*;
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};
use std::io::Cursor;
use std::thread;

/// Largest QR data URL accepted from the server.
const MAX_QR_BYTES: usize = 512 * 1024;

#[derive(Default)]
pub(super) struct DevicesView {
    snapshot: DevicesSnapshot,
    generation: u64,
}

/// The server's `status` answer.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Status {
    server_id: String,
    name: String,
    device: Option<RawDevice>,
    devices: Vec<RawDevice>,
    invitations: Vec<RawInvitation>,
    sharing: Option<Sharing>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawDevice {
    id: String,
    name: String,
    #[serde(deserialize_with = "flag")]
    admin: bool,
    #[serde(deserialize_with = "millis")]
    seen: i64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawInvitation {
    id: String,
    #[serde(deserialize_with = "flag")]
    admin: bool,
    #[serde(deserialize_with = "millis")]
    expires: i64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Sharing {
    state: String,
    can_change: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawInvite {
    id: String,
    code: String,
    link: String,
    #[serde(deserialize_with = "millis")]
    expires: i64,
    qr: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawRecovery {
    code: String,
}

/// SQLite sends 0/1 for booleans.
fn flag<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Bool(b) => b,
        Value::Number(n) => n.as_f64().is_some_and(|v| v != 0.0),
        _ => false,
    })
}

fn millis<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Number(n) => n.as_f64().unwrap_or(0.0) as i64,
        _ => 0,
    })
}

/// What a finished request changes in the window.
enum Outcome {
    Status(Status),
    Invite(DeviceInvite, Result<Status, SyncError>),
    Recovery(String, Result<Status, SyncError>),
    LoggedOut,
}

fn row(d: RawDevice, current: &str) -> DeviceRow {
    DeviceRow {
        current: d.id == current,
        id: d.id,
        name: d.name,
        admin: d.admin,
        seen: d.seen,
    }
}

/// Fixed wording for a failed request; the server's own text is never shown.
pub(super) fn message(action: &str, error: &SyncError) -> String {
    match error {
        SyncError::Unauthorized => {
            "This computer is no longer paired with the server. Pair it again from Settings.".into()
        }
        SyncError::HttpStatus(403) => "Use an administrator device to manage Devices.".into(),
        SyncError::HttpStatus(409) if matches!(action, "revoke" | "role") => {
            "Add another administrator before removing the last one.".into()
        }
        SyncError::HttpStatus(429) if action == "invite" => {
            "Too many unused pairing links. Cancel one first.".into()
        }
        SyncError::HttpStatus(429) => "Too many requests. Wait a minute and try again.".into(),
        SyncError::HttpStatus(400) => "The server did not accept this change.".into(),
        SyncError::Network(_) => {
            "Cannot reach the server. Check the connection and try again.".into()
        }
        _ => "Could not update Devices. Try again.".into(),
    }
}

/// Decode the server's QR data URL (GIF) and re-encode it as PNG for GPUI.
pub(super) fn qr_png(data_url: &str) -> String {
    if data_url.len() > MAX_QR_BYTES {
        return String::new();
    }
    let Some((head, data)) = data_url.split_once(',') else {
        return String::new();
    };
    if !head.starts_with("data:image/") || !head.ends_with(";base64") {
        return String::new();
    }
    let Ok(bytes) = BASE64_STANDARD.decode(data.trim()) else {
        return String::new();
    };
    let Ok(img) = image::load_from_memory(&bytes) else {
        return String::new();
    };
    let mut out = Vec::new();
    if img
        .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
        .is_err()
    {
        return String::new();
    }
    BASE64_STANDARD.encode(out)
}

fn post(transport: &HttpTransport, body: &Value) -> Result<String, SyncError> {
    transport.request("POST", "/api/access", Some(&body.to_string()))
}

fn status(transport: &HttpTransport) -> Result<Status, SyncError> {
    let text = post(transport, &json!({ "action": "status" }))?;
    serde_json::from_str(&text).map_err(SyncError::Json)
}

impl SessionActor {
    pub(super) fn handle_devices(&mut self, sub: &str, value: &str, number: f64) {
        match sub {
            "open" => {
                self.devices.snapshot.open = true;
                self.devices.snapshot.error.clear();
                self.devices_request("status", json!({}));
            }
            "close" => self.reset_devices(),
            "refresh" if self.devices.snapshot.open && !self.devices.snapshot.busy => {
                self.devices_request("status", json!({}));
            }
            "invite" => self.devices_request("invite", json!({ "admin": number > 0.5 })),
            "cancel" if !value.is_empty() => {
                self.devices_request("cancel", json!({ "id": value }));
            }
            "revoke" if !value.is_empty() => {
                let current = self.devices.snapshot.device.as_ref().map(|d| d.id.as_str());
                if current == Some(value) {
                    self.devices_request("logout", json!({}));
                } else {
                    self.devices_request("revoke", json!({ "id": value }));
                }
            }
            "role" if !value.is_empty() => {
                self.devices_request("role", json!({ "id": value, "admin": number > 0.5 }));
            }
            "rename" => {
                let name = value.trim();
                if name.is_empty() {
                    self.devices.snapshot.error = "Enter a server name.".into();
                    self.emit_devices();
                } else {
                    self.devices_request("rename", json!({ "name": name }));
                }
            }
            "recovery" => self.devices_request("recovery", json!({})),
            "sharing" => self.devices_request("sharing", json!({ "enable": number > 0.5 })),
            "logout" => self.devices_request("logout", json!({})),
            _ => {}
        }
    }

    pub(super) fn reset_devices(&mut self) {
        let was_open = self.devices.snapshot.open;
        // Invalidate replies even if the window reopens on the same server.
        self.devices.generation = self.devices.generation.wrapping_add(1);
        self.devices.snapshot = DevicesSnapshot::default();
        if was_open {
            self.emit_devices();
        }
    }

    fn emit_devices(&self) {
        let _ = self
            .events
            .try_send(Event::Devices(self.devices.snapshot.clone()));
    }

    /// Send one `/api/access` request off the actor thread, then read the status again.
    fn devices_request(&mut self, action: &'static str, fields: Value) {
        let Some(address) = self.server.clone() else {
            self.devices.snapshot.open = true;
            self.devices.snapshot.error = "Connect to a PodList server to manage Devices.".into();
            self.emit_devices();
            return;
        };
        if self.devices.snapshot.busy {
            return;
        }
        self.devices.snapshot.busy = true;
        self.devices.snapshot.error.clear();
        self.devices.snapshot.origin = address.origin().to_owned();
        self.emit_devices();

        let transport = HttpTransport::new(address, self.access.clone());
        let mut body = fields;
        if let Some(map) = body.as_object_mut() {
            map.insert("action".into(), json!(action));
        }
        let generation = self.devices.generation;
        self.spawn_task(
            "podlist-devices",
            move || -> Result<Outcome, SyncError> {
                if action == "status" {
                    return status(&transport).map(Outcome::Status);
                }
                let text = post(&transport, &body)?;
                match action {
                    "logout" => Ok(Outcome::LoggedOut),
                    "invite" => {
                        let invite: RawInvite = serde_json::from_str(&text)?;
                        let link = DeviceInvite {
                            qr_png: qr_png(&invite.qr),
                            id: invite.id,
                            code: invite.code,
                            link: invite.link,
                            admin: body["admin"] == true,
                            expires: invite.expires,
                        };
                        Ok(Outcome::Invite(link, status(&transport)))
                    }
                    "recovery" => {
                        let recovery: RawRecovery = serde_json::from_str(&text)?;
                        Ok(Outcome::Recovery(recovery.code, status(&transport)))
                    }
                    _ => status(&transport).map(Outcome::Status),
                }
            },
            move |actor, result| actor.devices_done(generation, action, result),
        );
    }

    fn devices_done(&mut self, generation: u64, action: &str, result: Result<Outcome, SyncError>) {
        // Removing this computer takes effect even after the window closes.
        if generation != self.devices.generation && !matches!(result, Ok(Outcome::LoggedOut)) {
            return;
        }
        let view = &mut self.devices.snapshot;
        view.busy = false;
        let status = match result {
            Err(error) => {
                view.error = message(action, &error);
                self.emit_devices();
                return;
            }
            Ok(Outcome::LoggedOut) => {
                self.handle_command(Command::new("disconnect", "", "", 0.));
                self.emit_notice("This computer was removed from the server.".into());
                return;
            }
            Ok(Outcome::Invite(invite, status)) => {
                view.invite = Some(invite);
                status
            }
            Ok(Outcome::Recovery(code, status)) => {
                view.recovery_code = code;
                status
            }
            Ok(Outcome::Status(status)) => Ok(status),
        };
        match status {
            Ok(status) => self.apply_devices_status(status),
            Err(_) => view.error = "Code created, but the Devices list could not refresh.".into(),
        }
        self.emit_devices();
    }

    fn apply_devices_status(&mut self, status: Status) {
        let view = &mut self.devices.snapshot;
        let current = status
            .device
            .as_ref()
            .map(|d| d.id.clone())
            .unwrap_or_default();
        view.server_id = status.server_id;
        view.server_name = status.name;
        view.device = status.device.map(|d| row(d, &current));
        view.devices = status
            .devices
            .into_iter()
            .map(|d| row(d, &current))
            .collect();
        view.invitations = status
            .invitations
            .into_iter()
            .map(|i| DeviceInvitation {
                id: i.id,
                admin: i.admin,
                expires: i.expires,
            })
            .collect();
        // A link that was used, cancelled or expired leaves the list.
        if let Some(invite) = view.invite.as_mut() {
            match view.invitations.iter().find(|i| i.id == invite.id) {
                Some(found) => invite.admin = found.admin,
                None => view.invite = None,
            }
        }
        let sharing = status.sharing.unwrap_or_default();
        view.sharing = sharing.state;
        view.sharing_can_change = sharing.can_change;
        if view.device.is_none() {
            view.error =
                "This computer is no longer paired with the server. Pair it again from Settings."
                    .into();
            view.recovery_code.clear();
            view.invite = None;
        } else if !view.device.as_ref().is_some_and(|d| d.admin) {
            view.error = "Use an administrator device to manage Devices.".into();
        }
    }

    /// Run `work` on a named thread and `done` with its result back on the actor,
    /// unless the Library changed meanwhile.
    pub(super) fn spawn_task<T: Send + 'static>(
        &self,
        name: &str,
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&mut SessionActor, T) + Send + 'static,
    ) {
        let msg_tx = self.msg_tx.clone();
        let epoch = self.profile_epoch;
        let _ = thread::Builder::new().name(name.into()).spawn(move || {
            let result = work();
            let _ = msg_tx.try_send(InternalMsg::Task {
                profile_epoch: epoch,
                run: Box::new(move |actor| done(actor, result)),
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopening_ignores_old_codes_but_honors_a_completed_logout() {
        let dir = std::env::temp_dir().join(format!("devices-{}", uuid::Uuid::new_v4()));
        let config = crate::session::SessionConfig {
            data_dir: Some(dir.clone()),
            muted: true,
            use_memory_secrets: true,
            ..Default::default()
        };
        let (events, received) = async_channel::unbounded();
        let mut actor = SessionActor::new(
            config,
            async_channel::unbounded().0,
            events,
            async_channel::bounded(1).0,
            None,
        );
        actor.devices.snapshot.open = true;
        actor.devices.snapshot.busy = true;
        let old = actor.devices.generation;
        actor.handle_devices("close", "", 0.);
        assert!(matches!(received.try_recv(), Ok(Event::Devices(d)) if !d.open));

        actor.devices.snapshot.open = true;
        actor.devices.snapshot.busy = true;
        actor.devices_done(
            old,
            "recovery",
            Ok(Outcome::Recovery(
                "private".into(),
                Err(SyncError::HttpStatus(503)),
            )),
        );
        assert!(actor.devices.snapshot.recovery_code.is_empty());
        assert!(actor.devices.snapshot.busy);
        assert!(received.is_empty());

        let epoch = actor.profile_epoch;
        actor.devices_done(old, "logout", Ok(Outcome::LoggedOut));
        assert_ne!(actor.profile_epoch, epoch);
        assert!(!actor.devices.snapshot.open);
        actor.handle_quit();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn status_accepts_sqlite_flags_and_missing_admin_fields() {
        let full: Status = serde_json::from_str(
            r#"{"serverId":"7f0c","name":"Home","claimed":true,"canClaim":false,
                "device":{"id":"d1","name":"Mac","admin":1,"seen":1766000000000},
                "devices":[{"id":"d1","name":"Mac","admin":1,"seen":1766000000000},
                           {"id":"d2","name":"Phone","admin":0,"seen":1765000000000.0}],
                "invitations":[{"id":"i1","admin":0,"expires":1766000300000,"issuer":"d1"}],
                "sharing":{"state":"Off","canChange":true}}"#,
        )
        .unwrap_or_default();
        assert_eq!(full.devices.len(), 2);
        assert!(full.devices[0].admin && !full.devices[1].admin);
        assert_eq!(full.devices[1].seen, 1_765_000_000_000);
        assert_eq!(full.invitations[0].expires, 1_766_000_300_000);
        assert!(full.sharing.as_ref().is_some_and(|s| s.can_change));

        let standard: Status =
            serde_json::from_str(r#"{"serverId":"7f0c","name":"Home","device":{"id":"d2","name":"Phone","admin":false,"seen":1}}"#)
                .unwrap_or_default();
        assert!(standard.devices.is_empty() && standard.sharing.is_none());
    }

    #[test]
    fn errors_use_fixed_wording() {
        assert!(message("revoke", &SyncError::HttpStatus(409)).contains("another administrator"));
        assert!(message("invite", &SyncError::HttpStatus(429)).contains("Cancel one"));
        assert!(message("status", &SyncError::Unauthorized).contains("no longer paired"));
        assert!(
            message("rename", &SyncError::Network("secret-token".into()))
                .starts_with("Cannot reach")
        );
        assert!(!message("rename", &SyncError::Network("secret-token".into())).contains("secret"));
    }

    #[test]
    fn qr_data_urls_become_png() {
        // A 1×1 GIF, the format the server's QR generator returns.
        let url = "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";
        let png = BASE64_STANDARD.decode(qr_png(url)).unwrap_or_default();
        assert!(png.starts_with(b"\x89PNG"));
        assert!(qr_png("javascript:alert(1)").is_empty());
        assert!(qr_png("data:text/html;base64,PGI+").is_empty());
    }
}
