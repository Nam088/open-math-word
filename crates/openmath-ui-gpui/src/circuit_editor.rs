//! Interactive circuit editor: drag parts from the palette onto a grid, drag them around,
//! draw wires, edit labels, then copy the diagram into Word.
//!
//! Dragging is tracked by the editor itself (mouse down, move, up), the same way wires are
//! drawn: GPUI's drag and drop never started inside the modal dialog. Placed parts follow
//! the pointer live, and wire ends and part terminals snap onto nearby connection points.

use std::{cell::Cell, rc::Rc};

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, AppContext as _, Bounds, ClipboardItem, Context, ElementId, Entity, EventEmitter,
    FocusHandle, Focusable as _, FontWeight, Hsla, Image, ImageFormat, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement as _, PathBuilder, Pixels, Point, Render, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, canvas, div, fill, point,
    px, size,
};

use crate::circuit::{
    Circuit, CircuitDoc, CircuitTemplate, Item, Part, paint_prims, render_circuit, snap,
};
use crate::design::Design;
use crate::figures::{FigureKind, Subject};
use crate::i18n::tr;

/// Pixels per grid unit on the editing canvas.
const UNIT: f32 = 26.0;
const CANVAS_W: f32 = 800.0;
const CANVAS_H: f32 = 338.0;
const UNDO_LIMIT: usize = 60;
/// How close (grid units) a wire end or part terminal must come to a connection point to
/// snap onto it.
const SNAP_REACH: f32 = 0.7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    Select,
    Wire,
}

/// What a palette chip drops onto the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NewItem {
    Part(Part),
    Dot,
    Text,
}

impl NewItem {
    /// The item as it would be drawn, centred on the origin.
    fn sample(self) -> Item {
        match self {
            Self::Part(part) => Item::Part {
                part,
                a: [-2.0, 0.0],
                b: [2.0, 0.0],
                label: part.default_label().to_owned(),
                side: 1.0,
            },
            Self::Dot => Item::Dot { at: [0.0, 0.0] },
            Self::Text => Item::Text {
                at: [0.0, 0.0],
                text: "A".to_owned(),
            },
        }
    }
}

/// A drag in progress.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Drag {
    /// A palette chip being carried to the grid.
    New(NewItem),
    /// A placed item following the pointer. `grab` is the pointer's offset from the item's
    /// centre; `moved` stays false for a plain click, so it leaves no undo step.
    Move {
        idx: usize,
        grab: [f32; 2],
        moved: bool,
    },
}

/// Tells the workspace the diagram went to the clipboard, so it can report and close.
pub(crate) enum CircuitEditorEvent {
    Copied,
}

pub(crate) struct CircuitEditor {
    doc: CircuitDoc,
    /// Dialog tab: which templates and parts are offered.
    subject: Subject,
    selected: Option<usize>,
    tool: Tool,
    /// Wire being drawn: start and current end (already snapped).
    wire: Option<([f32; 2], [f32; 2])>,
    drag: Option<Drag>,
    /// Pointer position in window coordinates, for the palette drag preview.
    pointer: Point<Pixels>,
    /// Connection point the pointer would snap to right now, highlighted on the grid.
    snap_target: Option<[f32; 2]>,
    /// Set when the selection changed without a window at hand; the next render fills the
    /// label field.
    label_needs_sync: bool,
    undo: Vec<CircuitDoc>,
    canvas_bounds: Rc<Cell<Bounds<Pixels>>>,
    label_input: Entity<InputState>,
    focus: FocusHandle,
    _label_sub: Subscription,
}

impl EventEmitter<CircuitEditorEvent> for CircuitEditor {}

impl CircuitEditor {
    pub(crate) fn new(template: usize, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let label_input = cx.new(|cx| InputState::new(window, cx).placeholder("R₁"));
        let label_sub = cx.subscribe_in(&label_input, window, |this, state, event, _, cx| {
            if !matches!(event, InputEvent::Change) {
                return;
            }
            let next = state.read(cx).value().to_string();
            match this.selected.and_then(|idx| this.doc.items.get_mut(idx)) {
                Some(Item::Part { label, .. } | Item::Text { text: label, .. })
                    if *label != next =>
                {
                    *label = next;
                    cx.notify();
                }
                Some(Item::Figure { fig }) if fig.label_list() != next => {
                    fig.set_labels(&next);
                    cx.notify();
                }
                _ => {}
            }
        });
        Self {
            doc: template_doc(template),
            subject: Subject::Circuit,
            selected: None,
            tool: Tool::Select,
            wire: None,
            drag: None,
            pointer: Point::default(),
            snap_target: None,
            label_needs_sync: false,
            undo: Vec::new(),
            canvas_bounds: Rc::new(Cell::new(Bounds::default())),
            label_input,
            focus: cx.focus_handle(),
            _label_sub: label_sub,
        }
    }

