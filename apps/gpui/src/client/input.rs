//! The text field element: it shapes the value, draws the selection, IME
//! marked text and caret, scrolls long values to keep the caret in view, maps
//! mouse positions to offsets for caret placement and drag selection, and
//! registers the Client as the platform input handler so IME composition,
//! dead keys, dictation and the character palette reach the field.

use super::Client;
use super::drafts::Drafts;
use super::text::TextField;
use gpui::{prelude::*, *};
use std::collections::HashMap;
use std::ops::Range;
use std::time::Instant;

/// Where a field was last painted, for mouse and IME geometry.
struct Layout {
    line: ShapedLine,
    bounds: Bounds<Pixels>,
    scroll: Pixels,
    /// The placeholder was drawn, not the value.
    placeholder: bool,
}

/// Text field and editor state that is not part of the field values.
#[derive(Default)]
pub struct InputState {
    layouts: HashMap<&'static str, Layout>,
    /// A drag selection is in progress in this field.
    pub(super) selecting: Option<&'static str>,
    pub(super) drafts: Drafts,
    /// Validation messages by field.
    pub(super) errors: HashMap<&'static str, String>,
    /// The View whose Length shows exact fields before any value is set.
    pub(super) custom_length: Option<String>,
    /// Views sent to the session and not yet seen in a snapshot, so quick
    /// successive edits build on each other instead of the stale snapshot.
    pub(super) pending: Vec<(podlist_core::domain::types::View, Instant)>,
    /// A dialog had the keyboard at the last frame; see `Client::settle_focus`.
    pub(super) dialog: bool,
    /// Returns the keyboard to the window root when the focused control goes away.
    pub(super) focus_lost: Option<Subscription>,
}

impl InputState {
    pub fn load() -> Self {
        Self {
            drafts: Drafts::load(),
            ..Default::default()
        }
    }

    pub(super) fn scroll(&self, name: &str) -> Pixels {
        self.layouts.get(name).map_or(px(0.), |l| l.scroll)
    }

    /// The byte offset under a window position, clamped to the field.
    pub(super) fn index_at(&self, name: &str, position: Point<Pixels>) -> Option<usize> {
        let l = self.layouts.get(name)?;
        if l.placeholder {
            return Some(0);
        }
        let x = position.x - l.bounds.left() + l.scroll;
        if x <= px(0.) {
            return Some(0);
        }
        Some(l.line.closest_index_for_x(x))
    }

    fn bounds_for(
        &self,
        name: &str,
        field: &TextField,
        range: Range<usize>,
    ) -> Option<Bounds<Pixels>> {
        let l = self.layouts.get(name)?;
        if l.placeholder != field.value.is_empty()
            || (!l.placeholder && l.line.text.as_ref() != field.value.as_str())
        {
            return None;
        }
        let x = |i: usize| {
            if l.placeholder {
                px(0.)
            } else {
                l.line.x_for_index(i)
            }
        };
        Some(Bounds::from_corners(
            point(l.bounds.left() + x(range.start) - l.scroll, l.bounds.top()),
            point(l.bounds.left() + x(range.end) - l.scroll, l.bounds.bottom()),
        ))
    }
}

/// Colours for a field, from the palette.
#[derive(Clone, Copy)]
pub struct FieldColors {
    pub ink: Hsla,
    pub muted: Hsla,
    pub caret: Hsla,
    pub selection: Hsla,
}

pub struct FieldText {
    client: Entity<Client>,
    name: &'static str,
    field: TextField,
    placeholder: SharedString,
    editing: bool,
    selecting: bool,
    scroll: Pixels,
    colors: FieldColors,
}

impl FieldText {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        client: Entity<Client>,
        name: &'static str,
        field: TextField,
        placeholder: SharedString,
        editing: bool,
        selecting: bool,
        scroll: Pixels,
        colors: FieldColors,
    ) -> Self {
        Self {
            client,
            name,
            field,
            placeholder,
            editing,
            selecting,
            scroll,
            colors,
        }
    }
}

