//! Single-line text field model shared by prompts, Add Podcasts and the
//! docked editors. GPUI 0.3 ships no text input element, so the shell keeps
//! the value, a selection (anchor and caret), IME marked text and an undo
//! history itself. Offsets are UTF-8 byte offsets on character-cluster
//! boundaries; the platform text services use UTF-16, so conversions live
//! here too. Nothing here depends on GPUI, so the rules are unit-tested.

use std::ops::Range;

/// What a key press did to the field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    /// The value changed.
    Changed,
    /// Only the caret or selection moved.
    Moved,
    /// Copy this text to the clipboard.
    Copy(String),
    /// This text was cut from the value: put it on the clipboard.
    Cut(String),
    /// Read the clipboard and call [`TextField::paste`].
    Paste,
    /// An editing key that changed nothing (Backspace at the start, ⌘C with
    /// nothing selected): consume it.
    Handled,
    /// Not an editing key: let the caller handle it.
    Ignored,
}

/// Modifier meaning for text editing, resolved per platform by the caller:
/// on macOS ⌘ is `cmd` and `line`, ⌥ is `word`; elsewhere Ctrl is `cmd` and
/// `word`, and Home/End move by line.
#[derive(Debug, Clone, Copy, Default)]
pub struct Mods {
    /// Shortcut modifier: select all, copy, cut, paste, undo.
    pub cmd: bool,
    /// Move or delete by word.
    pub word: bool,
    /// Move or delete to the start or end of the line.
    pub line: bool,
    /// Extend the selection.
    pub shift: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct Snapshot {
    value: String,
    anchor: usize,
    head: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Run {
    Typing,
    Deleting,
}

const UNDO_DEPTH: usize = 100;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TextField {
    pub value: String,
    /// Where the selection started; equals `head` when nothing is selected.
    anchor: usize,
    /// The caret: the moving end of the selection.
    head: usize,
    /// IME composition in progress, as a byte range of `value`.
    marked: Option<Range<usize>>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// Consecutive typing or deleting is undone as one step.
    run: Option<Run>,
}

impl TextField {
    /// A field holding `value` with all of it selected, as after focusing.
    pub fn new(value: impl Into<String>) -> Self {
        let value = single_line(&value.into());
        Self {
            anchor: 0,
            head: value.len(),
            value,
            ..Default::default()
        }
    }

    pub fn trimmed(&self) -> &str {
        self.value.trim()
    }

    /// The selection as an ordered byte range.
    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    pub fn caret(&self) -> usize {
        self.head
    }

    pub fn selected_text(&self) -> &str {
        &self.value[self.selection()]
    }

    pub fn marked(&self) -> Option<Range<usize>> {
        self.marked.clone()
    }

    /// An IME composition is in progress.
    pub fn composing(&self) -> bool {
        self.marked.is_some()
    }

    // -- Selection -----------------------------------------------------------

    fn set_selection(&mut self, anchor: usize, head: usize) {
        self.anchor = self.snap(anchor);
        self.head = self.snap(head);
        self.run = None;
    }

    pub fn select_all(&mut self) {
        self.set_selection(0, self.value.len());
    }

    /// Put the caret at `at` (a mouse press), or extend the selection to it.
    pub fn place(&mut self, at: usize, extend: bool) {
        let at = self.snap(at);
        if extend {
            self.head = at;
            self.run = None;
        } else {
            self.set_selection(at, at);
        }
    }

    /// Select the word, or the run of spaces or punctuation, around `at` (a
    /// double click).
    pub fn select_word_at(&mut self, at: usize) {
        let at = self.snap(at);
        let class = |c: char| {
            if is_word(c) {
                0
            } else if c.is_whitespace() {
                1
            } else {
                2
            }
        };
        let Some(c) = self.value[at..]
            .chars()
            .next()
            .or_else(|| self.value[..at].chars().next_back())
        else {
            return;
        };
        let kind = class(c);
        let start = self.value[..at]
            .char_indices()
            .rev()
            .take_while(|(_, c)| class(*c) == kind)
            .last()
            .map_or(at, |(i, _)| i);
        let end = self.value[at..]
            .char_indices()
            .find(|(_, c)| class(*c) != kind)
            .map_or(self.value.len(), |(i, _)| at + i);
        self.set_selection(start, end);
    }

    // -- Boundaries ----------------------------------------------------------

    /// The nearest cluster boundary at or before `at`.
    fn snap(&self, at: usize) -> usize {
        let at = at.min(self.value.len());
        if at == self.value.len() {
            return at;
        }
        let mut last = 0;
        let mut i = 0;
        while i < at {
            last = i;
            i = next_cluster(&self.value, i);
        }
        if i == at { at } else { last }
    }

    fn prev(&self, at: usize) -> usize {
        let mut last = 0;
        let mut i = 0;
        while i < at {
            last = i;
            i = next_cluster(&self.value, i);
        }
        last
    }

    fn next(&self, at: usize) -> usize {
        next_cluster(&self.value, at)
    }

    /// Byte length of each character the caret steps over, for assistive
    /// technology. AccessKit counts lengths in a byte each, so a cluster
    /// longer than 255 bytes is reported in pieces.
    pub fn character_lengths(&self) -> Vec<u8> {
        let mut lengths = Vec::new();
        let mut at = 0;
        while at < self.value.len() {
            let next = self.next(at);
            let mut rest = next - at;
            while rest > 0 {
                // Split only at a char boundary.
                let mut piece = rest.min(255);
                while !self.value.is_char_boundary(next - rest + piece) {
                    piece -= 1;
                }
                lengths.push(piece as u8);
                rest -= piece;
            }
            at = next;
        }
        lengths
    }

    /// Start of the word before `at`, skipping spaces and punctuation first.
    fn word_start(&self, at: usize) -> usize {
        let mut start = 0;
        let mut seen_word = false;
        for (i, c) in self.value[..at].char_indices().rev() {
            if is_word(c) {
                seen_word = true;
                start = i;
            } else if seen_word {
                break;
            }
        }
        start
    }

    fn word_end(&self, at: usize) -> usize {
        let after = &self.value[at..];
        let mut seen_word = false;
        for (i, c) in after.char_indices() {
            if is_word(c) {
                seen_word = true;
            } else if seen_word {
                return at + i;
            }
        }
        self.value.len()
    }

    // -- Editing -------------------------------------------------------------

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            value: self.value.clone(),
            anchor: self.anchor,
            head: self.head,
        }
    }