    fn to_grid(&self, pos: Point<Pixels>) -> [f32; 2] {
        let origin = self.canvas_bounds.get().origin;
        [
            f32::from(pos.x - origin.x) / UNIT,
            f32::from(pos.y - origin.y) / UNIT,
        ]
    }

    fn over_canvas(&self, pos: Point<Pixels>) -> bool {
        self.canvas_bounds.get().contains(&pos)
    }

    /// Where a wire end lands for pointer `p`: on a nearby connection point, else the grid.
    fn wire_point(&self, p: [f32; 2]) -> ([f32; 2], Option<[f32; 2]>) {
        match self.doc.nearest_terminal(p, SNAP_REACH, None) {
            Some(t) => (t, Some(t)),
            None => (snap(p), None),
        }
    }

    fn checkpoint(&mut self) {
        self.undo.push(self.doc.clone());
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
    }

    fn select(&mut self, idx: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = idx.filter(|i| *i < self.doc.items.len());
        let label = match self.selected.and_then(|i| self.doc.items.get(i)) {
            Some(Item::Part { label, .. } | Item::Text { text: label, .. }) => label.clone(),
            Some(Item::Figure { fig }) => fig.label_list(),
            _ => String::new(),
        };
        self.label_input
            .update(cx, |state, cx| state.set_value(label, window, cx));
        cx.notify();
    }