pub struct Prepaint {
    line: ShapedLine,
    scroll: Pixels,
    top: Pixels,
    selection: Option<PaintQuad>,
    caret: Option<PaintQuad>,
}

impl Element for FieldText {
    type RequestLayoutState = ();
    type PrepaintState = Prepaint;

    fn id(&self) -> Option<ElementId> {
        Some("field-text".into())
    }

    /// The field's text as an AccessKit text run inside the field's text
    /// input node. Without a run, AT-SPI offers no Text interface, so Orca
    /// cannot read what was typed, and UI Automation has no text pattern.
    fn a11y_role(&self) -> Option<accesskit::Role> {
        Some(accesskit::Role::TextRun)
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        node.set_value(self.field.value.clone());
        node.set_character_lengths(self.field.character_lengths());
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        _cx: &mut App,
    ) -> Self::PrepaintState {
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let empty = self.field.value.is_empty();
        let (text, color) = if empty {
            (self.placeholder.clone(), self.colors.muted)
        } else {
            (
                SharedString::from(self.field.value.clone()),
                self.colors.ink,
            )
        };
        let base = TextRun {
            len: text.len(),
            font: style.font(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = match self.field.marked().filter(|_| !empty) {
            Some(marked) => [
                TextRun {
                    len: marked.start,
                    ..base.clone()
                },
                TextRun {
                    len: marked.end - marked.start,
                    underline: Some(UnderlineStyle {
                        color: Some(color),
                        thickness: px(1.),
                        wavy: false,
                    }),
                    ..base.clone()
                },
                TextRun {
                    len: text.len() - marked.end,
                    ..base
                },
            ]
            .into_iter()
            .filter(|r| r.len > 0)
            .collect(),
            None => vec![base],
        };
        let line = window
            .text_system()
            .shape_line(text, font_size, &runs, None);
        let line_height = window.line_height();
        let width = bounds.size.width;
        let caret_x = if empty {
            px(0.)
        } else {
            line.x_for_index(self.field.caret())
        };
        // Keep the caret inside the field while editing a long value.
        let mut scroll = if self.editing { self.scroll } else { px(0.) };
        if self.editing {
            if caret_x - scroll > width - px(2.) {
                scroll = caret_x - width + px(2.);
            }
            if caret_x < scroll {
                scroll = caret_x;
            }
            let most = if empty {
                px(0.)
            } else {
                (line.width - width + px(2.)).max(px(0.))
            };
            scroll = scroll.min(most).max(px(0.));
        }
        let top = bounds.top() + (bounds.size.height - line_height) / 2.;
        let sel = self.field.selection();
        let selection = (self.editing && !empty && !sel.is_empty()).then(|| {
            fill(
                Bounds::from_corners(
                    point(bounds.left() + line.x_for_index(sel.start) - scroll, top),
                    point(
                        bounds.left() + line.x_for_index(sel.end) - scroll,
                        top + line_height,
                    ),
                ),
                self.colors.selection,
            )
        });
        let caret = (self.editing && sel.is_empty()).then(|| {
            fill(
                Bounds::new(
                    point(bounds.left() + caret_x - scroll, top),
                    size(px(1.5), line_height),
                ),
                self.colors.caret,
            )
        });
        Prepaint {
            line,
            scroll,
            top,
            selection,
            caret,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let name = self.name;
        if self.editing
            && let Some(focused) = window.focused(cx)
        {
            window.handle_input(
                &focused,
                ElementInputHandler::new(bounds, self.client.clone()),
                cx,
            );
        }
        let line = std::mem::take(&mut prepaint.line);
        let scroll = prepaint.scroll;
        let top = prepaint.top;
        let line_height = window.line_height();
        let selection = prepaint.selection.take();
        let caret = prepaint.caret.take();
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if let Some(q) = selection {
                window.paint_quad(q);
            }
            let _ = line.paint(
                point(bounds.left() - scroll, top),
                line_height,
                TextAlign::Left,
                None,
                window,
                cx,
            );
            if let Some(q) = caret {
                window.paint_quad(q);
            }
        });
        if self.selecting {
            // Follow the pointer outside the field until the button is released.
            let client = self.client.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble && e.pressed_button == Some(MouseButton::Left) {
                    client.update(cx, |c, cx| c.field_drag(name, e.position, cx));
                }
            });
            let client = self.client.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble {
                    client.update(cx, |c, cx| {
                        c.input.selecting = None;
                        cx.notify();
                    });
                }
            });
        }
        if self.editing {
            // A press anywhere else ends editing, like a native field losing focus.
            let client = self.client.clone();
            let field = bounds.dilate(px(12.));
            window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && !field.contains(&e.position) {
                    client.update(cx, |c, cx| c.blur_field(name, window, cx));
                }
            });
        }
        let placeholder = self.field.value.is_empty();
        self.client.update(cx, |c, _| {
            c.input.layouts.insert(
                name,
                Layout {
                    line,
                    bounds,
                    scroll,
                    placeholder,
                },
            );
        });
    }
}

