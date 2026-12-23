// Sorted half-open intervals keep Select All constant-space even for a million rows.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Selection {
    pub spans: Vec<[usize; 2]>,
    anchor: Option<usize>,
    /// Select All during a search includes matches that have not arrived yet.
    pub all_matches: bool,
}
impl Selection {
    pub fn all(total: usize, preview: bool) -> Self {
        if total == 0 {
            return Self::default();
        }
        Self {
            spans: vec![[0, total]],
            anchor: Some(0),
            all_matches: preview,
        }
    }
    pub fn follow_titles(&mut self, positions: &[usize], total: usize) {
        if self.all_matches {
            *self = Self::all(total, false);
            return;
        }
        let mut remapped = Self::default();
        for (i, &new) in positions.iter().enumerate() {
            if self.has(i) {
                remapped.toggle(new);
            }
        }
        remapped.anchor = self.anchor.and_then(|i| positions.get(i).copied());
        *self = remapped;
    }
    /// These rows left the list. Those after them move up.
    pub fn lose(&mut self, rows: &[usize]) {
        let moved = |i: usize| i - rows.partition_point(|&row| row < i);
        let mut spans: Vec<[usize; 2]> = Vec::new();
        for [a, b] in self.spans.drain(..) {
            let [a, b] = [moved(a), moved(b)];
            match spans.last_mut() {
                _ if a == b => {}
                Some(last) if last[1] == a => last[1] = b,
                _ => spans.push([a, b]),
            }
        }
        self.spans = spans;
        self.anchor = self.anchor.map(moved);
    }
    pub fn is_batch(&self) -> bool {
        self.all_matches || self.count() > 1
    }
    pub fn count(&self) -> usize {
        self.spans.iter().map(|[a, b]| b - a).sum()
    }
    pub fn has(&self, i: usize) -> bool {
        self.spans.iter().any(|&[a, b]| (a..b).contains(&i))
    }
    pub fn single(i: usize) -> Self {
        Self {
            spans: vec![[i, i + 1]],
            anchor: Some(i),
            all_matches: false,
        }
    }
    pub fn extend(&mut self, i: usize, fallback: usize) {
        self.all_matches = false;
        let a = *self.anchor.get_or_insert(fallback);
        self.spans = vec![[a.min(i), a.max(i) + 1]];
    }
    pub fn toggle(&mut self, i: usize) {
        self.all_matches = false;
        self.anchor = Some(i);
        let n = self.spans.partition_point(|&[_, b]| b <= i);
        if let Some(&[a, b]) = self.spans.get(n)
            && a <= i
        {
            self.spans.remove(n);
            if i + 1 < b {
                self.spans.insert(n, [i + 1, b]);
            }
            if a < i {
                self.spans.insert(n, [a, i]);
            }
        } else {
            self.spans.insert(n, [i, i + 1]);
            if n + 1 < self.spans.len() && self.spans[n + 1][0] == i + 1 {
                let end = self.spans.remove(n + 1)[1];
                self.spans[n][1] = end;
            }
            if n > 0 && self.spans[n - 1][1] == i {
                let end = self.spans.remove(n)[1];
                self.spans[n - 1][1] = end;
            }
        }
    }
}
#[test]
fn range_selection() {
    let mut s = Selection::single(0);
    s.extend(999999, 0);
    assert_eq!(s.spans, [[0, 1_000_000]]);
    for i in [15, 0, 999999] {
        s.toggle(i);
    }
    assert_eq!(s.count(), 999997);
    assert!(!s.has(15));
    for i in [0, 999999, 15] {
        s.toggle(i);
    }
    assert_eq!(s.spans, [[0, 1_000_000]]);
    s.extend(12, 0);
    assert_eq!(s.spans, [[12, 16]]);
}

#[test]
fn only_explicit_select_all_follows_a_growing_preview() {
    let mut one = Selection::all(1, true);
    assert!(one.is_batch());
    one.toggle(0);
    assert!(!one.all_matches);
    assert_eq!(one.count(), 0);

    let mut selection = Selection::all(192, true);
    selection.extend(191, 0);
    assert!(!selection.all_matches);
    assert_eq!(selection.spans, [[0, 192]]);
    assert!(!Selection::all(1_000_000, false).all_matches);
}

