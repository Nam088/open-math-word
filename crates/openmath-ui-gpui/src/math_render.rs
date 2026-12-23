//! Native `GPUI` 2D mathematical AST renderer.
//!
//! Renders [`MathNode`] trees into authentic 2D mathematical layouts (stacked fractions,
//! radical overbars, raised/lowered scripts, stacked n-ary limits, 2D matrices, stretchy
//! delimiters, vector/hat accents, and formatted chemistry formulas).

use std::{
    cell::{Cell, RefCell},
    cmp::Reverse,
    rc::Rc,
};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, PathBuilder, Pixels, Point, StatefulInteractiveElement as _, Styled as _,
    Window, canvas, div, point, px, relative, rgb,
};
use openmath_domain::{
    ColumnAlign, DelimiterKind, EnclosureKind, MathNode, MatrixKind, NaryOperator, StackPosition,
    TextStyle,
};

use crate::design::{Design, MONO_FONT};
use crate::redox_overlay::{self, RedoxAnchors};
use crate::visual_editor::{
    EditorAlign, InlineCommandState, PathStep, VisualCursor, VisualRange, is_bb_placeholder,
    is_editable_text_node,
};

/// Click callback invoked when the user clicks an interactive 2D AST slot.
pub(crate) type VisualSlotClick = Rc<dyn Fn(VisualCursor, bool, &mut Window, &mut App)>;
/// Click callback invoked on double-click or triple-click over a 2D AST target.
pub(crate) type VisualCursorClick = Rc<dyn Fn(VisualCursor, &mut Window, &mut App)>;
pub(crate) type MatrixToolbar<'a> = &'a dyn Fn(Option<MatrixKind>) -> AnyElement;
pub(crate) type ChemistryClick = Rc<dyn Fn(Vec<PathStep>, &mut Window, &mut App)>;

pub(crate) struct ChemistryInteraction<'a> {
    pub(crate) open: &'a ChemistryClick,
    pub(crate) render_field: &'a dyn Fn(&[PathStep]) -> Option<AnyElement>,
    pub(crate) aria_label: &'a str,
}

pub(crate) struct MathInteraction<'a> {
    pub(crate) cursor: &'a VisualCursor,
    pub(crate) focused: bool,
    pub(crate) selection: Option<&'a VisualRange>,
    pub(crate) inline_command: Option<&'a InlineCommandState>,
    pub(crate) hit_targets: &'a Rc<MathHitTargets>,
    pub(crate) select: &'a VisualSlotClick,
    pub(crate) double_click: &'a VisualCursorClick,
    pub(crate) triple_click: &'a VisualCursorClick,
    pub(crate) matrix_toolbar: Option<MatrixToolbar<'a>>,
    pub(crate) chemistry: ChemistryInteraction<'a>,
}

/// Color and typography palette used when painting a 2D equation.
#[derive(Clone, Copy)]
pub(crate) struct MathRenderStyle {
    ink: Hsla,
    muted_ink: Hsla,
    accent: Hsla,
    accent_soft: Hsla,
    accent_line: Hsla,
    active_line: Hsla,
    subtle: Hsla,
    stroke2: Hsla,
    slot_color: Hsla,
    slot_bg: Hsla,
    destructive: Hsla,
    is_hc: bool,
    base_px: f32,
    font_family: &'static str,
    editor_align: EditorAlign,
    icon_slots: bool,
    /// Face for large operators (∫ ∑ ∏). Same as `font_family` except in icon mode, where the
    /// letters use the UI sans but the operators keep their math-font shapes.
    symbol_font: &'static str,
    /// Script and limit sizes: TeX drops the medium and thick spaces around binary operators
    /// and relations there, so `b^{n+1}` and `\sum_{i=1}` stay compact.
    tight_ops: bool,
}

impl MathRenderStyle {
    pub(crate) fn new(design: Design, base_px: f32, font_family: &'static str) -> Self {
        Self {
            ink: design.text.into(),
            muted_ink: design.text3.into(),
            accent: design.accent_text.into(),
            accent_soft: design.accent_soft.into(),
            accent_line: design.accent_line.into(),
            active_line: design.active_line.into(),
            subtle: design.subtle.into(),
            stroke2: design.stroke2.into(),
            slot_color: design.slot_line.into(),
            slot_bg: design.slot.into(),
            destructive: design.destructive.into(),
            is_hc: design.is_hc,
            base_px,
            font_family,
            editor_align: EditorAlign::Left,
            icon_slots: false,
            // STIX Two Text has no display-size integral; the system fallback drew a truncated
            // `∫` in library cards, so large operators come from the matching math face.
            symbol_font: if matches!(font_family.as_bytes(), b"STIX Two Text") {
                "STIX Two Math"
            } else {
                font_family
            },
            tight_ops: false,
        }
    }

    /// Ribbon-icon mode: empty slots become small hollow boxes proportional to the font, so a
    /// button glyph is drawn by the same typesetter as the formula it inserts.
    /// `text_font` sets letters, digits and `lim`; large operators stay in the current face.
    pub(crate) const fn for_icon(mut self, text_font: &'static str) -> Self {
        self.icon_slots = true;
        self.symbol_font = self.font_family;
        self.font_family = text_font;
        self
    }

    pub(crate) const fn with_align(mut self, align: EditorAlign) -> Self {
        self.editor_align = align;
        self
    }

    fn scaled(self, factor: f32) -> Self {
        // Scripts keep a 10px floor for legibility in the editor, but tiny previews (library
        // thumbnails at 8px) scale them proportionally so they stay inside their box.
        Self {
            base_px: (self.base_px * factor).max(10.0_f32.min(self.base_px * 0.8)),
            tight_ops: self.tight_ops || factor <= 0.8,
            ..self
        }
    }

    /// OpenType math fonts ship a single upright face: italic and bold come from the Unicode
    /// Mathematical Alphanumeric block instead of synthesized CSS styles (as Word does).
    fn uses_math_alphanumerics(self) -> bool {
        matches!(self.font_family, "STIX Two Math" | "Cambria Math")
    }

    fn apply_font_to(self, el: gpui_kit::Div) -> gpui_kit::Div {
        el.font_family(self.font_family).line_height(relative(1.2))
    }
}

fn is_compound_child_step(step: PathStep) -> bool {
    matches!(
        step,
        PathStep::FracNum
            | PathStep::FracDen
            | PathStep::RadIndex
            | PathStep::RadBody
            | PathStep::ScriptBase
            | PathStep::ScriptSub
            | PathStep::ScriptSup
            | PathStep::NaryLower
            | PathStep::NaryUpper
            | PathStep::NaryBody
            | PathStep::DelimBody
            | PathStep::EnclosureBody
            | PathStep::EnclosureLabel
            | PathStep::MatrixCell(..)
            | PathStep::ArrayCell(..)
            | PathStep::AccentBase
            | PathStep::StackedBase
            | PathStep::StackedAnn
            | PathStep::ColorBody
            | PathStep::ArrowAbove
            | PathStep::ArrowBelow
            | PathStep::BevelNum
            | PathStep::BevelDen
            | PathStep::TextContent
    )
}

fn immediate_compound_scope(row_path: &[PathStep]) -> Option<&[PathStep]> {
    let idx = row_path
        .iter()
        .rposition(|&step| is_compound_child_step(step))?;
    Some(&row_path[..idx])
}

struct InteractiveCtx<'a> {
    cursor: Option<&'a VisualCursor>,
    focused: bool,
    selection: Option<&'a VisualRange>,
    inline_command: Option<&'a InlineCommandState>,
    active_scope_path: Option<&'a [PathStep]>,
    hit_targets: Option<&'a Rc<MathHitTargets>>,
    on_select: Option<&'a VisualSlotClick>,
    on_double_click: Option<&'a VisualCursorClick>,
    on_triple_click: Option<&'a VisualCursorClick>,
    matrix_toolbar: Option<MatrixToolbar<'a>>,
    chemistry: Option<ChemistryInteraction<'a>>,
    redox: Option<RedoxAnchors>,
    next_id: Cell<usize>,
}

impl<'a> InteractiveCtx<'a> {
    const fn passive() -> Self {
        Self {
            cursor: None,
            focused: false,
            selection: None,
            inline_command: None,
            active_scope_path: None,
            hit_targets: None,
            on_select: None,
            on_double_click: None,
            on_triple_click: None,
            matrix_toolbar: None,
            chemistry: None,
            redox: None,
            next_id: Cell::new(0),
        }
    }

    fn interactive(interaction: MathInteraction<'a>) -> Self {
        let active_scope_path = interaction
            .focused
            .then(|| immediate_compound_scope(&interaction.cursor.row_path))
            .flatten();
        Self {
            cursor: Some(interaction.cursor),
            focused: interaction.focused,
            selection: interaction.selection.filter(|_| interaction.focused),
            inline_command: interaction.inline_command.filter(|_| interaction.focused),
            active_scope_path,
            hit_targets: Some(interaction.hit_targets),
            on_select: Some(interaction.select),
            on_double_click: Some(interaction.double_click),
            on_triple_click: Some(interaction.triple_click),
            matrix_toolbar: interaction.matrix_toolbar,
            chemistry: Some(interaction.chemistry),
            redox: None,
            next_id: Cell::new(0),
        }
    }

    fn next_slot_id(&self) -> usize {
        let id = self.next_id.get();
        self.next_id.set(id.saturating_add(1));
        id
    }

    fn matches(&self, path: &[PathStep], index: usize) -> bool {
        self.focused
            && self.selection.is_none()
            && self
                .cursor
                .is_some_and(|c| c.row_path.as_slice() == path && c.index == index)
    }

    fn is_active_scope(&self, path: &[PathStep]) -> bool {
        self.active_scope_path.is_some_and(|scope| scope == path)
    }

    fn cell_is_active(&self, path: &[PathStep]) -> bool {
        self.focused
            && self.selection.is_none()
            && self
                .cursor
                .is_some_and(|cursor| cursor.row_path.starts_with(path))
    }

    fn toolbar_for(&self, path: &[PathStep]) -> Option<MatrixToolbar<'a>> {
        if self.selection.is_some() {
            return None;
        }
        let cursor = self.cursor?;
        let matrix_step = cursor
            .row_path
            .iter()
            .rposition(|step| matches!(step, PathStep::MatrixCell(..) | PathStep::ArrayCell(..)))?;
        self.matrix_toolbar
            .filter(|_| &cursor.row_path[..matrix_step] == path)
    }
}

/// Renders a parsed [`MathNode`] AST into a passive 2D `GPUI` element tree.
#[allow(dead_code)]
pub(crate) fn render_math_ast(node: &MathNode, style: MathRenderStyle) -> AnyElement {
    render_root(node, style, InteractiveCtx::passive())
}

/// Renders the whole equation, adding the redox bracket layer when it has any brackets.
fn render_root(node: &MathNode, style: MathRenderStyle, mut ctx: InteractiveCtx<'_>) -> AnyElement {
    let links = redox_overlay::collect_links(node);
    if links.is_empty() {
        return render_node(node, style, &[], &ctx);
    }
    let anchors = RedoxAnchors::default();
    ctx.redox = Some(Rc::clone(&anchors));
    let inner = render_node(node, style, &[], &ctx);
    redox_overlay::wrap_with_overlay(
        inner,
        links,
        anchors,
        style.ink,
        style.base_px,
        style.font_family,
    )
}

/// Renders an interactive 2D AST tree with clickable slots and an optional WYSIWYG caret.
pub(crate) fn render_interactive_math_ast(
    node: &MathNode,
    style: MathRenderStyle,
    interaction: MathInteraction<'_>,
) -> AnyElement {
    render_root(node, style, InteractiveCtx::interactive(interaction))
}

fn render_caret(style: MathRenderStyle, inline_command: Option<&InlineCommandState>) -> AnyElement {
    render_caret_sized(style, (style.base_px * 1.12).max(14.0), inline_command)
}

fn render_caret_sized(
    style: MathRenderStyle,
    caret_h: f32,
    inline_command: Option<&InlineCommandState>,
) -> AnyElement {
    if let Some(cmd) = inline_command {
        return div()
            .flex()
            .flex_row()
            .items_center()
            .flex_shrink_0()
            .mx(px(2.0))
            .px(px(6.0))
            .py(px(1.0))
            .rounded(px(4.0))
            .bg(style.accent_soft)
            .border_1()
            .border_color(style.accent_line)
            .font_family(MONO_FONT)
            .text_size(px(14.0))
            .line_height(px(18.0))
            .text_color(style.accent)
            .whitespace_nowrap()
            .child(format!("\\{}", cmd.query))
            .child(
                div()
                    .w(px(1.5))
                    .h(px(14.0))
                    .ml(px(1.0))
                    .rounded(px(1.0))
                    .bg(style.accent),
            )
            .into_any_element();
    }

    div()
        .relative()
        .w(px(0.0))
        .h(px(caret_h))
        .flex_shrink_0()
        .child(
            div()
                .absolute()
                .left(px(-1.0))
                .top(px(0.0))
                .w(px(2.0))
                .h(px(caret_h))
                .rounded(px(1.0))
                .bg(style.accent),
        )
        .into_any_element()
}

#[derive(Clone, Copy)]
enum CaretHit {
    Boundary(usize),
    Atom(usize),
}

impl CaretHit {
    fn index(self, after: bool) -> usize {
        match self {
            Self::Boundary(index) => index,
            Self::Atom(index) => index + usize::from(after),
        }
    }

    fn atom_index(self) -> usize {
        match self {
            Self::Boundary(index) | Self::Atom(index) => index,
        }
    }
}

struct MathHitArea {
    bounds: Bounds<Pixels>,
    path: Rc<[PathStep]>,
    hit: CaretHit,
}

#[derive(Default)]
pub(crate) struct MathHitTargets(RefCell<Vec<Option<MathHitArea>>>);

impl MathHitTargets {
    fn record(&self, id: usize, area: MathHitArea) {
        let mut areas = self.0.borrow_mut();
        if id >= areas.len() {
            areas.resize_with(id + 1, || None);
        }
        areas[id] = Some(area);
    }