impl Client {
    fn editing_field(&self) -> Option<&TextField> {
        self.fields.get(self.editing?)
    }

    /// A press in a field: start editing, then place the caret, select a
    /// word (double click) or everything (triple click).
    pub(super) fn field_mouse_down(
        &mut self,
        name: &'static str,
        shown: &str,
        e: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(other) = self.editing.filter(|other| *other != name) {
            self.blur_field(other, window, cx);
        }
        self.fields
            .entry(name)
            .or_insert_with(|| TextField::new(shown));
        self.editing = Some(name);
        self.focus.focus(window, cx);
        window.prevent_default();
        let at = self.input.index_at(name, e.position);
        if let Some(f) = self.fields.get_mut(name) {
            let at = at.unwrap_or(f.value.len());
            match e.click_count {
                0 | 1 => f.place(at, e.modifiers.shift),
                2 => f.select_word_at(at),
                _ => f.select_all(),
            }
        }
        self.input.selecting = (e.click_count <= 1).then_some(name);
        cx.notify();
    }

    fn field_drag(&mut self, name: &'static str, position: Point<Pixels>, cx: &mut Context<Self>) {
        if self.input.selecting != Some(name) || self.editing != Some(name) {
            return;
        }
        let Some(at) = self.input.index_at(name, position) else {
            return;
        };
        if let Some(f) = self.fields.get_mut(name) {
            f.place(at, true);
            cx.notify();
        }
    }

    /// A change made by the platform's text input.
    fn platform_edit(&mut self, edit: impl FnOnce(&mut TextField), cx: &mut Context<Self>) {
        let Some(name) = self.editing else {
            return;
        };
        let field = self.fields.entry(name).or_default();
        let before = field.value.clone();
        edit(field);
        if field.value != before {
            self.field_changed(name);
        }
        cx.notify();
    }
}

impl EntityInputHandler for Client {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let (text, actual) = self.editing_field()?.text_for_utf16(&range);
        *adjusted = Some(actual);
        Some(text)
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let (range, reversed) = self.editing_field()?.selected_utf16();
        Some(UTF16Selection { range, reversed })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.editing_field()?.marked_utf16()
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.platform_edit(TextField::unmark, cx);
        if let Some(name) = self.editing {
            self.field_changed(name);
        }
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.platform_edit(|f| f.replace_utf16(range.as_ref(), text), cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.platform_edit(
            |f| f.replace_and_mark_utf16(range.as_ref(), new_text, new_selected_range.as_ref()),
            cx,
        );
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        _element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let name = self.editing?;
        let field = self.fields.get(name)?;
        self.input
            .bounds_for(name, field, field.range_from_utf16(&range_utf16))
    }

    fn selection_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range_utf16, element_bounds, window, cx)
            .into_iter()
            .collect()
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let name = self.editing?;
        let at = self.input.index_at(name, point)?;
        Some(self.fields.get(name)?.offset_to_utf16(at))
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.platform_edit(|f| f.set_selected_utf16(&range_utf16), cx);
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.editing_field()?.len_utf16())
    }

    fn accepts_text_input(&self, _window: &mut Window, _cx: &mut Context<Self>) -> bool {
        self.editing.is_some()
    }
}
