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