    pub(crate) fn cursor_at(
        &self,
        point: Point<Pixels>,
        snap_to_edge: bool,
    ) -> Option<VisualCursor> {
        let areas = self.0.borrow();
        if snap_to_edge {
            let mut root_min_x: Option<Pixels> = None;
            let mut root_max_x: Option<Pixels> = None;
            let mut root_end_idx = 0usize;
            for area in areas.iter().flatten().filter(|area| area.path.is_empty()) {
                let left = area.bounds.left();
                let right = area.bounds.right();
                root_min_x = Some(root_min_x.map_or(left, |cur| cur.min(left)));
                root_max_x = Some(root_max_x.map_or(right, |cur| cur.max(right)));
                let end_idx = area.hit.index(true);
                if end_idx > root_end_idx {
                    root_end_idx = end_idx;
                }
            }
            if let (Some(min_x), Some(max_x)) = (root_min_x, root_max_x) {
                if point.x < min_x {
                    return Some(VisualCursor {
                        row_path: Vec::new(),
                        index: 0,
                    });
                }
                if point.x > max_x {
                    return Some(VisualCursor {
                        row_path: Vec::new(),
                        index: root_end_idx,
                    });
                }
            }
        }
        let area = areas
            .iter()
            .flatten()
            .filter(|area| snap_to_edge || area.bounds.contains(&point))
            .min_by_key(|area| {
                let b = area.bounds;
                let distance = (b.left() - point.x).max(point.x - b.right()).max(px(0.0))
                    + (b.top() - point.y).max(point.y - b.bottom()).max(px(0.0));
                (
                    distance,
                    Reverse(area.path.len()),
                    b.size.width + b.size.height,
                )
            })?;
        Some(VisualCursor {
            row_path: area.path.to_vec(),
            index: area.hit.index(point.x >= area.bounds.center().x),
        })
    }
}

