//! Refresh Now progress with Cancel and Retry, the OPML review and per-podcast import
//! list with Retry failed imports, and the Podcast preview in Add Podcasts, worded like
//! the web (`DesktopFeedRefresh.tsx`, `OpmlFlow.tsx`, `DesktopPodcastPage.tsx`).

use super::Client;
use super::menus::prompt_import_opml;
use super::session::send;
use super::ui::Palette;
use gpui::{prelude::*, *};
use podlist_core::session::{FeedRefreshStatus, OpmlImportStatus, PodcastPreview};
use std::time::Duration;

/// A refresh that went well says so this long; errors stay until the next refresh.
const RESULT_SECONDS: u64 = 8;
/// Episodes a Podcast preview lists.
const PREVIEW_EPISODES: usize = 50;
const IMPORT_NOTE: &str = "Leaving Settings does not stop an import. Progress stays visible in Library. Keep the app running; after quitting, import the same file again to finish the rest. Podcasts already in the Library are skipped.";

#[derive(Debug, Default)]
pub(super) struct FeedState {
    refresh: FeedRefreshStatus,
    /// Bumped for every status, so a stale dismissal timer does nothing.
    shown: u64,
    opml: OpmlImportStatus,
}

impl FeedState {
    pub(super) fn refreshing(&self) -> bool {
        self.refresh.running()
    }
}

/// Wrapped secondary text (`Palette::sub` truncates to one line).
pub(super) fn note(p: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(p.small())
        .text_color(rgb(p.secondary))
        .child(text.into())
}

/// A button that can't be used right now: dimmed and described, with no click handler.
fn unavailable(button: Stateful<Div>) -> Stateful<Div> {
    button
        .opacity(0.6)
        .cursor_default()
        .aria_description("Unavailable")
}

fn length(seconds: f64) -> String {
    let minutes = (seconds / 60.0).round() as u64;
    match minutes {
        0 => String::new(),
        m if m < 60 => format!("{m} min"),
        m if m % 60 == 0 => format!("{} h", m / 60),
        m => format!("{} h {} min", m / 60, m % 60),
    }
}

