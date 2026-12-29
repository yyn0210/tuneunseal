//! Minimal multi-line text area adapted from the single-line `TextInput`
//! (selection, clipboard, IME composition, Enter for new lines).

use std::ops::Range;

use gpui::{
    actions, div, fill, hsla, point, prelude::*, px, relative, size, App, Bounds, ClipboardItem,
    Context, CursorStyle, Element, ElementId, ElementInputHandler, Entity, EntityInputHandler,
    FocusHandle, Focusable, GlobalElementId, Hsla, InspectorElementId, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, Rgba, ShapedLine,
    SharedString, Style, TextRun, UTF16Selection, UnderlineStyle, Window,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::widgets::text_input::{
    Backspace, Copy, Cut, Delete, End, Home, Left, Paste, Right, SelectAll, SelectLeft,
    SelectRight, ShowCharacterPalette,
};

actions!(text_area, [InsertNewline]);

pub struct TextArea {
    focus_handle: FocusHandle,
    content: SharedString,
    placeholder: SharedString,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    line_starts: Vec<usize>,
    last_layouts: Vec<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    is_selecting: bool,
    font_size: Pixels,
    line_height: Pixels,
    min_lines: usize,
    text_color: Hsla,
    placeholder_color: Hsla,
    cursor_color: Hsla,
    selection_color: Rgba,
}

impl TextArea {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        cx: &mut Context<Self>,
        placeholder: &str,
        initial: &str,
        font_size: Pixels,
        text_color: Rgba,
        placeholder_color: Rgba,
        cursor_color: Rgba,
        selection_color: Rgba,
    ) -> Self {
        let line_height = px((f32::from(font_size) + 8.0).max(24.0));
        Self {
            focus_handle: cx.focus_handle(),
            content: initial.to_string().into(),
            placeholder: placeholder.to_string().into(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            line_starts: vec![0],
            last_layouts: Vec::new(),
            last_bounds: None,
            is_selecting: false,
            font_size,
            line_height,
            min_lines: 6,
            text_color: text_color.into(),
            placeholder_color: placeholder_color.into(),
            cursor_color: cursor_color.into(),
            selection_color,
        }
    }

    pub fn text(&self) -> String {
        self.content.to_string()
    }

    pub fn set_colors(
        &mut self,
        text_color: Rgba,
        placeholder_color: Rgba,
        cursor_color: Rgba,
        selection_color: Rgba,
        cx: &mut Context<Self>,
    ) {
        self.text_color = text_color.into();
        self.placeholder_color = placeholder_color.into();
        self.cursor_color = cursor_color.into();
        self.selection_color = selection_color;
        cx.notify();
    }

    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let normalized = normalize_newlines(text);
        self.content = normalized.into();
        self.selected_range = self.content.len()..self.content.len();
        self.selection_reversed = false;
        self.marked_range = None;
        self.last_layouts.clear();
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), window, cx);
        } else {
            self.move_to(self.selected_range.start, window, cx);
        }
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), window, cx);
        } else {
            self.move_to(self.selected_range.end, window, cx);
        }
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
        self.select_to(self.content.len(), window, cx);
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        let line = self.line_index_for_offset(self.cursor_offset());
        let start = self.line_starts.get(line).copied().unwrap_or(0);
        self.move_to(start, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        let line = self.line_index_for_offset(self.cursor_offset());
        let content = self.content.to_string();
        let starts = line_starts(&content);
        let start = starts.get(line).copied().unwrap_or(0);
        let end = content[start..]
            .find('\n')
            .map(|len| start + len)
            .unwrap_or(content.len());
        self.move_to(end, window, cx);
    }

    fn insert_newline(&mut self, _: &InsertNewline, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_text_in_range(None, "\n", window, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let prev = self.previous_boundary(self.cursor_offset());
            if self.cursor_offset() == prev {
                return;
            }
            self.select_to(prev, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let next = self.next_boundary(self.cursor_offset());
            if self.cursor_offset() == next {
                return;
            }
            self.select_to(next, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.is_selecting = true;
        window.request_virtual_keyboard();
        if event.modifiers.shift {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        } else {
            self.move_to(self.index_for_mouse_position(event.position), window, cx);
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _window: &mut Window, _cx: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        }
    }

    fn show_character_palette(
        &mut self,
        _: &ShowCharacterPalette,
        window: &mut Window,
        _: &mut Context<Self>,
    ) {
        window.show_character_palette();
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.replace_text_in_range(None, &normalize_newlines(&text), window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx);
        }
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn line_index_for_offset(&self, offset: usize) -> usize {
        let content = self.content.to_string();
        let starts = line_starts(&content);
        starts.partition_point(|start| *start <= offset).saturating_sub(1)
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        let (Some(bounds), Some(starts)) = (self.last_bounds.as_ref(), self.last_layouts.first().map(|_| self.line_starts.clone())) else {
            return 0;
        };
        if starts.is_empty() {
            return 0;
        }
        if position.y < bounds.top() {
            return 0;
        }
        let line_height = f32::from(self.line_height).max(1.0);
        let relative_y = f32::from(position.y - bounds.top());
        let line_index = ((relative_y / line_height).floor() as usize).min(self.last_layouts.len() - 1);
        let Some(line) = self.last_layouts.get(line_index) else {
            return self.content.len();
        };
        let local = line.closest_index_for_x(position.x - bounds.left());
        let start = starts.get(line_index).copied().unwrap_or(0);
        (start + local).min(self.content.len())
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset;
        } else {
            self.selected_range.end = offset;
        }
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }
        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;
        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }
        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(idx, _)| (idx < offset).then_some(idx))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(idx, _)| (idx > offset).then_some(idx))
            .unwrap_or(self.content.len())
    }
}