fn attach_slot_click(
    el: gpui_kit::Div,
    target_path: Vec<PathStep>,
    hit: CaretHit,
    style: MathRenderStyle,
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    let Some(cb) = ctx.on_select else {
        return el.into_any_element();
    };
    let cb = Rc::clone(cb);
    let on_double = ctx.on_double_click.map(Rc::clone);
    let on_triple = ctx.on_triple_click.map(Rc::clone);
    let slot_id = ctx.next_slot_id();
    let selected = matches!(hit, CaretHit::Atom(index) if ctx.selection.is_some_and(|selection|
        selection.path == target_path && selection.items.contains(&index)));
    let midpoint = Rc::new(Cell::new(px(0.0)));
    let measured = Rc::clone(&midpoint);
    let targets = ctx.hit_targets.cloned();
    let target_path: Rc<[PathStep]> = target_path.into();
    let measured_path = target_path.clone();
    let el = el.relative().child(
        canvas(
            move |bounds, _, _| {
                measured.set(bounds.center().x);
                if let Some(targets) = &targets {
                    targets.record(
                        slot_id,
                        MathHitArea {
                            bounds,
                            path: measured_path.clone(),
                            hit,
                        },
                    );
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0(),
    );
    let el = if selected {
        if style.is_hc {
            el.rounded(px(3.0))
                .border_1()
                .border_color(style.slot_color)
        } else {
            el.rounded(px(3.0)).bg(style.accent.opacity(0.25))
        }
    } else {
        el
    };
    el.id(("math-slot", slot_id))
        .cursor_text()
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            let clicks = event.click_count();
            if clicks >= 3
                && let Some(triple) = &on_triple
            {
                triple(
                    VisualCursor {
                        row_path: target_path.to_vec(),
                        index: hit.atom_index(),
                    },
                    window,
                    cx,
                );
                return;
            }
            if clicks == 2
                && let Some(double) = &on_double
            {
                double(
                    VisualCursor {
                        row_path: target_path.to_vec(),
                        index: hit.atom_index(),
                    },
                    window,
                    cx,
                );
                return;
            }
            let after = event
                .mouse_position()
                .is_none_or(|position| position.x >= midpoint.get());
            cb(
                VisualCursor {
                    row_path: target_path.to_vec(),
                    index: hit.index(after),
                },
                event.modifiers().shift,
                window,
                cx,
            );
        })
        .into_any_element()
}

fn apply_font(el: gpui_kit::Div, style: MathRenderStyle) -> gpui_kit::Div {
    style.apply_font_to(el)
}

fn child_path(path: &[PathStep], step: PathStep) -> Vec<PathStep> {
    let mut next = path.to_vec();
    next.push(step);
    next
}

fn render_node(
    node: &MathNode,
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    let inner = match node {
        MathNode::Row(items) => return render_row(items, style, path, ctx),
        MathNode::Identifier(text) => render_identifier(text, style, path, ctx),
        MathNode::Number(num) => apply_font(div(), style)
            .text_size(px(style.base_px))
            .text_color(style.ink)
            .child(num.clone())
            .into_any_element(),
        MathNode::Operator(op) => render_operator(op, style),
        MathNode::Text { content, style: ts } => {
            render_text_run(node, content, *ts, style, path, ctx)
        }
        MathNode::Fraction {
            numerator,
            denominator,
            show_bar,
        } => render_fraction(numerator, denominator, *show_bar, style, path, ctx),
        MathNode::Radical { index, radicand } => {
            render_radical(index.as_deref(), radicand, style, path, ctx)
        }
        MathNode::Script {
            base,
            subscript,
            superscript,
        } => render_script(
            base,
            subscript.as_deref(),
            superscript.as_deref(),
            style,
            path,
            ctx,
        ),
        MathNode::Nary {
            operator,
            lower,
            upper,
            body,
        } => render_nary(
            *operator,
            lower.as_deref(),
            upper.as_deref(),
            body,
            style,
            path,
            ctx,
        ),
        MathNode::Matrix { kind, rows } => render_matrix(*kind, rows, style, path, ctx),
        MathNode::Delimiter { left, right, body } => {
            render_delimited(*left, *right, body, style, path, ctx)
        }
        MathNode::Accent { symbol, base } => render_accent(symbol, base, style, path, ctx),
        MathNode::Enclosure { kind, label, body } => {
            render_enclosure(*kind, label.as_deref(), body, style, path, ctx)
        }
        MathNode::Stacked {
            position,
            base,
            annotation,
        } => render_stacked(*position, base, annotation, style, path, ctx),
        MathNode::AlignedArray { alignments, rows } => {
            render_aligned_array(alignments, rows, style, path, ctx)
        }
        MathNode::Colored { color, body } => render_colored(color, body, style, path, ctx),
        MathNode::LabeledArrow {
            arrow,
            above,
            below,
        } => render_labeled_arrow(arrow, above, below.as_deref(), style, path, ctx),
        MathNode::BevelledFraction {
            numerator,
            denominator,
        } => render_bevelled_fraction(numerator, denominator, style, path, ctx),
        // Anchors and brackets take no room: the overlay from `render_root` draws them.
        MathNode::RedoxMark(_) | MathNode::RedoxLink { .. } => div().into_any_element(),
        MathNode::Chemistry(expr) => {
            if let Some(chemistry) = &ctx.chemistry {
                if let Some(field) = (chemistry.render_field)(path) {
                    return field;
                }
                let text_path = child_path(path, PathStep::TextContent);
                if expr.is_empty() {
                    render_placeholder_slot(style, &text_path, ctx)
                } else {
                    let open = Rc::clone(chemistry.open);
                    let chem_path = path.to_vec();
                    let char_len = expr.chars().count();
                    let cursor_in_chem = ctx
                        .cursor
                        .filter(|c| {
                            ctx.focused && ctx.selection.is_none() && c.row_path == text_path
                        })
                        .map(|c| c.index.min(char_len));
                    let mut formula = div().flex().flex_row().items_center();
                    if cursor_in_chem == Some(0) {
                        formula = formula.child(render_caret(style, ctx.inline_command));
                    }
                    formula = formula.child(render_chemistry(expr, style));
                    if cursor_in_chem.is_some_and(|idx| idx > 0) {
                        formula = formula.child(render_caret(style, ctx.inline_command));
                    }
                    let select_cb = ctx.on_select.map(Rc::clone);
                    div()
                        .id(("chemistry-formula", ctx.next_slot_id()))
                        .role(gpui_kit::Role::Button)
                        .aria_label(chemistry.aria_label)
                        .tab_index(0)
                        .rounded(px(3.0))
                        .cursor_text()
                        .hover(|hover| hover.bg(style.slot_bg))
                        .on_click(move |event, window, cx| {
                            cx.stop_propagation();
                            if event.is_keyboard() || event.click_count() >= 2 {
                                open(chem_path.clone(), window, cx);
                            } else if let Some(select) = &select_cb {
                                select(
                                    VisualCursor {
                                        row_path: text_path.clone(),
                                        index: char_len,
                                    },
                                    event.modifiers().shift,
                                    window,
                                    cx,
                                );
                            }
                        })
                        .child(formula)
                        .into_any_element()
                }
            } else if expr.is_empty() {
                render_placeholder_slot(style, path, ctx)
            } else {
                render_chemistry(expr, style)
            }
        }
    };

    let is_empty_single_placeholder = is_bb_placeholder(node)
        || matches!(node, MathNode::Text { content, .. } if content.is_empty())
        || matches!(node, MathNode::Chemistry(expr) if expr.is_empty());
    let is_compound = matches!(
        node,
        MathNode::Fraction { .. }
            | MathNode::Radical { .. }
            | MathNode::Script { .. }
            | MathNode::Nary { .. }
            | MathNode::Matrix { .. }
            | MathNode::AlignedArray { .. }
            | MathNode::Delimiter { .. }
            | MathNode::Accent { .. }
            | MathNode::Enclosure { .. }
            | MathNode::Stacked { .. }
    ) || (is_editable_text_node(node) && !is_empty_single_placeholder);
    let inner = if is_compound && ctx.is_active_scope(path) {
        let border = if style.is_hc {
            style.slot_color
        } else {
            style.accent_line.opacity(0.70)
        };
        div()
            .relative()
            .flex()
            .items_center()
            .child(
                div()
                    .absolute()
                    .left(px(-3.0))
                    .right(px(-3.0))
                    .top(px(-2.0))
                    .bottom(px(-2.0))
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(border)
                    .when(!style.is_hc, |scope| scope.bg(style.slot_bg)),
            )
            .child(inner)
            .into_any_element()
    } else {
        inner
    };

    if path.is_empty()
        || matches!(path.last(), Some(PathStep::RowChild(_)))
        || ctx.on_select.is_none()
    {
        return inner;
    }

    let before = ctx.matches(path, 0);
    let after = ctx.matches(path, 1);
    if !before && !after {
        return attach_slot_click(
            div().flex().flex_row().items_center().child(inner),
            path.to_vec(),
            CaretHit::Atom(0),
            style,
            ctx,
        );
    }

    let mut row = div().flex().flex_row().items_center();
    if before {
        row = row.child(render_caret(style, ctx.inline_command));
    }
    row = row.child(inner);
    if after {
        row = row.child(render_caret(style, ctx.inline_command));
    }
    attach_slot_click(row, path.to_vec(), CaretHit::Atom(0), style, ctx)
}

fn render_row(
    items: &[MathNode],
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    if items.is_empty() {
        return render_placeholder_slot(style, path, ctx);
    }

    // Root-level multi-line document array: render full-width directly so line gutters,
    // active-line highlight bands, and right-margin clicks target each exact line cleanly.
    if path.is_empty() && items.len() == 1 && matches!(&items[0], MathNode::AlignedArray { .. }) {
        let item_path = child_path(path, PathStep::RowChild(0));
        return div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_row()
            .items_center()
            .when(ctx.matches(path, 0), |row| {
                row.child(render_caret(style, ctx.inline_command))
            })
            .child(render_node(&items[0], style, &item_path, ctx))
            .when(ctx.matches(path, 1), |row| {
                row.child(render_caret(style, ctx.inline_command))
            })
            .into_any_element();
    }

    let mut row = div().flex().flex_row().items_center();
    if ctx.matches(path, 0) {
        row = row.child(render_caret(style, ctx.inline_command));
    }
    let mut pending_anchor: Option<&str> = None;
    for (idx, item) in items.iter().enumerate() {
        let mut child_wrap = div().flex().items_center();
        if idx > 0 && needs_gap_between(&items[idx - 1], item) {
            child_wrap = child_wrap.ml(px(style.base_px * 0.167));
        }
        let item_path = child_path(path, PathStep::RowChild(idx));
        let item_el = match item {
            MathNode::Operator(op) if is_unary_sign(items, idx) => {
                render_operator_spaced(op, style, false)
            }
            _ => render_node(item, style, &item_path, ctx),
        };
        // A `\redoxmark` names the atom right after it: that atom records where it landed.
        let item_el = match (item, pending_anchor.take(), &ctx.redox) {
            (MathNode::RedoxMark(id), _, _) => {
                pending_anchor = Some(id.as_str());
                item_el
            }
            (_, Some(id), Some(anchors)) => div()
                .relative()
                .flex()
                .items_center()
                .child(item_el)
                .child(redox_overlay::anchor_recorder(
                    id.to_owned(),
                    Rc::clone(anchors),
                ))
                .into_any_element(),
            _ => item_el,
        };
        row = row.child(attach_slot_click(
            child_wrap.child(item_el),
            path.to_vec(),
            CaretHit::Atom(idx),
            style,
            ctx,
        ));
        if ctx.matches(path, idx + 1) {
            row = row.child(render_caret(style, ctx.inline_command));
        }
    }
    row.into_any_element()
}

fn render_placeholder_slot(
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    if style.icon_slots {
        // Scripts already arrive with a scaled-down style, so one ratio fits every slot.
        // Floors keep limit/script slots readable when the icon font is small.
        return div()
            .w(px((style.base_px * 0.5).max(5.0)))
            .h(px((style.base_px * 0.62).max(6.5)))
            .mx(px(style.base_px * 0.07))
            .flex_shrink_0()
            .rounded(px(1.5))
            .border_1()
            .border_color(style.muted_ink.opacity(0.8))
            .into_any_element();
    }
    let is_compact_slot = matches!(
        path.last(),
        Some(
            PathStep::ScriptSub
                | PathStep::ScriptSup
                | PathStep::NaryLower
                | PathStep::NaryUpper
                | PathStep::RadIndex
                | PathStep::StackedAnn
                | PathStep::EnclosureLabel
                | PathStep::ArrowAbove
                | PathStep::ArrowBelow
        )
    );
    let (min_w, min_h, radius, margin_x) = if is_compact_slot {
        (
            (style.base_px * 0.72).max(13.0),
            (style.base_px * 0.84).max(15.0),
            2.0,
            1.5,
        )
    } else {
        (
            (style.base_px * 0.72).max(20.0),
            (style.base_px * 0.82).max(22.0),
            3.0,
            2.0,
        )
    };
    let caret_h = (min_h - 6.0).max(10.0);
    let is_active = ctx.matches(path, 0);
    let mut slot = div()
        .min_w(px(min_w))
        .min_h(px(min_h))
        .mx(px(margin_x))
        .px(px(2.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(radius))
        .border_1()
        .border_dashed();
    if is_active {
        slot = slot
            .border_color(style.slot_color)
            .when(!style.is_hc, |slot| slot.bg(style.slot_bg))
            .child(render_caret_sized(
                style.scaled(0.82),
                caret_h,
                ctx.inline_command,
            ));
    } else {
        slot = slot
            .border_color(if style.is_hc {
                style.slot_color
            } else {
                style.stroke2
            })
            .when(!style.is_hc, |slot| slot.bg(style.subtle.opacity(0.65)));
    }
    attach_slot_click(slot, path.to_vec(), CaretHit::Boundary(0), style, ctx)
}

fn render_identifier(
    text: &str,
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    if text == "\\mathbb{}" || text.is_empty() {
        let slot_path = if is_bb_placeholder(&MathNode::Identifier(text.to_string())) {
            child_path(path, PathStep::TextContent)
        } else {
            path.to_vec()
        };
        return render_placeholder_slot(style, &slot_path, ctx);
    }
    // Icon mode sets letters in the UI sans, which ships no italic face (the fallback picked a
    // heavy weight), so variables stay upright there as icon glyphs usually are.
    let should_italic = !style.icon_slots && text.chars().all(char::is_alphabetic);
    // `f'` parses the apostrophe as an identifier; typeset it as a real prime (same char count,
    // so caret offsets are unaffected).
    let shown: String = text
        .chars()
        .map(|c| if c == '\'' { '′' } else { c })
        .collect();
    let (shown, css_style) = math_styled_text(
        &shown,
        if should_italic {
            TextStyle::Italic
        } else {
            TextStyle::Normal
        },
        style,
    );
    apply_text_style(
        apply_font(div(), style)
            .text_size(px(style.base_px))
            .text_color(style.ink)
            .child(shown),
        css_style,
    )
    .into_any_element()
}

/// Returns the text to draw and the CSS style still to apply. With a math font the style is
/// baked into the characters (`x` → `𝑥`, `M` → `𝐌`), one char for one char so caret offsets hold.
/// Rule and stroke width for fraction bars, radicals, brackets and arrows: STIX Two Math's
/// FractionRuleThickness (0.068 em, close to a regular letter stem) scaled down a little to
/// match text rendering, with a hairline floor so small icons are not drawn heavier than
/// their letters.
fn rule_px(style: MathRenderStyle) -> f32 {
    (style.base_px * 0.056).clamp(0.9, 2.2)
}

fn math_styled_text(
    text: &str,
    text_style: TextStyle,
    style: MathRenderStyle,
) -> (String, TextStyle) {
    if !style.uses_math_alphanumerics() {
        return (text.to_string(), text_style);
    }
    let (bold, italic) = match text_style {
        TextStyle::Bold => (true, false),
        TextStyle::Italic => (false, true),
        TextStyle::BoldItalic => (true, true),
        TextStyle::Normal | TextStyle::Monospace => return (text.to_string(), text_style),
    };
    let mapped = text
        .chars()
        .map(|c| math_alphanumeric(c, bold, italic))
        .collect();
    (mapped, TextStyle::Normal)
}

/// Maps a letter, digit or Greek letter to its Mathematical Alphanumeric Symbol (U+1D400 block).
/// Capital Greek stays upright in italic, following TeX; anything unmapped is returned as is.
fn math_alphanumeric(c: char, bold: bool, italic: bool) -> char {
    let (base, offset) = match (c, bold, italic) {
        ('h', false, true) => return 'ℎ', // Planck constant fills the italic h hole.
        ('A'..='Z', true, false) => (0x1D400, c as u32 - 'A' as u32),
        ('a'..='z', true, false) => (0x1D41A, c as u32 - 'a' as u32),
        ('A'..='Z', false, true) => (0x1D434, c as u32 - 'A' as u32),
        ('a'..='z', false, true) => (0x1D44E, c as u32 - 'a' as u32),
        ('A'..='Z', true, true) => (0x1D468, c as u32 - 'A' as u32),
        ('a'..='z', true, true) => (0x1D482, c as u32 - 'a' as u32),
        ('0'..='9', true, _) => (0x1D7CE, c as u32 - '0' as u32),
        ('Α'..='Ω', true, false) => (0x1D6A8, c as u32 - 'Α' as u32),
        ('α'..='ω', true, false) => (0x1D6C2, c as u32 - 'α' as u32),
        ('α'..='ω', false, true) => (0x1D6FC, c as u32 - 'α' as u32),
        ('Α'..='Ω', true, true) => (0x1D71C, c as u32 - 'Α' as u32),
        ('α'..='ω', true, true) => (0x1D736, c as u32 - 'α' as u32),
        _ => return c,
    };
    char::from_u32(base + offset).unwrap_or(c)
}

fn render_operator(op: &str, style: MathRenderStyle) -> AnyElement {
    render_operator_spaced(op, style, true)
}

/// Returns true when a `+`/`-`/`±`/`∓` at `idx` acts as a unary sign (start of a row, or
/// right after another operator / opening bracket), so it must not get binary spacing.
fn is_unary_sign(items: &[MathNode], idx: usize) -> bool {
    let MathNode::Operator(op) = &items[idx] else {
        return false;
    };
    if !matches!(op.as_str(), "+" | "-" | "−" | "±" | "∓") {
        return false;
    }
    match idx.checked_sub(1).map(|i| &items[i]) {
        None => true,
        Some(MathNode::Operator(prev)) => !matches!(
            prev.as_str(),
            ")" | "]" | "}" | "|" | "!" | "'" | "′" | "″" | "°" | "⋯" | "…" | "⋮" | "⋱"
        ),
        Some(_) => false,
    }
}

fn render_operator_spaced(op: &str, style: MathRenderStyle, spaced: bool) -> AnyElement {
    // Typeset ASCII hyphen-minus as the real minus sign (U+2212) and an apostrophe as prime.
    let glyph = match op {
        "-" => "−",
        // Set difference: textbooks print a full height backslash (ℝ \ {1}); the font's
        // U+2216 is a small diagonal that reads as a stray mark.
        "∖" => "\\",
        "'" => "′",
        "''" => "″",
        other => other,
    };
    let is_binary_or_rel = spaced
        && matches!(
            op,
            "+" | "-"
                | "="
                | "<"
                | ">"
                | "×"
                | "·"
                | "÷"
                | "±"
                | "∓"
                | "∗"
                | "⊕"
                | "⊗"
                | "≤"
                | "≥"
                | "≠"
                | "≈"
                | "≡"
                | "≃"
                | "≅"
                | "∝"
                | "→"
                | "←"
                | "↔"
                | "⇒"
                | "⇐"
                | "⇔"
                | "⟺"
                | "⟹"
                | "⟸"
                | "↦"
                | "↗"
                | "↘"
                | "↖"
                | "↙"
                | "∈"
                | "∉"
                | "⊂"
                | "⊆"
                | "⊃"
                | "⊇"
                | "∪"
                | "∩"
                | "∖"
                | "∧"
                | "∨"
                | "∴"
                | "∵"
                | "∣"
                | "∼"
                | "∽"
                | "∥"
                | "⊥"
        );
    if op == "\u{200B}" {
        // `\!`: a negative thin space.
        return div().ml(px(-style.base_px * 0.17)).into_any_element();
    }
    let mut el = apply_font(div(), style)
        .text_size(px(style.base_px))
        .text_color(style.ink)
        .child(glyph.to_string());
    if needs_math_font(glyph) {
        // STIX Two Text has no math operator glyphs; left to system fallback, ∥ ∽ ⌢ come out
        // small and off weight. Take them from the matching STIX Two Math face.
        el = el.font_family(crate::design::MATH_FONT_STIX_MATH);
    }
    if is_binary_or_rel {
        // TeX math spacing: medium space (4/18 em) around binary operators, thick space
        // (5/18 em) around relations and arrows.
        let is_binary = matches!(
            op,
            "+" | "-"
                | "×"
                | "·"
                | "÷"
                | "±"
                | "∓"
                | "∗"
                | "⊕"
                | "⊗"
                | "∪"
                | "∩"
                | "∖"
                | "∧"
                | "∨"
        );
        let spacing = match (style.tight_ops, is_binary) {
            // A hair of space: a fully set-solid `n+1` touched in the UI font.
            (true, _) => 0.08,
            (false, true) => 0.222,
            (false, false) => 0.278,
        };
        // The 3px floor keeps body text airy, but it must shrink with the font: at thumbnail
        // sizes a fixed 3px outgrew the glyphs and pushed formulas out of their box.
        let floor = if style.tight_ops {
            1.0
        } else {
            3.0_f32.min(style.base_px * 0.3)
        };
        el = el.mx(px((style.base_px * spacing).max(floor)));
    } else if spaced && matches!(op, "," | ";") {
        // TeX punctuation: thin space after commas in lists (`1, 2, \cdots, n`).
        el = el.mr(px((style.base_px * 0.17).max(2.0)));
    }
    el.into_any_element()
}

/// Glyphs from the Unicode math symbol blocks, which STIX Two Text does not cover.
fn needs_math_font(glyph: &str) -> bool {
    glyph.chars().any(|c| {
        matches!(
            u32::from(c),
            0x2190..=0x23FF | 0x27C0..=0x27FF | 0x2900..=0x2AFF | 0x25A0..=0x25FF
        )
    })
}

fn apply_text_style(el: gpui_kit::Div, text_style: TextStyle) -> gpui_kit::Div {
    match text_style {
        TextStyle::Bold => el.font_weight(FontWeight::BOLD),
        TextStyle::Italic => el.italic(),
        TextStyle::BoldItalic => el.font_weight(FontWeight::BOLD).italic(),
        TextStyle::Normal | TextStyle::Monospace => el,
    }
}

fn render_text_run(
    node: &MathNode,
    content: &str,
    text_style: TextStyle,
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    if is_editable_text_node(node) {
        let text_path = child_path(path, PathStep::TextContent);
        if content.is_empty() {
            return render_placeholder_slot(style, &text_path, ctx);
        }
        if ctx.on_select.is_some() {
            let mut row = div().flex().flex_row().items_center();
            if ctx.matches(&text_path, 0) {
                row = row.child(render_caret(style, ctx.inline_command));
            }
            for (char_idx, ch) in content.chars().enumerate() {
                let (display, css_style) = if ch == ' ' {
                    ("\u{00A0}".to_string(), text_style)
                } else {
                    math_styled_text(&ch.to_string(), text_style, style)
                };
                let glyph = apply_text_style(
                    apply_font(div(), style)
                        .text_size(px(style.base_px))
                        .text_color(style.ink)
                        .child(display),
                    css_style,
                );
                row = row.child(attach_slot_click(
                    glyph,
                    text_path.clone(),
                    CaretHit::Atom(char_idx),
                    style,
                    ctx,
                ));
                if ctx.matches(&text_path, char_idx + 1) {
                    row = row.child(render_caret(style, ctx.inline_command));
                }
            }
            return row.into_any_element();
        }
    }

    if content.is_empty() {
        return render_placeholder_slot(style, path, ctx);
    }
    let (shown, css_style) = math_styled_text(content, text_style, style);
    apply_text_style(
        apply_font(div(), style)
            .text_size(px(style.base_px))
            .text_color(style.ink)
            .child(shown),
        css_style,
    )
    .into_any_element()
}

fn render_fraction(
    numerator: &MathNode,
    denominator: &MathNode,
    show_bar: bool,
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    let sub_style = style.scaled(0.95);
    // The bar overhangs its numerator and denominator by about a tenth of an em, as in TeX.
    let pad_x = (style.base_px * 0.1).max(2.0);
    let pad_y = (style.base_px * 0.12).max(2.0);
    let num_path = child_path(path, PathStep::FracNum);
    let den_path = child_path(path, PathStep::FracDen);

    let mut col = div().flex().flex_col().items_center().mx(px(3.0)).child(
        div()
            .flex()
            .justify_center()
            .px(px(pad_x))
            .pb(px(pad_y))
            .child(render_node(numerator, sub_style, &num_path, ctx)),
    );

    if show_bar {
        col = col.child(div().w_full().h(px(rule_px(style))).bg(style.ink));
    }

    col.child(
        div()
            .flex()
            .justify_center()
            .px(px(pad_x))
            .pt(px(pad_y))
            .child(render_node(denominator, sub_style, &den_path, ctx)),
    )
    .into_any_element()
}

fn render_radical(
    index: Option<&MathNode>,
    radicand: &MathNode,
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    let inner_style = style.scaled(0.95);
    let idx_style = style.scaled(0.60);
    let hook_w = (style.base_px * 0.56).clamp(11.0, 24.0);
    let stroke_w = rule_px(style);
    let ink = style.ink;

    // Stretch so the index column is exactly as tall as the drawn sign.
    let mut row = div().flex().flex_row().items_stretch().mx(px(2.0));

    if let Some(deg) = index {
        let deg_path = child_path(path, PathStep::RadIndex);
        // The tick peaks 51% down the sign, whatever the radicand holds (nested roots,
        // scripts, stacked fractions). Seat the index on a spacer that is a share of the
        // real sign height, with a floor for short radicands, so it always clears the tick.
        let floor = style.base_px * 0.5;
        row = row.child(
            div()
                .flex()
                .flex_col()
                .justify_end()
                .mr(px(-hook_w * 0.22))
                .child(render_node(deg, idx_style, &deg_path, ctx))
                .child(div().flex_shrink_0().min_h(px(floor)).h(relative(0.53))),
        );
    }

    let body_path = child_path(path, PathStep::RadBody);
    let radical_box = div()
        .relative()
        .flex()
        .flex_row()
        .items_stretch()
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let x0 = f32::from(bounds.left());
                    let x1 = f32::from(bounds.right());
                    let y0 = f32::from(bounds.top());
                    let y1 = f32::from(bounds.bottom());
                    let h = (y1 - y0).max(1.0);
                    let w = (x1 - x0).max(1.0);
                    let hw = hook_w.min(w * 0.6);

                    let y_bar = y0 + 1.0 + stroke_w * 0.5;
                    let y_bot = y1 - 1.5;
                    let y_tick_start = y0 + h * 0.58;
                    let y_tick_peak = y0 + h * 0.51;

                    let p0 = point(px(x0 + hw * 0.06), px(y_tick_start));
                    let p1 = point(px(x0 + hw * 0.26), px(y_tick_peak));
                    let p2 = point(px(x0 + hw * 0.48), px(y_bot));
                    let p3 = point(px(x0 + hw), px(y_bar));
                    let p4 = point(px(x1 - 1.0), px(y_bar));

                    let mut path = PathBuilder::stroke(px(stroke_w));
                    path.move_to(p0);
                    path.line_to(p1);
                    path.line_to(p2);
                    path.line_to(p3);
                    path.line_to(p4);
                    if let Ok(built) = path.build() {
                        window.paint_path(built, ink);
                    }

                    // Typographic downstroke accent for crisp radical weight.
                    let mut down = PathBuilder::stroke(px(stroke_w * 1.2));
                    down.move_to(p1);
                    down.line_to(p2);
                    if let Ok(built) = down.build() {
                        window.paint_path(built, ink);
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
        .child(div().w(px(hook_w)).flex_shrink_0())
        .child(
            div()
                .pt(px(stroke_w + 3.0))
                .pb(px(1.0))
                .pl(px(3.0))
                .pr(px(5.0))
                .flex()
                .items_center()
                .child(render_node(radicand, inner_style, &body_path, ctx)),
        );

    row.child(radical_box).into_any_element()
}

fn is_limit_operator(base: &MathNode) -> bool {
    matches!(
        base,
        MathNode::Text { content, .. }
            if matches!(
                content.as_str(),
                "lim" | "limsup" | "liminf" | "max" | "min" | "sup" | "inf" | "argmax" | "argmin"
            )
    )
}

fn render_script(
    base: &MathNode,
    subscript: Option<&MathNode>,
    superscript: Option<&MathNode>,
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    let script_style = style.scaled(0.68);
    let base_path = child_path(path, PathStep::ScriptBase);
    let sub_path = child_path(path, PathStep::ScriptSub);
    let sup_path = child_path(path, PathStep::ScriptSup);

    if is_limit_operator(base) {
        let mut col = div().flex().flex_col().items_center().mx(px(3.0));
        if let Some(sup) = superscript {
            col = col.child(div().mb(px(1.0)).child(render_node(
                sup,
                script_style,
                &sup_path,
                ctx,
            )));
        }
        col = col.child(render_node(base, style, &base_path, ctx));
        if let Some(sub) = subscript {
            col = col.child(div().mt(px(1.0)).child(render_node(
                sub,
                script_style,
                &sub_path,
                ctx,
            )));
        }
        return col.into_any_element();
    }

    // `60^\circ`: the ring operator shrunk to script size read as a stray dot. Draw the
    // degree sign at full size instead, which already sits at superscript height.
    if subscript.is_none() && superscript.is_some_and(is_degree_ring) {
        return div()
            .flex()
            .flex_row()
            .items_center()
            .child(render_node(base, style, &base_path, ctx))
            .child(render_node(
                &MathNode::Operator("°".into()),
                style,
                &sup_path,
                ctx,
            ))
            .into_any_element();
    }

    // With both scripts the stacked pair already straddles the base; the single-script
    // offsets would push them too far apart (`x_i^2`).
    let both = superscript.is_some() && subscript.is_some();
    // The column is centered on the base, so a margin only moves a lone script by half its
    // size: a subscript needs ~0.6em to drop below the baseline (`a_1 x`, not `a1x`).
    let tall_base = contains_tall_node(base) || matches!(base, MathNode::Radical { .. });
    let (sup_mb, sub_mt) = if both || tall_base {
        (0.02, 0.0)
    } else {
        (0.30, 0.60)
    };
    // TeX placement: a lone subscript tucks under the italic overhang (no gap after `a`), and
    // every script column ends with ~0.1em of script space so it never touches the next glyph
    // (`b_1 y` used to render as `b ₁y` with the `₁` against the `y`).
    let radical_base = matches!(base, MathNode::Radical { .. });
    let tuck = if subscript.is_some() && superscript.is_none() {
        -style.base_px * 0.07
    } else if radical_base {
        // The overbar runs past the radicand; TeX hangs the exponent right at its end.
        -style.base_px * 0.12
    } else {
        style.base_px * 0.02
    };
    let mut scripts_col = div()
        .flex()
        .flex_col()
        .justify_between()
        .ml(px(tuck))
        // TeX's script space (0.05 em): a wider gap made `b^2 - 4ac` look loose.
        .mr(px(style.base_px * 0.06));
    if let Some(sup) = superscript {
        let lift = if radical_base {
            -style.base_px * 0.22
        } else {
            0.0
        };
        scripts_col = scripts_col.child(
            div()
                .mt(px(lift))
                .mb(px(style.base_px * sup_mb))
                .child(render_node(sup, script_style, &sup_path, ctx)),
        );
    }
    if let Some(sub) = subscript {
        scripts_col = scripts_col.child(div().mt(px(style.base_px * sub_mt)).child(render_node(
            sub,
            script_style,
            &sub_path,
            ctx,
        )));
    }

    // A tall base (`\left( … \frac12 \right)^4`): centering the scripts on it left the
    // exponent floating halfway up the bracket. TeX hangs a superscript off the top corner
    // and a subscript off the bottom one, so pin the column to the matching edge.
    let row = div()
        .flex()
        .flex_row()
        .child(render_node(base, style, &base_path, ctx));
    // A radical's overbar makes it taller than its letters, so `\sqrt{x}^3` also hangs its
    // exponent off the top corner instead of floating beside the middle.
    let row = if !contains_tall_node(base) && !matches!(base, MathNode::Radical { .. }) {
        row.items_center()
    } else if both {
        row.items_stretch()
    } else if superscript.is_some() {
        row.items_start()
    } else {
        row.items_end()
    };
    row.child(scripts_col).into_any_element()
}

fn is_degree_ring(node: &MathNode) -> bool {
    match node {
        MathNode::Operator(op) | MathNode::Identifier(op) => op == "∘" || op == "°",
        MathNode::Row(items) => items.len() == 1 && is_degree_ring(&items[0]),
        _ => false,
    }
}

fn render_nary(
    operator: NaryOperator,
    lower: Option<&MathNode>,
    upper: Option<&MathNode>,
    body: &MathNode,
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    let (sym, stacked_limits) = match operator {
        NaryOperator::Integral => ("∫", false),
        NaryOperator::DoubleIntegral => ("∬", false),
        NaryOperator::TripleIntegral => ("∭", false),
        NaryOperator::ContourIntegral => ("∮", false),
        NaryOperator::SurfaceIntegral => ("∯", false),
        NaryOperator::Sum => ("∑", true),
        NaryOperator::Product => ("∏", true),
        NaryOperator::Coproduct => ("∐", true),
        NaryOperator::Union => ("⋃", true),
        NaryOperator::Intersection => ("⋂", true),
        NaryOperator::DirectSum => ("⨁", true),
    };
    let limit_style = style.scaled(0.57);
    let glyph_px = if stacked_limits {
        style.base_px * 1.55
    } else {
        style.base_px * 2.28
    };
    let lower_path = child_path(path, PathStep::NaryLower);
    let upper_path = child_path(path, PathStep::NaryUpper);
    let body_path = child_path(path, PathStep::NaryBody);

    // With STIX Two Math, draw the font's display-size variant (normal stroke weight, as Word
    // and TeX do). Other faces fall back to the scaled text glyph.
    let display = if style.symbol_font == "STIX Two Math" {
        sym.chars()
            .next()
            .and_then(crate::math_glyphs::display_glyph)
    } else {
        None
    };
    let glyph_el = || match &display {
        Some(g) => crate::math_glyphs::render_display_glyph(g, style.base_px, style.ink),
        None => apply_font(div(), style)
            .font_family(style.symbol_font)
            // The glyph's ink overshoots a 1.2 line box; size the box to the ink so an
            // `overflow_hidden` parent (library cards, thumbnails) doesn't cut its tails.
            .line_height(relative(1.4))
            .text_size(px(glyph_px))
            .text_color(style.ink)
            .child(sym)
            .into_any_element(),
    };
    let glyph_h = display
        .as_ref()
        .map_or(style.base_px * 2.4, |g| g.height_px(style.base_px));
    let italic = display
        .as_ref()
        .map_or(style.base_px * 0.2, |g| g.italic_px(style.base_px));

    let op_block = if stacked_limits {
        let mut col = div().flex().flex_col().items_center().mr(px(4.0));
        if let Some(u) = upper {
            col = col.child(render_node(u, limit_style, &upper_path, ctx));
        }
        col = col.child(div().my(px(style.base_px * 0.08)).child(glyph_el()));
        if let Some(l) = lower {
            col = col.child(render_node(l, limit_style, &lower_path, ctx));
        }
        col.into_any_element()
    } else {
        let mut row = div()
            .flex()
            .flex_row()
            .items_center()
            .mr(px(style.base_px * 0.12))
            .child(glyph_el());
        if upper.is_some() || lower.is_some() {
            // Limits span the glyph's ink: the top one sits past the slanted top by the italic
            // correction, the bottom one tucks in at the glyph's foot (TeX placement).
            let mut limits = div()
                .flex()
                .flex_col()
                .h(px(glyph_h))
                .justify_between()
                .ml(px(style.base_px * 0.02));
            // Half the italic correction: the full value left the top limit floating far from
            // the integral's slanted top.
            limits = limits.child(div().ml(px(italic * 0.45)).when_some(upper, |el, u| {
                el.child(render_node(u, limit_style, &upper_path, ctx))
            }));
            limits = limits.child(div().ml(px(-italic * 0.35)).when_some(lower, |el, l| {
                el.child(render_node(l, limit_style, &lower_path, ctx))
            }));
            row = row.child(limits);
        }
        row.into_any_element()
    };

    div()
        .flex()
        .flex_row()
        .items_center()
        .child(op_block)
        .child(render_node(body, style, &body_path, ctx))
        .into_any_element()
}

fn starts_with_relation(cell: &MathNode) -> bool {
    let first = match cell {
        MathNode::Row(items) => items.first(),
        other => Some(other),
    };
    matches!(first, Some(MathNode::Operator(op)) if matches!(
        op.as_str(),
        "=" | "<" | ">" | "≤" | "≥" | "≠" | "≈" | "≡" | "∼" | "≃" | "≅" | "∝" | "→" | "⇒" | "⇔" | "↔"
    ))
}

/// An empty alignment cell is drawn as plain space unless the caret is inside it.
fn alignment_cell_is_quiet(cell: &MathNode, caret_inside: bool) -> bool {
    !caret_inside && matches!(cell, MathNode::Row(items) if items.is_empty())
}

/// `aligned`/`align` parse to a plain matrix; when every column after the first starts
/// with a relation (`x &= 2`), it is laid out like TeX alignment.
fn is_alignment_layout(kind: MatrixKind, rows: &[Vec<MathNode>]) -> bool {
    matches!(kind, MatrixKind::Plain)
        && rows.iter().any(|r| r.len() > 1)
        && rows
            .iter()
            .all(|r| r.iter().skip(1).step_by(2).all(starts_with_relation))
}

/// Renders an alignment cell. A deliberately empty column (the left side of `&= ...`)
/// stays invisible until the caret enters it, instead of showing a dashed slot.
fn render_alignment_cell(
    cell: &MathNode,
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    if alignment_cell_is_quiet(cell, ctx.matches(path, 0)) {
        return div()
            .w(px((style.base_px * 0.25).max(4.0)))
            .h(px((style.base_px * 0.82).max(22.0)))
            .into_any_element();
    }
    render_node(cell, style, path, ctx)
}

fn render_aligned_grid(
    rows: &[Vec<MathNode>],
    alignments: &[ColumnAlign],
    default_align: ColumnAlign,
    is_array: bool,
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    render_aligned_grid_gap(
        rows,
        alignments,
        default_align,
        is_array,
        1.08,
        false,
        style,
        path,
        ctx,
    )
}

#[allow(clippy::too_many_arguments)]
fn render_aligned_grid_gap(
    rows: &[Vec<MathNode>],
    alignments: &[ColumnAlign],
    default_align: ColumnAlign,
    is_array: bool,
    col_gap_em: f32,
    alignment: bool,
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut grid = div()
        .grid()
        .grid_cols_max_content(u16::try_from(columns).unwrap_or(u16::MAX))
        .gap_x(px(style.base_px * col_gap_em))
        .gap_y(px(style.base_px * 0.31))
        // Brackets hug the cells closely, as in TeX and Word.
        .px(px((style.base_px * 0.14).max(3.0)))
        .py(px((style.base_px * 0.12).max(2.0)));
    for (r_idx, row) in rows.iter().enumerate() {
        for (c_idx, cell) in row.iter().enumerate() {
            let align = alignments.get(c_idx).copied().unwrap_or(default_align);
            let cell_box = div().min_w(px(style.base_px * 0.9)).flex().items_center();
            // Each `rl` pair is its own equation: TeX separates pairs by about 2em.
            let cell_box = if alignment && c_idx > 0 && c_idx % 2 == 0 {
                cell_box.ml(px(style.base_px * 1.6))
            } else {
                cell_box
            };
            let cell_box = match align {
                ColumnAlign::Left => cell_box.justify_start(),
                ColumnAlign::Center => cell_box.justify_center(),
                ColumnAlign::Right => cell_box.justify_end(),
            };
            let step = if is_array {
                PathStep::ArrayCell(r_idx, c_idx)
            } else {
                PathStep::MatrixCell(r_idx, c_idx)
            };
            let c_path = child_path(path, step);
            let mut content = div().relative();
            if ctx.cell_is_active(&c_path) {
                content = content.child(
                    div()
                        .absolute()
                        .left(px(-5.0))
                        .right(px(-5.0))
                        .top(px(-1.0))
                        .bottom(px(-1.0))
                        .rounded(px(3.0))
                        .border_1()
                        .border_dashed()
                        .border_color(style.slot_color)
                        .when(!style.is_hc, |cell| cell.bg(style.slot_bg)),
                );
            }
            let index = match cell {
                MathNode::Row(items) => items.len(),
                _ => 1,
            };
            let cell_el = if alignment {
                render_alignment_cell(cell, style, &c_path, ctx)
            } else {
                render_node(cell, style, &c_path, ctx)
            };
            grid = grid.child(attach_slot_click(
                cell_box.child(content.child(cell_el)),
                c_path,
                CaretHit::Boundary(index),
                style,
                ctx,
            ));
        }
        for _ in row.len()..columns {
            grid = grid.child(div());
        }
    }
    grid.into_any_element()
}

fn render_matrix(
    kind: MatrixKind,
    rows: &[Vec<MathNode>],
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    let default_align = if matches!(kind, MatrixKind::Cases | MatrixKind::Plain) {
        ColumnAlign::Left
    } else {
        ColumnAlign::Center
    };
    // `aligned`/`align` parse to a plain matrix; when every column after the first starts
    // with a relation (`x &= 2`), lay it out like TeX: right/left pairs with no column gap.
    let is_alignment = is_alignment_layout(kind, rows);
    let grid = if is_alignment {
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        let aligns: Vec<ColumnAlign> = (0..columns)
            .map(|c| {
                if c % 2 == 0 {
                    ColumnAlign::Right
                } else {
                    ColumnAlign::Left
                }
            })
            .collect();
        render_aligned_grid_gap(
            rows,
            &aligns,
            default_align,
            false,
            0.12,
            true,
            style,
            path,
            ctx,
        )
    } else {
        render_aligned_grid(rows, &[], default_align, false, style, path, ctx)
    };
    let (left_delim, right_delim) = match kind {
        MatrixKind::Plain => (DelimiterKind::Empty, DelimiterKind::Empty),
        MatrixKind::Parentheses => (DelimiterKind::ParenOpen, DelimiterKind::ParenClose),
        MatrixKind::Brackets => (DelimiterKind::BracketOpen, DelimiterKind::BracketClose),
        MatrixKind::Braces => (DelimiterKind::BraceOpen, DelimiterKind::BraceClose),
        MatrixKind::VerticalBars => (DelimiterKind::Pipe, DelimiterKind::Pipe),
        MatrixKind::DoubleVerticalBars => (DelimiterKind::DoublePipe, DelimiterKind::DoublePipe),
        MatrixKind::Cases => (DelimiterKind::BraceOpen, DelimiterKind::Empty),
    };

    with_matrix_toolbar(
        wrap_with_delimiters(left_delim, right_delim, grid, rows.len().max(2), style),
        Some(kind),
        path,
        ctx,
    )
}

fn render_line_margin_click_zone(
    id: usize,
    c_path: Vec<PathStep>,
    target_index: usize,
    min_h: f32,
    grow: bool,
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    let mut zone = div().min_h(px(min_h));
    if grow {
        zone = zone.flex_1().min_w(px(20.0));
    } else {
        zone = zone.w(px(16.0)).flex_shrink_0();
    }
    let Some(cb) = ctx.on_select else {
        return zone.into_any_element();
    };
    let cb = Rc::clone(cb);
    zone.id(("math-line-margin", id))
        .cursor_text()
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            cb(
                VisualCursor {
                    row_path: c_path.clone(),
                    index: target_index,
                },
                event.modifiers().shift,
                window,
                cx,
            );
        })
        .into_any_element()
}

fn render_aligned_array(
    alignments: &[ColumnAlign],
    rows: &[Vec<MathNode>],
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    let is_root_doc = path == [PathStep::RowChild(0)] || path.is_empty();
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);

    if is_root_doc {
        // Line numbers are an editor gutter, not math: only show them in the live editor.
        let show_line_numbers = rows.len() >= 2 && ctx.cursor.is_some();
        let line_min_h = (style.base_px * 1.25).max(26.0);
        let mut lines_col = div().w_full().min_w_0().flex().flex_col().gap(px(12.0));

        for (r_idx, row) in rows.iter().enumerate() {
            let is_active_line = ctx.focused
                && ctx.cursor.is_some_and(|cursor| {
                    cursor.row_path.starts_with(path)
                        && matches!(
                            cursor.row_path.get(path.len()),
                            Some(PathStep::ArrayCell(r, _)) if *r == r_idx
                        )
                });

            let mut line_band = div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_row()
                .items_center()
                .rounded(px(4.0))
                .px(px(8.0))
                .py(px(4.0));

            if is_active_line {
                line_band = line_band.bg(style.active_line).when(style.is_hc, |band| {
                    band.border_1().border_color(style.accent_line)
                });
            }

            if show_line_numbers {
                line_band = line_band.child(
                    div()
                        .w(px(22.0))
                        .flex_shrink_0()
                        .mr(px(10.0))
                        .text_right()
                        .font_family(MONO_FONT)
                        .text_size(px(11.0))
                        .text_color(if is_active_line {
                            style.accent
                        } else {
                            style.muted_ink
                        })
                        .child((r_idx + 1).to_string()),
                );
            }

            if columns <= 1 {
                let empty_fallback = MathNode::Row(Vec::new());
                let cell = row.first().unwrap_or(&empty_fallback);
                let c_path = child_path(path, PathStep::ArrayCell(r_idx, 0));
                let end_index = match cell {
                    MathNode::Row(items) => items.len(),
                    _ => 1,
                };
                let math_content = div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .child(render_node(cell, style, &c_path, ctx));

                let left_id = ctx.next_slot_id();
                let right_id = ctx.next_slot_id();
                match style.editor_align {
                    EditorAlign::Left => {
                        line_band =
                            line_band
                                .child(math_content)
                                .child(render_line_margin_click_zone(
                                    right_id, c_path, end_index, line_min_h, true, ctx,
                                ));
                    }
                    EditorAlign::Center => {
                        line_band = line_band
                            .child(render_line_margin_click_zone(
                                left_id,
                                c_path.clone(),
                                0,
                                line_min_h,
                                true,
                                ctx,
                            ))
                            .child(math_content)
                            .child(render_line_margin_click_zone(
                                right_id, c_path, end_index, line_min_h, true, ctx,
                            ));
                    }
                    EditorAlign::Right => {
                        line_band = line_band
                            .child(render_line_margin_click_zone(
                                left_id,
                                c_path.clone(),
                                0,
                                line_min_h,
                                true,
                                ctx,
                            ))
                            .child(math_content)
                            .child(render_line_margin_click_zone(
                                right_id, c_path, end_index, line_min_h, false, ctx,
                            ));
                    }
                }
            } else {
                let mut cells_row = div()
                    .flex_shrink_0()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(style.base_px * 1.08));
                let mut last_cell_path = child_path(path, PathStep::ArrayCell(r_idx, 0));
                let mut last_end_idx = 0usize;
                for (c_idx, cell) in row.iter().enumerate() {
                    let align = alignments
                        .get(c_idx)
                        .copied()
                        .unwrap_or(ColumnAlign::Center);
                    let cell_box = div().min_w(px(style.base_px * 0.9)).flex().items_center();
                    let cell_box = match align {
                        ColumnAlign::Left => cell_box.justify_start(),
                        ColumnAlign::Center => cell_box.justify_center(),
                        ColumnAlign::Right => cell_box.justify_end(),
                    };
                    let c_path = child_path(path, PathStep::ArrayCell(r_idx, c_idx));
                    let mut content = div().relative();
                    if ctx.cell_is_active(&c_path) {
                        content = content.child(
                            div()
                                .absolute()
                                .left(px(-5.0))
                                .right(px(-5.0))
                                .top(px(-1.0))
                                .bottom(px(-1.0))
                                .rounded(px(3.0))
                                .border_1()
                                .border_dashed()
                                .border_color(style.slot_color)
                                .when(!style.is_hc, |box_el| box_el.bg(style.slot_bg)),
                        );
                    }
                    let index = match cell {
                        MathNode::Row(items) => items.len(),
                        _ => 1,
                    };
                    last_cell_path = c_path.clone();
                    last_end_idx = index;
                    cells_row = cells_row.child(attach_slot_click(
                        cell_box
                            .child(content.child(render_alignment_cell(cell, style, &c_path, ctx))),
                        c_path,
                        CaretHit::Boundary(index),
                        style,
                        ctx,
                    ));
                }
                let right_id = ctx.next_slot_id();
                let first_path = child_path(path, PathStep::ArrayCell(r_idx, 0));
                let left_id = ctx.next_slot_id();
                match style.editor_align {
                    EditorAlign::Left => {
                        line_band =
                            line_band
                                .child(cells_row)
                                .child(render_line_margin_click_zone(
                                    right_id,
                                    last_cell_path,
                                    last_end_idx,
                                    line_min_h,
                                    true,
                                    ctx,
                                ));
                    }
                    EditorAlign::Center => {
                        line_band = line_band
                            .child(render_line_margin_click_zone(
                                left_id, first_path, 0, line_min_h, true, ctx,
                            ))
                            .child(cells_row)
                            .child(render_line_margin_click_zone(
                                right_id,
                                last_cell_path,
                                last_end_idx,
                                line_min_h,
                                true,
                                ctx,
                            ));
                    }
                    EditorAlign::Right => {
                        line_band = line_band
                            .child(render_line_margin_click_zone(
                                left_id, first_path, 0, line_min_h, true, ctx,
                            ))
                            .child(cells_row)
                            .child(render_line_margin_click_zone(
                                right_id,
                                last_cell_path,
                                last_end_idx,
                                line_min_h,
                                false,
                                ctx,
                            ));
                    }
                }
            }

            lines_col = lines_col.child(line_band);
        }

        let content = lines_col.into_any_element();
        if columns > 1 {
            return with_matrix_toolbar(content, None, path, ctx);
        }
        return content;
    }

    with_matrix_toolbar(
        render_aligned_grid(
            rows,
            alignments,
            ColumnAlign::Center,
            true,
            style,
            path,
            ctx,
        ),
        None,
        path,
        ctx,
    )
}