    fn edit_selected(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut CircuitDoc, usize),
    ) {
        if let Some(idx) = self.selected {
            self.checkpoint();
            f(&mut self.doc, idx);
            self.select(Some(idx), window, cx);
        }
    }

    fn delete_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(idx) = self.selected.filter(|i| *i < self.doc.items.len()) {
            self.checkpoint();
            self.doc.items.remove(idx);
            self.select(None, window, cx);
        }
    }

    fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(prev) = self.undo.pop() {
            self.doc = prev;
            self.select(None, window, cx);
        }
    }

    fn replace_doc(&mut self, doc: CircuitDoc, window: &mut Window, cx: &mut Context<Self>) {
        self.checkpoint();
        self.doc = doc;
        self.select(None, window, cx);
    }

    /// Moves item `idx` so its centre sits at `target` (grid units), snapped to the grid, or
    /// further so one of its terminals lands exactly on a nearby connection point.
    fn move_item_to(&mut self, idx: usize, target: [f32; 2]) -> bool {
        let Some(item) = self.doc.items.get(idx) else {
            return false;
        };
        let mid = item.mid();
        let mut delta = snap([target[0] - mid[0], target[1] - mid[1]]);
        let mut best: Option<([f32; 2], f32)> = None;
        for t in item.terminals() {
            let moved = [t[0] + delta[0], t[1] + delta[1]];
            if let Some(hit) = self.doc.nearest_terminal(moved, SNAP_REACH, Some(idx)) {
                let d = (hit[0] - moved[0]).hypot(hit[1] - moved[1]);
                if best.is_none_or(|(_, bd)| d < bd) {
                    best = Some(([hit[0] - moved[0], hit[1] - moved[1]], d));
                }
            }
        }
        self.snap_target = None;
        if let Some((fix, _)) = best {
            delta = [delta[0] + fix[0], delta[1] + fix[1]];
            if let Some(item) = self.doc.items.get(idx) {
                self.snap_target = item
                    .terminals()
                    .into_iter()
                    .map(|t| [t[0] + delta[0], t[1] + delta[1]])
                    .find(|t| self.doc.nearest_terminal(*t, 0.01, Some(idx)).is_some());
            }
        }
        if delta == [0.0, 0.0] {
            return false;
        }
        if let Some(item) = self.doc.items.get_mut(idx) {
            item.translate(delta);
        }
        true
    }

    fn on_canvas_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        let at = self.to_grid(event.position);
        match self.tool {
            Tool::Wire => {
                let (start, target) = self.wire_point(at);
                self.wire = Some((start, start));
                self.snap_target = target;
                cx.notify();
            }
            Tool::Select => {
                let hit = self.doc.hit(at);
                self.select(hit, window, cx);
                if let Some(idx) = hit {
                    let mid = self.doc.items[idx].mid();
                    self.checkpoint();
                    self.drag = Some(Drag::Move {
                        idx,
                        grab: [at[0] - mid[0], at[1] - mid[1]],
                        moved: false,
                    });
                }
            }
        }
    }

    fn on_pointer_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        self.pointer = event.position;
        let at = self.to_grid(event.position);
        let left_down = event.pressed_button == Some(MouseButton::Left);
        if (self.drag.is_some() || self.wire.is_some()) && !left_down {
            // The button came up outside the editor: end the gesture where it stands.
            self.finish_gesture(cx);
            return;
        }
        match self.drag {
            Some(Drag::Move { idx, grab, moved }) => {
                let target = [at[0] - grab[0], at[1] - grab[1]];
                if self.move_item_to(idx, target) && !moved {
                    self.drag = Some(Drag::Move {
                        idx,
                        grab,
                        moved: true,
                    });
                }
                cx.notify();
                return;
            }
            Some(Drag::New(_)) => {
                cx.notify();
                return;
            }
            None => {}
        }
        if let Some((start, _)) = self.wire {
            let (end, target) = self.wire_point(at);
            // A free end stays straight; an end on a connection point may bend into an L.
            let end = if target.is_some() {
                end
            } else if (end[0] - start[0]).abs() >= (end[1] - start[1]).abs() {
                [end[0], start[1]]
            } else {
                [start[0], end[1]]
            };
            self.wire = Some((start, end));
            self.snap_target = target;
            cx.notify();
        } else if self.tool == Tool::Wire && self.over_canvas(event.position) {
            let target = self.doc.nearest_terminal(at, SNAP_REACH, None);
            if target != self.snap_target {
                self.snap_target = target;
                cx.notify();
            }
        }
    }

    fn finish_gesture(&mut self, cx: &mut Context<Self>) {
        if let Some((a, b)) = self.wire.take()
            && a != b
        {
            self.checkpoint();
            self.doc.connect(a, b);
        }
        match self.drag.take() {
            Some(Drag::Move { moved: false, .. }) => {
                // A click, not a drag: drop the undo step taken on mouse down.
                self.undo.pop();
            }
            Some(Drag::Move { idx, .. }) => {
                for t in self
                    .doc
                    .items
                    .get(idx)
                    .map(Item::terminals)
                    .unwrap_or_default()
                {
                    self.doc.add_junction_dot(t);
                }
            }
            Some(Drag::New(kind)) if self.over_canvas(self.pointer) => {
                let at = self.to_grid(self.pointer);
                self.checkpoint();
                let idx = match kind {
                    NewItem::Part(part) => self.doc.add_part_at(part, at),
                    NewItem::Dot => {
                        let (p, _) = self.wire_point(at);
                        self.doc.dot(p);
                        self.doc.items.len() - 1
                    }
                    NewItem::Text => {
                        self.doc.items.push(Item::Text {
                            at: snap(at),
                            text: "A".to_owned(),
                        });
                        self.doc.items.len() - 1
                    }
                };
                self.move_item_to(idx, self.doc.items[idx].mid());
                self.tool = Tool::Select;
                self.selected = Some(idx);
                self.label_needs_sync = true;
            }
            _ => {}
        }
        self.snap_target = None;
        cx.notify();
    }

    fn copy_image(&mut self, cx: &mut Context<Self>) {
        let svg = self.doc.to_circuit().to_svg(28.0);
        match openmath_adapter_omml::svg_to_png_bytes(&svg, 192) {
            Ok(png) => cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(
                ImageFormat::Png,
                png,
            ))),
            Err(_) => cx.write_to_clipboard(ClipboardItem::new_string(svg)),
        }
        cx.emit(CircuitEditorEvent::Copied);
    }

    fn copy_svg(&mut self, cx: &mut Context<Self>) {
        let svg = self.doc.to_circuit().to_svg(28.0);
        cx.write_to_clipboard(ClipboardItem::new_string(svg));
        cx.emit(CircuitEditorEvent::Copied);
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .label_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
        {
            return;
        }
        let mods = event.keystroke.modifiers;
        let shortcut = mods.platform || mods.control;
        match event.keystroke.key.as_str() {
            "delete" | "backspace" => self.delete_selected(window, cx),
            "r" if !shortcut => self.edit_selected(window, cx, CircuitDoc::rotate),
            "w" if !shortcut => {
                self.tool = Tool::Wire;
                self.select(None, window, cx);
            }
            "v" | "escape" if !shortcut && self.tool == Tool::Wire => {
                self.tool = Tool::Select;
                cx.notify();
            }
            "z" if shortcut => self.undo(window, cx),
            _ => return,
        }
        cx.stop_propagation();
    }
}

/// A ready-made figure placed near the grid's top-left corner.
fn figure_doc(kind: FigureKind) -> CircuitDoc {
    let mut doc = kind.doc();
    doc.place_at([2.0, 0.5]);
    doc
}

/// Pulls item `idx` back inside the grid when an edit (a bigger angle) pushed it past the
/// top or left edge.
fn keep_on_grid(doc: &mut CircuitDoc, idx: usize) {
    let Some(item) = doc.items.get_mut(idx) else {
        return;
    };
    let (lo, _) = Circuit {
        prims: item.prims(),
    }
    .bounds();
    let d = [(-lo[0]).max(0.0), (-lo[1]).max(0.0)];
    if d != [0.0, 0.0] {
        item.translate(snap([d[0] + 0.25, d[1] + 0.25]));
    }
}

