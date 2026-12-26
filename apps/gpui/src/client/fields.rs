//! Text fields in the Client: which field has the keyboard, the editing keys,
//! commit, cancel and losing focus, unsaved-draft bookkeeping for the docked
//! editors, and the field element itself. The editing rules live in
//! `text.rs`; drawing, mouse and IME geometry in `input.rs`.

use super::Client;
use super::drafts;
use super::editors::name_clash;
use super::input::{FieldColors, FieldText};
use super::session::send;
use super::text::{Edit, Mods, TextField};
use gpui::{prelude::*, *};

/// Docked editor fields: cleared when the editor closes or changes item.
pub const DOCK_FIELDS: [&str; 7] = drafts::FIELDS;

/// Fields in the View editor that apply a condition when committed or left.
pub const FILTER_FIELDS: [&str; 5] = ["view-text", "view-from", "view-to", "view-min", "view-max"];

/// Editing modifiers on this platform, and the key with macOS's Control
/// shortcuts (⌃A, ⌃E, ⌃B, ⌃F, ⌃H, ⌃D) mapped to the keys they stand for.
fn platform_key<'a>(key: &'a str, m: &Modifiers) -> (&'a str, Mods) {
    if cfg!(target_os = "macos") {
        let mods = Mods {
            cmd: m.platform,
            word: m.alt,
            line: m.platform,
            shift: m.shift,
        };
        if m.control && !m.platform && !m.alt {
            let mapped = match key {
                "a" => Some("home"),
                "e" => Some("end"),
                "b" => Some("left"),
                "f" => Some("right"),
                "h" => Some("backspace"),
                "d" => Some("delete"),
                "p" => Some("up"),
                "n" => Some("down"),
                _ => None,
            };
            if let Some(mapped) = mapped {
                return (
                    mapped,
                    Mods {
                        shift: m.shift,
                        ..Mods::default()
                    },
                );
            }
        }
        (key, mods)
    } else {
        (
            key,
            Mods {
                cmd: m.control,
                word: m.control,
                line: false,
                shift: m.shift,
            },
        )
    }
}

impl Client {
    pub(super) fn begin_edit(&mut self, name: &'static str, value: &str) {
        self.fields.insert(name, TextField::new(value));
        self.input.errors.remove(name);
        self.editing = Some(name);
    }

    pub(super) fn field_value(&self, name: &str) -> String {
        self.fields
            .get(name)
            .map(|f| f.trimmed().to_owned())
            .unwrap_or_default()
    }