fn with_matrix_toolbar(
    content: AnyElement,
    kind: Option<MatrixKind>,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    let Some(toolbar) = ctx.toolbar_for(path) else {
        return content;
    };
    div()
        .relative()
        .child(content)
        .child(
            div()
                .absolute()
                .bottom_full()
                .left_0()
                .right_0()
                .mb(px(12.0))
                .flex()
                .justify_center()
                .child(toolbar(kind)),
        )
        .into_any_element()
}

fn render_delimited(
    left: DelimiterKind,
    right: DelimiterKind,
    body: &MathNode,
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    let row_scale = if contains_tall_node(body) { 2 } else { 1 };
    let body_path = child_path(path, PathStep::DelimBody);
    wrap_with_delimiters(
        left,
        right,
        render_node(body, style, &body_path, ctx),
        row_scale,
        style,
    )
}

fn contains_tall_node(node: &MathNode) -> bool {
    match node {
        MathNode::Fraction { .. }
        | MathNode::Matrix { .. }
        | MathNode::AlignedArray { .. }
        | MathNode::Nary { .. } => true,
        MathNode::Row(items) => items.iter().any(contains_tall_node),
        MathNode::Delimiter { body, .. }
        | MathNode::Radical { radicand: body, .. }
        | MathNode::Enclosure { body, .. }
        | MathNode::Stacked { base: body, .. }
        | MathNode::Colored { body, .. } => contains_tall_node(body),
        MathNode::BevelledFraction {
            numerator,
            denominator,
        } => contains_tall_node(numerator) || contains_tall_node(denominator),
        _ => false,
    }
}