fn normalize_newlines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

fn line_starts(content: &str) -> Vec<usize> {
    let mut starts = vec![0usize];
    for (index, byte) in content.bytes().enumerate() {
        if byte == b'\n' {
            starts.push(index + 1);
        }
    }
    starts
}

fn line_bounds(content: &str, starts: &[usize], line_index: usize) -> (usize, usize) {
    let start = starts.get(line_index).copied().unwrap_or(content.len());
    let end = starts
        .get(line_index + 1)
        .map(|next| next.saturating_sub(1))
        .unwrap_or(content.len());
    (start.min(content.len()), end.min(content.len()).max(start.min(content.len())))
}

fn multiline_bounds_for_range(
    content: &str,
    line_height: Pixels,
    range: Range<usize>,
    bounds: Bounds<Pixels>,
    mut x_for_line_offset: impl FnMut(usize, usize) -> Option<Pixels>,
) -> Bounds<Pixels> {
    let starts = line_starts(content);
    let content_len = content.len();
    let start = range.start.min(content_len);
    let end = range.end.min(content_len).max(start);
    let start_line = starts
        .partition_point(|line_start| *line_start <= start)
        .saturating_sub(1);
    let end_line = starts
        .partition_point(|line_start| *line_start <= end)
        .saturating_sub(1);
    let mut x_at = |line_index: usize, offset: usize| -> Pixels {
        let line_start = starts.get(line_index).copied().unwrap_or(0);
        x_for_line_offset(line_index, offset.saturating_sub(line_start)).unwrap_or(px(0.0))
    };
    let left = bounds.left() + x_at(start_line, start);
    let right = bounds.left() + x_at(end_line, end);
    let top = bounds.top() + line_height * start_line as f32;
    let bottom = bounds.top() + line_height * (end_line + 1) as f32;
    Bounds::from_corners(point(left, top), point(right, bottom))
}

impl EntityInputHandler for TextArea {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        let start = range.start.min(self.content.len());
        let end = range.end.min(self.content.len());
        let range = start..end;
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_range = self.range_from_utf16(&range_utf16);
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());
        let start = range.start.min(self.content.len());
        let end = range.end.min(self.content.len());
        let range = start..end;
        let new_text = normalize_newlines(new_text);
        self.content =
            (self.content[0..range.start].to_owned() + &new_text + &self.content[range.end..])
                .into();
        self.selected_range = range.start + new_text.len()..range.start + new_text.len();
        self.selection_reversed = false;
        self.marked_range.take();
        self.last_layouts.clear();
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());
        let start = range.start.min(self.content.len());
        let end = range.end.min(self.content.len());
        let range = start..end;
        let new_text = normalize_newlines(new_text);
        self.content =
            (self.content[0..range.start].to_owned() + &new_text + &self.content[range.end..])
                .into();
        if !new_text.is_empty() {
            self.marked_range = Some(range.start..range.start + new_text.len());
        } else {
            self.marked_range = None;
        }
        let insertion_start_utf16 = self.offset_to_utf16(range.start);
        let inserted_length_utf16 = new_text.encode_utf16().count();
        self.selected_range = new_selected_range_utf16
            .map(|selected| {
                self.range_from_utf16(
                    &(insertion_start_utf16 + selected.start.min(inserted_length_utf16)
                        ..insertion_start_utf16 + selected.end.min(inserted_length_utf16)),
                )
            })
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());
        self.selection_reversed = false;
        self.last_layouts.clear();
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.range_from_utf16(&range_utf16);
        // Layouts are cleared on edits and hold the placeholder line when content
        // is empty. Fall back to the element bounds (and current line geometry)
        // instead of returning `None`, which leaves the Windows IME candidate
        // window at its default position.
        Some(multiline_bounds_for_range(
            &self.content,
            self.line_height,
            range,
            bounds,
            |line_index, offset| {
                let line = self.last_layouts.get(line_index)?;
                Some(line.x_for_index(offset))
            },
        ))
    }

    fn selection_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range_utf16, bounds, window, cx)
            .into_iter()
            .collect()
    }

    fn character_index_for_point(
        &mut self,
        point: gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let bounds = self.last_bounds?;
        let local = bounds.localize(&point)?;
        if self.content.is_empty() {
            return Some(0);
        }
        let line_height = f32::from(self.line_height).max(1.0);
        let line_index =
            ((f32::from(local.y).max(0.0) / line_height).floor() as usize).min(self.last_layouts.len().saturating_sub(1));
        let line = self.last_layouts.get(line_index)?;
        let content = self.content.to_string();
        let starts = line_starts(&content);
        let start = starts.get(line_index).copied().unwrap_or(0);
        let local_index = line.closest_index_for_x(local.x);
        Some(self.offset_to_utf16((start + local_index).min(content.len())))
    }
}