/// A template as an editable drawing, moved off the grid's edge.
fn template_doc(template: usize) -> CircuitDoc {
    let mut doc = CircuitTemplate::ALL
        .get(template)
        .copied()
        .unwrap_or(CircuitTemplate::Series)
        .doc();
    doc.place_at([2.0, 1.0]);
    doc
}

impl Render for CircuitEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.label_needs_sync) {
            let idx = self.selected;
            self.select(idx, window, cx);
        }
        let design = Design::get(cx);
        let m = tr(cx);

        let ghost = match self.drag {
            Some(Drag::New(kind)) => Some(kind.sample().prims()),
            _ => None,
        };
        let pointer = self.pointer;
        let snapped = self.over_canvas(pointer).then(|| {
            let origin = self.canvas_bounds.get().origin;
            let g = snap(self.to_grid(pointer));
            point(origin.x + px(g[0] * UNIT), origin.y + px(g[1] * UNIT))
        });
        let ghost_ink: Hsla = Hsla::from(design.accent).opacity(0.75);
        let ghost_layer = canvas(
            |_, _, _| {},
            move |_, (), window, cx| {
                if let Some(prims) = &ghost {
                    let at = snapped.unwrap_or(pointer);
                    paint_prims(prims, at, [0.0, 0.0], UNIT, ghost_ink, window, cx);
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        v_flex()
            .id("circuit-editor")
            .relative()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_mouse_move(
                cx.listener(|this, e: &MouseMoveEvent, _, cx| this.on_pointer_move(e, cx)),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.finish_gesture(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.finish_gesture(cx)),
            )
            .w_full()
            .gap(px(8.0))
            .child(self.render_templates(&design, cx))
            .child(self.render_canvas(&design, cx))
            .child(self.render_selection_bar(&design, cx))
            .child(self.render_palette(&design, cx))
            .child(
                h_flex()
                    .w_full()
                    .gap(px(8.0))
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.0))
                            .line_height(px(16.0))
                            .text_color(design.text2)
                            .child(
                                if matches!(
                                    self.selected.and_then(|i| self.doc.items.get(i)),
                                    Some(Item::Figure { .. })
                                ) {
                                    m.dialogs.fig_labels_tip.as_str()
                                } else {
                                    m.dialogs.circuit_hint.as_str()
                                },
                            ),
                    )
                    .child(
                        small_button(
                            "circuit-copy-svg",
                            None,
                            m.dialogs.circuit_copy_svg.as_str(),
                            &design,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.copy_svg(cx))),
                    )
                    .child(
                        accent_button("circuit-copy", m.dialogs.circuit_copy.as_str(), &design)
                            .on_click(cx.listener(|this, _, _, cx| this.copy_image(cx))),
                    ),
            )
            .child(ghost_layer)
    }
}