fn wrap_with_delimiters(
    left: DelimiterKind,
    right: DelimiterKind,
    inner: AnyElement,
    height_rows: usize,
    style: MathRenderStyle,
) -> AnyElement {
    let mut row = div().flex().flex_row().items_stretch().mx(px(2.0));
    if left != DelimiterKind::Empty {
        row = row.child(render_stretchy_delimiter(left, height_rows, style));
    }
    row = row.child(div().flex().items_center().px(px(2.0)).child(inner));
    if right != DelimiterKind::Empty {
        row = row.child(render_stretchy_delimiter(right, height_rows, style));
    }
    row.into_any_element()
}

fn paint_delimiter_path(
    kind: DelimiterKind,
    bounds: Bounds<Pixels>,
    stroke_w: f32,
    ink: Hsla,
    window: &mut Window,
) {
    let x0 = f32::from(bounds.left());
    let x1 = f32::from(bounds.right());
    let y0 = f32::from(bounds.top());
    let y1 = f32::from(bounds.bottom());
    let w = (x1 - x0).max(1.0);
    let h = (y1 - y0).max(1.0);
    let pad_y = (stroke_w * 0.5 + 1.0).min(h * 0.15);
    let top_y = y0 + pad_y;
    let bot_y = y1 - pad_y;
    let mid_y = y0 + h * 0.5;

    let mut path = PathBuilder::stroke(px(stroke_w));
    match kind {
        DelimiterKind::ParenOpen => {
            let x_tip = x0 + w * 0.84;
            let x_ctrl = x0 + w * 0.14;
            path.move_to(point(px(x_tip), px(top_y)));
            path.cubic_bezier_to(
                point(px(x_tip), px(bot_y)),
                point(px(x_ctrl), px(y0 + h * 0.24)),
                point(px(x_ctrl), px(y0 + h * 0.76)),
            );
        }
        DelimiterKind::ParenClose => {
            let x_tip = x0 + w * 0.16;
            let x_ctrl = x0 + w * 0.86;
            path.move_to(point(px(x_tip), px(top_y)));
            path.cubic_bezier_to(
                point(px(x_tip), px(bot_y)),
                point(px(x_ctrl), px(y0 + h * 0.24)),
                point(px(x_ctrl), px(y0 + h * 0.76)),
            );
        }
        DelimiterKind::BracketOpen => {
            let x_in = x0 + w * 0.84;
            let x_stem = x0 + w * 0.24;
            path.move_to(point(px(x_in), px(top_y)));
            path.line_to(point(px(x_stem), px(top_y)));
            path.line_to(point(px(x_stem), px(bot_y)));
            path.line_to(point(px(x_in), px(bot_y)));
        }
        DelimiterKind::BracketClose => {
            let x_in = x0 + w * 0.16;
            let x_stem = x0 + w * 0.76;
            path.move_to(point(px(x_in), px(top_y)));
            path.line_to(point(px(x_stem), px(top_y)));
            path.line_to(point(px(x_stem), px(bot_y)));
            path.line_to(point(px(x_in), px(bot_y)));
        }
        DelimiterKind::FloorOpen => {
            let x_in = x0 + w * 0.84;
            let x_stem = x0 + w * 0.24;
            path.move_to(point(px(x_stem), px(top_y)));
            path.line_to(point(px(x_stem), px(bot_y)));
            path.line_to(point(px(x_in), px(bot_y)));
        }
        DelimiterKind::FloorClose => {
            let x_in = x0 + w * 0.16;
            let x_stem = x0 + w * 0.76;
            path.move_to(point(px(x_stem), px(top_y)));
            path.line_to(point(px(x_stem), px(bot_y)));
            path.line_to(point(px(x_in), px(bot_y)));
        }
        DelimiterKind::CeilOpen => {
            let x_in = x0 + w * 0.84;
            let x_stem = x0 + w * 0.24;
            path.move_to(point(px(x_in), px(top_y)));
            path.line_to(point(px(x_stem), px(top_y)));
            path.line_to(point(px(x_stem), px(bot_y)));
        }
        DelimiterKind::CeilClose => {
            let x_in = x0 + w * 0.16;
            let x_stem = x0 + w * 0.76;
            path.move_to(point(px(x_in), px(top_y)));
            path.line_to(point(px(x_stem), px(top_y)));
            path.line_to(point(px(x_stem), px(bot_y)));
        }
        DelimiterKind::BraceOpen => {
            paint_curly_brace(
                &mut path,
                x0 + w * 0.86,
                x0 + w * 0.50,
                x0 + w * 0.14,
                top_y,
                bot_y,
                mid_y,
            );
        }
        DelimiterKind::BraceClose => {
            paint_curly_brace(
                &mut path,
                x0 + w * 0.14,
                x0 + w * 0.50,
                x0 + w * 0.86,
                top_y,
                bot_y,
                mid_y,
            );
        }
        DelimiterKind::AngleOpen => {
            let x_tip = x0 + w * 0.82;
            let x_mid = x0 + w * 0.20;
            path.move_to(point(px(x_tip), px(top_y)));
            path.line_to(point(px(x_mid), px(mid_y)));
            path.line_to(point(px(x_tip), px(bot_y)));
        }
        DelimiterKind::AngleClose => {
            let x_tip = x0 + w * 0.18;
            let x_mid = x0 + w * 0.80;
            path.move_to(point(px(x_tip), px(top_y)));
            path.line_to(point(px(x_mid), px(mid_y)));
            path.line_to(point(px(x_tip), px(bot_y)));
        }
        DelimiterKind::Pipe => {
            let cx = x0 + w * 0.5;
            path.move_to(point(px(cx), px(top_y)));
            path.line_to(point(px(cx), px(bot_y)));
        }
        DelimiterKind::DoublePipe => {
            let cx = x0 + w * 0.5;
            let half_gap = (w * 0.16).clamp(1.5, 2.4);
            path.move_to(point(px(cx - half_gap), px(top_y)));
            path.line_to(point(px(cx - half_gap), px(bot_y)));
            path.move_to(point(px(cx + half_gap), px(top_y)));
            path.line_to(point(px(cx + half_gap), px(bot_y)));
        }
        DelimiterKind::Empty => return,
    }
    if let Ok(built) = path.build() {
        window.paint_path(built, ink);
    }
}