#[test]
fn title_selection_follows_ids_across_interleaved_notes() {
    let mut manual = Selection::single(0);
    manual.extend(2, 0);
    manual.follow_titles(&[1, 3, 4], 7);
    assert_eq!(manual.spans, [[1, 2], [3, 5]]);
    manual.extend(5, 0);
    assert_eq!(manual.spans, [[1, 6]]);
    let mut all = Selection::all(3, true);
    all.follow_titles(&[1, 3, 4], 7);
    assert_eq!(all, Selection::all(7, false));
}

#[test]
fn a_selection_loses_only_the_rows_that_left() {
    let mut s = Selection::single(2);
    s.extend(5, 2);
    s.toggle(8);
    // Row 1 and the gap go, and one of the selected rows.
    s.lose(&[1, 4, 6, 7]);
    assert_eq!(s.spans, [[1, 5]]);
    assert_eq!(s.anchor, Some(4));
    s.lose(&[1, 2, 3, 4]);
    assert_eq!(s.count(), 0);
    let mut all = Selection::all(1_000_000, false);
    all.lose(&[0, 999_999]);
    assert_eq!(all.spans, [[0, 999_998]]);
}

/// A list during the first sync loses rows above, among and below those on screen.
#[cfg(all(test, feature = "capture", debug_assertions))]
#[gpui::test]
fn a_list_that_loses_rows_keeps_its_place_and_selection(cx: &mut gpui::TestAppContext) {
    use super::session::{Episode, Event, Library};
    use gpui::{AppContext as _, ScrollStrategy, VisualTestContext, px};

    let library = |generation: u64, ids: Vec<usize>, taken_out: Vec<usize>, selection: usize| {
        let row = |i: usize| Episode {
            id: format!("ep-{i}"),
            title: format!("Row {i}"),
            ..Default::default()
        };
        Event::Library(Library {
            revision: generation as i64,
            generation,
            block: 256,
            total: ids.len(),
            rows: ids.into_iter().map(row).collect(),
            scope: "view".into(),
            key: "v".into(),
            source: "Fixture Library".into(),
            taken_out,
            selection,
            editable: true,
            ..Default::default()
        })
    };
    let (events, rx) = async_channel::unbounded();
    let window = cx.add_window(|window, cx| super::Client::new(rx, window, cx));
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let mut frame = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    };
    let top = |cx: &mut VisualTestContext| {
        window.read_with(cx, |c, _| {
            let state = c.scroll.0.borrow();
            let row = state
                .last_item_size
                .map(|s| s.contents.height)
                .unwrap_or(px(0.))
                / c.library.total as f32;
            let top = (-state.base_handle.offset().y / row).round() as usize;
            c.ranges.get(top).map(|e| e.id.clone())
        })
    };

    assert!(
        events
            .try_send(library(1, (0..200).collect(), vec![], 52))
            .is_ok()
    );
    frame(&mut cx);
    let scrolled = window.update(&mut cx, |c, _, cx| {
        c.multi = Selection::single(50);
        c.multi.extend(54, 50);
        c.scroll.scroll_to_item_strict(48, ScrollStrategy::Top);
        cx.notify();
    });
    assert!(scrolled.is_ok());
    frame(&mut cx);
    assert_eq!(top(&mut cx).ok().flatten().as_deref(), Some("ep-48"));

    let gone = vec![0, 7, 51, 90];
    let left = (0..200).filter(|i| !gone.contains(i)).collect();
    assert!(
        events
            .try_send(library(2, left, gone.clone(), 50 - 1))
            .is_ok()
    );
    frame(&mut cx);
    assert_eq!(top(&mut cx).ok().flatten().as_deref(), Some("ep-48"));
    let kept = window.read_with(&cx, |c, _| (c.multi.spans.clone(), c.selected));
    assert_eq!(kept.ok(), Some((vec![[48, 52]], Some(49))));

    // A list that doesn't say what it lost can't keep a selection by position.
    let left = (0..190).collect();
    assert!(events.try_send(library(3, left, vec![], 0)).is_ok());
    frame(&mut cx);
    let kept = window.read_with(&cx, |c, _| c.multi.count());
    assert_eq!(kept.ok(), Some(0));
}