impl Client {
    pub(super) fn accept_feed_refresh(
        &mut self,
        status: FeedRefreshStatus,
        cx: &mut Context<Self>,
    ) {
        self.feeds.shown += 1;
        let shown = self.feeds.shown;
        let fleeting = status.kind == "finished" && !status.error;
        self.feeds.refresh = status;
        if fleeting {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_secs(RESULT_SECONDS))
                    .await;
                let _ = this.update(cx, |c, cx| {
                    if c.feeds.shown == shown {
                        c.feeds.refresh = FeedRefreshStatus::default();
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }

    pub(super) fn accept_opml(&mut self, status: OpmlImportStatus) {
        self.feeds.opml = status;
    }

    /// Refresh this Podcast, or every feed when `subscription_id` is empty.
    pub(super) fn refresh_feeds(&self, subscription_id: &str) {
        if !self.feeds.refreshing() {
            send("refreshFeeds", subscription_id, "", 0.);
        }
    }

    /// The refresh line under the list header: progress with Cancel, or the result with
    /// Retry after a failure.
    pub(super) fn feed_refresh_line(&self) -> Option<Stateful<Div>> {
        let s = &self.feeds.refresh;
        let line = s.line();
        if line.is_empty() {
            return None;
        }
        let p = self.colors;
        let error = s.kind == "finished" && s.error;
        Some(
            div()
                .id("feed-refresh")
                .flex()
                .flex_none()
                .items_center()
                .justify_end()
                .gap_2()
                .px_5()
                .pb_2()
                .child(
                    div()
                        .id("feed-refresh-status")
                        .role(if error { Role::Alert } else { Role::Status })
                        .aria_label(line.clone())
                        .min_w_0()
                        .text_size(p.small())
                        .text_color(rgb(if error { p.warning } else { p.secondary }))
                        .child(line),
                )
                .when(s.running(), |r| {
                    r.child(p.action("Cancel Feed Refresh", "cancelFeedRefresh", "", "", 0.))
                })
                .when(error, |r| {
                    r.child(p.action("Retry", "refreshFeeds", &s.podcast_id, "", 0.))
                }),
        )
    }

    /// Settings › Feeds: Refresh Now, unavailable while a refresh runs.
    pub(super) fn refresh_now_button(&self) -> Stateful<Div> {
        let p = self.colors;
        let running = self.feeds.refreshing();
        p.button_with("refresh-now", "Refresh Now")
            .when(running, unavailable)
            .when(!running, |b| {
                b.on_click(|_, _, _| send("refreshFeeds", "", "", 0.))
            })
    }

    /// Settings › OPML: choose a file, review it, Import, and the import's progress.
    pub(super) fn opml_flow(&self, cx: &mut Context<Self>) -> Div {
        let p = self.colors;
        let o = &self.feeds.opml;
        let busy = o.running();
        let mut flow = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(note(
                p,
                format!("Choose a file to review before Import. {IMPORT_NOTE}"),
            ))
            .child(
                p.button_with("opml-choose", "Choose a File…")
                    .when(busy, unavailable)
                    .when(!busy, |b| {
                        b.on_click(cx.listener(|_, _, _, cx| prompt_import_opml(cx)))
                    }),
            );
        match o.phase.as_str() {
            "reading" => {
                flow = flow.child(
                    note(p, format!("Reading {}…", o.name))
                        .id("opml-reading")
                        .role(Role::Status),
                )
            }
            "error" => {
                flow = flow.child(
                    div()
                        .id("opml-error")
                        .role(Role::Alert)
                        .text_color(rgb(p.warning))
                        .child(format!("{}: {}", o.name, o.error)),
                )
            }
            "ready" => {
                let empty = o.podcasts.is_empty();
                flow = flow
                    .child(div().id("opml-ready").role(Role::Status).child(format!(
                        "{}: {} podcasts; {} already in the Library.",
                        o.name,
                        o.podcasts.len(),
                        o.already()
                    )))
                    .child(
                        p.primary("Import")
                            .when(empty, unavailable)
                            .when(!empty, |b| {
                                b.on_click(|_, _, _| send("opmlImport", "start", "", 0.))
                            }),
                    );
            }
            _ => {}
        }
        if matches!(o.phase.as_str(), "ready" | "reading" | "error") {
            flow = flow.child(
                p.button_with("opml-cancel", "Cancel")
                    .on_click(|_, _, _| send("opmlImport", "cancel", "", 0.)),
            );
        }
        flow.children(self.opml_status())
    }

    /// The running or finished import: one line per podcast and Retry failed imports.
    /// Shown in Settings and on the Library page.
    pub(super) fn opml_status(&self) -> Option<Stateful<Div>> {
        let p = self.colors;
        let o = &self.feeds.opml;
        if !matches!(o.phase.as_str(), "running" | "finished") {
            return None;
        }
        let rows = o.podcasts.iter().enumerate().map(|(i, row)| {
            div()
                .id(("opml-row", i))
                .role(Role::ListItem)
                .text_size(p.small())
                .when(row.result == "failed", |r| r.text_color(rgb(p.warning)))
                .child(format!("{} · {}", row.title, row.label()))
        });
        Some(
            div()
                .id("opml-progress")
                .role(Role::Region)
                .aria_label("OPML import progress")
                .flex()
                .flex_col()
                .gap_2()
                .py_2()
                .child(
                    div()
                        .id("opml-summary")
                        .role(Role::Status)
                        .font_weight(FontWeight::MEDIUM)
                        .child(o.summary()),
                )
                .child(note(p, IMPORT_NOTE))
                .child(
                    div()
                        .id("opml-rows")
                        .role(Role::List)
                        .flex()
                        .flex_col()
                        .max_h(px(192.))
                        .overflow_y_scroll()
                        .children(rows),
                )
                .when(o.phase == "finished" && o.any_failed(), |s| {
                    s.child(
                        p.button_with("opml-retry", "Retry failed imports")
                            .on_click(|_, _, _| send("opmlImport", "retry", "", 0.)),
                    )
                }),
        )
    }

    /// A Podcast read from its feed in Add Podcasts, before subscribing.
    pub(super) fn podcast_preview(&self, pv: &PodcastPreview) -> Div {
        let p = self.colors;
        let mut body = div().flex().flex_col().gap_3().child(
            div().flex().child(
                p.icon_button("preview-back", "arrow-left", "Back to Results")
                    .on_click(|_, _, _| send("previewPodcast", "", "", 0.)),
            ),
        );
        match pv.phase.as_str() {
            "failed" => {
                let url = pv.feed_url.clone();
                return body
                    .child(
                        div()
                            .id("preview-error")
                            .role(Role::Alert)
                            .text_color(rgb(p.warning))
                            .child(pv.message.clone()),
                    )
                    .child(
                        div().flex().child(
                            p.button_with("preview-retry", "Try Again")
                                .on_click(move |_, _, _| send("previewPodcast", "", &url, 0.)),
                        ),
                    );
            }
            "loaded" => {}
            _ => {
                return body.child(
                    p.sub("Reading the feed…")
                        .id("preview-status")
                        .role(Role::Status),
                );
            }
        }
        let feed = pv.feed_url.clone();
        let subscribe = if pv.subscribed {
            p.sub("Subscribed").flex_none().into_any_element()
        } else {
            p.primary("Subscribe")
                .aria_label(SharedString::from(format!("Subscribe to {}", pv.title)))
                .on_click(move |_, _, _| send("subscribeFeed", "", &feed, 0.))
                .into_any_element()
        };
        body = body.child(
            div()
                .flex()
                .items_start()
                .gap_4()
                .child(self.cover(&pv.title, &pv.artwork_url, 80.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(
                            div()
                                .id("preview-title")
                                .role(Role::Heading)
                                .text_size(px(20. * p.zoom))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(pv.title.clone()),
                        )
                        .when(!pv.author.is_empty(), |s| s.child(p.sub(pv.author.clone())))
                        .when(!pv.website.is_empty(), |s| {
                            let url = pv.website.clone();
                            s.child(
                                div()
                                    .id("preview-website")
                                    .role(Role::Link)
                                    .tab_index(0)
                                    .cursor_pointer()
                                    .text_size(p.small())
                                    .text_color(rgb(p.accent))
                                    .underline()
                                    .child("Podcast Website")
                                    .on_click(move |_, _, cx| cx.open_url(&url)),
                            )
                        }),
                )
                .child(subscribe),
        );
        if !pv.description.is_empty() {
            body = body.child(note(p, pv.description.clone()).line_clamp(6));
        }
        let count = pv.episodes.len();
        body = body.child(
            div()
                .id("preview-episodes-heading")
                .role(Role::Heading)
                .font_weight(FontWeight::SEMIBOLD)
                .child(match count {
                    1 => "1 Episode".to_owned(),
                    n => format!("{n} Episodes"),
                }),
        );
        let rows = pv
            .episodes
            .iter()
            .take(PREVIEW_EPISODES)
            .enumerate()
            .map(|(i, e)| {
                let facts = [e.date.clone(), length(e.duration)]
                    .into_iter()
                    .filter(|f| !f.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ");
                div()
                    .id(("preview-episode", i))
                    .role(Role::ListItem)
                    .flex()
                    .flex_col()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(p.rule))
                    .child(
                        div()
                            .text_size(p.row_text())
                            .font_weight(FontWeight::MEDIUM)
                            .line_clamp(2)
                            .child(e.title.clone()),
                    )
                    .when(!facts.is_empty(), |s| s.child(p.sub(facts)))
            });
        body = body.child(div().id("preview-episodes").role(Role::List).children(rows));
        if count > PREVIEW_EPISODES {
            body = body.child(note(
                p,
                format!(
                    "Showing the newest {PREVIEW_EPISODES}. Subscribe to see every Episode in the Library."
                ),
            ));
        }
        body
    }
}