impl CircuitEditor {
    fn render_templates(&self, design: &Design, cx: &mut Context<Self>) -> AnyElement {
        let m = tr(cx);
        let mut tabs = h_flex().gap(px(2.0)).items_center();
        for (idx, subject) in Subject::ALL.into_iter().enumerate() {
            tabs = tabs.child(
                tab_button(
                    ("diagram-subject", idx),
                    subject.title(m),
                    self.subject == subject,
                    design,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.subject = subject;
                    this.tool = Tool::Select;
                    cx.notify();
                })),
            );
        }
        let mut row = h_flex()
            .gap(px(4.0))
            .items_center()
            .flex_wrap()
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(design.text2)
                    .mr(px(4.0))
                    .child(m.dialogs.circuit_templates.as_str()),
            )
            .child(
                small_button(
                    "circuit-blank",
                    None,
                    m.dialogs.circuit_new.as_str(),
                    design,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.replace_doc(CircuitDoc::default(), window, cx);
                })),
            );
        if self.subject == Subject::Circuit {
            for (idx, template) in CircuitTemplate::ALL.into_iter().enumerate() {
                row = row.child(
                    small_button(("circuit-template", idx), None, template.title(m), design)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.replace_doc(template_doc(idx), window, cx);
                        })),
                );
            }
        }
        for (idx, kind) in FigureKind::ALL
            .into_iter()
            .enumerate()
            .filter(|(_, k)| k.subject() == self.subject)
        {
            row = row.child(
                small_button(("figure-template", idx), None, kind.title(m), design).on_click(
                    cx.listener(move |this, _, window, cx| {
                        this.replace_doc(figure_doc(kind), window, cx);
                    }),
                ),
            );
        }
        v_flex()
            .gap(px(6.0))
            .child(
                div()
                    .pb(px(6.0))
                    .border_b_1()
                    .border_color(design.stroke)
                    .child(tabs),
            )
            .child(row)
            .into_any_element()
    }

    /// Tools and parts, in one strip under the grid.
    fn render_palette(&self, design: &Design, cx: &mut Context<Self>) -> AnyElement {
        let m = tr(cx);
        let ink: Hsla = design.text.into();
        let tools = v_flex()
            .gap(px(4.0))
            .flex_shrink_0()
            .child(
                mode_button(
                    "circuit-tool-select",
                    IconName::MousePointer2,
                    m.dialogs.circuit_tool_select.as_str(),
                    self.tool == Tool::Select,
                    design,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.tool = Tool::Select;
                    cx.notify();
                })),
            )
            .child(
                mode_button(
                    "circuit-tool-wire",
                    IconName::Spline,
                    m.dialogs.circuit_tool_wire.as_str(),
                    self.tool == Tool::Wire,
                    design,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.tool = Tool::Wire;
                    this.select(None, window, cx);
                })),
            );
        let subject = self.subject;
        let chips: Vec<AnyElement> = Part::ALL
            .into_iter()
            .filter(|part| part.subjects().contains(&subject))
            .map(|part| (NewItem::Part(part), part.name(m)))
            .chain(
                (subject == Subject::Circuit)
                    .then_some((NewItem::Dot, m.dialogs.circuit_dot.as_str())),
            )
            .chain(std::iter::once((
                NewItem::Text,
                m.dialogs.part_text.as_str(),
            )))
            .enumerate()
            .map(|(idx, (kind, name))| {
                let dragging = self.drag == Some(Drag::New(kind));
                palette_chip(idx, kind, name, ink, dragging, design)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                            this.pointer = e.position;
                            this.wire = None;
                            this.drag = Some(Drag::New(kind));
                            cx.notify();
                        }),
                    )
                    .into_any_element()
            })
            .collect();
        v_flex()
            .w(px(CANVAS_W))
            .gap(px(4.0))
            .child(section_title(m.dialogs.circuit_parts.as_str(), design))
            .child(
                h_flex().items_start().gap(px(10.0)).child(tools).child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(px(4.0))
                        .children(chips),
                ),
            )
            .into_any_element()
    }

    fn render_canvas(&self, design: &Design, cx: &mut Context<Self>) -> AnyElement {
        let doc = self.doc.clone();
        let selected = self.selected;
        let wire = self.wire;
        let show_terminals = self.tool == Tool::Wire || self.drag.is_some();
        let snap_target = self.snap_target;
        let ink: Hsla = design.text.into();
        let accent: Hsla = design.accent.into();
        let grid: Hsla = design.stroke2.into();
        let bounds_cell = Rc::clone(&self.canvas_bounds);
        let painter = canvas(
            move |bounds, _, _| bounds_cell.set(bounds),
            move |bounds, (), window, cx| {
                let o = bounds.origin;
                let cols = (CANVAS_W / UNIT).floor();
                let rows = (CANVAS_H / UNIT).floor();
                let mut gy = 1.0;
                while gy <= rows {
                    let mut gx = 1.0;
                    while gx <= cols {
                        let at = point(o.x + px(gx * UNIT - 0.75), o.y + px(gy * UNIT - 0.75));
                        window.paint_quad(fill(Bounds::new(at, size(px(1.5), px(1.5))), grid));
                        gx += 1.0;
                    }
                    gy += 1.0;
                }
                for (idx, item) in doc.items.iter().enumerate() {
                    let color = if Some(idx) == selected { accent } else { ink };
                    paint_prims(&item.prims(), o, [0.0, 0.0], UNIT, color, window, cx);
                }
                if let Some((a, b)) = wire {
                    let mut preview = CircuitDoc::default();
                    preview.connect(a, b);
                    paint_prims(
                        &preview.to_circuit().prims,
                        o,
                        [0.0, 0.0],
                        UNIT,
                        accent,
                        window,
                        cx,
                    );
                }
                if show_terminals {
                    for t in doc.all_terminals() {
                        ring(window, o, t, 3.5, accent.opacity(0.55), false);
                    }
                }
                if let Some(t) = snap_target {
                    ring(window, o, t, 6.0, accent, false);
                    ring(window, o, t, 2.5, accent, true);
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        div()
            .id("circuit-canvas")
            .relative()
            .w(px(CANVAS_W))
            .h(px(CANVAS_H))
            .flex_shrink_0()
            .rounded(px(6.0))
            .border_1()
            .border_color(if matches!(self.drag, Some(Drag::New(_))) {
                design.accent
            } else {
                design.stroke2
            })
            .bg(design.paper)
            .overflow_hidden()
            .when(self.tool == Tool::Wire, |c| c.cursor_crosshair())
            .when(self.tool == Tool::Select, |c| c.cursor_default())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    this.on_canvas_down(e, window, cx)
                }),
            )
            .child(painter)
            .into_any_element()
    }

    fn render_selection_bar(&self, design: &Design, cx: &mut Context<Self>) -> AnyElement {
        let m = tr(cx);
        let selected = self.selected.and_then(|i| self.doc.items.get(i));
        let is_part = matches!(selected, Some(Item::Part { .. }));
        let is_line = matches!(selected, Some(Item::Part { .. } | Item::Wire { .. }));
        let is_text = matches!(selected, Some(Item::Text { .. }));
        let figure = match selected {
            Some(Item::Figure { fig }) => Some(fig.clone()),
            _ => None,
        };
        let mut bar = h_flex()
            .w(px(CANVAS_W))
            .h(px(30.0))
            .gap(px(6.0))
            .items_center();
        if selected.is_none() {
            bar = bar.child(
                div()
                    .flex_1()
                    .text_size(px(12.0))
                    .text_color(design.text3)
                    .child(m.dialogs.circuit_no_selection.as_str()),
            );
        }
        if is_part || is_text {
            let caption = if is_text {
                m.dialogs.text_label.as_str()
            } else {
                m.dialogs.circuit_label.as_str()
            };
            bar = bar
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(design.text2)
                        .child(caption),
                )
                .child(
                    div()
                        .w(px(if is_text { 140.0 } else { 96.0 }))
                        .child(Input::new(&self.label_input).small()),
                );
        }
        if let Some(fig) = &figure {
            bar = bar
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(design.text2)
                        .child(m.dialogs.fig_labels.as_str()),
                )
                .child(
                    div()
                        .w(px(230.0))
                        .child(Input::new(&self.label_input).small()),
                );
            if fig.kind.angle_range().is_some() {
                bar = bar
                    .child(
                        small_button("figure-angle-down", Some(IconName::Minus), "", design)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.edit_selected(window, cx, |doc, idx| {
                                    if let Some(Item::Figure { fig }) = doc.items.get_mut(idx) {
                                        fig.step_angle(-5.0);
                                    }
                                    keep_on_grid(doc, idx);
                                });
                            })),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(design.text)
                            .child(format!("{} {:.0}°", m.dialogs.fig_angle, fig.angle)),
                    )
                    .child(
                        small_button("figure-angle-up", Some(IconName::Plus), "", design).on_click(
                            cx.listener(|this, _, window, cx| {
                                this.edit_selected(window, cx, |doc, idx| {
                                    if let Some(Item::Figure { fig }) = doc.items.get_mut(idx) {
                                        fig.step_angle(5.0);
                                    }
                                    keep_on_grid(doc, idx);
                                });
                            }),
                        ),
                    );
            }
            bar = bar.child(
                small_button(
                    "figure-mirror",
                    Some(IconName::FlipHorizontal2),
                    m.dialogs.fig_mirror.as_str(),
                    design,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.edit_selected(window, cx, |doc, idx| {
                        if let Some(Item::Figure { fig }) = doc.items.get_mut(idx) {
                            fig.mirrored = !fig.mirrored;
                        }
                    });
                })),
            );
        }
        if is_line {
            bar = bar
                .child(
                    small_button(
                        "circuit-rotate",
                        Some(IconName::RotateCw),
                        m.dialogs.circuit_rotate.as_str(),
                        design,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.edit_selected(window, cx, CircuitDoc::rotate);
                    })),
                )
                .child(
                    small_button(
                        "circuit-shorter",
                        Some(IconName::Minus),
                        m.dialogs.circuit_shorter.as_str(),
                        design,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.edit_selected(window, cx, |doc, idx| doc.resize(idx, -0.5));
                    })),
                )
                .child(
                    small_button(
                        "circuit-longer",
                        Some(IconName::Plus),
                        m.dialogs.circuit_longer.as_str(),
                        design,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.edit_selected(window, cx, |doc, idx| doc.resize(idx, 0.5));
                    })),
                );
        }
        if is_part {
            bar = bar.child(
                small_button(
                    "circuit-flip",
                    Some(IconName::FlipVertical2),
                    m.dialogs.circuit_flip.as_str(),
                    design,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.edit_selected(window, cx, CircuitDoc::flip_label);
                })),
            );
        }
        if selected.is_some() {
            bar = bar.child(
                small_button(
                    "circuit-delete",
                    Some(IconName::Trash),
                    m.dialogs.circuit_delete.as_str(),
                    design,
                )
                .on_click(cx.listener(|this, _, window, cx| this.delete_selected(window, cx))),
            );
        }
        bar.child(div().flex_1())
            .child(
                small_button(
                    "circuit-undo",
                    Some(IconName::Undo2),
                    m.dialogs.circuit_undo.as_str(),
                    design,
                )
                .when(self.undo.is_empty(), |b| b.opacity(0.45))
                .on_click(cx.listener(|this, _, window, cx| this.undo(window, cx))),
            )
            .child(
                small_button(
                    "circuit-clear",
                    Some(IconName::Eraser),
                    m.dialogs.circuit_clear.as_str(),
                    design,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.replace_doc(CircuitDoc::default(), window, cx);
                })),
            )
            .into_any_element()
    }
}