    /// Record an undo step unless this edit continues the same run.
    fn remember(&mut self, run: Option<Run>) {
        if run.is_none() || run != self.run {
            self.undo.push(self.snapshot());
            if self.undo.len() > UNDO_DEPTH {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.run = run;
    }

    /// Replace `range` with `text`, leaving the caret after it.
    fn splice(&mut self, range: Range<usize>, text: &str) {
        self.value.replace_range(range.clone(), text);
        let at = range.start + text.len();
        self.anchor = at;
        self.head = at;
        self.marked = None;
    }

    /// Type `text` over the selection (or the marked text).
    pub fn insert(&mut self, text: &str) {
        let text = single_line(text);
        let range = self.marked.clone().unwrap_or_else(|| self.selection());
        // A space ends the typing run, so Undo takes back a word at a time.
        let run = (!text.contains(' ') && range.is_empty()).then_some(Run::Typing);
        self.remember(run);
        self.splice(range, &text);
    }

    /// Paste clipboard text, flattened to one line.
    pub fn paste(&mut self, text: &str) {
        let text = text
            .split(['\r', '\n'])
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        self.remember(None);
        let range = self.marked.clone().unwrap_or_else(|| self.selection());
        self.splice(range, &text);
    }

    fn delete_range(&mut self, range: Range<usize>) -> Edit {
        if range.is_empty() {
            return Edit::Handled;
        }
        self.remember(Some(Run::Deleting));
        self.splice(range, "");
        Edit::Changed
    }

    fn restore(&mut self, s: Snapshot) {
        self.value = s.value;
        self.anchor = s.anchor.min(self.value.len());
        self.head = s.head.min(self.value.len());
        self.marked = None;
        self.run = None;
    }

    pub fn undo(&mut self) -> bool {
        let Some(s) = self.undo.pop() else {
            return false;
        };
        self.redo.push(self.snapshot());
        self.restore(s);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(s) = self.redo.pop() else {
            return false;
        };
        self.undo.push(self.snapshot());
        self.restore(s);
        true
    }

    /// Apply an editing key. `key` uses GPUI key names; `typed` is the
    /// keystroke's printable character, if any.
    pub fn key(&mut self, key: &str, typed: Option<&str>, m: Mods) -> Edit {
        let len = self.value.len();
        let sel = self.selection();
        let head = self.head;
        match key {
            "a" if m.cmd => {
                self.select_all();
                Edit::Moved
            }
            "c" if m.cmd => {
                if sel.is_empty() {
                    Edit::Handled
                } else {
                    Edit::Copy(self.selected_text().to_owned())
                }
            }
            "x" if m.cmd => {
                if sel.is_empty() {
                    return Edit::Handled;
                }
                let text = self.selected_text().to_owned();
                self.remember(None);
                self.splice(sel, "");
                Edit::Cut(text)
            }
            "v" if m.cmd => Edit::Paste,
            "z" if m.cmd => {
                let done = if m.shift { self.redo() } else { self.undo() };
                if done { Edit::Changed } else { Edit::Handled }
            }
            "y" if m.cmd && !m.line => {
                if self.redo() {
                    Edit::Changed
                } else {
                    Edit::Handled
                }
            }
            "backspace" | "delete" if !sel.is_empty() => self.delete_range(sel),
            "backspace" => {
                let from = if m.line {
                    0
                } else if m.word {
                    self.word_start(head)
                } else {
                    self.prev(head)
                };
                self.delete_range(from..head)
            }
            "delete" => {
                let to = if m.line {
                    len
                } else if m.word {
                    self.word_end(head)
                } else {
                    self.next(head)
                };
                self.delete_range(head..to)
            }
            "left" | "right" | "home" | "end" | "up" | "down" => {
                let target = match key {
                    "home" | "up" => 0,
                    "end" | "down" => len,
                    "left" if m.line => 0,
                    "right" if m.line => len,
                    "left" if m.word => self.word_start(head),
                    "right" if m.word => self.word_end(head),
                    "left" if !m.shift && !sel.is_empty() => sel.start,
                    "right" if !m.shift && !sel.is_empty() => sel.end,
                    "left" => self.prev(head),
                    _ => self.next(head),
                };
                if m.shift {
                    self.head = target;
                    self.run = None;
                } else {
                    self.set_selection(target, target);
                }
                Edit::Moved
            }
            _ => {
                let Some(text) = typed.filter(|t| !t.is_empty() && !m.cmd) else {
                    return Edit::Ignored;
                };
                if text.chars().any(char::is_control) {
                    return Edit::Ignored;
                }
                self.insert(text);
                Edit::Changed
            }
        }
    }

    // -- Platform text input (UTF-16) -----------------------------------------

    pub fn offset_to_utf16(&self, at: usize) -> usize {
        self.value[..at.min(self.value.len())]
            .chars()
            .map(char::len_utf16)
            .sum()
    }

    pub fn byte_from_utf16(&self, at: usize) -> usize {
        let mut units = 0;
        for (i, c) in self.value.char_indices() {
            if units >= at {
                return i;
            }
            units += c.len_utf16();
        }
        self.value.len()
    }

    pub fn range_to_utf16(&self, r: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(r.start)..self.offset_to_utf16(r.end)
    }

    pub fn range_from_utf16(&self, r: &Range<usize>) -> Range<usize> {
        let (a, b) = (self.byte_from_utf16(r.start), self.byte_from_utf16(r.end));
        a.min(b)..a.max(b)
    }

    pub fn len_utf16(&self) -> usize {
        self.offset_to_utf16(self.value.len())
    }

    /// Text in a UTF-16 range, with the range actually returned.
    pub fn text_for_utf16(&self, r: &Range<usize>) -> (String, Range<usize>) {
        let bytes = self.range_from_utf16(r);
        (
            self.value[bytes.clone()].to_owned(),
            self.range_to_utf16(&bytes),
        )
    }

    /// The selection in UTF-16 units and whether the caret is at its start.
    pub fn selected_utf16(&self) -> (Range<usize>, bool) {
        (
            self.range_to_utf16(&self.selection()),
            self.head < self.anchor,
        )
    }

    pub fn set_selected_utf16(&mut self, r: &Range<usize>) {
        let bytes = self.range_from_utf16(r);
        self.set_selection(bytes.start, bytes.end);
    }

    pub fn marked_utf16(&self) -> Option<Range<usize>> {
        self.marked.as_ref().map(|r| self.range_to_utf16(r))
    }

    /// Accept the composition as typed text.
    pub fn unmark(&mut self) {
        self.marked = None;
    }

    /// Insert committed text from the platform over `range` (UTF-16), the
    /// marked text or the selection.
    pub fn replace_utf16(&mut self, range: Option<&Range<usize>>, text: &str) {
        let range = range
            .map(|r| self.range_from_utf16(r))
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.selection());
        let text = single_line(text);
        if self.marked.is_none() {
            self.remember(None);
        }
        self.splice(range, &text);
        self.run = None;
    }

    /// Replace with uncommitted IME text and mark it. `selected` is relative
    /// to the new text, in UTF-16 units.
    pub fn replace_and_mark_utf16(
        &mut self,
        range: Option<&Range<usize>>,
        text: &str,
        selected: Option<&Range<usize>>,
    ) {
        let range = range
            .map(|r| self.range_from_utf16(r))
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.selection());
        if self.marked.is_none() {
            self.remember(None);
        }
        let text = single_line(text);
        self.value.replace_range(range.clone(), &text);
        let start = range.start;
        self.marked = (!text.is_empty()).then(|| start..start + text.len());
        let (a, b) = match selected {
            Some(sel) => {
                let base = self.offset_to_utf16(start);
                let units = text.encode_utf16().count();
                (
                    self.byte_from_utf16(base + sel.start.min(units)),
                    self.byte_from_utf16(base + sel.end.min(units)),
                )
            }
            None => (start + text.len(), start + text.len()),
        };
        self.anchor = a.min(b);
        self.head = a.max(b);
        self.run = None;
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '\''
}

/// Line breaks become spaces and other control characters are dropped.
fn single_line(text: &str) -> String {
    text.chars()
        .filter_map(|c| match c {
            '\n' | '\r' | '\t' => Some(' '),
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect()
}

/// Characters that attach to the one before them: combining marks, joiners,
/// variation selectors, emoji modifiers and tags. A small approximation of
/// extended grapheme clusters, enough that one Backspace or arrow press
/// treats "é", a flag or a family emoji as one character.
fn extends(c: char) -> bool {
    matches!(c as u32,
        0x0300..=0x036F
        | 0x0483..=0x0489
        | 0x0591..=0x05BD
        | 0x0610..=0x061A
        | 0x064B..=0x065F
        | 0x0900..=0x0903
        | 0x093A..=0x094F
        | 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E
        | 0x1AB0..=0x1AFF
        | 0x1DC0..=0x1DFF
        | 0x200C | 0x200D
        | 0x20D0..=0x20FF
        | 0x3099 | 0x309A
        | 0xFE00..=0xFE0F
        | 0xFE20..=0xFE2F
        | 0x1F3FB..=0x1F3FF
        | 0xE0020..=0xE007F
        | 0xE0100..=0xE01EF)
}

fn regional(c: char) -> bool {
    matches!(c as u32, 0x1F1E6..=0x1F1FF)
}

/// Byte offset of the cluster boundary after `at`.
fn next_cluster(text: &str, at: usize) -> usize {
    let mut chars = text[at.min(text.len())..].char_indices();
    let Some((_, first)) = chars.next() else {
        return text.len();
    };
    let mut prev = first;
    let mut pairs = usize::from(regional(first));
    for (i, c) in chars {
        let joined = prev == '\u{200D}';
        let flag = regional(c) && regional(prev) && !pairs.is_multiple_of(2);
        if !(extends(c) || joined || flag) {
            return at + i;
        }
        if regional(c) {
            pairs += 1;
        }
        prev = c;
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn character_lengths_follow_the_caret() {
        let f = TextField::new("e\u{301}🇯🇵👩\u{200D}👩\u{200D}👧東");
        let lengths = f.character_lengths();
        assert_eq!(lengths, vec![3, 8, 18, 3]);
        assert_eq!(
            lengths.iter().map(|&l| l as usize).sum::<usize>(),
            f.value.len()
        );
        assert!(TextField::new("").character_lengths().is_empty());
        let long = "a".to_owned() + &"\u{301}".repeat(200);
        let lengths = TextField::new(&long).character_lengths();
        assert_eq!(
            lengths.iter().map(|&l| l as usize).sum::<usize>(),
            long.len()
        );
        assert!(lengths.len() == 2);
    }

    fn none() -> Mods {
        Mods::default()
    }
    fn shift() -> Mods {
        Mods {
            shift: true,
            ..none()
        }
    }
    fn word() -> Mods {
        Mods {
            word: true,
            ..none()
        }
    }
    fn cmd() -> Mods {
        Mods {
            cmd: true,
            line: true,
            ..none()
        }
    }

    fn typed(f: &mut TextField, text: &str) {
        for c in text.chars() {
            let s = c.to_string();
            f.key(&s, Some(&s), none());
        }
    }

    #[test]
    fn typing_replaces_the_initial_selection() {
        let mut f = TextField::new("old");
        assert_eq!(f.selection(), 0..3);
        typed(&mut f, "new");
        assert_eq!(f.value, "new");
        assert_eq!(f.selection(), 3..3);
    }

    #[test]
    fn caret_moves_and_inserts_in_the_middle() {
        let mut f = TextField::default();
        f.insert("héllo");
        f.key("left", None, none());
        f.key("left", None, none());
        f.key("x", Some("x"), none());
        assert_eq!(f.value, "hélxlo");
        assert_eq!(&f.value[..f.caret()], "hélx");
        f.key("home", None, none());
        f.key("delete", None, none());
        assert_eq!(f.value, "élxlo");
        f.key("end", None, none());
        f.key("backspace", None, none());
        assert_eq!(f.value, "élxl");
    }

    #[test]
    fn shift_extends_and_arrows_collapse_a_partial_selection() {
        let mut f = TextField::new("morning walks");
        f.key("home", None, none());
        f.key("right", None, shift());
        f.key("right", None, shift());
        assert_eq!(f.selected_text(), "mo");
        // Plain → collapses to the selection's end, not one past it.
        assert_eq!(f.key("right", None, none()), Edit::Moved);
        assert_eq!(f.selection(), 2..2);
        f.key(
            "right",
            None,
            Mods {
                shift: true,
                word: true,
                ..none()
            },
        );
        assert_eq!(f.selected_text(), "rning");
        f.key(
            "left",
            None,
            Mods {
                shift: true,
                ..none()
            },
        );
        assert_eq!(f.selected_text(), "rnin");
        f.key("end", None, shift());
        assert_eq!(f.selected_text(), "rning walks");
        f.key("left", None, none());
        assert_eq!(f.selection(), 2..2);
        // Typing over a partial selection replaces only that part.
        f.key("end", None, none());
        f.key(
            "left",
            None,
            Mods {
                shift: true,
                word: true,
                ..none()
            },
        );
        typed(&mut f, "runs");
        assert_eq!(f.value, "morning runs");
        // Selecting backwards past the anchor flips direction.
        f.key("left", None, shift());
        f.key("right", None, shift());
        f.key("right", None, shift());
        assert_eq!(f.selection(), 12..12);
    }

    #[test]
    fn word_and_line_deletion() {
        let mut f = TextField::default();
        f.insert("long morning  walks");
        f.key("backspace", None, word());
        assert_eq!(f.value, "long morning  ");
        f.key("left", None, word());
        assert_eq!(&f.value[..f.caret()], "long ");
        f.key("backspace", None, cmd());
        assert_eq!(f.value, "morning  ");
        f.key("delete", None, word());
        assert_eq!(f.value, "  ");
        let mut f = TextField::default();
        f.insert("feeds.example.com/rss");
        f.key("left", None, word());
        assert_eq!(&f.value[f.caret()..], "rss");
        f.key("left", None, word());
        assert_eq!(&f.value[f.caret()..], "com/rss");
        f.key("delete", None, cmd());
        assert_eq!(f.value, "feeds.example.");
    }

    #[test]
    fn copy_cut_and_paste_use_the_selection() {
        let mut f = TextField::new("pod list");
        assert_eq!(f.key("c", None, cmd()), Edit::Copy("pod list".into()));
        f.key("end", None, none());
        assert_eq!(f.key("c", None, cmd()), Edit::Handled);
        assert_eq!(f.key("x", None, cmd()), Edit::Handled);
        f.key(
            "left",
            None,
            Mods {
                shift: true,
                word: true,
                ..none()
            },
        );
        assert_eq!(f.key("x", None, cmd()), Edit::Cut("list".into()));
        assert_eq!(f.value, "pod ");
        assert_eq!(f.key("v", Some("v"), cmd()), Edit::Paste);
        f.paste("  casts\r\n and more \n");
        assert_eq!(f.value, "pod casts and more");
        assert_eq!(f.key("f1", None, none()), Edit::Ignored);
        assert_eq!(f.key("q", Some("q"), cmd()), Edit::Ignored);
        f.key("a", None, cmd());
        assert_eq!(f.key("backspace", None, none()), Edit::Changed);
        assert_eq!(f.value, "");
        assert_eq!(f.key("backspace", None, none()), Edit::Handled);
    }

    #[test]
    fn undo_takes_back_typing_by_word_and_redo_replays() {
        let mut f = TextField::default();
        typed(&mut f, "late night");
        f.key("backspace", None, none());
        f.key("backspace", None, none());
        assert_eq!(f.value, "late nig");
        f.key("z", None, cmd());
        assert_eq!(f.value, "late night");
        f.key("z", None, cmd());
        assert_eq!(f.value, "late ");
        f.key("z", None, cmd());
        assert_eq!(f.value, "late");
        f.key("z", None, cmd());
        assert_eq!(f.value, "");
        assert_eq!(f.key("z", None, cmd()), Edit::Handled);
        f.key(
            "z",
            None,
            Mods {
                shift: true,
                ..cmd()
            },
        );
        assert_eq!(f.value, "late");
        typed(&mut f, "r");
        assert!(!f.redo());
    }

    #[test]
    fn clusters_move_and_delete_as_one_character() {
        let flag = "🇫🇷";
        let family = "👨\u{200D}👩\u{200D}👧";
        let e = "e\u{301}";
        let mut f = TextField::default();
        f.insert(&format!("a{flag}{family}{e}"));
        f.key("backspace", None, none());
        assert_eq!(f.value, format!("a{flag}{family}"));
        f.key("left", None, none());
        assert_eq!(&f.value[f.caret()..], family);
        f.key("backspace", None, none());
        assert_eq!(f.value, format!("a{family}"));
        let mut g = TextField::default();
        g.insert("🇫🇷🇩🇪");
        g.key("left", None, none());
        assert_eq!(&g.value[g.caret()..], "🇩🇪");
        // A mouse position inside a cluster snaps to its start.
        g.place(5, false);
        assert_eq!(g.caret(), 0);
    }

    #[test]
    fn mouse_places_drags_and_double_clicks() {
        let mut f = TextField::new("open the feed");
        f.place(5, false);
        assert_eq!(f.selection(), 5..5);
        f.place(8, true);
        assert_eq!(f.selected_text(), "the");
        f.place(2, true);
        assert_eq!(f.selected_text(), "en ");
        f.select_word_at(10);
        assert_eq!(f.selected_text(), "feed");
        f.select_word_at(4);
        assert_eq!(f.selected_text(), " ");
        f.select_word_at(13);
        assert_eq!(f.selected_text(), "feed");
        f.place(99, false);
        assert_eq!(f.caret(), 13);
    }

    #[test]
    fn ime_composition_marks_then_commits() {
        let mut f = TextField::default();
        f.insert("A🙂Z");
        // Replace the emoji (UTF-16 1..3) with marked text, selection inside it.
        f.replace_and_mark_utf16(Some(&(1..3)), "é🙂", Some(&(1..3)));
        assert_eq!(f.value, "Aé🙂Z");
        assert_eq!(f.marked(), Some(1..7));
        assert_eq!(f.selection(), 3..7);
        assert_eq!(f.marked_utf16(), Some(1..4));
        assert!(f.composing());
        f.replace_and_mark_utf16(None, "漢", Some(&(1..1)));
        assert_eq!(f.value, "A漢Z");
        assert_eq!(f.selection(), 4..4);
        f.replace_utf16(None, "漢字");
        assert_eq!(f.value, "A漢字Z");
        assert!(!f.composing());
        assert_eq!(f.selected_utf16(), (3..3, false));
        assert_eq!(f.text_for_utf16(&(1..3)), ("漢字".into(), 1..3));
        assert_eq!(f.len_utf16(), 4);
        // An empty composition removes the marked text.
        f.replace_and_mark_utf16(None, "x", None);
        f.replace_and_mark_utf16(None, "", Some(&(0..0)));
        assert_eq!(f.value, "A漢字Z");
        assert!(!f.composing());
        // The whole composition is one undo step.
        f.key("z", None, cmd());
        assert_eq!(f.value, "A漢字Z");
        f.key("z", None, cmd());
        assert_eq!(f.value, "A🙂Z");
        f.set_selected_utf16(&(3..99));
        assert_eq!(f.selected_text(), "Z");
    }

    #[test]
    fn values_stay_on_one_line() {
        let mut f = TextField::new("a\nb\u{7}");
        assert_eq!(f.value, "a b");
        f.replace_utf16(None, "x\ty");
        assert_eq!(f.value, "x y");
        f.select_all();
        f.paste("pasted\ndraft");
        assert_eq!(f.value, "pasted draft");
        assert_eq!(f.caret(), f.value.len());
    }
}