struct TextAreaElement {
    input: Entity<TextArea>,
}

struct PrepaintState {
    lines: Vec<ShapedLine>,
    selection: Vec<PaintQuad>,
    cursor: Option<PaintQuad>,
}

impl Element for TextAreaElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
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
        let input = self.input.read(cx);
        let line_count = input.content.split('\n').count().max(input.min_lines);
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = px(f32::from(input.line_height) * line_count as f32).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let content = input.content.to_string();
        let selected_range = input.selected_range.clone();
        let cursor = input.cursor_offset();
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line_height = f32::from(input.line_height);
        let is_empty = content.is_empty();
        let display_content = if is_empty {
            input.placeholder.to_string()
        } else {
            content.clone()
        };
        let starts = line_starts(&content);
        let mut lines = Vec::new();
        let mut selection = Vec::new();
        let line_count = display_content.split('\n').count().max(1);
        for line_index in 0..line_count {
            let (line_start, line_end) = if is_empty {
                (0, display_content.len())
            } else {
                line_bounds(&content, &starts, line_index)
            };
            let text: &str = if is_empty {
                &display_content
            } else {
                &content[line_start..line_end]
            };
            let color = if is_empty {
                input.placeholder_color
            } else {
                style.color
            };
            let run = TextRun {
                len: text.len(),
                font: style.font(),
                color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let runs = if !is_empty {
                if let Some(marked) = input.marked_range.as_ref() {
                    let global_start = line_start;
                    let global_end = line_end;
                    let mark_start = marked.start.clamp(global_start, global_end) - global_start;
                    let mark_end = marked.end.clamp(global_start, global_end) - global_start;
                    if mark_end > mark_start {
                        vec![
                            TextRun {
                                len: mark_start,
                                ..run.clone()
                            },
                            TextRun {
                                len: mark_end - mark_start,
                                underline: Some(UnderlineStyle {
                                    color: Some(run.color),
                                    thickness: px(1.0),
                                    wavy: false,
                                }),
                                ..run.clone()
                            },
                            TextRun {
                                len: text.len() - mark_end,
                                ..run
                            },
                        ]
                        .into_iter()
                        .filter(|run| run.len > 0)
                        .collect()
                    } else {
                        vec![run]
                    }
                } else {
                    vec![run]
                }
            } else {
                vec![run]
            };
            let line = window
                .text_system()
                .shape_line(text.to_string().into(), font_size, &runs, None);
            if !is_empty && !selected_range.is_empty() {
                let start = selected_range.start.clamp(line_start, line_end);
                let end = selected_range.end.clamp(line_start, line_end);
                if end > start {
                    let x1 = line.x_for_index(start - line_start);
                    let x2 = line.x_for_index(end - line_start);
                    selection.push(fill(
                        Bounds::new(
                            point(
                                bounds.left() + x1,
                                bounds.top() + px(line_index as f32 * line_height),
                            ),
                            size(x2 - x1, input.line_height),
                        ),
                        input.selection_color,
                    ));
                }
            }
            lines.push(line);
        }
        let cursor_quad = if selected_range.is_empty() {
            let line_index = if is_empty {
                0
            } else {
                starts
                    .partition_point(|start| *start <= cursor)
                    .saturating_sub(1)
                    .min(lines.len().saturating_sub(1))
            };
            let line = lines.get(line_index);
            let line_start = starts.get(line_index).copied().unwrap_or(0);
            let local = cursor.saturating_sub(line_start);
            let x = line.map(|line| line.x_for_index(local)).unwrap_or(px(0.));
            Some(fill(
                Bounds::new(
                    point(
                        bounds.left() + x,
                        bounds.top() + px(line_index as f32 * line_height),
                    ),
                    size(px(2.), input.line_height),
                ),
                input.cursor_color,
            ))
        } else {
            None
        };
        PrepaintState {
            lines,
            selection,
            cursor: cursor_quad,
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
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        for quad in prepaint.selection.drain(..) {
            window.paint_quad(quad);
        }
        let line_height = self.input.read(cx).line_height;
        let lines = std::mem::take(&mut prepaint.lines);
        for (index, line) in lines.iter().enumerate() {
            let origin = point(bounds.left(), bounds.top() + line_height * index as f32);
            line.paint(origin, line_height, gpui::TextAlign::Left, None, window, cx)
                .ok();
        }
        if focus_handle.is_focused(window) {
            if let Some(cursor) = prepaint.cursor.take() {
                window.paint_quad(cursor);
            }
        }
        let starts = line_starts(&self.input.read(cx).content);
        self.input.update(cx, |input, _cx| {
            input.last_layouts = lines;
            input.line_starts = starts;
            input.last_bounds = Some(bounds);
        });
    }
}