/// A horizontal curly brace spanning its parent's width (`\overbrace` tip up, `\underbrace`
/// tip down), drawn on a canvas so it stretches like the TeX glyph instead of a bracket box.
fn horizontal_brace_el(style: MathRenderStyle, tip_up: bool) -> AnyElement {
    let ink = style.ink;
    let stroke_w = rule_px(style);
    let h = (style.base_px * 0.38).clamp(6.0, 14.0);
    let gap = (style.base_px * 0.08).max(1.5);
    let el = div()
        .w_full()
        .min_w(px(style.base_px * 0.9))
        .h(px(h))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let inset = stroke_w * 0.5;
                    let x0 = f32::from(bounds.left()) + inset;
                    let x1 = f32::from(bounds.right()) - inset;
                    let top = f32::from(bounds.top()) + inset;
                    let bot = f32::from(bounds.bottom()) - inset;
                    let (y_edge, y_tip) = if tip_up { (bot, top) } else { (top, bot) };
                    let y_stem = f32::midpoint(top, bot);
                    let cx = f32::midpoint(x0, x1);
                    let r = ((x1 - x0) * 0.18).min((bot - top) * 1.2).max(1.0);
                    let mut path = PathBuilder::stroke(px(stroke_w));
                    path.move_to(point(px(x0), px(y_edge)));
                    path.curve_to(point(px(x0 + r), px(y_stem)), point(px(x0), px(y_stem)));
                    path.line_to(point(px((cx - r).max(x0 + r)), px(y_stem)));
                    path.curve_to(point(px(cx), px(y_tip)), point(px(cx), px(y_stem)));
                    path.curve_to(
                        point(px((cx + r).min(x1 - r)), px(y_stem)),
                        point(px(cx), px(y_stem)),
                    );
                    path.line_to(point(px(x1 - r), px(y_stem)));
                    path.curve_to(point(px(x1), px(y_edge)), point(px(x1), px(y_stem)));
                    if let Ok(built) = path.build() {
                        window.paint_path(built, ink);
                    }
                },
            )
            .size_full(),
        );
    if tip_up {
        el.mb(px(gap))
    } else {
        el.mt(px(gap))
    }
    .into_any_element()
}

fn paint_curly_brace(
    path: &mut PathBuilder,
    x_outer: f32,
    x_stem: f32,
    x_cusp: f32,
    top_y: f32,
    bot_y: f32,
    mid_y: f32,
) {
    let r = ((bot_y - top_y) * 0.16).clamp(2.5, 9.0);
    path.move_to(point(px(x_outer), px(top_y)));
    path.curve_to(
        point(px(x_stem), px(top_y + r)),
        point(px(x_stem), px(top_y)),
    );
    path.line_to(point(px(x_stem), px((mid_y - r).max(top_y + r))));
    path.curve_to(point(px(x_cusp), px(mid_y)), point(px(x_stem), px(mid_y)));
    path.curve_to(
        point(px(x_stem), px((mid_y + r).min(bot_y - r))),
        point(px(x_stem), px(mid_y)),
    );
    path.line_to(point(px(x_stem), px(bot_y - r)));
    path.curve_to(point(px(x_outer), px(bot_y)), point(px(x_stem), px(bot_y)));
}

fn render_stretchy_delimiter(
    kind: DelimiterKind,
    height_rows: usize,
    style: MathRenderStyle,
) -> AnyElement {
    let tall = height_rows >= 2;
    let stroke_w = rule_px(style) * 0.9;
    let width_px = match kind {
        DelimiterKind::Empty => return div().into_any_element(),
        DelimiterKind::ParenOpen | DelimiterKind::ParenClose => {
            if tall {
                (style.base_px * 0.40).clamp(10.0, 18.0)
            } else {
                (style.base_px * 0.34).clamp(8.0, 14.0)
            }
        }
        DelimiterKind::BracketOpen
        | DelimiterKind::BracketClose
        | DelimiterKind::FloorOpen
        | DelimiterKind::FloorClose
        | DelimiterKind::CeilOpen
        | DelimiterKind::CeilClose => (style.base_px * 0.32).clamp(7.5, 13.0),
        DelimiterKind::BraceOpen | DelimiterKind::BraceClose => {
            if tall {
                (style.base_px * 0.48).clamp(12.0, 20.0)
            } else {
                (style.base_px * 0.42).clamp(10.0, 17.0)
            }
        }
        DelimiterKind::AngleOpen | DelimiterKind::AngleClose => {
            (style.base_px * 0.40).clamp(9.0, 16.0)
        }
        DelimiterKind::Pipe => (style.base_px * 0.22).clamp(6.0, 10.0),
        DelimiterKind::DoublePipe => (style.base_px * 0.36).clamp(9.0, 15.0),
    };
    let ink = style.ink;

    div()
        .relative()
        .w(px(width_px))
        .flex_shrink_0()
        .my(px(1.0))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    paint_delimiter_path(kind, bounds, stroke_w, ink, window);
                },
            )
            .absolute()
            .inset_0(),
        )
        .into_any_element()
}

fn render_accent(
    symbol: &str,
    base: &MathNode,
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    // Rows center their items, so a mark stacked on top pushed the base half its height below
    // the baseline (`\dot{x} + 1` had the x sitting low). Balance it with the same space below.
    let em = style.base_px;
    let balance = match symbol {
        "\u{0332}" | "\u{0305}" => 0.0,
        "\u{0302}" => (em * 0.30).max(7.0) + 1.0,
        "⌒" => (em * 0.34).max(7.0) + 1.0,
        "\u{0304}" => rule_px(style) + em * 0.06,
        "\u{20D7}" | "\u{20D6}" => (em * 0.32).max(7.0),
        _ if matches!(base, MathNode::Row(items) if items.is_empty()) => 0.0,
        _ => em * 0.62,
    };
    let inner = render_accent_mark(symbol, base, style, path, ctx);
    if balance <= 0.0 {
        return inner;
    }
    div().pb(px(balance)).child(inner).into_any_element()
}

fn render_accent_mark(
    symbol: &str,
    base: &MathNode,
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    let base_path = child_path(path, PathStep::AccentBase);
    if symbol == "\u{0332}" {
        return div()
            .border_b_1()
            .border_color(style.ink)
            .pb(px(1.0))
            .child(render_node(base, style, &base_path, ctx))
            .into_any_element();
    }
    if symbol == "\u{0305}" {
        return div()
            .border_t_1()
            .border_color(style.ink)
            .pt(px(1.0))
            .child(render_node(base, style, &base_path, ctx))
            .into_any_element();
    }
    if symbol == "\u{0302}" || symbol == "⌒" {
        let is_arc = symbol == "⌒";
        let ink = style.ink;
        let stroke_w = rule_px(style);
        let mark_h = (style.base_px * if is_arc { 0.34 } else { 0.30 }).max(7.0);
        return div()
            .flex()
            .flex_col()
            .items_center()
            .mx(px(1.0))
            .child(
                div()
                    .relative()
                    .w_full()
                    .min_w(px(12.0))
                    .h(px(mark_h))
                    .mb(px(1.0))
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, (), window, _| {
                                let x0 = f32::from(bounds.left()) + 1.0;
                                let x1 = f32::from(bounds.right()) - 1.0;
                                if x1 <= x0 {
                                    return;
                                }
                                let y0 = f32::from(bounds.top()) + 1.0;
                                let y1 = f32::from(bounds.bottom()) - 1.0;
                                let mid_x = (x0 + x1) * 0.5;
                                let mut path = PathBuilder::stroke(px(stroke_w));
                                if is_arc {
                                    let ctrl_y = y0 - (y1 - y0) * 0.45;
                                    path.move_to(point(px(x0), px(y1)));
                                    path.curve_to(
                                        point(px(x1), px(y1)),
                                        point(px(mid_x), px(ctrl_y)),
                                    );
                                } else {
                                    path.move_to(point(px(x0), px(y1)));
                                    path.line_to(point(px(mid_x), px(y0)));
                                    path.line_to(point(px(x1), px(y1)));
                                }
                                if let Ok(built) = path.build() {
                                    window.paint_path(built, ink);
                                }
                            },
                        )
                        .absolute()
                        .inset_0(),
                    ),
            )
            .child(render_node(base, style, &base_path, ctx))
            .into_any_element();
    }

    if symbol == "\u{0304}" {
        // Macron: a thin rule a little narrower than the base, not a floating hyphen glyph.
        let stroke_w = rule_px(style);
        return div()
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .w_full()
                    .min_w(px(style.base_px * 0.45))
                    .px(px(style.base_px * 0.08))
                    .mb(px(style.base_px * 0.06))
                    .child(div().w_full().h(px(stroke_w)).bg(style.ink)),
            )
            .child(render_node(base, style, &base_path, ctx))
            .into_any_element();
    }
    if symbol == "\u{20D7}" || symbol == "\u{20D6}" {
        // Vector arrows stretch across the whole base (`\vec{AB}`), drawn as a path.
        let points_right = symbol == "\u{20D7}";
        let ink = style.ink;
        let stroke_w = rule_px(style);
        let mark_h = (style.base_px * 0.32).max(7.0);
        return div()
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .relative()
                    .w_full()
                    .min_w(px(style.base_px * 0.6))
                    .h(px(mark_h))
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, (), window, _| {
                                let x0 = f32::from(bounds.left()) + 1.0;
                                let x1 = f32::from(bounds.right()) - 1.0;
                                if x1 <= x0 {
                                    return;
                                }
                                let top = f32::from(bounds.top());
                                let bottom = f32::from(bounds.bottom());
                                let mid_y = f32::midpoint(top, bottom);
                                let head = ((bottom - top) * 0.45).min((x1 - x0) * 0.5);
                                let (tip, back) = if points_right {
                                    (x1, x1 - head)
                                } else {
                                    (x0, x0 + head)
                                };
                                let mut path = PathBuilder::stroke(px(stroke_w));
                                path.move_to(point(px(x0), px(mid_y)));
                                path.line_to(point(px(x1), px(mid_y)));
                                path.move_to(point(px(back), px(mid_y - head * 0.75)));
                                path.line_to(point(px(tip), px(mid_y)));
                                path.line_to(point(px(back), px(mid_y + head * 0.75)));
                                if let Ok(built) = path.build() {
                                    window.paint_path(built, ink);
                                }
                            },
                        )
                        .absolute()
                        .inset_0(),
                    ),
            )
            .child(render_node(base, style, &base_path, ctx))
            .into_any_element();
    }

    let mark = match symbol {
        "\u{20D7}" => "→",
        "\u{20D6}" => "←",
        "\u{0302}" => "^",
        "\u{0303}" => "~",
        "\u{0307}" => "•",
        "\u{0308}" => "••",
        _ => "¯",
    };

    let base_is_empty = matches!(base, MathNode::Row(items) if items.is_empty());
    let mark_mb = if base_is_empty {
        -2.0
    } else {
        -style.base_px * 0.34
    };

    div()
        .flex()
        .flex_col()
        .items_center()
        .child(
            div()
                .text_size(px((style.base_px * 0.65).max(9.0)))
                .text_color(style.ink)
                .mb(px(mark_mb))
                .child(mark),
        )
        .child(render_node(base, style, &base_path, ctx))
        .into_any_element()
}

fn render_enclosure(
    kind: EnclosureKind,
    label: Option<&MathNode>,
    body: &MathNode,
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    let body_path = child_path(path, PathStep::EnclosureBody);
    let label_path = child_path(path, PathStep::EnclosureLabel);
    let body_el = render_node(body, style, &body_path, ctx);
    let label_style = style.scaled(0.68);

    match kind {
        EnclosureKind::Boxed => div()
            .border_1()
            .border_color(style.ink)
            .rounded(px(2.0))
            .px(px(6.0))
            .py(px(3.0))
            .mx(px(2.0))
            .child(body_el)
            .into_any_element(),
        EnclosureKind::Cancel => div()
            .relative()
            .mx(px(2.0))
            .px(px(3.0))
            .child(body_el)
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top_1_2()
                    .h(px(1.5))
                    .bg(style.destructive),
            )
            .into_any_element(),
        EnclosureKind::Overbrace => {
            let mut col = div().flex().flex_col().items_center().mx(px(3.0));
            if let Some(lbl) = label {
                col = col.child(render_node(lbl, label_style, &label_path, ctx));
            }
            col.child(horizontal_brace_el(style, true))
                .child(body_el)
                .into_any_element()
        }
        EnclosureKind::Underbrace => {
            let mut col = div()
                .flex()
                .flex_col()
                .items_center()
                .mx(px(3.0))
                .child(body_el)
                .child(horizontal_brace_el(style, false));
            if let Some(lbl) = label {
                col = col.child(render_node(lbl, label_style, &label_path, ctx));
            }
            col.into_any_element()
        }
    }
}

