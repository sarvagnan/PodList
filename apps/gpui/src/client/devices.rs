//! The Devices window and Bring Over, matching Electron's **Devices…** (the
//! server's `/devices` page) and the web desktop `DesktopBringOver` dialog and
//! Settings rows. All state comes from `podlist-core` `Devices` and `BringOver`
//! events; the shell never holds a server credential. A created pairing link
//! and a recovery code live only in the open window.

use super::Client;
use super::editors::Confirm;
use super::session::send;
use gpui::{prelude::*, *};
use podlist_core::session::{BringOverSnapshot, DeviceRow, DevicesSnapshot, Event};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

actions!(podlist, [ManageDevices]);

/// The web page refreshes its list every 15 seconds while open.
const REFRESH_SECONDS: u64 = 15;

#[derive(Default)]
pub struct ConnectionState {
    pub devices: DevicesSnapshot,
    pub bring_over: BringOverSnapshot,
    /// Role for the next pairing link.
    pub invite_admin: bool,
    /// QR image for the shown link, by link id.
    qr: Option<(String, Arc<Image>)>,
    /// The one-second tick for the link's countdown and the periodic refresh runs.
    ticking: bool,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn computer() -> &'static str {
    if cfg!(target_os = "macos") {
        "Mac"
    } else if cfg!(target_os = "windows") {
        "PC"
    } else {
        "Computer"
    }
}

/// "Seen 5 minutes ago", as plain words for the list and screen readers.
pub fn seen(ms: i64, now: i64) -> String {
    let minutes = (now - ms).max(0) / 60_000;
    match minutes {
        0 => "Seen just now".into(),
        1 => "Seen 1 minute ago".into(),
        2..=59 => format!("Seen {minutes} minutes ago"),
        60..=119 => "Seen 1 hour ago".into(),
        120..=1439 => format!("Seen {} hours ago", minutes / 60),
        1440..=2879 => "Seen yesterday".into(),
        _ => format!("Seen {} days ago", minutes / 1440),
    }
}