    /// Route a key to the field being edited. Returns true when consumed.
    pub(super) fn field_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(name) = self.editing else {
            return false;
        };
        let k = &event.keystroke;
        let (key, m) = platform_key(k.key.as_str(), &k.modifiers);
        let composing = self.fields.get(name).is_some_and(TextField::composing);
        match key {
            // Return or Escape that reach here mid-composition accept it.
            "enter" | "escape" if composing => {
                if let Some(f) = self.fields.get_mut(name) {
                    f.unmark();
                }
                self.field_changed(name);
                cx.notify();
                return true;
            }
            "enter" => {
                self.commit_field(name, window, cx);
                return true;
            }
            "escape" => {
                self.cancel_field(name, window, cx);
                return true;
            }
            "tab" => {
                self.blur_field(name, window, cx);
                return false;
            }
            _ => {}
        }
        let field = self.fields.entry(name).or_default();
        let edit = field.key(key, k.key_char.as_deref(), m);
        self.apply_field_edit(name, edit, m.cmd, window, cx)
    }

    pub(super) fn edit_menu(
        &mut self,
        key: &str,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(name) = self.editing {
            let edit = self.fields.entry(name).or_default().key(
                key,
                None,
                Mods {
                    cmd: true,
                    shift,
                    ..Default::default()
                },
            );
            self.apply_field_edit(name, edit, true, window, cx);
        }
    }

    fn apply_field_edit(
        &mut self,
        name: &'static str,
        edit: Edit,
        command: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let consumed = match edit {
            Edit::Changed => {
                self.field_changed(name);
                true
            }
            Edit::Moved | Edit::Handled => true,
            Edit::Copy(text) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                true
            }
            Edit::Cut(text) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                self.field_changed(name);
                true
            }
            Edit::Paste => {
                if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    self.fields.entry(name).or_default().paste(&text);
                    self.field_changed(name);
                }
                true
            }
            // Keep shortcuts such as ⌘Q and ⌘W; swallow other keys while typing.
            Edit::Ignored => return !command,
        };
        if let Some(focused) = window.focused(cx) {
            window.notify_text_input_changed(&focused);
        }
        cx.notify();
        consumed
    }

    /// The value changed: mirror it where the shell reads it and keep a
    /// draft of docked editor text.
    pub(super) fn field_changed(&mut self, name: &'static str) {
        let value = self
            .fields
            .get(name)
            .map(|f| f.value.clone())
            .unwrap_or_default();
        if name == "prompt"
            && let Some(prompt) = self.prompt.as_mut()
        {
            prompt.value = value.clone();
        }
        if name == "subscribe" {
            self.subscribe_input = value;
        }
        self.input.errors.remove(name);
        self.keep_draft(name);
    }

    fn draft_scope(&self) -> Option<(String, String)> {
        Some((
            drafts::scope(&self.library.source)?,
            self.dock.clone().filter(|d| !d.is_empty())?,
        ))
    }

    /// The saved draft of a docked editor field, if any.
    pub(super) fn draft(&self, name: &str) -> Option<&str> {
        let (library, target) = self.draft_scope()?;
        self.input.drafts.get(&library, name, &target)
    }

    fn keep_draft(&mut self, name: &'static str) {
        if !drafts::FIELDS.contains(&name) {
            return;
        }
        let Some((library, target)) = self.draft_scope() else {
            return;
        };
        let Some(field) = self.fields.get(name).filter(|f| !f.composing()) else {
            return;
        };
        let value = field.value.clone();
        let saved = self.field_base(name);
        let changed = if saved.as_deref().map(str::trim) == Some(value.trim()) {
            self.input.drafts.clear(&library, name, &target)
        } else {
            self.input
                .drafts
                .set(&library, name, &target, &value, drafts::now_ms())
        };
        if changed {
            self.input.drafts.save();
        }
    }

    pub(super) fn forget_draft(&mut self, name: &'static str) {
        if let Some((library, target)) = self.draft_scope()
            && self.input.drafts.clear(&library, name, &target)
        {
            self.input.drafts.save();
        }
    }

    /// Drop the drafts of a View or Playlist that is being deleted.
    pub(super) fn forget_drafts_for(&mut self, target: &str) {
        if let Some(library) = drafts::scope(&self.library.source)
            && self.input.drafts.clear_target(&library, target)
        {
            self.input.drafts.save();
        }
    }

    /// The text a docked field shows: what is being typed, else the draft,
    /// else the saved value.
    pub(super) fn dock_text(&self, name: &str) -> String {
        if let Some(f) = self.fields.get(name) {
            return f.value.clone();
        }
        if let Some(d) = self.draft(name) {
            return d.to_owned();
        }
        self.field_base(name).unwrap_or_default()
    }

    /// A docked field is open: being edited, or holding a restored draft.
    pub(super) fn dock_open(&self, name: &str) -> bool {
        self.fields.contains_key(name) || self.draft(name).is_some()
    }

    /// A docked field's text differs from the saved value.
    pub(super) fn dock_unsaved(&self, name: &str) -> bool {
        self.dock_open(name)
            && self.field_base(name).as_deref().map(str::trim) != Some(self.dock_text(name).trim())
    }

    /// Forget docked fields when the editor closes or shows another item.
    /// Their drafts stay on disk.
    pub(super) fn reset_dock_fields(&mut self) {
        for name in DOCK_FIELDS {
            self.fields.remove(name);
            self.input.errors.remove(name);
        }
        if self.editing.is_some_and(|e| DOCK_FIELDS.contains(&e)) {
            self.editing = None;
        }
        self.input.selecting = None;
        self.input.custom_length = None;
        self.input.pending.clear();
    }

    /// The field lost the keyboard (Tab, or a press elsewhere). Conditions
    /// in the View editor apply, as a native form applies on change.
    pub(super) fn blur_field(
        &mut self,
        name: &'static str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editing != Some(name) {
            return;
        }
        if let Some(f) = self.fields.get_mut(name)
            && f.composing()
        {
            f.unmark();
            self.field_changed(name);
        }
        self.editing = None;
        self.input.selecting = None;
        if FILTER_FIELDS.contains(&name) && self.fields.contains_key(name) {
            self.apply_filter_field(name);
        }
        cx.notify();
    }

    pub(super) fn commit_field(
        &mut self,
        name: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(f) = self.fields.get_mut(name) {
            f.unmark();
        }
        let value = if DOCK_FIELDS.contains(&name) {
            self.dock_text(name).trim().to_owned()
        } else {
            self.field_value(name)
        };
        match name {
            "prompt" => {
                if let Some(prompt) = self.prompt.take() {
                    let mut submitted = prompt.clone();
                    submitted.value = value;
                    if submitted.kind == "rename" {
                        self.show_toast(format!("Renamed to “{}”", submitted.value.trim()), true);
                    }
                    submitted.submit();
                }
                self.editing = None;
                self.focus.focus(window, cx);
            }
            "subscribe" => {
                if value.starts_with("http://") || value.starts_with("https://") {
                    send("subscribeFeed", "", &value, 0.);
                } else if !value.is_empty() {
                    send("directorySearch", "", &value, 0.);
                }
            }
            "view-name" | "playlist-name" => {
                let Some(t) = self.docked() else { return };
                let id = t.focus_key.clone();
                if value.is_empty() {
                    self.input.errors.insert(name, "Enter a name.".into());
                    cx.notify();
                    return;
                }
                let clash = if name == "view-name" {
                    name_clash(
                        t.views.iter().map(|v| (v.id.as_str(), v.name.as_str())),
                        &value,
                        &id,
                    )
                    .map(|c| format!("A View named “{c}” already exists."))
                } else {
                    name_clash(
                        t.playlists.iter().map(|v| (v.id.as_str(), v.name.as_str())),
                        &value,
                        &id,
                    )
                    .map(|c| format!("A Playlist named “{c}” already exists."))
                };
                if let Some(clash) = clash {
                    self.input.errors.insert(name, clash);
                    cx.notify();
                    return;
                }
                let unchanged = self.field_base(name).as_deref() == Some(value.as_str());
                if !unchanged {
                    if name == "view-name" {
                        let renamed = value.clone();
                        self.edit_view(&id, move |v| v.name = renamed);
                    } else {
                        send("rename", &id, &value, 0.);
                    }
                    self.show_toast(format!("Renamed to “{value}”"), true);
                }
                self.fields.remove(name);
                self.forget_draft(name);
                self.editing = None;
                self.focus.focus(window, cx);
            }
            _ if FILTER_FIELDS.contains(&name) => {
                if self.apply_filter_field(name) {
                    self.editing = None;
                    self.focus.focus(window, cx);
                }
            }
            _ => self.editing = None,
        }
        cx.notify();
    }

    pub(super) fn cancel_field(
        &mut self,
        name: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editing = None;
        self.input.selecting = None;
        self.fields.remove(name);
        self.input.errors.remove(name);
        match name {
            "prompt" => self.prompt = None,
            "subscribe" => {
                self.panel = super::session::PanelState::None;
                send("closePanel", "", "", 0.);
            }
            _ if DOCK_FIELDS.contains(&name) => self.forget_draft(name),
            _ => {}
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// A dialog that takes the keyboard is showing, in the order `overlay` picks one.
    pub(super) fn dialog_open(&self) -> bool {
        self.confirm.is_some()
            || self.prompt.is_some()
            || self.shortcuts
            || self.connection_modal()
            || (self.docked().is_none()
                && !matches!(
                    self.panel,
                    super::session::PanelState::None | super::session::PanelState::Tools(_)
                ))
    }

    /// Keys for a field being edited or a dialog go through the window root,
    /// which routes them (`handle_overlay_key`). When editing starts or a dialog
    /// opens, move the keyboard there, so a control left behind the dialog, such
    /// as an Up next handle or a slider, stops acting on Up, Down and Return, and
    /// assistive technology follows the field (`aria_active_descendant`) instead
    /// of the control behind it. Tab can still move into the dialog afterwards.
    ///
    /// When the focused control itself goes away, such as the welcome screen's
    /// buttons once a Library opens, GPUI leaves nothing focused and sends keys
    /// past the root's handler. The root takes the keyboard back then too.
    pub(super) fn settle_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.input.focus_lost.is_none() {
            self.input.focus_lost = Some(cx.on_focus_lost(window, |this, window, cx| {
                this.focus.focus(window, cx);
            }));
        }
        let dialog = self.dialog_open();
        let opened = dialog && !self.input.dialog;
        self.input.dialog = dialog;
        self.settle_question(window, cx);
        if self.is_asked() {
            return;
        }
        if (opened || self.editing.is_some() || window.focused(cx).is_none())
            && !self.focus.is_focused(window)
        {
            self.focus.focus(window, cx);
        }
    }

    /// A focusable single-line field.
    pub(super) fn field(
        &self,
        name: &'static str,
        label: &str,
        placeholder: &str,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.field_showing(name, label, placeholder, String::new(), cx)
    }

    /// A field that shows `shown` until it is edited.
    pub(super) fn field_showing(
        &self,
        name: &'static str,
        label: &str,
        placeholder: &str,
        shown: String,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.colors;
        let editing = self.editing == Some(name);
        let field = self
            .fields
            .get(name)
            .cloned()
            .unwrap_or_else(|| TextField::new(shown));
        let value = field.value.clone();
        let error = self.input.errors.get(name).cloned();
        let colors = FieldColors {
            ink: rgb(p.ink).into(),
            muted: rgb(p.secondary).into(),
            caret: rgb(p.accent).into(),
            selection: rgb(p.tint).into(),
        };
        let text = FieldText::new(
            cx.entity(),
            name,
            field,
            SharedString::from(placeholder.to_owned()),
            editing,
            self.input.selecting == Some(name),
            self.input.scroll(name),
            colors,
        );
        let border = if error.is_some() {
            p.warning
        } else if editing {
            p.accent
        } else {
            p.rule
        };
        let shown = value.clone();
        div()
            .id(SharedString::from(format!("field-{name}")))
            .role(Role::TextInput)
            .aria_label(label.to_owned())
            .aria_value(value)
            .aria_placeholder(placeholder.to_owned())
            .when_some(error, |s, e| s.aria_description(e))
            // The window root keeps the keyboard while a field is edited, so
            // the field reports itself as the focused node.
            .when(editing, |s| s.aria_active_descendant())
            .tab_index(0)
            .w_full()
            .min_w_0()
            .px_3()
            .h(px(32. * p.zoom.max(1.)))
            .flex()
            .items_center()
            .rounded_md()
            .border_1()
            .border_color(rgb(border))
            .when(editing, |s| s.border_2())
            .bg(rgb(p.rail))
            .cursor_text()
            .focus_visible(move |s| s.border_2().border_color(rgb(p.accent)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    this.field_mouse_down(name, &shown, e, window, cx)
                }),
            )
            // Keyboard activation of a focused field starts editing with
            // everything selected.
            .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                if this.editing != Some(name) && e.is_keyboard() {
                    let value = this
                        .fields
                        .get(name)
                        .map(|f| f.value.clone())
                        .unwrap_or_default();
                    this.fields.insert(name, TextField::new(value));
                    this.editing = Some(name);
                    this.focus.focus(window, cx);
                    cx.notify();
                }
            }))
            .child(div().flex_1().min_w_0().overflow_hidden().child(text))
    }

    /// A field's validation message, drawn under it.
    pub(super) fn field_error(&self, names: &[&str]) -> Option<Div> {
        let p = self.colors;
        let text = names
            .iter()
            .find_map(|n| self.input.errors.get(n).cloned())?;
        Some(
            div()
                .text_color(rgb(p.warning))
                .text_size(px(12. * p.zoom))
                .child(text),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // `gpui::*` brings its own `test` attribute; these are plain unit tests.
    use core::prelude::v1::test;

    #[test]
    fn macos_control_shortcuts_map_to_movement() {
        let ctrl = Modifiers {
            control: true,
            ..Default::default()
        };
        let (key, m) = platform_key("a", &ctrl);
        if cfg!(target_os = "macos") {
            assert_eq!(key, "home");
            assert!(!m.cmd);
        } else {
            assert_eq!(key, "a");
            assert!(m.cmd && m.word && !m.line);
        }
        let cmd = Modifiers {
            platform: true,
            ..Default::default()
        };
        let (key, m) = platform_key("left", &cmd);
        assert_eq!(key, "left");
        assert_eq!(m.line, cfg!(target_os = "macos"));
    }
}