fn render_stacked(
    position: StackPosition,
    base: &MathNode,
    annotation: &MathNode,
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    let base_path = child_path(path, PathStep::StackedBase);
    let ann_path = child_path(path, PathStep::StackedAnn);
    let ann_el = render_node(annotation, style.scaled(0.68), &ann_path, ctx);
    let base_el = render_node(base, style, &base_path, ctx);

    let mut col = div().flex().flex_col().items_center().mx(px(2.0));
    match position {
        StackPosition::Over => col = col.child(ann_el).child(base_el),
        StackPosition::Under => col = col.child(base_el).child(ann_el),
    }
    col.into_any_element()
}

pub(crate) fn resolve_color_hsla(raw: &str) -> Option<Hsla> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let hex_u32 = match trimmed.to_ascii_lowercase().as_str() {
        "red" => Some(0x00C5_0F1F),
        "blue" => Some(0x000F_6CBD),
        "green" => Some(0x0010_7C10),
        "orange" => Some(0x00CA_5010),
        "purple" => Some(0x0076_53A8),
        "black" => Some(0x0024_2424),
        "gray" | "grey" => Some(0x006B_7280),
        "teal" => Some(0x000D_9488),
        "cyan" => Some(0x0008_91B2),
        "magenta" => Some(0x00C0_26D3),
        "brown" => Some(0x0092_400E),
        "yellow" => Some(0x00CA_8A04),
        "white" => Some(0x00FF_FFFF),
        _ => {
            let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
            if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                u32::from_str_radix(hex, 16).ok()
            } else if hex.len() == 3 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                let mut expanded = String::with_capacity(6);
                for ch in hex.chars() {
                    expanded.push(ch);
                    expanded.push(ch);
                }
                u32::from_str_radix(&expanded, 16).ok()
            } else {
                None
            }
        }
    }?;
    Some(rgb(hex_u32).into())
}

fn render_colored(
    color: &str,
    body: &MathNode,
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    let mut colored_style = style;
    if let Some(parsed) = resolve_color_hsla(color) {
        colored_style.ink = parsed;
    }
    let body_path = child_path(path, PathStep::ColorBody);
    render_node(body, colored_style, &body_path, ctx)
}

fn render_labeled_arrow(
    arrow: &str,
    above: &MathNode,
    below: Option<&MathNode>,
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    let sub_style = style.scaled(0.66);
    let above_path = child_path(path, PathStep::ArrowAbove);
    let below_path = child_path(path, PathStep::ArrowBelow);
    let ink = style.ink;
    let stroke_w = rule_px(style);
    let min_arrow_w = (style.base_px * 1.55).max(28.0);
    let arrow_h = (style.base_px * 0.56).max(12.0);
    let is_double = matches!(arrow, "⇒" | "⇐" | "⇔");
    let has_left = matches!(arrow, "←" | "↔" | "⇐" | "⇔");
    let has_right = matches!(arrow, "→" | "↔" | "⇒" | "⇔") || (!has_left && !is_double);

    let arrow_track = div()
        .relative()
        .w_full()
        .min_w(px(min_arrow_w))
        .h(px(arrow_h))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let x0 = f32::from(bounds.left()) + 2.0;
                    let x1 = f32::from(bounds.right()) - 2.0;
                    if x1 <= x0 + 4.0 {
                        return;
                    }
                    let y0 = f32::from(bounds.top());
                    let y1 = f32::from(bounds.bottom());
                    let mid_y = (y0 + y1) * 0.5;
                    let head = ((y1 - y0) * 0.42).clamp(4.0, 8.0);
                    let mut p = PathBuilder::stroke(px(stroke_w));
                    if is_double {
                        let off = (stroke_w * 1.35).clamp(1.7, 3.0);
                        let sx0 = if has_left { x0 + head * 0.55 } else { x0 };
                        let sx1 = if has_right { x1 - head * 0.55 } else { x1 };
                        p.move_to(point(px(sx0), px(mid_y - off)));
                        p.line_to(point(px(sx1), px(mid_y - off)));
                        p.move_to(point(px(sx0), px(mid_y + off)));
                        p.line_to(point(px(sx1), px(mid_y + off)));
                    } else {
                        p.move_to(point(px(x0), px(mid_y)));
                        p.line_to(point(px(x1), px(mid_y)));
                    }
                    if has_right {
                        p.move_to(point(px(x1 - head), px(mid_y - head * 0.65)));
                        p.line_to(point(px(x1), px(mid_y)));
                        p.line_to(point(px(x1 - head), px(mid_y + head * 0.65)));
                    }
                    if has_left {
                        p.move_to(point(px(x0 + head), px(mid_y - head * 0.65)));
                        p.line_to(point(px(x0), px(mid_y)));
                        p.line_to(point(px(x0 + head), px(mid_y + head * 0.65)));
                    }
                    if let Ok(built) = p.build() {
                        window.paint_path(built, ink);
                    }
                },
            )
            .absolute()
            .inset_0(),
        );

    let mut col = div()
        .flex()
        .flex_col()
        .items_center()
        .mx(px(4.0))
        .child(
            div()
                .px(px(6.0))
                .mb(px(1.0))
                .child(render_node(above, sub_style, &above_path, ctx)),
        )
        .child(arrow_track);

    if let Some(low) = below {
        col = col.child(div().px(px(6.0)).mt(px(1.0)).child(render_node(
            low,
            sub_style,
            &below_path,
            ctx,
        )));
    }

    col.into_any_element()
}

fn render_bevelled_fraction(
    numerator: &MathNode,
    denominator: &MathNode,
    style: MathRenderStyle,
    path: &[PathStep],
    ctx: &InteractiveCtx<'_>,
) -> AnyElement {
    let sub_style = style.scaled(0.76);
    let num_path = child_path(path, PathStep::BevelNum);
    let den_path = child_path(path, PathStep::BevelDen);
    let slash_w = (style.base_px * 0.44).max(9.0);
    let slash_h = (style.base_px * 1.18).max(20.0);
    let stroke_w = rule_px(style);
    let ink = style.ink;

    let slash = div()
        .relative()
        .w(px(slash_w))
        .h(px(slash_h))
        .flex_shrink_0()
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let x0 = f32::from(bounds.left()) + 1.5;
                    let x1 = f32::from(bounds.right()) - 1.5;
                    let y0 = f32::from(bounds.top()) + 2.0;
                    let y1 = f32::from(bounds.bottom()) - 2.0;
                    let mut p = PathBuilder::stroke(px(stroke_w));
                    p.move_to(point(px(x0), px(y1)));
                    p.line_to(point(px(x1), px(y0)));
                    if let Ok(built) = p.build() {
                        window.paint_path(built, ink);
                    }
                },
            )
            .absolute()
            .inset_0(),
        );

    div()
        .flex()
        .flex_row()
        .items_center()
        .mx(px(2.0))
        .child(
            div()
                .mb(px(style.base_px * 0.28))
                .mr(px(1.0))
                .child(render_node(numerator, sub_style, &num_path, ctx)),
        )
        .child(slash)
        .child(
            div()
                .mt(px(style.base_px * 0.28))
                .ml(px(1.0))
                .child(render_node(denominator, sub_style, &den_path, ctx)),
        )
        .into_any_element()
}

/// Lightweight visual renderer for `\ce{...}` chemistry formulas.
fn render_chemistry(expr: &str, style: MathRenderStyle) -> AnyElement {
    // One line like every other formula: wrapping split `2NH₃` across lines in narrow boxes.
    let mut row = div().flex().flex_row().items_center().flex_shrink_0();
    let chars: Vec<char> = expr.chars().collect();
    let mut idx = 0usize;

    while idx < chars.len() {
        let ch = chars[idx];
        if ch.is_whitespace() {
            idx += 1;
            continue;
        }
        if let Some((el, next_idx)) = try_render_chem_arrow(expr, &chars, idx, style) {
            row = row.child(el);
            idx = next_idx;
            continue;
        }
        if let Some((el, next_idx)) = try_render_chem_latex(&chars, idx, style) {
            row = row.child(el);
            idx = next_idx;
            continue;
        }
        if let Some((el, next_idx)) = try_render_chem_special(&chars, idx, style) {
            row = row.child(el);
            idx = next_idx;
            continue;
        }
        if let Some((el, next_idx)) = try_render_chem_script(&chars, idx, style) {
            row = row.child(el);
            idx = next_idx;
            continue;
        }

        row = row.child(
            div()
                .text_size(px(style.base_px))
                .text_color(style.ink)
                .child(ch.to_string()),
        );
        idx += 1;
    }

    row.into_any_element()
}

/// A LaTeX command inside `\ce{…}` (e.g. the `\frac{3n+1}{2}` stoichiometric coefficient)
/// is typeset by the math renderer instead of being printed character by character.
fn try_render_chem_latex(
    chars: &[char],
    idx: usize,
    style: MathRenderStyle,
) -> Option<(AnyElement, usize)> {
    if chars.get(idx) != Some(&'\\') {
        return None;
    }
    let name_end = idx
        + 1
        + chars[idx + 1..]
            .iter()
            .take_while(|c| c.is_ascii_alphabetic())
            .count();
    if name_end == idx + 1 {
        return None;
    }
    // Swallow the command's brace groups so `\frac{a}{b}` parses as a whole.
    let mut end = name_end;
    while chars.get(end) == Some(&'{') {
        let mut depth = 0usize;
        let mut close = None;
        for (off, c) in chars[end..].iter().enumerate() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(end + off);
                        break;
                    }
                }
                _ => {}
            }
        }
        end = close? + 1;
    }
    let src: String = chars[idx..end].iter().collect();
    let ast = openmath_adapter_omml::parse_latex_ast(&src).ok()?;
    Some((render_math_ast(&ast, style), end))
}

fn try_render_chem_arrow(
    expr: &str,
    chars: &[char],
    idx: usize,
    style: MathRenderStyle,
) -> Option<(AnyElement, usize)> {
    let rest = &expr[char_byte_offset(chars, idx)..];
    // Longest spelling first, so `<=>` is not read as `<-`.
    let (arrow, len) = [("<=>", "⇌"), ("<->", "↔"), ("->", "→"), ("<-", "←")]
        .into_iter()
        .find(|(pat, _)| rest.starts_with(pat))
        .map(|(pat, glyph)| (glyph, pat.len()))?;
    // Any arrow may carry reaction conditions: `->[t^\circ]`, `<=>[t^\circ, p, xt]`, and a
    // second bracket goes under the arrow (`->[\text{men}][30-35^\circ C]`).
    let mut next = idx + len;
    let mut conds: Vec<String> = Vec::new();
    while conds.len() < 2 && chars.get(next) == Some(&'[') {
        let start = next + 1;
        let Some(end_rel) = chars[start..].iter().position(|c| *c == ']') else {
            break;
        };
        let raw_cond: String = chars[start..start + end_rel].iter().collect();
        conds.push(
            raw_cond
                .replace("\\text{", "")
                .replace('}', "")
                .replace("^\\circ", "°")
                .replace("^{o}", "°")
                .replace("^o", "°"),
        );
        next = start + end_rel + 1;
    }
    let mut conds = conds.into_iter();
    let (above, below) = (conds.next(), conds.next());
    Some((chem_arrow_el(arrow, above, below, style), next))
}

fn try_render_chem_special(
    chars: &[char],
    idx: usize,
    style: MathRenderStyle,
) -> Option<(AnyElement, usize)> {
    let ch = chars[idx];
    let at_boundary = idx == 0 || chars[idx - 1].is_whitespace();
    if ch == 'v' && at_boundary {
        return Some((
            div()
                .ml(px(3.0))
                .text_size(px(style.base_px))
                .text_color(style.ink)
                .child("↓")
                .into_any_element(),
            idx + 1,
        ));
    }
    if ch == '^' && at_boundary && !(idx + 1 < chars.len() && chars[idx + 1] == '{') {
        return Some((
            div()
                .ml(px(3.0))
                .text_size(px(style.base_px))
                .text_color(style.ink)
                .child("↑")
                .into_any_element(),
            idx + 1,
        ));
    }

    // A trailing `+` glued to a species is its charge (`H+`, `NH4+`), not a plus sign.
    let glued = idx > 0 && (chars[idx - 1].is_ascii_alphanumeric() || chars[idx - 1] == ')');
    let ends_species = chars.get(idx + 1).is_none_or(|c| c.is_whitespace());
    if ch == '+' && glued && ends_species {
        return Some((
            div()
                .text_size(px((style.base_px * 0.68).max(9.0)))
                .text_color(style.ink)
                .mb(px(style.base_px * 0.38))
                .child("+")
                .into_any_element(),
            idx + 1,
        ));
    }

    let (glyph, mx_px) = match ch {
        '+' => ("+", 4.0),
        '=' => ("=", 0.0),
        '#' => ("≡", 0.0),
        '.' => ("·", 2.0),
        _ => return None,
    };
    Some((
        div()
            .mx(px(mx_px))
            .text_size(px(style.base_px))
            .text_color(style.ink)
            .child(glyph)
            .into_any_element(),
        idx + 1,
    ))
}

fn try_render_chem_script(
    chars: &[char],
    idx: usize,
    style: MathRenderStyle,
) -> Option<(AnyElement, usize)> {
    let ch = chars[idx];
    let script_px = (style.base_px * 0.68).max(9.0);

    if (ch == '^' || ch == '_') && idx + 1 < chars.len() && chars[idx + 1] == '{' {
        let is_sup = ch == '^';
        let start = idx + 2;
        if let Some(end_rel) = chars[start..].iter().position(|c| *c == '}') {
            let text: String = chars[start..start + end_rel]
                .iter()
                .map(|c| if *c == '-' { '−' } else { *c })
                .collect();
            let mut el = div().text_size(px(script_px)).text_color(style.ink);
            if is_sup {
                el = el.mb(px(style.base_px * 0.38));
            } else {
                el = el.mt(px(style.base_px * 0.34));
            }
            return Some((el.child(text).into_any_element(), start + end_rel + 1));
        }
    }

    // Unbraced mhchem charge: `SO4^2-`, `Fe^3+`, `Cl^-` -> superscript "2−", "3+", "−".
    if ch == '^' && idx > 0 && !chars[idx - 1].is_whitespace() {
        let start = idx + 1;
        let mut end = start;
        while end < chars.len() && chars[end].is_ascii_digit() {
            end += 1;
        }
        if end < chars.len() && matches!(chars[end], '+' | '-') {
            end += 1;
        }
        if end > start {
            let charge: String = chars[start..end]
                .iter()
                .map(|c| if *c == '-' { '−' } else { *c })
                .collect();
            return Some((
                div()
                    .text_size(px(script_px))
                    .text_color(style.ink)
                    .mb(px(style.base_px * 0.38))
                    .child(charge)
                    .into_any_element(),
                end,
            ));
        }
    }

    if ch.is_ascii_digit()
        && idx > 0
        && (chars[idx - 1].is_ascii_alphabetic() || matches!(chars[idx - 1], ')' | ']'))
    {
        let mut end = idx;
        while end < chars.len() && chars[end].is_ascii_digit() {
            end += 1;
        }
        let num: String = chars[idx..end].iter().collect();
        return Some((
            div()
                .text_size(px(script_px))
                .text_color(style.ink)
                .mt(px(style.base_px * 0.32))
                .child(num)
                .into_any_element(),
            end,
        ));
    }

    if (ch == '+' || ch == '-')
        && idx > 0
        && (chars[idx - 1].is_ascii_alphanumeric() || chars[idx - 1] == ')')
    {
        return Some((
            div()
                .text_size(px(script_px))
                .text_color(style.ink)
                .mb(px(style.base_px * 0.38))
                .child(if ch == '-' { "−" } else { "+" })
                .into_any_element(),
            idx + 1,
        ));
    }

    None
}

