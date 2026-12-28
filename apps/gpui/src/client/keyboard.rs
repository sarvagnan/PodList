//! Keyboard navigation in a virtualized Episode list. Only the selected row
//! owns these handles. Jump requests remain bounded even for a huge Library.
use super::*;

const WIDE: &[usize] = &[0, 1, 2, 3, 4, 5];
const COMPACT: &[usize] = &[2, 3, 5];

pub(super) struct ListKeys {
    pub actions: [FocusHandle; 6],
    typed: String,
    at: Instant,
    start: usize,
    request: u64,
}

impl ListKeys {
    pub fn new(cx: &App) -> Self {
        Self {
            actions: std::array::from_fn(|_| cx.focus_handle().tab_index(-1)),
            typed: String::new(),
            at: Instant::now(),
            start: 0,
            request: 0,
        }
    }

    pub fn clear(&mut self) {
        self.typed.clear();
        self.request = self.request.wrapping_add(1);
    }

    fn query(&self, lib: &Library, scanned: usize) {
        if lib.total == 0 || scanned >= lib.total {
            return;
        }
        let id = format!("[{},{},{}]", lib.generation, self.request, scanned);
        send(
            "titleJump",
            &id,
            &self.typed,
            ((self.start + scanned) % lib.total) as f64,
        );
    }
}

impl Client {
    pub(super) fn list_keys_enabled(&self) -> bool {
        self.page.is_none()
            && !self.expanded
            && !self.timeline_tab
            && !self.sidebar_sheet
            && !self.menu
            && (self.three_pane() || !self.inspector_visible())
            && self.docked().is_none()
    }

    pub(super) fn title_match(
        &mut self,
        generation: u64,
        request: u64,
        index: Option<usize>,
        scanned: usize,
        cx: &mut Context<Self>,
    ) {
        if generation != self.library.generation
            || self.keys.request != request
            || self.keys.typed.is_empty()
        {
            return;
        }
        if let Some(row) = index {
            self.select_match(row, cx);
        } else if scanned > 0 {
            self.keys.query(&self.library, scanned);
        }
    }

    pub(super) fn list_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let k = &event.keystroke;
        let Some(selected) = self.selected else {
            return false;
        };
        if !self.list_keys_enabled()
            || k.modifiers.alt
            || k.modifiers.control
            || k.modifiers.platform
        {
            self.keys.clear();
            return false;
        }
        let actions = if self.wide_actions() { WIDE } else { COMPACT };
        let active = actions
            .iter()
            .position(|&i| self.keys.actions[i].is_focused(window));
        if !self.focus.is_focused(window) && active.is_none() {
            return false;
        }
        let key = k.key.as_str();
        if matches!(key, "left" | "right") && self.current().is_some() {
            self.keys.clear();
            let cell = active.map_or(0, |n| n + 1);
            let next = if key == "left" {
                cell.saturating_sub(1)
            } else {
                (cell + 1).min(actions.len())
            };
            if next == 0 {
                self.focus.focus(window, cx);
            } else {
                self.keys.actions[actions[next - 1]].focus(window, cx);
            }
            return true;
        }
        if active.is_some() && key == "escape" {
            self.focus.focus(window, cx);
            return true;
        }
        let continued =
            !self.keys.typed.is_empty() && self.keys.at.elapsed() < Duration::from_millis(700);
        let letter = if key == "space" && continued {
            " "
        } else {
            key
        };
        if letter.chars().count() != 1 {
            self.keys.clear();
            return false;
        }
        if !continued {
            self.keys.clear();
            self.keys.start = selected + 1;
        }
        self.keys.request = self.keys.request.wrapping_add(1);
        self.keys.typed.push_str(letter);
        self.keys.at = Instant::now();
        self.keys.query(&self.library, 0);
        true
    }
}
