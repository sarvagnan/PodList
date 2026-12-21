//! Turn a feed's untrusted HTML fragment into inert text and explicit web links.
//! Parse only when the selected or playing Episode changes, never on a player tick.
use super::*;
use ego_tree::iter::Edge;
use scraper::{Html, Node};
use std::ops::Range;

#[derive(Default)]
pub(super) struct NotesCache(RefCell<Vec<(String, Arc<Notes>)>>);

#[derive(Default)]
struct Notes {
    text: String,
    spans: Vec<(Range<usize>, HighlightStyle)>,
    links: Vec<(Range<usize>, String)>,
}

fn web_url(raw: &str) -> Option<String> {
    let url = url::Url::parse(raw.trim()).ok()?;
    (matches!(url.scheme(), "http" | "https")
        && url.has_host()
        && url.username().is_empty()
        && url.password().is_none())
    .then(|| url.to_string())
}

impl Notes {
    fn parse(source: &str) -> Self {
        let fragment = Html::parse_fragment(source);
        let mut notes = Self::default();
        let mut finder = linkify::LinkFinder::new();
        finder.kinds(&[linkify::LinkKind::Url]);
        let mut bold = 0usize;
        let mut italic = 0usize;
        let mut hidden = 0usize;
        let mut anchor = None;
        for edge in fragment.tree.root().traverse() {
            let (node, start) = match edge {
                Edge::Open(node) => (node, true),
                Edge::Close(node) => (node, false),
            };
            match node.value() {
                Node::Element(el) => {
                    let name = el.name();
                    if matches!(
                        name,
                        "script" | "style" | "template" | "iframe" | "noscript" | "svg"
                    ) {
                        if start {
                            hidden += 1;
                        } else {
                            hidden -= 1;
                        }
                    }
                    if hidden != 0 {
                        continue;
                    }
                    if matches!(
                        name,
                        "br" | "p" | "div" | "li" | "h1" | "h2" | "h3" | "h4" | "blockquote"
                    ) && !notes.text.is_empty()
                        && !notes.text.ends_with('\n')
                    {
                        notes.text.push('\n');
                    }
                    match name {
                        "li" if start => notes.text.push_str("• "),
                        "strong" | "b" | "h1" | "h2" | "h3" | "h4" => {
                            if start {
                                bold += 1;
                            } else {
                                bold -= 1;
                            }
                        }
                        "em" | "i" => {
                            if start {
                                italic += 1;
                            } else {
                                italic -= 1;
                            }
                        }
                        "a" if start => anchor = el.attr("href").and_then(web_url),
                        "a" => anchor = None,
                        _ => {}
                    }
                }
                Node::Text(t) if start && hidden == 0 => {
                    let offset = notes.text.len();
                    notes.text.push_str(t);
                    let span = offset..notes.text.len();
                    if let Some(url) = &anchor {
                        notes.links.push((span.clone(), url.clone()));
                    } else {
                        for link in finder.links(t) {
                            if let Some(url) = web_url(link.as_str()) {
                                notes
                                    .links
                                    .push((offset + link.start()..offset + link.end(), url));
                            }
                        }
                    }
                    let style = HighlightStyle {
                        font_weight: (bold > 0).then_some(FontWeight::SEMIBOLD),
                        font_style: (italic > 0).then_some(FontStyle::Italic),
                        ..Default::default()
                    };
                    notes.spans.push((span, style));
                }
                _ => {}
            }
        }
        notes
    }

    fn styled(&self, color: Hsla) -> StyledText {
        // StyledText requires ordered, disjoint byte ranges, including nested
        // emphasis inside links and multiple bare URLs in one text node.
        let mut highlights = Vec::new();
        let mut links = self.links.iter().peekable();
        for (span, style) in &self.spans {
            let mut from = span.start;
            while let Some((range, _)) = links.next_if(|(r, _)| r.start < span.end) {
                if from < range.start {
                    highlights.push((from..range.start, *style));
                }
                highlights.push((
                    range.clone(),
                    HighlightStyle {
                        color: Some(color),
                        underline: Some(UnderlineStyle {
                            thickness: px(1.),
                            ..Default::default()
                        }),
                        ..*style
                    },
                ));
                from = range.end;
            }
            if from < span.end {
                highlights.push((from..span.end, *style));
            }
        }
        StyledText::new(self.text.clone()).with_highlights(highlights)
    }
}

impl Client {
    pub(super) fn notes_body(&self, notes: &str) -> Div {
        let p = self.colors;
        let body = div()
            .text_size(p.row_text())
            .text_color(rgb(p.secondary))
            .line_height(px(22. * p.zoom));
        let mut cache = self.notes_cache.0.borrow_mut();
        let parsed = if let Some((_, value)) = cache.iter().find(|(text, _)| text == notes) {
            value.clone()
        } else {
            let value = Arc::new(Notes::parse(notes));
            if cache.len() == 2 {
                cache.remove(0);
            }
            cache.push((notes.to_owned(), value.clone()));
            value
        };
        if parsed.text.trim().is_empty() {
            return body.child("No show notes.");
        }
        let styled = parsed.styled(rgb(p.accent).into());
        let links = parsed
            .links
            .iter()
            .map(|(range, _)| range.clone())
            .collect();
        body.child(InteractiveText::new("show-notes", styled).on_click(
            links,
            move |index, _, cx| {
                if let Some((_, url)) = parsed.links.get(index) {
                    cx.open_url(url);
                }
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{Notes, web_url};

    #[test]
    fn notes_preserve_unicode_ranges_and_only_offer_web_links() {
        let notes = Notes::parse(
            r#"<h2>🎧 &amp; news</h2><script>bad</script><li><a href="https://example.org"><em>épisode</em></a> https://example.com/a.</li><a href="javascript:bad()">unsafe</a>"#,
        );
        assert!(notes.text.contains("🎧 & news\n• épisode"));
        assert!(!notes.text.contains("bad"));
        assert_eq!(notes.links.len(), 2);
        assert_eq!(&notes.text[notes.links[0].0.clone()], "épisode");
        assert_eq!(
            &notes.text[notes.links[1].0.clone()],
            "https://example.com/a"
        );
        assert_eq!(web_url("file:///tmp/a"), None);
        assert_eq!(web_url("https://user:pass@host.invalid"), None);
    }
}