fn chem_arrow_el(
    arrow: &str,
    above: Option<String>,
    below: Option<String>,
    style: MathRenderStyle,
) -> AnyElement {
    let above = above.filter(|s| !s.trim().is_empty());
    let below = below.filter(|s| !s.trim().is_empty());
    let cond_el = |text: &str, color: Hsla| {
        div()
            .text_size(px((style.base_px * 0.65).max(9.0)))
            .text_color(color)
            .line_height(relative(1.0))
            .child(text.to_string())
    };
    let hidden = style.ink.opacity(0.0);
    let mut col = div().flex().flex_col().items_center().mx(px(6.0));
    // Each side shows its own condition, or an invisible copy of the other one, so the arrow
    // stays on the formula's center line whichever labels are present.
    match (above.as_deref(), below.as_deref()) {
        (Some(a), _) => col = col.child(cond_el(a, style.muted_ink)),
        (None, Some(b)) => col = col.child(cond_el(b, hidden)),
        (None, None) => {}
    }
    col = col.child(
        div()
            .text_size(px(style.base_px * 1.1))
            .text_color(style.ink)
            .line_height(relative(1.0))
            .child(arrow.to_string()),
    );
    match (below.as_deref(), above.as_deref()) {
        (Some(b), _) => col = col.child(cond_el(b, style.muted_ink)),
        (None, Some(a)) => col = col.child(cond_el(a, hidden)),
        (None, None) => {}
    }
    col.into_any_element()
}

fn char_byte_offset(chars: &[char], char_idx: usize) -> usize {
    chars.iter().take(char_idx).map(|c| c.len_utf8()).sum()
}

/// Rough rendered width of `node` in em, used to shrink a formula so it fits a fixed-width
/// box (compact canvas, 84px library thumbnails) instead of being clipped. Errs a little wide.
pub(crate) fn approx_width_em(node: &MathNode) -> f32 {
    const SCRIPT: f32 = 0.7;
    let opt = |n: Option<&MathNode>| n.map_or(0.0, approx_width_em);
    #[allow(clippy::cast_precision_loss)]
    let chars = |s: &str| s.chars().count() as f32;
    match node {
        MathNode::Row(items) => items.iter().map(approx_width_em).sum(),
        MathNode::Identifier(t) | MathNode::Number(t) => chars(t) * 0.55,
        MathNode::Text { content, .. } => chars(content) * 0.5,
        // Spaced `+` and wide arrows make mhchem runs wider per source char than plain text.
        MathNode::Chemistry(src) => chars(src) * 0.72,
        MathNode::Operator(op) => match op.as_str() {
            "(" | ")" | "[" | "]" | "," | ";" | "!" | "'" => 0.35,
            // Binary/relation glyphs carry ~0.22em of margin on each side (`render_operator_spaced`).
            "+" | "-" | "−" | "=" | "±" | "∓" | "×" | "÷" | "<" | ">" | "≤" | "≥" | "≠" | "≈"
            | "→" | "⇌" | "⇒" | "⇔" => 1.3,
            _ => 1.0,
        },
        MathNode::Fraction {
            numerator,
            denominator,
            ..
        } => approx_width_em(numerator).max(approx_width_em(denominator)) * 0.85 + 0.4,
        MathNode::RedoxMark(_) | MathNode::RedoxLink { .. } => 0.0,
        MathNode::BevelledFraction {
            numerator,
            denominator,
        } => (approx_width_em(numerator) + approx_width_em(denominator)) * SCRIPT + 0.5,
        MathNode::Radical { index, radicand } => {
            approx_width_em(radicand) + 0.9 + opt(index.as_deref()) * 0.5
        }
        MathNode::Script {
            base,
            subscript,
            superscript,
        } => {
            approx_width_em(base)
                + opt(subscript.as_deref()).max(opt(superscript.as_deref())) * SCRIPT
                + 0.1
        }
        MathNode::Nary {
            lower, upper, body, ..
        } => {
            1.3 + opt(lower.as_deref()).max(opt(upper.as_deref())) * SCRIPT * 0.6
                + approx_width_em(body)
        }
        MathNode::Matrix { rows, .. } | MathNode::AlignedArray { rows, .. } => {
            let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
            let widths: f32 = (0..cols)
                .map(|c| {
                    rows.iter()
                        .filter_map(|r| r.get(c))
                        .map(approx_width_em)
                        .fold(0.0, f32::max)
                })
                .sum();
            #[allow(clippy::cast_precision_loss)]
            let gaps = cols.saturating_sub(1) as f32 * 1.1;
            widths + gaps + 1.4
        }
        MathNode::Delimiter { body, .. } => approx_width_em(body) + 0.9,
        MathNode::Accent { base, .. } | MathNode::Colored { body: base, .. } => {
            approx_width_em(base)
        }
        MathNode::Enclosure { body, label, .. } => {
            approx_width_em(body).max(opt(label.as_deref()) * SCRIPT) + 0.5
        }
        MathNode::Stacked {
            base, annotation, ..
        } => approx_width_em(base).max(approx_width_em(annotation) * SCRIPT),
        MathNode::LabeledArrow { above, below, .. } => {
            (approx_width_em(above).max(opt(below.as_deref())) * SCRIPT).max(1.5) + 0.6
        }
    }
}

/// Font size that makes `node` fit `available_px`, never larger than `max_px` nor below `min_px`.
pub(crate) fn fit_font_px(node: &MathNode, available_px: f32, max_px: f32, min_px: f32) -> f32 {
    // The estimate runs ~20% narrow for math fonts (wide italic glyphs, script padding).
    let em = approx_width_em(node).max(0.5) * 1.25;
    (available_px / em).clamp(min_px, max_px)
}

fn needs_gap_between(prev: &MathNode, next: &MathNode) -> bool {
    // Operators carry their own TeX spacing, and letters set side by side (`4ac`, `dx`) touch,
    // as in TeX and Word. Only a fraction or a large operator next to an ordinary atom gets a
    // thin space, which keeps `\frac{a}{b}x` and `\sum x` from colliding.
    if matches!(prev, MathNode::Operator(_)) || matches!(next, MathNode::Operator(_)) {
        return false;
    }
    let roomy = |n: &MathNode| matches!(n, MathNode::Fraction { .. } | MathNode::Nary { .. });
    // TeX treats `\sin` as an operator atom: a thin space before an argument (`\sin x`,
    // `\log_2 x`) and after an ordinary atom (`A\cos`), but none before a bracket (`\sin(x)`).
    if is_function_atom(prev) {
        return !matches!(next, MathNode::Delimiter { .. });
    }
    roomy(prev) || roomy(next) || is_function_atom(next)
}

fn is_function_atom(node: &MathNode) -> bool {
    match node {
        MathNode::Text {
            content,
            style: TextStyle::Normal,
        } => matches!(
            content.as_str(),
            "sin"
                | "cos"
                | "tan"
                | "cot"
                | "sec"
                | "csc"
                | "arcsin"
                | "arccos"
                | "arctan"
                | "sinh"
                | "cosh"
                | "tanh"
                | "ln"
                | "log"
                | "exp"
                | "lim"
                | "limsup"
                | "liminf"
                | "max"
                | "min"
                | "sup"
                | "inf"
                | "det"
                | "gcd"
                | "argmax"
                | "argmin"
        ),
        MathNode::Script { base, .. } => is_function_atom(base),
        _ => false,
    }
}

#[cfg(test)]
mod math_alphanumeric_tests {
    use super::math_alphanumeric;

    #[test]
    fn maps_to_unicode_math_letters() {
        assert_eq!(math_alphanumeric('x', false, true), '𝑥');
        assert_eq!(math_alphanumeric('h', false, true), 'ℎ');
        assert_eq!(math_alphanumeric('M', true, false), '𝐌');
        assert_eq!(math_alphanumeric('λ', false, true), '𝜆');
        assert_eq!(math_alphanumeric('2', true, false), '𝟐');
        // Upright capital Greek in italic, untouched symbols.
        assert_eq!(math_alphanumeric('Δ', false, true), 'Δ');
        assert_eq!(math_alphanumeric('+', true, true), '+');
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, point, px, size};

    use openmath_domain::{MathNode, MatrixKind};

    use super::{
        CaretHit, MathHitArea, MathHitTargets, alignment_cell_is_quiet, immediate_compound_scope,
        is_alignment_layout,
    };
    use crate::visual_editor::{PathStep, VisualCursor};

    fn parse_matrix(src: &str) -> (MatrixKind, Vec<Vec<MathNode>>) {
        match openmath_adapter_omml::parse_latex_ast(src) {
            Ok(MathNode::Matrix { kind, rows }) => (kind, rows),
            other => panic!("expected a matrix for {src}, got {other:?}"),
        }
    }

    #[test]
    fn aligned_continuation_lines_hide_their_empty_left_cell() {
        let (kind, rows) = parse_matrix(
            "\\begin{aligned}x^{2}+x-16 &= 0 \\\\ \\Delta &= b^{2}-4ac \\\\ &= 1^{2}-4\\cdot1\\cdot(-16) \\\\ &= 65 \\\\ x_1 &= \\frac{-1+\\sqrt{65}}{2}\\end{aligned}",
        );
        assert!(is_alignment_layout(kind, &rows));
        let continuation: Vec<_> = rows
            .iter()
            .filter(|r| matches!(r.first(), Some(MathNode::Row(items)) if items.is_empty()))
            .collect();
        assert_eq!(continuation.len(), 2);
        for row in continuation {
            assert!(alignment_cell_is_quiet(&row[0], false));
            // The caret entering the cell shows the slot again so it stays editable.
            assert!(!alignment_cell_is_quiet(&row[0], true));
            assert!(!alignment_cell_is_quiet(&row[1], false));
        }
    }

    #[test]
    fn multi_pair_align_and_empty_right_side_are_alignment() {
        let (kind, rows) =
            parse_matrix("\\begin{aligned}a &= b & c &= d \\\\ &= e & &= f\\end{aligned}");
        assert!(is_alignment_layout(kind, &rows));
        assert!(
            rows[1]
                .iter()
                .step_by(2)
                .all(|c| alignment_cell_is_quiet(c, false))
        );
    }

    #[test]
    fn real_matrices_keep_their_empty_slots() {
        let (kind, rows) = parse_matrix("\\begin{pmatrix} & 1 \\\\ 2 & \\end{pmatrix}");
        assert!(!is_alignment_layout(kind, &rows));
        let (kind, rows) = parse_matrix("\\begin{matrix} 1 & 2 \\\\ & 4 \\end{matrix}");
        assert!(!is_alignment_layout(kind, &rows));
    }

    #[test]
    fn immediate_compound_scope_targets_innermost_enclosing_structure() {
        assert_eq!(immediate_compound_scope(&[]), None);
        assert_eq!(
            immediate_compound_scope(&[PathStep::RowChild(0), PathStep::FracNum]),
            Some(&[PathStep::RowChild(0)][..])
        );
        let nested = [
            PathStep::RowChild(0),
            PathStep::FracNum,
            PathStep::RowChild(1),
            PathStep::RadBody,
        ];
        assert_eq!(
            immediate_compound_scope(&nested),
            Some(
                &[
                    PathStep::RowChild(0),
                    PathStep::FracNum,
                    PathStep::RowChild(1)
                ][..]
            )
        );
    }

    #[test]
    fn paper_click_snaps_to_left_or_right_edge_and_nearest_token() {
        let targets = MathHitTargets::default();
        targets.record(
            0,
            MathHitArea {
                bounds: Bounds::new(point(px(100.0), px(50.0)), size(px(30.0), px(30.0))),
                path: Vec::new().into(),
                hit: CaretHit::Atom(0),
            },
        );
        targets.record(
            1,
            MathHitArea {
                bounds: Bounds::new(point(px(140.0), px(50.0)), size(px(30.0), px(30.0))),
                path: Vec::new().into(),
                hit: CaretHit::Atom(1),
            },
        );

        // Clicking left of the entire equation snaps to start (index 0).
        assert_eq!(
            targets.cursor_at(point(px(20.0), px(65.0)), true),
            Some(VisualCursor {
                row_path: Vec::new(),
                index: 0,
            })
        );
        // Clicking right of the entire equation snaps to end (index 2).
        assert_eq!(
            targets.cursor_at(point(px(300.0), px(65.0)), true),
            Some(VisualCursor {
                row_path: Vec::new(),
                index: 2,
            })
        );
        // Clicking vertically above the left half of second token snaps to index 1.
        assert_eq!(
            targets.cursor_at(point(px(145.0), px(10.0)), true),
            Some(VisualCursor {
                row_path: Vec::new(),
                index: 1,
            })
        );
    }

    #[test]
    fn resolves_named_and_hex_formula_colors() {
        use super::resolve_color_hsla;
        use gpui_kit::{Hsla, rgb};

        let expected = [
            ("black", 0x0024_2424),
            ("red", 0x00C5_0F1F),
            ("blue", 0x000F_6CBD),
            ("green", 0x0010_7C10),
            ("orange", 0x00CA_5010),
            ("purple", 0x0076_53A8),
            ("#C50F1F", 0x00C5_0F1F),
            ("0f6cbd", 0x000F_6CBD),
            ("#F00", 0x00FF_0000),
        ];
        for (name, hex) in expected {
            let expected_hsla: Hsla = rgb(hex).into();
            assert_eq!(resolve_color_hsla(name), Some(expected_hsla));
        }
        assert_eq!(resolve_color_hsla(""), None);
        assert_eq!(resolve_color_hsla("not-a-color"), None);
    }
}