/// Circle marker at grid point `at`: a hollow ring or a filled dot, `r` in pixels.
fn ring(
    window: &mut Window,
    origin: Point<Pixels>,
    at: [f32; 2],
    r: f32,
    color: Hsla,
    filled: bool,
) {
    let c = point(origin.x + px(at[0] * UNIT), origin.y + px(at[1] * UNIT));
    let mut b = if filled {
        PathBuilder::fill()
    } else {
        PathBuilder::stroke(px(1.2))
    };
    let left = point(c.x - px(r), c.y);
    let right = point(c.x + px(r), c.y);
    b.move_to(left);
    b.arc_to(point(px(r), px(r)), px(0.0), false, true, right);
    b.arc_to(point(px(r), px(r)), px(0.0), false, true, left);
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

/// Palette entry: a thumbnail of the part and its name, pressed and dragged onto the grid.
fn palette_chip(
    idx: usize,
    kind: NewItem,
    name: &'static str,
    ink: Hsla,
    active: bool,
    design: &Design,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let thumb = Circuit {
        prims: kind.sample().prims(),
    };
    let hover = design.hover;
    v_flex()
        .id(("circuit-chip", idx))
        .role(Role::Button)
        .aria_label(name)
        .w(px(66.0))
        .h(px(50.0))
        .items_center()
        .justify_center()
        .gap(px(1.0))
        .rounded(px(5.0))
        .border_1()
        .border_color(if active { design.accent } else { design.stroke })
        .bg(if active {
            design.accent_soft
        } else {
            design.surface
        })
        .cursor_grab()
        .hover(move |s| s.bg(hover))
        .child(render_circuit(&thumb, ink, 46.0, 22.0))
        .child(
            div()
                .w_full()
                .text_center()
                .text_size(px(10.0))
                .line_height(px(12.0))
                .text_color(design.text2)
                .child(name),
        )
}

fn section_title(text: &'static str, design: &Design) -> AnyElement {
    div()
        .text_size(px(12.0))
        .line_height(px(16.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(design.text2)
        .child(text)
        .into_any_element()
}

/// Subject tab: text with an accent underline when active.
fn tab_button(
    id: impl Into<ElementId>,
    label: &'static str,
    active: bool,
    design: &Design,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover = design.hover;
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .h(px(28.0))
        .px(px(12.0))
        .flex()
        .items_center()
        .rounded(px(5.0))
        .text_size(px(13.0))
        .when(active, |d| {
            d.bg(design.accent_soft)
                .text_color(design.accent_text)
                .font_weight(FontWeight::SEMIBOLD)
        })
        .when(!active, |d| d.text_color(design.text2))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(label)
}

fn mode_button(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    active: bool,
    design: &Design,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover = design.hover;
    h_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .w(px(132.0))
        .h(px(23.0))
        .px(px(8.0))
        .gap(px(6.0))
        .items_center()
        .rounded(px(5.0))
        .border_1()
        .border_color(if active { design.accent } else { design.stroke })
        .bg(if active {
            design.accent_soft
        } else {
            design.surface
        })
        .text_size(px(12.0))
        .text_color(if active {
            design.accent_text
        } else {
            design.text
        })
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(Icon::new(icon).with_size(px(14.0)))
        .child(label)
}

fn small_button(
    id: impl Into<ElementId>,
    icon: Option<IconName>,
    label: impl Into<SharedString>,
    design: &Design,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let label: SharedString = label.into();
    let hover = design.hover;
    let icon_color = design.text2;
    h_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .h(px(28.0))
        .px(px(8.0))
        .gap(px(4.0))
        .items_center()
        .rounded(px(4.0))
        .border_1()
        .border_color(design.stroke2)
        .bg(design.surface)
        .text_size(px(12.0))
        .text_color(design.text)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .when_some(icon, |b, icon| {
            b.child(Icon::new(icon).with_size(px(14.0)).text_color(icon_color))
        })
        .child(label)
}

fn accent_button(
    id: &'static str,
    label: &'static str,
    design: &Design,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let pressed = design.accent_pressed;
    h_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .h(px(32.0))
        .px(px(14.0))
        .gap(px(6.0))
        .items_center()
        .rounded(px(4.0))
        .bg(design.accent)
        .text_color(design.on_accent)
        .text_size(px(13.0))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(|s| s.opacity(0.92))
        .active(move |s| s.bg(pressed))
        .child(Icon::new(IconName::ImageDown).with_size(px(16.0)))
        .child(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_open_inside_the_grid() {
        for idx in 0..CircuitTemplate::ALL.len() {
            let (lo, hi) = template_doc(idx).to_circuit().bounds();
            assert!(
                lo[0] >= 0.0 && lo[1] >= 0.0,
                "template {idx} starts off grid"
            );
            assert!(
                hi[0] * UNIT <= CANVAS_W && hi[1] * UNIT <= CANVAS_H,
                "template {idx} overflows the canvas"
            );
        }
    }

    #[test]
    fn mechanics_figures_fit_the_grid_and_move_as_one_block() {
        for template in FigureKind::ALL {
            let mut doc = figure_doc(template);
            let (lo, hi) = doc.to_circuit().bounds();
            assert!(lo[0] >= 0.0 && lo[1] >= 0.0, "{template:?} starts off grid");
            assert!(
                hi[0] * UNIT <= CANVAS_W && hi[1] * UNIT <= CANVAS_H,
                "{template:?} overflows the canvas: {hi:?}"
            );
            let mid = doc.items[0].mid();
            assert_eq!(doc.hit(mid), Some(0));
            doc.items[0].translate([1.0, 0.5]);
            let (lo2, _) = doc.to_circuit().bounds();
            assert!((lo2[0] - lo[0] - 1.0).abs() < 1e-4 && (lo2[1] - lo[1] - 0.5).abs() < 1e-4);
        }
    }

    #[test]
    fn every_part_and_free_text_draws_and_exports() {
        let mut doc = CircuitDoc::default();
        for (k, part) in Part::ALL.into_iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let y = 1.0 + k as f32 * 0.5;
            let idx = doc.add_part_at(part, [5.0, y]);
            assert!(doc.items[idx].prims().len() > 1, "{part:?} draws nothing");
            assert!(!part.subjects().is_empty());
        }
        doc.items.push(Item::Text {
            at: [12.0, 2.0],
            text: "M_1".to_owned(),
        });
        let last = doc.items.len() - 1;
        assert_eq!(doc.hit([12.1, 2.1]), Some(last));
        let svg = doc.to_circuit().to_svg(28.0);
        assert!(svg.contains("M<tspan") && svg.contains("font-style=\"normal\">1</tspan>"));
    }

    #[test]
    fn figure_angle_change_stays_on_the_grid() {
        let mut doc = figure_doc(FigureKind::Incline);
        if let Item::Figure { fig } = &mut doc.items[0] {
            fig.step_angle(30.0);
        }
        keep_on_grid(&mut doc, 0);
        let (lo, _) = doc.to_circuit().bounds();
        assert!(lo[0] >= 0.0 && lo[1] >= 0.0);
    }

    #[test]
    fn dropped_part_can_be_picked_rotated_and_resized() {
        let mut doc = CircuitDoc::default();
        let idx = doc.add_part_at(Part::Resistor, [5.2, 3.9]);
        assert_eq!(doc.hit([5.0, 4.0]), Some(idx));
        doc.rotate(idx);
        let Item::Part { a, b, .. } = &doc.items[idx] else {
            panic!("not a part");
        };
        assert_eq!(a[0], b[0], "rotated part should be vertical");
        doc.resize(idx, 0.5);
        let Item::Part { a, b, .. } = &doc.items[idx] else {
            panic!("not a part");
        };
        assert!((b[1] - a[1]).abs() > 4.0);
    }

    #[test]
    fn wires_snap_to_terminals_and_bend_when_offset() {
        let mut doc = CircuitDoc::default();
        let r = doc.add_part_at(Part::Resistor, [5.0, 2.0]);
        let Item::Part { b, .. } = doc.items[r].clone() else {
            panic!("not a part");
        };
        assert_eq!(
            doc.nearest_terminal([b[0] + 0.3, b[1] - 0.2], SNAP_REACH, None),
            Some(b)
        );
        doc.connect(b, [b[0] + 2.0, b[1] + 3.0]);
        assert_eq!(
            doc.items.len(),
            3,
            "an offset end becomes an L of two wires"
        );
    }

    #[test]
    fn three_branches_get_a_junction_dot() {
        let mut doc = CircuitDoc::default();
        doc.connect([0.0, 0.0], [4.0, 0.0]);
        doc.connect([4.0, 0.0], [8.0, 0.0]);
        doc.connect([4.0, 0.0], [4.0, 3.0]);
        assert!(
            doc.items
                .iter()
                .any(|i| matches!(i, Item::Dot { at } if *at == [4.0, 0.0]))
        );
    }
}