impl Render for TextArea {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .w_full()
            .key_context("TextArea")
            .track_focus(&self.focus_handle(cx))
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::insert_newline))
            .on_action(cx.listener(Self::show_character_palette))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .line_height(self.line_height)
            .text_size(self.font_size)
            .text_color(self.text_color)
            .overflow_hidden()
            .child(TextAreaElement { input: cx.entity() })
    }
}

impl Focusable for TextArea {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

#[allow(dead_code)]
fn _keep_imports_used() -> Hsla {
    hsla(0., 0., 0., 0.)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_bounds() -> Bounds<Pixels> {
        Bounds::new(point(px(40.0), px(80.0)), size(px(320.0), px(180.0)))
    }

    #[test]
    fn multiline_bounds_fall_back_to_line_start_without_layouts() {
        let bounds = test_bounds();
        let empty = multiline_bounds_for_range("", px(24.0), 0..0, bounds, |_, _| None);
        assert_eq!(empty.left(), bounds.left());
        assert_eq!(empty.top(), bounds.top());
        assert_eq!(empty.right(), bounds.left());
        assert_eq!(empty.bottom(), bounds.top() + px(24.0));

        // Stale layouts after an edit still use current line geometry.
        let stale = multiline_bounds_for_range("ab\ncd", px(24.0), 3..5, bounds, |_, _| None);
        assert_eq!(stale.left(), bounds.left());
        assert_eq!(stale.right(), bounds.left());
        assert_eq!(stale.top(), bounds.top() + px(24.0));
        assert_eq!(stale.bottom(), bounds.top() + px(48.0));
    }

    #[test]
    fn multiline_bounds_map_line_offsets_and_clamp_ranges() {
        let bounds = test_bounds();
        // Line 0 has "ab" (width 2*10), line 1 has "cd" (offset 3..5).
        let x_at = |line_index: usize, offset: usize| Some(px((line_index * 100 + offset * 10) as f32));
        let range = multiline_bounds_for_range("ab\ncd", px(24.0), 1..4, bounds, x_at);
        assert_eq!(range.left(), bounds.left() + px(10.0));
        assert_eq!(range.top(), bounds.top());
        assert_eq!(range.right(), bounds.left() + px(110.0));
        assert_eq!(range.bottom(), bounds.top() + px(48.0));

        let clamped = multiline_bounds_for_range("ab\ncd", px(24.0), 4..99, bounds, x_at);
        assert_eq!(clamped.left(), bounds.left() + px(110.0));
        assert_eq!(clamped.right(), bounds.left() + px(120.0));
        assert_eq!(clamped.top(), bounds.top() + px(24.0));
        assert_eq!(clamped.bottom(), bounds.top() + px(48.0));
    }

    #[test]
    fn multiline_bounds_handle_empty_content_and_trailing_newline() {
        let bounds = test_bounds();
        let x_at = |_line_index: usize, offset: usize| Some(px(offset as f32 * 10.0));

        let empty = multiline_bounds_for_range("", px(24.0), 0..0, bounds, x_at);
        assert_eq!(empty.left(), bounds.left());
        assert_eq!(empty.right(), bounds.left());
        assert_eq!(empty.top(), bounds.top());
        assert_eq!(empty.bottom(), bounds.top() + px(24.0));

        let trailing = multiline_bounds_for_range("a\n", px(24.0), 2..2, bounds, x_at);
        assert_eq!(trailing.left(), bounds.left());
        assert_eq!(trailing.right(), bounds.left());
        assert_eq!(trailing.top(), bounds.top() + px(24.0));
        assert_eq!(trailing.bottom(), bounds.top() + px(48.0));
    }

    #[test]
    fn line_helpers_handle_multibyte_lines() {
        let content = "你好\n世界";
        let starts = line_starts(content);
        assert_eq!(starts, vec![0, 7]);
        assert_eq!(line_bounds(content, &starts, 0), (0, 6));
        assert_eq!(line_bounds(content, &starts, 1), (7, content.len()));
    }
}
