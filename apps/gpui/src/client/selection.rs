// Sorted half-open intervals keep Select All constant-space even for a million rows.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Selection {
    pub spans: Vec<[usize; 2]>,
    anchor: Option<usize>,
}
impl Selection {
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
        }
    }
    pub fn extend(&mut self, i: usize, fallback: usize) {
        let a = *self.anchor.get_or_insert(fallback);
        self.spans = vec![[a.min(i), a.max(i) + 1]];
    }
    pub fn toggle(&mut self, i: usize) {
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