/// "One use · Expires in 4:59", or `None` once the link has expired.
pub fn expiry(expires: i64, now: i64) -> Option<String> {
    let left = (expires - now + 999) / 1000;
    (left > 0).then(|| format!("One use · Expires in {}:{:02}", left / 60, left % 60))
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Listening time like the web's `formatTime`: "1:02:03" or "12:34".
pub fn listening(seconds: f64) -> String {
    let total = seconds.max(0.).round() as u64;
    let (h, m, s) = (total / 3600, total / 60 % 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// The preview's rows, in the web dialog's order.
pub fn preview_rows(b: &BringOverSnapshot) -> Vec<(&'static str, String)> {
    let c = &b.preview;
    vec![
        (
            "Subscriptions",
            format!(
                "{} added · {} merged",
                c.added_subscriptions, c.merged_subscriptions
            ),
        ),
        (
            "Episodes",
            format!("{} added · {} matched", c.added_episodes, c.merged_episodes),
        ),
        (
            "Playlists",
            format!("{} added · Default merged", c.playlists),
        ),
        (
            "Entries and Positions",
            format!(
                "{} · {}",
                count(c.entries, "Entry", "Entries"),
                count(c.positions, "Position", "Positions")
            ),
        ),
        (
            "Played and Starred",
            format!("{} Played · {} Starred", c.played, c.starred),
        ),
        ("Listening Log", listening(c.listening_seconds)),
        (
            "Views and Downloads",
            format!(
                "{} · {}",
                count(c.views, "View", "Views"),
                count(c.downloads, "Download", "Downloads")
            ),
        ),
    ]
}

/// The Settings line for a transfer in progress or finished.
pub fn progress_line(b: &BringOverSnapshot) -> Option<String> {
    match b.status.as_str() {
        "pending" => Some(format!(
            "Bringing over: {} of {} feeds transferred, {} of {} downloads copied. Progress is saved.",
            b.feeds, b.feed_total, b.downloads, b.download_total
        )),
        "complete" => {
            Some("Library brought over. The original Library is retained on this computer.".into())
        }
        _ => None,
    }
}

impl Client {
    /// Take a `Devices` or `BringOver` event.
    pub(super) fn connection_event(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Devices(snapshot) => {
                let opening = snapshot.open && !self.connection.devices.open;
                match &snapshot.invite {
                    Some(invite)
                        if self.connection.qr.as_ref().map(|q| &q.0) != Some(&invite.id) =>
                    {
                        use base64::prelude::*;
                        self.connection.qr = BASE64_STANDARD
                            .decode(&invite.qr_png)
                            .ok()
                            .filter(|b| !b.is_empty())
                            .map(|b| {
                                (
                                    invite.id.clone(),
                                    Arc::new(Image::from_bytes(ImageFormat::Png, b)),
                                )
                            });
                    }
                    Some(_) => {}
                    None => self.connection.qr = None,
                }
                if !snapshot.open && self.editing == Some("server-name") {
                    self.editing = None;
                }
                self.connection.devices = snapshot;
                if opening {
                    self.fields.remove("server-name");
                    self.start_devices_tick(cx);
                }
            }
            Event::BringOver(snapshot) => {
                let was = self.connection.bring_over.status.clone();
                if snapshot.status == "error" && was != "error" && !snapshot.error.is_empty() {
                    self.message = format!(
                        "Bring Over stopped: {} Retry from Settings.",
                        snapshot.error
                    );
                }
                self.connection.bring_over = snapshot;
            }
            _ => {}
        }
    }

    fn start_devices_tick(&mut self, cx: &mut Context<Self>) {
        if self.connection.ticking {
            return;
        }
        self.connection.ticking = true;
        cx.spawn(async move |this, cx| {
            let mut ticks = 0u64;
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                ticks += 1;
                let open = this
                    .update(cx, |c, cx| {
                        if !c.connection.devices.open {
                            c.connection.ticking = false;
                            return false;
                        }
                        if ticks.is_multiple_of(REFRESH_SECONDS) {
                            send("devices", "refresh", "", 0.);
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !open {
                    break;
                }
            }
        })
        .detach();
    }

    /// The Devices window or the Bring Over preview has the keyboard.
    pub(super) fn connection_modal(&self) -> bool {
        self.connection.devices.open || self.connection.bring_over.open
    }

    /// Keys for the Devices window and the preview. Returns true when consumed.
    pub(super) fn connection_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.connection_modal() {
            return false;
        }
        let key = event.keystroke.key.as_str();
        if self.editing == Some("server-name") {
            if key == "enter" {
                self.rename_server(window, cx);
                return true;
            }
            return false;
        }
        match key {
            "escape" => {
                if self.connection.bring_over.open {
                    send("bringOver", "decline", "", 0.);
                    self.connection.bring_over.open = false;
                } else {
                    self.close_devices();
                }
                self.focus.focus(window, cx);
                cx.notify();
                true
            }
            "tab" => false,
            _ => true,
        }
    }

    fn close_devices(&mut self) {
        send("devices", "close", "", 0.);
        self.connection.devices.open = false;
        self.connection.qr = None;
        self.fields.remove("server-name");
        if self.editing == Some("server-name") {
            self.editing = None;
        }
    }

    fn rename_server(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.field_value("server-name");
        if !name.is_empty() && name != self.connection.devices.server_name {
            send("devices", "rename", &name, 0.);
        }
        self.editing = None;
        self.fields.remove("server-name");
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// The Devices window or the Bring Over preview, drawn over the Library.
    pub(super) fn connection_overlay(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        if self.connection.bring_over.open && self.connection.bring_over.status == "offer" {
            return Some(self.render_bring_over(cx));
        }
        if self.connection.devices.open {
            return Some(self.render_devices(cx));
        }
        None
    }

    fn dialog(
        &self,
        id: &'static str,
        title: SharedString,
        width: f32,
        body: Div,
    ) -> Stateful<Div> {
        let p = self.colors;
        div()
            .id(SharedString::from(format!("{id}-backdrop")))
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x00000078))
            .child(
                div()
                    .id(id)
                    .role(Role::Dialog)
                    .aria_label(title.clone())
                    .flex()
                    .flex_col()
                    .w(px(width))
                    .max_w(relative(0.94))
                    .max_h(relative(0.86))
                    .rounded_2xl()
                    .bg(rgb(p.card))
                    .border_1()
                    .border_color(rgb(p.rule))
                    .overflow_hidden()
                    .child(
                        div()
                            .id(SharedString::from(format!("{id}-scroll")))
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .p_5()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
                                    .id(SharedString::from(format!("{id}-title")))
                                    .role(Role::Heading)
                                    .text_size(px(20. * p.zoom))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .child(body),
                    ),
            )
    }

    fn render_bring_over(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let b = &self.connection.bring_over;
        let rows = preview_rows(b).into_iter().fold(
            div()
                .id("bring-over-counts")
                .role(Role::Table)
                .flex()
                .flex_col()
                .gap_2()
                .py_2(),
            |list, (label, value)| {
                list.child(
                    div()
                        .id(label)
                        .role(Role::Row)
                        .flex()
                        .gap_3()
                        .text_size(p.row_text())
                        .child(
                            div()
                                .w(relative(0.5))
                                .font_weight(FontWeight::MEDIUM)
                                .child(label),
                        )
                        .child(div().w(relative(0.5)).child(value)),
                )
            },
        );
        let body = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(p.sub(format!("To {}", b.address)))
            .child(rows)
            .child(
                div().text_size(p.row_text()).child(
                    "Podcasts match by feed address and Episodes by GUID. The Default Playlist merges with the server. Other Playlists and Views keep unique names. Downloads are kept as Manual Downloads.",
                ),
            )
            .child(self.note(
                "The original Library stays on this computer. Not Now keeps the Libraries separate, and you can return to this preview from Settings.",
            ))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .pt_2()
                    .child(p.button_with("bring-over-later", "Not Now").on_click(cx.listener(
                        |this, _, window, cx| {
                            send("bringOver", "decline", "", 0.);
                            this.connection.bring_over.open = false;
                            this.focus.focus(window, cx);
                            cx.notify();
                        },
                    )))
                    .child(p.primary("Bring Over").on_click(cx.listener(
                        |this, _, window, cx| {
                            send("bringOver", "accept", "", 0.);
                            this.connection.bring_over.open = false;
                            this.focus.focus(window, cx);
                            cx.notify();
                        },
                    ))),
            );
        let whose = if cfg!(target_os = "macos") {
            "Mac’s"
        } else {
            "computer’s"
        };
        self.dialog(
            "bring-over",
            format!("Bring this {whose} Library over?").into(),
            560.,
            body,
        )
    }

    /// Settings rows under Library & Sync: Devices…, then Bring Over status.
    pub(super) fn connection_settings(&self, mode: &str, cx: &mut Context<Self>) -> Div {
        let p = self.colors;
        let b = &self.connection.bring_over;
        let mut rows = div().flex().flex_col().gap_2();
        if mode == "connected" {
            rows = rows.child(
                div().flex().flex_wrap().gap_2().child(
                    p.button_with("settings-devices", "Devices…")
                        .on_click(|_, _, _| send("devices", "open", "", 0.)),
                ),
            );
        }
        match b.status.as_str() {
            "offer" => {
                rows = rows.child(
                    div().flex().child(
                        p.button_with(
                            "settings-bring-over",
                            format!("Bring Library from This {}…", computer()),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            send("bringOver", "show", "", 0.);
                            this.connection.bring_over.open = true;
                            cx.notify();
                        })),
                    ),
                )
            }
            "error" => {
                rows = rows.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .id("bring-over-error")
                                .role(Role::Alert)
                                .text_size(p.row_text())
                                .text_color(rgb(p.warning))
                                .child(b.error.clone()),
                        )
                        .child(
                            div().flex().child(
                                p.button_with("bring-over-retry", "Retry")
                                    .on_click(|_, _, _| send("bringOver", "retry", "", 0.)),
                            ),
                        ),
                )
            }
            _ => {
                if let Some(line) = progress_line(b) {
                    rows = rows.child(
                        div()
                            .id("bring-over-status")
                            .role(Role::Status)
                            .text_size(p.row_text())
                            .child(line),
                    );
                }
            }
        }
        rows
    }

    /// Wrapped muted text: `Palette::sub` truncates to one line.
    fn note(&self, text: impl Into<SharedString>) -> Div {
        let p = self.colors;
        div()
            .text_size(p.small())
            .text_color(rgb(p.secondary))
            .child(text.into())
    }

    fn section(&self, title: &'static str) -> Stateful<Div> {
        let p = self.colors;
        div()
            .id(title)
            .pt_2()
            .role(Role::Heading)
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(15. * p.zoom))
            .child(title)
    }

    fn device_row(&self, d: &DeviceRow, now: i64, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let name = if d.current {
            format!("{} (this computer)", d.name)
        } else {
            d.name.clone()
        };
        let role = if d.admin { "Administrator" } else { "Standard" };
        let (id, label, admin) = (d.id.clone(), d.name.clone(), d.admin);
        let (rid, rlabel, current) = (d.id.clone(), d.name.clone(), d.current);
        div()
            .id(SharedString::from(format!("device-{}", d.id)))
            .role(Role::ListItem)
            .aria_label(format!("{name}, {role}"))
            .flex()
            .items_center()
            .gap_3()
            .py_2()
            .border_b_1()
            .border_color(rgb(p.rule))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().text_size(p.row_text()).font_weight(FontWeight::MEDIUM).truncate().child(name))
                    .child(p.sub(format!("{role} · {}", seen(d.seen, now)))),
            )
            .child(
                p.button_with(
                    SharedString::from(format!("role-{}", d.id)),
                    if d.admin { "Make Standard" } else { "Make Administrator" },
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.ask(Confirm {
                        title: format!("Change access for {label}?"),
                        detail: if admin {
                            "Standard devices use the Library but cannot manage Devices.".into()
                        } else {
                            "Administrators can pair, remove and change other Devices.".into()
                        },
                        button: if admin { "Make Standard" } else { "Make Administrator" },
                        action: "devices",
                        id: "role".into(),
                        value: id.clone(),
                        number: if admin { 0. } else { 1. },
                        done: String::new(),
                        undoable: false,
                    });
                    cx.notify();
                })),
            )
            .child(
                p.button_with(SharedString::from(format!("revoke-{}", d.id)), if current { "Remove…" } else { "Revoke…" })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.ask(Confirm {
                            title: if current {
                                "Remove this computer from the server?".into()
                            } else {
                                format!("Remove {rlabel} from this server?")
                            },
                            detail: if current {
                                "PodList forgets this server's credential and returns to the welcome screen. This computer's copy of the Library stays.".into()
                            } else {
                                "It can no longer reach this server. Its local files will remain.".into()
                            },
                            button: if current { "Remove" } else { "Revoke" },
                            action: "devices",
                            id: "revoke".into(),
                            value: rid.clone(),
                            number: 0.,
                            done: String::new(),
                            undoable: false,
                        });
                        cx.notify();
                    })),
            )
    }

    fn render_invite(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let d = &self.connection.devices;
        let now = now_ms();
        let Some(invite) = d
            .invite
            .as_ref()
            .filter(|i| expiry(i.expires, now).is_some())
        else {
            let admin = self.connection.invite_admin;
            let choice = |id: &'static str, label: &'static str, value: bool| {
                p.button_with(id, label)
                    .role(Role::RadioButton)
                    .aria_toggled(if admin == value {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .when(admin == value, |b| b.border_2().border_color(rgb(p.accent)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.connection.invite_admin = value;
                        cx.notify();
                    }))
            };
            return div()
                .id("invite-setup")
                .flex()
                .flex_col()
                .gap_2()
                .child(self.note("Create a one-use link, then open it on the new device or paste it into PodList there."))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            div()
                                .id("invite-role")
                                .role(Role::RadioGroup)
                                .aria_label("Access for the new device")
                                .flex()
                                .gap_2()
                                .child(choice("invite-standard", "Standard", false))
                                .child(choice("invite-admin", "Administrator", true)),
                        )
                        .child(
                            p.primary("Create Pairing Link")
                                .when(d.busy, |b| b.opacity(0.6))
                                .on_click(move |_, _, _| {
                                    send("devices", "invite", "", if admin { 1. } else { 0. })
                                }),
                        ),
                );
        };
        let link = invite.link.clone();
        let invite_id = invite.id.clone();
        div()
            .id("invite")
            .flex()
            .gap_4()
            .items_start()
            .when_some(
                self.connection.qr.as_ref().filter(|q| q.0 == invite.id),
                |row, (_, qr)| {
                    row.child(
                        div()
                            .id("invite-qr")
                            .role(Role::Image)
                            .aria_label("QR code for the pairing link")
                            .size(px(148.))
                            .flex_none()
                            .rounded_md()
                            .bg(rgb(0xffffff))
                            .p_1()
                            .child(img(qr.clone()).size_full()),
                    )
                },
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.note(if invite.admin {
                        "Administrator link"
                    } else {
                        "Standard link"
                    }))
                    .child(
                        div()
                            .id("invite-code")
                            .aria_label(format!("Pairing code {}", invite.code))
                            .text_size(px(24. * p.zoom))
                            .font_weight(FontWeight::SEMIBOLD)
                            .font_family("monospace")
                            .child(invite.code.clone()),
                    )
                    .child(p.sub(invite.link.clone()))
                    .child(
                        div()
                            .id("invite-expiry")
                            .role(Role::Timer)
                            .text_size(p.small())
                            .text_color(rgb(p.secondary))
                            .child(expiry(invite.expires, now).unwrap_or_default()),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                p.button_with("invite-copy", "Copy Link")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            link.clone(),
                                        ));
                                        this.show_toast("Copied pairing link".into(), false);
                                        cx.notify();
                                    })),
                            )
                            .child(p.button_with("invite-cancel", "Cancel Link").on_click(
                                move |_, _, _| send("devices", "cancel", &invite_id, 0.),
                            )),
                    ),
            )
    }

    fn render_devices(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let d = &self.connection.devices;
        let now = now_ms();
        let admin = d.device.as_ref().is_some_and(|me| me.admin);
        let mut body = div().flex().flex_col().gap_3();
        body = body.child(p.sub(if d.server_name.is_empty() {
            d.origin.clone()
        } else {
            format!("{} · {}", d.server_name, d.origin)
        }));
        if let Some(me) = &d.device {
            body = body.child(div().text_size(p.row_text()).child(format!(
                "{} · {}",
                me.name,
                if me.admin {
                    "Administrator"
                } else {
                    "Standard access"
                }
            )));
        } else if d.busy {
            body = body.child(p.sub("Checking access…"));
        }
        if !d.error.is_empty() {
            body = body.child(
                div()
                    .id("devices-error")
                    .role(Role::Alert)
                    .text_size(p.row_text())
                    .text_color(rgb(p.warning))
                    .child(d.error.clone()),
            );
        }
        if admin {
            let list = d.devices.iter().fold(
                div()
                    .id("device-list")
                    .role(Role::List)
                    .aria_label("Devices")
                    .flex()
                    .flex_col(),
                |list, row| list.child(self.device_row(row, now, cx)),
            );
            body = body
                .child(self.section("Devices"))
                .child(list)
                .child(self.section("Pair a Device"))
                .child(self.render_invite(cx));
            let shown = d.invite.as_ref().map(|i| i.id.as_str());
            let pending: Vec<_> = d
                .invitations
                .iter()
                .filter(|i| Some(i.id.as_str()) != shown && i.expires > now)
                .collect();
            if !pending.is_empty() {
                body = body.child(self.section("Unused Links"));
                for inv in pending {
                    let id = inv.id.clone();
                    body = body.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(div().flex_1().text_size(p.row_text()).child(if inv.admin {
                                "Administrator"
                            } else {
                                "Standard"
                            }))
                            .child(p.sub(expiry(inv.expires, now).unwrap_or_default()))
                            .child(
                                p.button_with(
                                    SharedString::from(format!("cancel-{}", inv.id)),
                                    "Cancel",
                                )
                                .on_click(move |_, _, _| send("devices", "cancel", &id, 0.)),
                            ),
                    );
                }
            }
            body = body.child(self.section("Server")).child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(self.field_showing(
                        "server-name",
                        "Server name",
                        "Server name",
                        d.server_name.clone(),
                        cx,
                    ))
                    .child(p.button_with("server-rename", "Rename").on_click(
                        cx.listener(|this, _, window, cx| this.rename_server(window, cx)),
                    )),
            );
            body = body.child(p.sub(format!("Server ID · {}", d.server_id)));
            if !d.sharing.is_empty() {
                let off = d.sharing == "Off";
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(div().flex_1().child(p.sub(format!("Tailscale sharing · {}", d.sharing))))
                        .when(d.sharing_can_change, |row| {
                            row.child(
                                p.button_with(
                                    "sharing",
                                    if off { "Enable Tailscale Sharing" } else { "Disable Tailscale Sharing…" },
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if off {
                                        send("devices", "sharing", "", 1.);
                                    } else {
                                        this.ask(Confirm {
                                            title: "Disable Tailscale sharing?".into(),
                                            detail: "Devices using Tailscale lose their connection to this server.".into(),
                                            button: "Disable",
                                            action: "devices",
                                            id: "sharing".into(),
                                            value: String::new(),
                                            number: 0.,
                                            done: String::new(),
                                            undoable: false,
                                        });
                                    }
                                    cx.notify();
                                })),
                            )
                        }),
                );
            }
            body = body.child(self.section("Recovery"));
            if d.recovery_code.is_empty() {
                body = body
                    .child(self.note("A recovery code lets you regain access if every administrator device is lost."))
                    .child(div().flex().child(p.button_with("recovery", "Generate Recovery Code…").on_click(
                        cx.listener(|this, _, _, cx| {
                            this.ask(Confirm {
                                title: "Generate a new recovery code?".into(),
                                detail: "This replaces any previous recovery code. Store the new one offline.".into(),
                                button: "Generate",
                                action: "devices",
                                id: "recovery".into(),
                                value: String::new(),
                                number: 0.,
                                done: String::new(),
                                undoable: false,
                            });
                            cx.notify();
                        }),
                    )));
            } else {
                let code = d.recovery_code.clone();
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .id("recovery-code")
                                .flex_1()
                                .font_family("monospace")
                                .text_size(px(16. * p.zoom))
                                .child(d.recovery_code.clone()),
                        )
                        .child(p.button_with("recovery-copy", "Copy").on_click(cx.listener(
                            move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(code.clone()));
                                this.show_toast("Copied recovery code".into(), false);
                                cx.notify();
                            },
                        ))),
                );
                body = body.child(self.note("Shown once. It closes with this window."));
            }
        } else if d.device.is_some() {
            let id = d
                .device
                .as_ref()
                .map(|me| me.id.clone())
                .unwrap_or_default();
            body = body.child(div().flex().child(p.button_with("remove-self", "Remove This Computer…").on_click(
                cx.listener(move |this, _, _, cx| {
                    this.ask(Confirm {
                        title: "Remove this computer from the server?".into(),
                        detail: "PodList forgets this server's credential and returns to the welcome screen. This computer's copy of the Library stays.".into(),
                        button: "Remove",
                        action: "devices",
                        id: "revoke".into(),
                        value: id.clone(),
                        number: 0.,
                        done: String::new(),
                        undoable: false,
                    });
                    cx.notify();
                }),
            )));
        }
        body = body.child(
            div()
                .flex()
                .justify_end()
                .gap_2()
                .pt_2()
                .child(
                    p.button_with(
                        "devices-refresh",
                        if d.busy { "Refreshing…" } else { "Refresh" },
                    )
                    .on_click(|_, _, _| send("devices", "refresh", "", 0.)),
                )
                .child(
                    p.primary("Done")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.close_devices();
                            this.focus.focus(window, cx);
                            cx.notify();
                        })),
                ),
        );
        self.dialog("devices", "Devices".into(), 600., body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // `gpui::*` brings its own `test` attribute; these are plain unit tests.
    use core::prelude::v1::test;

    #[test]
    fn link_countdown_and_last_seen_read_plainly() {
        assert_eq!(
            expiry(300_000, 1_000).as_deref(),
            Some("One use · Expires in 4:59")
        );
        assert_eq!(expiry(1_000, 1_000), None);
        assert_eq!(seen(0, 30_000), "Seen just now");
        assert_eq!(seen(0, 5 * 60_000), "Seen 5 minutes ago");
        assert_eq!(seen(0, 3 * 3_600_000), "Seen 3 hours ago");
        assert_eq!(seen(0, 26 * 3_600_000), "Seen yesterday");
        assert_eq!(seen(0, 5 * 86_400_000), "Seen 5 days ago");
    }

    #[test]
    fn preview_rows_follow_the_web_dialog() {
        let mut b = BringOverSnapshot::default();
        b.preview.added_subscriptions = 2;
        b.preview.merged_subscriptions = 1;
        b.preview.entries = 1;
        b.preview.positions = 3;
        b.preview.listening_seconds = 3_723.;
        b.preview.downloads = 1;
        let rows = preview_rows(&b);
        assert_eq!(rows[0], ("Subscriptions", "2 added · 1 merged".into()));
        assert_eq!(rows[3].1, "1 Entry · 3 Positions");
        assert_eq!(rows[5].1, "1:02:03");
        assert_eq!(rows[6].1, "0 Views · 1 Download");
        assert_eq!(listening(754.), "12:34");
    }

    #[test]
    fn settings_line_reports_saved_progress() {
        let b = BringOverSnapshot {
            status: "pending".into(),
            feeds: 1,
            feed_total: 3,
            download_total: 2,
            ..Default::default()
        };
        assert!(
            progress_line(&b)
                .is_some_and(|l| l.contains("1 of 3 feeds") && l.contains("Progress is saved"))
        );
        assert!(progress_line(&BringOverSnapshot::default()).is_none());
    }
}
