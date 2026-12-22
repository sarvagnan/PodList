// The selected block stays available to the inspector even when the user
// scrolls far away. Requests outside the moving window are cancelled.
use super::session::{Episode, Library, send};
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

#[derive(Default)]
pub(super) struct Ranges {
    generation: u64,
    block: usize,
    total: usize,
    cached: HashMap<usize, Vec<Episode>>,
    pending: HashSet<usize>,
    failed: HashSet<usize>,
}

impl Ranges {
    /// The same generation means the same rows: only what surrounds them changed, so
    /// loaded blocks and outstanding requests stand.
    pub fn reset(&mut self, library: &mut Library) {
        let block = library.block.max(1);
        // A matching search prefix grows in place. Keep complete blocks under
        // the viewport, but fetch the former last block again if it was short.
        if self.generation == library.generation
            && self.block == block
            && self.total < library.total
        {
            if !self.total.is_multiple_of(block) {
                let tail = self.start(self.total);
                self.cached.remove(&tail);
                self.pending.remove(&tail);
            }
            self.total = library.total;
        }
        if (self.generation, self.block, self.total) != (library.generation, block, library.total) {
            *self = Self {
                generation: library.generation,
                block,
                total: library.total,
                ..Default::default()
            };
        }
        if !library.rows.is_empty() {
            self.cached
                .insert(library.offset, std::mem::take(&mut library.rows));
        }
    }

    fn start(&self, index: usize) -> usize {
        index / self.block * self.block
    }

    pub fn get(&self, index: usize) -> Option<&Episode> {
        let start = self.start(index);
        self.cached.get(&start)?.get(index - start)
    }

    pub fn failed(&self, index: usize) -> bool {
        self.failed.contains(&self.start(index))
    }

    pub fn retry(&mut self, index: usize) {
        self.failed.remove(&self.start(index));
    }

    pub fn accept(&mut self, generation: u64, offset: usize, rows: Vec<Episode>) -> bool {
        if self.generation != generation || !self.pending.remove(&offset) {
            return false;
        }
        if rows.len() != self.block.min(self.total - offset) {
            self.failed.insert(offset);
        } else {
            self.cached.insert(offset, rows);
        }
        true
    }

    pub fn ensure(&mut self, visible: Range<usize>, selected: Option<usize>) {
        self.plan(visible, selected, |action, generation, offset| {
            send(action, &generation.to_string(), "", offset as f64)
        })
    }

    fn plan(
        &mut self,
        visible: Range<usize>,
        selected: Option<usize>,
        mut issue: impl FnMut(&str, u64, usize),
    ) {
        if self.total == 0 || visible.is_empty() {
            return;
        }
        let low = self.start(visible.start.saturating_sub(self.block / 2));
        let high = (visible.end + self.block / 2).min(self.total);
        let pinned = selected.map(|index| self.start(index));
        let keep = |start: usize| {
            Some(start) == pinned
                || (low.saturating_sub(self.block)..high + self.block).contains(&start)
        };
        self.cached.retain(|&start, _| keep(start));
        self.failed.retain(|&start| keep(start));
        self.pending.retain(|&start| {
            if !keep(start) {
                issue("cancelRange", self.generation, start);
                return false;
            }
            true
        });
        // Visible and keyboard-selected rows take priority over lookahead.
        let first = self.start(visible.start);
        for start in (first..visible.end.min(self.total))
            .step_by(self.block)
            .chain(pinned)
            .chain((low..high).step_by(self.block))
        {
            if start < self.total
                && !self.cached.contains_key(&start)
                && !self.failed.contains(&start)
                && self.pending.insert(start)
            {
                issue("range", self.generation, start)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prefetch_cancel_and_pin() {
        let mut r = Ranges::default();
        r.reset(&mut Library {
            generation: 7,
            block: 64,
            total: 1000,
            rows: (0..64).map(|_| Episode::default()).collect(),
            ..Default::default()
        });
        let mut log = vec![];
        r.plan(35..44, Some(1), |a, _, i| log.push((a.to_owned(), i)));
        r.plan(987..999, Some(1), |a, _, i| log.push((a.to_owned(), i)));
        assert_eq!(
            log,
            vec![
                ("range".into(), 64),
                ("cancelRange".into(), 64),
                ("range".into(), 960),
                ("range".into(), 896)
            ]
        );
        assert!(r.get(1).is_some());
        assert!(!r.accept(7, 64, vec![]));
        assert!(!r.accept(6, 960, vec![]));
        assert!(r.accept(7, 960, (0..40).map(|_| Episode::default()).collect()));
        assert!(r.get(999).is_some());
        assert!(r.get(1000).is_none());
    }

    #[test]
    fn a_library_of_the_same_generation_keeps_loaded_and_requested_blocks() {
        let library = |generation, total| Library {
            generation,
            total,
            block: 64,
            rows: (0..64).map(|_| Episode::default()).collect(),
            ..Default::default()
        };
        let rows = || (0..64).map(|_| Episode::default()).collect::<Vec<_>>();
        let mut r = Ranges::default();
        r.reset(&mut library(7, 1000));
        r.plan(64..80, Some(1), |_, _, _| {});
        assert!(r.accept(7, 64, rows()));
        r.plan(140..150, Some(1), |_, _, _| {});
        r.reset(&mut library(7, 1000));
        assert!(r.get(70).is_some());
        assert!(r.accept(7, 128, rows()));
        r.reset(&mut library(7, 2000));
        assert!(r.get(70).is_some());
        r.reset(&mut library(7, 999));
        assert!(r.get(70).is_none());
        r.reset(&mut library(8, 999));
        assert!(r.get(0).is_some() && r.get(70).is_none());
    }
}
