//! Structural WYSIWYG AST cursor and editing operations for 2D live equation editing.

use openmath_domain::{
    ColumnAlign, DelimiterKind, EnclosureKind, MathNode, MatrixKind, NaryOperator, StackPosition,
    TextStyle,
};

mod selection;

pub(crate) use selection::{VisualRange, delete_forward_at_cursor, extend_horizontal};

/// Maximum number of undo/redo snapshots retained by [`VisualHistory`].
pub(crate) const VISUAL_HISTORY_LIMIT: usize = 100;

/// Horizontal alignment of equations inside the 2D document editor sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum EditorAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// Single step along an AST path from the equation root to a child node or slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum PathStep {
    RowChild(usize),
    FracNum,
    FracDen,
    RadIndex,
    RadBody,
    ScriptBase,
    ScriptSub,
    ScriptSup,
    NaryLower,
    NaryUpper,
    NaryBody,
    MatrixCell(usize, usize),
    ArrayCell(usize, usize),
    DelimBody,
    AccentBase,
    EnclosureBody,
    EnclosureLabel,
    StackedBase,
    StackedAnn,
    ColorBody,
    ArrowAbove,
    ArrowBelow,
    BevelNum,
    BevelDen,
    TextContent,
}

/// Active insertion cursor inside a [`MathNode`] tree.
///
/// `row_path` locates the active container slot (normalized to a `MathNode::Row` when edited)
/// and `index` is the item insertion boundary `0..=items.len()`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct VisualCursor {
    pub(crate) row_path: Vec<PathStep>,
    pub(crate) index: usize,
}

/// Dynamic row/column mutation on an enclosing matrix or aligned array.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MatrixEditOp {
    AddRow,
    RemoveRow,
    AddCol,
    RemoveCol,
    SetKind(MatrixKind),
}

/// Result of a 2-step safe Backspace / Delete operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BackspaceOutcome {
    /// AST was mutated directly (atom deleted, selection deleted, or compound unwrapped).
    Mutated,
    /// First keypress before/after a compound node: highlight it instead of deleting immediately.
    Select(VisualCursor, VisualCursor),
    /// Cursor was at a boundary with nothing to delete or unwrap.
    NoOp,
}

/// Immutable AST + cursor/selection snapshot stored in [`VisualHistory`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VisualSnapshot {
    pub ast: MathNode,
    pub cursor: VisualCursor,
    pub anchor: Option<VisualCursor>,
}

/// Undo state for an immediate `AutoCorrect` / ligature replacement so one `Backspace` reverts it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AutoCorrectUndo {
    pub before: VisualSnapshot,
    pub after_cursor: VisualCursor,
}

/// Native 2D visual editor Undo/Redo stack (up to [`VISUAL_HISTORY_LIMIT`] snapshots).
#[derive(Debug, Clone, Default)]
pub(crate) struct VisualHistory {
    pub undo_stack: Vec<VisualSnapshot>,
    pub redo_stack: Vec<VisualSnapshot>,
    pub last_autocorrect: Option<AutoCorrectUndo>,
}

impl VisualHistory {
    /// Records a pre-mutation snapshot on the undo stack and clears redo history.
    pub(crate) fn push(&mut self, snapshot: VisualSnapshot) {
        if self.undo_stack.last() == Some(&snapshot) {
            return;
        }
        self.undo_stack.push(snapshot);
        if self.undo_stack.len() > VISUAL_HISTORY_LIMIT {
            let excess = self.undo_stack.len() - VISUAL_HISTORY_LIMIT;
            self.undo_stack.drain(..excess);
        }
        self.redo_stack.clear();
    }

    /// Pops the previous snapshot, pushing `current` onto the redo stack.
    pub(crate) fn undo(&mut self, current: VisualSnapshot) -> Option<VisualSnapshot> {
        let prev = self.undo_stack.pop()?;
        self.redo_stack.push(current);
        if self.redo_stack.len() > VISUAL_HISTORY_LIMIT {
            let excess = self.redo_stack.len() - VISUAL_HISTORY_LIMIT;
            self.redo_stack.drain(..excess);
        }
        self.last_autocorrect = None;
        Some(prev)
    }

    /// Pops the next redo snapshot, pushing `current` back onto the undo stack.
    pub(crate) fn redo(&mut self, current: VisualSnapshot) -> Option<VisualSnapshot> {
        let next = self.redo_stack.pop()?;
        self.undo_stack.push(current);
        if self.undo_stack.len() > VISUAL_HISTORY_LIMIT {
            let excess = self.undo_stack.len() - VISUAL_HISTORY_LIMIT;
            self.undo_stack.drain(..excess);
        }
        self.last_autocorrect = None;
        Some(next)
    }

    /// Stores an `AutoCorrect` revert record valid while cursor remains at `after_cursor`.
    pub(crate) fn record_autocorrect(&mut self, record: AutoCorrectUndo) {
        self.last_autocorrect = Some(record);
    }

    /// Consumes the pending `AutoCorrect` revert if cursor has not moved away.
    pub(crate) fn take_autocorrect_if_at(
        &mut self,
        cursor: &VisualCursor,
    ) -> Option<VisualSnapshot> {
        let matches = self
            .last_autocorrect
            .as_ref()
            .is_some_and(|entry| &entry.after_cursor == cursor);
        if matches {
            self.last_autocorrect.take().map(|entry| entry.before)
        } else {
            self.last_autocorrect = None;
            None
        }
    }

    /// Clears any pending one-step `AutoCorrect` revert.
    pub(crate) fn clear_autocorrect(&mut self) {
        self.last_autocorrect = None;
    }

    /// Clears all undo/redo snapshots and `AutoCorrect` state.
    #[allow(dead_code)]
    pub(crate) fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.last_autocorrect = None;
    }
}

/// Active inline `\command` entry popup state inside the 2D live equation canvas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InlineCommandState {
    pub query: String,
    pub selected_idx: usize,
    pub anchor_cursor: VisualCursor,
}

/// Single clickable structural breadcrumb segment describing the cursor's current nesting.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BreadcrumbItem {
    pub label: &'static str,
    pub target_cursor: VisualCursor,
    pub is_current: bool,
}

/// Ensures the root AST node and every editable child slot use flattened `MathNode::Row` semantics.
pub(crate) fn ensure_root_row(ast: &mut MathNode) {
    normalize_editable_ast(ast);
}

/// Normalizes the entire AST so the root and every editable slot are flattened `MathNode::Row`s.
///
/// Preserves bare limit-operator bases (`\lim`, `\max`, etc.) and `\binom` inside `Delimiter`
/// so existing 2D layout and canonical LaTeX serialization stay intact.
pub(crate) fn normalize_editable_ast(ast: &mut MathNode) {
    if !matches!(ast, MathNode::Row(_)) {
        let prev = std::mem::replace(ast, MathNode::Row(Vec::new()));
        *ast = MathNode::Row(vec![prev]);
    }
    normalize_node_children(ast);
}

fn normalize_node_children(node: &mut MathNode) {
    match node {
        MathNode::Row(items) => {
            let taken = std::mem::take(items);
            for child in taken {
                flatten_into_row(child, items);
            }
        }
        MathNode::Fraction {
            numerator,
            denominator,
            ..
        } => {
            normalize_slot(numerator);
            normalize_slot(denominator);
        }
        MathNode::Radical { index, radicand } => {
            if let Some(deg) = index {
                normalize_slot(deg);
            }
            normalize_slot(radicand);
        }
        MathNode::Script {
            base,
            subscript,
            superscript,
        } => {
            if is_limit_operator_node(base) {
                // Keep bare limit operator text so stacked limits render properly.
            } else {
                normalize_slot(base);
            }
            if let Some(sub) = subscript {
                normalize_slot(sub);
            }
            if let Some(sup) = superscript {
                normalize_slot(sup);
            }
        }
        MathNode::Nary {
            lower, upper, body, ..
        } => {
            if let Some(l) = lower {
                normalize_slot(l);
            }
            if let Some(u) = upper {
                normalize_slot(u);
            }
            normalize_slot(body);
        }
        MathNode::Matrix { rows, .. } | MathNode::AlignedArray { rows, .. } => {
            for row in rows {
                for cell in row {
                    normalize_slot(cell);
                }
            }
        }
        MathNode::Delimiter { left, right, body } => {
            if *left == DelimiterKind::ParenOpen
                && *right == DelimiterKind::ParenClose
                && matches!(
                    body.as_ref(),
                    MathNode::Fraction {
                        show_bar: false,
                        ..
                    }
                )
            {
                normalize_node_children(body);
            } else {
                normalize_slot(body);
            }
        }
        MathNode::Accent { base, .. } => normalize_slot(base),
        MathNode::Enclosure { body, label, .. } => {
            normalize_slot(body);
            if let Some(lbl) = label {
                normalize_slot(lbl);
            }
        }
        MathNode::Stacked {
            base, annotation, ..
        } => {
            normalize_slot(base);
            normalize_slot(annotation);
        }
        MathNode::Colored { body, .. } => normalize_slot(body),
        MathNode::LabeledArrow { above, below, .. } => {
            normalize_slot(above);
            if let Some(low) = below {
                normalize_slot(low);
            }
        }
        MathNode::BevelledFraction {
            numerator,
            denominator,
        } => {
            normalize_slot(numerator);
            normalize_slot(denominator);
        }
        MathNode::Identifier(_)
        | MathNode::Number(_)
        | MathNode::Operator(_)
        | MathNode::Text { .. }
        | MathNode::Chemistry(_)
        | MathNode::RedoxMark(_)
        | MathNode::RedoxLink { .. } => {}
    }
}

fn normalize_slot(slot: &mut MathNode) {
    if !matches!(slot, MathNode::Row(_)) {
        let prev = std::mem::replace(slot, MathNode::Row(Vec::new()));
        *slot = MathNode::Row(vec![prev]);
    }
    normalize_node_children(slot);
}

fn flatten_into_row(mut node: MathNode, out: &mut Vec<MathNode>) {
    if let MathNode::Row(children) = node {
        for child in children {
            flatten_into_row(child, out);
        }
    } else {
        normalize_node_children(&mut node);
        out.push(node);
    }
}

fn is_limit_operator_node(node: &MathNode) -> bool {
    matches!(
        node,
        MathNode::Text { content, .. }
            if matches!(
                content.as_str(),
                "lim" | "limsup" | "liminf" | "max" | "min" | "sup" | "inf" | "argmax" | "argmin"
            )
    )
}

/// Normalizes `ast` while preserving `cursor.row_path` when bare compound slots get wrapped into `Row`.
fn normalize_ast_preserving_cursor(ast: &mut MathNode, cursor: &mut VisualCursor) {
    let mut remapped = Vec::with_capacity(cursor.row_path.len() + 2);
    let mut cur: &MathNode = ast;
    let mut valid = true;

    for (idx, &step) in cursor.row_path.iter().enumerate() {
        let has_next = idx + 1 < cursor.row_path.len();
        let next_is_row_child = matches!(cursor.row_path.get(idx + 1), Some(PathStep::RowChild(_)));
        let is_binom_delim = matches!(
            (step, cur),
            (
                PathStep::DelimBody,
                MathNode::Delimiter {
                    left: DelimiterKind::ParenOpen,
                    right: DelimiterKind::ParenClose,
                    body,
                }
            ) if matches!(body.as_ref(), MathNode::Fraction { show_bar: false, .. })
        );

        let Some(next) = step_child(cur, step) else {
            valid = false;
            break;
        };
        remapped.push(step);

        // If `step` enters a slot whose current value is a bare compound node (not `Row`),
        // `normalize_editable_ast` will wrap it into `Row(vec![next])`, so downstream steps
        // need a `RowChild(0)` hop.
        if has_next
            && !matches!(step, PathStep::RowChild(_))
            && !next_is_row_child
            && !matches!(next, MathNode::Row(_))
            && is_compound_node(next)
            && !is_binom_delim
        {
            remapped.push(PathStep::RowChild(0));
        }

        cur = next;
    }

    normalize_editable_ast(ast);
    if valid {
        cursor.row_path = remapped;
    }
    normalize_cursor(ast, cursor);
}

fn step_child(node: &MathNode, step: PathStep) -> Option<&MathNode> {
    match (step, node) {
        (PathStep::RowChild(idx), MathNode::Row(items)) => items.get(idx),
        (PathStep::FracNum, MathNode::Fraction { numerator, .. }) => Some(numerator),
        (PathStep::FracDen, MathNode::Fraction { denominator, .. }) => Some(denominator),
        (
            PathStep::RadIndex,
            MathNode::Radical {
                index: Some(deg), ..
            },
        ) => Some(deg),
        (PathStep::RadBody, MathNode::Radical { radicand, .. }) => Some(radicand),
        (PathStep::ScriptBase, MathNode::Script { base, .. })
        | (PathStep::AccentBase, MathNode::Accent { base, .. })
        | (PathStep::StackedBase, MathNode::Stacked { base, .. }) => Some(base),
        (
            PathStep::ScriptSub,
            MathNode::Script {
                subscript: Some(s), ..
            },
        ) => Some(s),
        (
            PathStep::ScriptSup,
            MathNode::Script {
                superscript: Some(p),
                ..
            },
        ) => Some(p),
        (PathStep::NaryLower, MathNode::Nary { lower: Some(l), .. }) => Some(l),
        (PathStep::NaryUpper, MathNode::Nary { upper: Some(u), .. }) => Some(u),
        (PathStep::NaryBody, MathNode::Nary { body, .. })
        | (PathStep::DelimBody, MathNode::Delimiter { body, .. })
        | (PathStep::EnclosureBody, MathNode::Enclosure { body, .. }) => Some(body),
        (PathStep::MatrixCell(r, c), MathNode::Matrix { rows, .. })
        | (PathStep::ArrayCell(r, c), MathNode::AlignedArray { rows, .. }) => {
            rows.get(r).and_then(|row| row.get(c))
        }
        (
            PathStep::EnclosureLabel,
            MathNode::Enclosure {
                label: Some(lbl), ..
            },
        ) => Some(lbl),
        (PathStep::StackedAnn, MathNode::Stacked { annotation, .. }) => Some(annotation),
        (PathStep::ColorBody, MathNode::Colored { body, .. }) => Some(body),
        (PathStep::ArrowAbove, MathNode::LabeledArrow { above, .. }) => Some(above),
        (
            PathStep::ArrowBelow,
            MathNode::LabeledArrow {
                below: Some(low), ..
            },
        ) => Some(low),
        (PathStep::BevelNum, MathNode::BevelledFraction { numerator, .. }) => Some(numerator),
        (PathStep::BevelDen, MathNode::BevelledFraction { denominator, .. }) => Some(denominator),
        (PathStep::TextContent, node) if is_editable_text_node(node) => Some(node),
        _ => None,
    }
}

/// Returns `true` when `node` is an empty `\mathbb{}` placeholder awaiting a character.
#[must_use]
pub(crate) fn is_bb_placeholder(node: &MathNode) -> bool {
    matches!(node, MathNode::Identifier(text) if text == "\\mathbb{}")
}

/// Maps an ASCII letter or `'1'` to its Unicode blackboard-bold equivalent.
#[must_use]
pub(crate) const fn to_blackboard_bold_char(ch: char) -> char {
    match ch {
        'R' => 'ℝ',
        'N' => 'ℕ',
        'Z' => 'ℤ',
        'Q' => 'ℚ',
        'C' => 'ℂ',
        'H' => 'ℍ',
        'P' => 'ℙ',
        'A' => '𝔸',
        'B' => '𝔹',
        'D' => '𝔻',
        'E' => '𝔼',
        'F' => '𝔽',
        'G' => '𝔾',
        'I' => '𝕀',
        'J' => '𝕁',
        'K' => '𝕂',
        'L' => '𝕃',
        'M' => '𝕄',
        'O' => '𝕆',
        'S' => '𝕊',
        'T' => '𝕋',
        'U' => '𝕌',
        'V' => '𝕍',
        'W' => '𝕎',
        'X' => '𝕏',
        'Y' => '𝕐',
        '1' => '𝟙',
        other => other,
    }
}

/// Returns `true` when `node` is a 2D-editable text run (`\text{}`, `\mathbf{}`, `\mathrm{}`,
/// `\textit{}`), a `\mathbb{}` placeholder, or a `\ce{}` chemistry node, excluding atomic
/// built-in math operators (`\sin`, `\lim`) and spacing runs (`\,`, `\quad`).
#[must_use]
pub(crate) fn is_editable_text_node(node: &MathNode) -> bool {
    if is_bb_placeholder(node) {
        return true;
    }
    match node {
        MathNode::Chemistry(_) => true,
        MathNode::Text { content, style } => {
            if content.is_empty() {
                return true;
            }
            if *style == TextStyle::Normal
                && (is_math_function_node(node)
                    || is_limit_operator_node(node)
                    || content.chars().all(|ch| {
                        matches!(
                            ch,
                            '\u{00A0}'
                                | '\u{2000}'
                                | '\u{2001}'
                                | '\u{2002}'
                                | '\u{2003}'
                                | '\u{2004}'
                                | '\u{2005}'
                                | '\u{2006}'
                                | '\u{2009}'
                                | '\u{205F}'
                        )
                    }))
            {
                return false;
            }
            true
        }
        _ => false,
    }
}

/// Returns `true` when `cursor` is positioned inside an editable text box (`PathStep::TextContent`).
#[must_use]
pub(crate) fn is_inside_text_content(cursor: &VisualCursor) -> bool {
    cursor.row_path.last() == Some(&PathStep::TextContent)
}

/// Returns all editable slot paths in depth-first reading order.
#[must_use]
pub(crate) fn list_editable_slots(ast: &MathNode) -> Vec<Vec<PathStep>> {
    let mut slots = Vec::new();
    collect_slots(ast, &mut Vec::new(), &mut slots);
    if slots.is_empty() {
        slots.push(Vec::new());
    }
    slots
}

fn collect_slots(node: &MathNode, path: &mut Vec<PathStep>, out: &mut Vec<Vec<PathStep>>) {
    match node {
        MathNode::Row(items) => {
            out.push(path.clone());
            for (idx, item) in items.iter().enumerate() {
                if is_compound_node(item) {
                    path.push(PathStep::RowChild(idx));
                    collect_slots(item, path, out);
                    path.pop();
                }
            }
        }
        node if is_editable_text_node(node) => {
            if is_bare_slot_path(path) {
                out.push(path.clone());
            }
            path.push(PathStep::TextContent);
            out.push(path.clone());
            path.pop();
        }
        MathNode::Identifier(_)
        | MathNode::Number(_)
        | MathNode::Operator(_)
        | MathNode::Text { .. }
        | MathNode::Chemistry(_) => {
            out.push(path.clone());
        }
        compound => {
            // Even when an un-normalized AST places a bare compound directly inside a slot
            // (e.g. `\frac{\sqrt{x}}{2}`), expose that slot itself before its child slots so
            // before/after caret positions are never skipped.
            if is_bare_slot_path(path) {
                out.push(path.clone());
            }
            for step in direct_child_slots(compound) {
                if let Some(child) = step_child(compound, step) {
                    path.push(step);
                    collect_slots(child, path, out);
                    path.pop();
                }
            }
        }
    }
}

fn is_bare_slot_path(path: &[PathStep]) -> bool {
    !path.is_empty() && !matches!(path.last(), Some(PathStep::RowChild(_)))
}

fn direct_child_slots(node: &MathNode) -> Vec<PathStep> {
    match node {
        MathNode::Fraction { .. } => vec![PathStep::FracNum, PathStep::FracDen],
        MathNode::Radical { index, .. } => {
            let mut out = Vec::with_capacity(2);
            if index.is_some() {
                out.push(PathStep::RadIndex);
            }
            out.push(PathStep::RadBody);
            out
        }
        MathNode::Script {
            subscript,
            superscript,
            ..
        } => {
            let mut out = Vec::with_capacity(3);
            out.push(PathStep::ScriptBase);
            if subscript.is_some() {
                out.push(PathStep::ScriptSub);
            }
            if superscript.is_some() {
                out.push(PathStep::ScriptSup);
            }
            out
        }
        MathNode::Nary { lower, upper, .. } => {
            let mut out = Vec::with_capacity(3);
            if lower.is_some() {
                out.push(PathStep::NaryLower);
            }
            if upper.is_some() {
                out.push(PathStep::NaryUpper);
            }
            out.push(PathStep::NaryBody);
            out
        }
        MathNode::Matrix { rows, .. } => {
            let mut out = Vec::new();
            for (r, row) in rows.iter().enumerate() {
                for c in 0..row.len() {
                    out.push(PathStep::MatrixCell(r, c));
                }
            }
            out
        }
        MathNode::AlignedArray { rows, .. } => {
            let mut out = Vec::new();
            for (r, row) in rows.iter().enumerate() {
                for c in 0..row.len() {
                    out.push(PathStep::ArrayCell(r, c));
                }
            }
            out
        }
        MathNode::Delimiter { .. } => vec![PathStep::DelimBody],
        MathNode::Accent { .. } => vec![PathStep::AccentBase],
        MathNode::Enclosure { label, .. } => {
            let mut out = Vec::with_capacity(2);
            out.push(PathStep::EnclosureBody);
            if label.is_some() {
                out.push(PathStep::EnclosureLabel);
            }
            out
        }
        MathNode::Stacked { .. } => vec![PathStep::StackedBase, PathStep::StackedAnn],
        MathNode::Colored { .. } => vec![PathStep::ColorBody],
        MathNode::LabeledArrow { below, .. } => {
            let mut out = Vec::with_capacity(2);
            out.push(PathStep::ArrowAbove);
            if below.is_some() {
                out.push(PathStep::ArrowBelow);
            }
            out
        }
        MathNode::BevelledFraction { .. } => vec![PathStep::BevelNum, PathStep::BevelDen],
        other if is_editable_text_node(other) => vec![PathStep::TextContent],
        MathNode::Row(_)
        | MathNode::Identifier(_)
        | MathNode::Number(_)
        | MathNode::Operator(_)
        | MathNode::Text { .. }
        | MathNode::Chemistry(_)
        | MathNode::RedoxMark(_)
        | MathNode::RedoxLink { .. } => Vec::new(),
    }
}

fn is_compound_node(node: &MathNode) -> bool {
    if is_editable_text_node(node) {
        return true;
    }
    !matches!(
        node,
        MathNode::Identifier(_)
            | MathNode::Number(_)
            | MathNode::Operator(_)
            | MathNode::Text { .. }
            | MathNode::Chemistry(_)
    )
}

fn is_deletable_compound(node: &MathNode) -> bool {
    if is_bb_placeholder(node)
        || matches!(node, MathNode::Text { content, .. } if content.is_empty())
        || matches!(node, MathNode::Chemistry(expr) if expr.is_empty())
    {
        return false;
    }
    is_compound_node(node) && !matches!(node, MathNode::Row(_))
}

fn slot_len(node: &MathNode, path: &[PathStep]) -> usize {
    if path.last() == Some(&PathStep::TextContent) {
        return match node {
            MathNode::Text { content, .. } | MathNode::Chemistry(content) => {
                content.chars().count()
            }
            _ => 0,
        };
    }
    row_len(node)
}

fn char_index_to_byte(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map_or(text.len(), |(byte_idx, _)| byte_idx)
}

/// Clamps `cursor` to a valid row container and index inside `ast`.
pub(crate) fn normalize_cursor(ast: &MathNode, cursor: &mut VisualCursor) {
    if let Some(target) = node_at_path(ast, &cursor.row_path) {
        let len = slot_len(target, &cursor.row_path);
        cursor.index = cursor.index.min(len);
        return;
    }
    let slots = list_editable_slots(ast);
    if let Some(first) = slots.into_iter().next() {
        let len = node_at_path(ast, &first).map_or(0, |node| slot_len(node, &first));
        cursor.row_path = first;
        cursor.index = len;
    } else {
        cursor.row_path.clear();
        cursor.index = 0;
    }
}

/// Moves `cursor` to the next (`forward = true`) or previous (`forward = false`) editable slot,
/// visiting EVERY nested slot in depth-first reading order before exiting to root.
pub(crate) fn tab_step(ast: &MathNode, cursor: &mut VisualCursor, forward: bool) -> bool {
    normalize_cursor(ast, cursor);

    let all_slots: Vec<Vec<PathStep>> = list_editable_slots(ast)
        .into_iter()
        .filter(|path| !path.is_empty())
        .collect();

    if cursor.row_path.is_empty() {
        let MathNode::Row(items) = ast else {
            return false;
        };
        let target_idx = if forward {
            (cursor.index..items.len()).find(|&i| is_compound_node(&items[i]))
        } else {
            (0..cursor.index)
                .rev()
                .find(|&i| is_compound_node(&items[i]))
        };
        let Some(root_idx) = target_idx else {
            return false;
        };
        let prefix = PathStep::RowChild(root_idx);
        let slot = if forward {
            all_slots
                .iter()
                .find(|s| s.first() == Some(&prefix))
                .cloned()
        } else {
            all_slots
                .iter()
                .rfind(|s| s.first() == Some(&prefix))
                .cloned()
        };
        if let Some(slot) = slot {
            place_at_slot_edge(ast, cursor, slot, forward);
            return true;
        }
        return false;
    }

    let Some(pos) = all_slots.iter().position(|s| s == &cursor.row_path) else {
        return false;
    };
    let current_top = cursor.row_path.first().copied();

    if forward {
        if let Some(next_slot) = all_slots.get(pos + 1)
            && (next_slot.first().copied() == current_top
                || matches!(
                    (current_top, next_slot.first().copied()),
                    (
                        Some(PathStep::RowChild(cur_idx)),
                        Some(PathStep::RowChild(next_idx))
                    ) if next_idx == cur_idx + 1
                        && node_at_path(ast, next_slot).is_some_and(is_empty_node)
                ))
        {
            place_at_tab_slot(ast, cursor, next_slot.clone(), true);
            return true;
        }
        // Finished the last slot of this top-level compound: exit right after it in root.
        if let Some(PathStep::RowChild(root_idx)) = current_top {
            cursor.row_path.clear();
            cursor.index = root_idx + 1;
            return true;
        }
        return false;
    }

    if let Some(prev_idx) = pos.checked_sub(1)
        && let Some(prev_slot) = all_slots.get(prev_idx)
        && prev_slot.first().copied() == current_top
    {
        place_at_tab_slot(ast, cursor, prev_slot.clone(), false);
        return true;
    }
    if let Some(PathStep::RowChild(root_idx)) = current_top {
        cursor.row_path.clear();
        cursor.index = root_idx;
        return true;
    }
    false
}

/// Moves within the current expression or enters/exits adjacent compound structures smoothly.
pub(crate) fn move_horizontal(ast: &MathNode, cursor: &mut VisualCursor, dir: i32) {
    if dir == 0 {
        return;
    }
    normalize_cursor(ast, cursor);
    let Some(current) = node_at_path(ast, &cursor.row_path) else {
        return;
    };

    let forward = dir > 0;
    if cursor.row_path.last() == Some(&PathStep::TextContent) {
        let len = slot_len(current, &cursor.row_path);
        if forward {
            if cursor.index < len {
                cursor.index += 1;
            } else {
                exit_slot_horizontal(ast, cursor, true);
            }
        } else if let Some(prev) = cursor.index.checked_sub(1) {
            cursor.index = prev;
        } else {
            exit_slot_horizontal(ast, cursor, false);
        }
        return;
    }

    let adjacent = if forward {
        (cursor.index < row_len(current)).then_some(cursor.index)
    } else {
        cursor.index.checked_sub(1)
    };
    let Some(adjacent) = adjacent else {
        exit_slot_horizontal(ast, cursor, forward);
        return;
    };

    let mut path = cursor.row_path.clone();
    let child = if let MathNode::Row(items) = current {
        path.push(PathStep::RowChild(adjacent));
        &items[adjacent]
    } else {
        current
    };

    if is_compound_node(child) {
        let slots = direct_child_slots(child);
        let chosen = if forward {
            slots.first().copied()
        } else {
            slots.last().copied()
        };
        if let Some(step) = chosen {
            path.push(step);
            place_at_slot_edge(ast, cursor, path, forward);
            return;
        }
    }

    cursor.index = adjacent + usize::from(forward);
}

fn exit_slot_horizontal(ast: &MathNode, cursor: &mut VisualCursor, forward: bool) {
    for depth in (0..cursor.row_path.len()).rev() {
        let step = cursor.row_path[depth];
        let parent_path = &cursor.row_path[..depth];
        if let PathStep::RowChild(index) = step {
            cursor.row_path.truncate(depth);
            cursor.index = index + usize::from(forward);
            return;
        }

        let Some(parent) = node_at_path(ast, parent_path) else {
            continue;
        };
        let siblings = direct_child_slots(parent);
        if let Some(pos) = siblings.iter().position(|&s| s == step) {
            let next_step = if forward {
                siblings.get(pos + 1).copied()
            } else {
                pos.checked_sub(1).and_then(|i| siblings.get(i).copied())
            };
            if let Some(next_step) = next_step {
                let mut next_path = parent_path.to_vec();
                next_path.push(next_step);
                place_at_slot_edge(ast, cursor, next_path, forward);
                return;
            }
        }

        // Exiting the edge of a bare compound node sitting directly inside a slot
        // (e.g. exiting `\sqrt{x}` inside un-normalized `\frac{\sqrt{x}}{2}`):
        // land at index 0 (before) or index 1 (after) of that slot!
        if is_bare_slot_path(parent_path) {
            cursor.row_path.truncate(depth);
            cursor.index = usize::from(forward);
            return;
        }
    }
}

fn place_at_slot_edge(
    ast: &MathNode,
    cursor: &mut VisualCursor,
    slot: Vec<PathStep>,
    forward: bool,
) {
    cursor.index = if forward {
        0
    } else {
        node_at_path(ast, &slot).map_or(0, |node| slot_len(node, &slot))
    };
    cursor.row_path = slot;
}

fn is_aligned_equals_cell(slot: &[PathStep], node: &MathNode) -> bool {
    matches!(slot.last(), Some(PathStep::MatrixCell(_, col)) if *col > 0)
        && matches!(
            node,
            MathNode::Row(items)
                if items.len() == 1 && matches!(&items[0], MathNode::Operator(op) if op == "=")
        )
}

fn place_at_tab_slot(
    ast: &MathNode,
    cursor: &mut VisualCursor,
    slot: Vec<PathStep>,
    forward: bool,
) {
    if forward && node_at_path(ast, &slot).is_some_and(|node| is_aligned_equals_cell(&slot, node)) {
        cursor.index = 1;
        cursor.row_path = slot;
        return;
    }
    place_at_slot_edge(ast, cursor, slot, forward);
}

/// Moves vertically within the closest enclosing structure with an available destination.
pub(crate) fn move_vertical(ast: &MathNode, cursor: &mut VisualCursor, dir: i32) {
    if dir == 0 {
        return;
    }
    normalize_cursor(ast, cursor);
    if cursor.row_path.is_empty()
        && let MathNode::Row(items) = ast
        && items.len() == 1
        && let MathNode::AlignedArray { rows, .. } = &items[0]
        && !rows.is_empty()
    {
        if dir > 0 && cursor.index == 0 {
            cursor.row_path = vec![PathStep::RowChild(0), PathStep::ArrayCell(0, 0)];
            cursor.index = 0;
            normalize_cursor(ast, cursor);
            return;
        }
        if dir < 0 && cursor.index >= 1 {
            let last_r = rows.len() - 1;
            let last_c = rows[last_r].len().saturating_sub(1);
            cursor.row_path = vec![PathStep::RowChild(0), PathStep::ArrayCell(last_r, last_c)];
            cursor.index = rows[last_r].get(last_c).map_or(0, row_len);
            normalize_cursor(ast, cursor);
            return;
        }
    }
    for depth in (0..cursor.row_path.len()).rev() {
        let Some(parent) = node_at_path(ast, &cursor.row_path[..depth]) else {
            continue;
        };
        let Some(next_step) = vertical_neighbor(parent, cursor.row_path[depth], dir > 0) else {
            continue;
        };
        cursor.row_path.truncate(depth + 1);
        cursor.row_path[depth] = next_step;
        normalize_cursor(ast, cursor);
        return;
    }
}

#[allow(clippy::too_many_lines)]
fn vertical_neighbor(parent: &MathNode, step: PathStep, down: bool) -> Option<PathStep> {
    match (parent, step, down) {
        (MathNode::Fraction { .. }, PathStep::FracNum, true) => Some(PathStep::FracDen),
        (MathNode::Fraction { .. }, PathStep::FracDen, false) => Some(PathStep::FracNum),
        (MathNode::BevelledFraction { .. }, PathStep::BevelNum, true) => Some(PathStep::BevelDen),
        (MathNode::BevelledFraction { .. }, PathStep::BevelDen, false) => Some(PathStep::BevelNum),
        (MathNode::LabeledArrow { below: Some(_), .. }, PathStep::ArrowAbove, true) => {
            Some(PathStep::ArrowBelow)
        }
        (MathNode::LabeledArrow { .. }, PathStep::ArrowBelow, false) => Some(PathStep::ArrowAbove),

        (MathNode::Script { .. }, PathStep::ScriptSup, true)
        | (MathNode::Script { .. }, PathStep::ScriptSub, false) => Some(PathStep::ScriptBase),
        (
            MathNode::Script {
                superscript: Some(_),
                ..
            },
            PathStep::ScriptBase,
            false,
        ) => Some(PathStep::ScriptSup),
        (
            MathNode::Script {
                subscript: Some(_), ..
            },
            PathStep::ScriptBase,
            true,
        ) => Some(PathStep::ScriptSub),

        (MathNode::Nary { .. }, PathStep::NaryUpper, true)
        | (MathNode::Nary { .. }, PathStep::NaryLower, false) => Some(PathStep::NaryBody),
        (MathNode::Nary { upper: Some(_), .. }, PathStep::NaryBody, false) => {
            Some(PathStep::NaryUpper)
        }
        (MathNode::Nary { lower: Some(_), .. }, PathStep::NaryBody, true) => {
            Some(PathStep::NaryLower)
        }

        (MathNode::Radical { .. }, PathStep::RadIndex, true) => Some(PathStep::RadBody),
        (MathNode::Radical { index: Some(_), .. }, PathStep::RadBody, false) => {
            Some(PathStep::RadIndex)
        }

        (
            MathNode::Stacked {
                position: StackPosition::Over,
                ..
            },
            PathStep::StackedAnn,
            true,
        )
        | (
            MathNode::Stacked {
                position: StackPosition::Under,
                ..
            },
            PathStep::StackedAnn,
            false,
        ) => Some(PathStep::StackedBase),
        (
            MathNode::Stacked {
                position: StackPosition::Over,
                ..
            },
            PathStep::StackedBase,
            false,
        )
        | (
            MathNode::Stacked {
                position: StackPosition::Under,
                ..
            },
            PathStep::StackedBase,
            true,
        ) => Some(PathStep::StackedAnn),

        (
            MathNode::Enclosure {
                kind: EnclosureKind::Overbrace,
                label: Some(_),
                ..
            },
            PathStep::EnclosureLabel,
            true,
        )
        | (
            MathNode::Enclosure {
                kind: EnclosureKind::Underbrace,
                label: Some(_),
                ..
            },
            PathStep::EnclosureLabel,
            false,
        ) => Some(PathStep::EnclosureBody),
        (
            MathNode::Enclosure {
                kind: EnclosureKind::Overbrace,
                label: Some(_),
                ..
            },
            PathStep::EnclosureBody,
            false,
        )
        | (
            MathNode::Enclosure {
                kind: EnclosureKind::Underbrace,
                label: Some(_),
                ..
            },
            PathStep::EnclosureBody,
            true,
        ) => Some(PathStep::EnclosureLabel),

        (MathNode::Matrix { rows, .. }, PathStep::MatrixCell(row, col), _)
        | (MathNode::AlignedArray { rows, .. }, PathStep::ArrayCell(row, col), _) => {
            let next_row = if down {
                row.checked_add(1)?
            } else {
                row.checked_sub(1)?
            };
            let target_row = rows.get(next_row)?;
            if target_row.is_empty() {
                return None;
            }
            let clamped_col = col.min(target_row.len() - 1);
            Some(if matches!(step, PathStep::MatrixCell(..)) {
                PathStep::MatrixCell(next_row, clamped_col)
            } else {
                PathStep::ArrayCell(next_row, clamped_col)
            })
        }
        _ => None,
    }
}

/// Jumps to the start (`to_end = false`) or end (`to_end = true`) of the current slot.
///
/// If `to_root` is true, or the cursor is already at that edge of a nested slot,
/// jumps to the start/end of the root equation.
pub(crate) fn move_home_end(
    ast: &MathNode,
    cursor: &mut VisualCursor,
    to_end: bool,
    to_root: bool,
) {
    normalize_cursor(ast, cursor);
    if to_root {
        cursor.row_path.clear();
        cursor.index = if to_end { row_len(ast) } else { 0 };
        return;
    }
    let slot_edge = if to_end {
        node_at_path(ast, &cursor.row_path).map_or(0, |node| slot_len(node, &cursor.row_path))
    } else {
        0
    };
    if cursor.index != slot_edge {
        cursor.index = slot_edge;
    } else if !cursor.row_path.is_empty() {
        cursor.row_path.clear();
        cursor.index = if to_end { row_len(ast) } else { 0 };
    }
}

/// Smart `Space` exit (Word Equation / Desmos style):
/// - From numerator -> jumps to denominator if empty, otherwise exits right after fraction.
/// - From Nary lower/upper -> advances to next empty limit/body, otherwise exits right after Nary.
/// - From `RadIndex` -> moves to `RadBody`.
/// - From denominator, exponent, subscript, radical body, delimiter, Nary body, enclosure, etc. ->
///   exits right after the enclosing compound structure.
/// - From matrix cell -> advances to next cell or exits after matrix.
/// - Never inserts invisible `\u{2009}` garbage!
#[allow(clippy::too_many_lines)]
pub(crate) fn smart_exit_slot(ast: &MathNode, cursor: &mut VisualCursor) -> bool {
    normalize_cursor(ast, cursor);
    let Some((&last_step, parent_slice)) = cursor.row_path.split_last() else {
        return false;
    };
    let parent_path = parent_slice.to_vec();
    let Some(parent) = node_at_path(ast, &parent_path) else {
        return false;
    };

    match (parent, last_step) {
        (MathNode::Fraction { denominator, .. }, PathStep::FracNum)
            if is_empty_node(denominator) =>
        {
            cursor.row_path.pop();
            cursor.row_path.push(PathStep::FracDen);
            cursor.index = 0;
            true
        }
        (MathNode::BevelledFraction { denominator, .. }, PathStep::BevelNum)
            if is_empty_node(denominator) =>
        {
            cursor.row_path.pop();
            cursor.row_path.push(PathStep::BevelDen);
            cursor.index = 0;
            true
        }
        (
            MathNode::LabeledArrow {
                below: Some(low), ..
            },
            PathStep::ArrowAbove,
        ) if is_empty_node(low) => {
            cursor.row_path.pop();
            cursor.row_path.push(PathStep::ArrowBelow);
            cursor.index = 0;
            true
        }
        (MathNode::Nary { upper, body, .. }, PathStep::NaryLower) => {
            if let Some(u) = upper
                && is_empty_node(u)
            {
                cursor.row_path.pop();
                cursor.row_path.push(PathStep::NaryUpper);
                cursor.index = 0;
                return true;
            }
            if is_empty_node(body) {
                cursor.row_path.pop();
                cursor.row_path.push(PathStep::NaryBody);
                cursor.index = 0;
                return true;
            }
            exit_enclosing_compound_after(cursor, &parent_path)
        }
        (MathNode::Nary { body, .. }, PathStep::NaryUpper) if is_empty_node(body) => {
            cursor.row_path.pop();
            cursor.row_path.push(PathStep::NaryBody);
            cursor.index = 0;
            true
        }
        (MathNode::Radical { radicand, .. }, PathStep::RadIndex) => {
            cursor.row_path.pop();
            cursor.row_path.push(PathStep::RadBody);
            cursor.index = if is_empty_node(radicand) {
                0
            } else {
                row_len(radicand)
            };
            true
        }
        (
            MathNode::Script {
                subscript,
                superscript,
                ..
            },
            PathStep::ScriptBase,
        ) => {
            if let Some(sub) = subscript
                && is_empty_node(sub)
            {
                cursor.row_path.pop();
                cursor.row_path.push(PathStep::ScriptSub);
                cursor.index = 0;
                return true;
            }
            if let Some(sup) = superscript
                && is_empty_node(sup)
            {
                cursor.row_path.pop();
                cursor.row_path.push(PathStep::ScriptSup);
                cursor.index = 0;
                return true;
            }
            exit_enclosing_compound_after(cursor, &parent_path)
        }
        (
            MathNode::Enclosure {
                label: Some(lbl), ..
            },
            PathStep::EnclosureBody,
        ) if is_empty_node(lbl) => {
            cursor.row_path.pop();
            cursor.row_path.push(PathStep::EnclosureLabel);
            cursor.index = 0;
            true
        }
        (MathNode::Stacked { annotation, .. }, PathStep::StackedBase)
            if is_empty_node(annotation) =>
        {
            cursor.row_path.pop();
            cursor.row_path.push(PathStep::StackedAnn);
            cursor.index = 0;
            true
        }
        (MathNode::Stacked { base, .. }, PathStep::StackedAnn) if is_empty_node(base) => {
            cursor.row_path.pop();
            cursor.row_path.push(PathStep::StackedBase);
            cursor.index = 0;
            true
        }
        (MathNode::AlignedArray { rows, .. }, PathStep::ArrayCell(r, c)) => {
            // Single-column multi-line equation document: keep caret on current line instead of
            // jumping outside the aligned document root when Space is pressed.
            let is_single_col_doc = rows.iter().all(|row| row.len() <= 1);
            if is_single_col_doc {
                return false;
            }
            if let Some(row) = rows.get(r)
                && c + 1 < row.len()
            {
                cursor.row_path.pop();
                cursor.row_path.push(PathStep::ArrayCell(r, c + 1));
                cursor.index = 0;
                return true;
            }
            if r + 1 < rows.len() && !rows[r + 1].is_empty() {
                cursor.row_path.pop();
                cursor.row_path.push(PathStep::ArrayCell(r + 1, 0));
                cursor.index = 0;
                return true;
            }
            exit_enclosing_compound_after(cursor, &parent_path)
        }
        (MathNode::Matrix { rows, .. }, PathStep::MatrixCell(r, c)) => {
            if let Some(row) = rows.get(r)
                && c + 1 < row.len()
            {
                cursor.row_path.pop();
                cursor.row_path.push(PathStep::MatrixCell(r, c + 1));
                cursor.index = usize::from(is_aligned_equals_cell(&cursor.row_path, &row[c + 1]));
                return true;
            }
            if r + 1 < rows.len() && !rows[r + 1].is_empty() {
                cursor.row_path.pop();
                cursor.row_path.push(PathStep::MatrixCell(r + 1, 0));
                cursor.index = 0;
                return true;
            }
            exit_enclosing_compound_after(cursor, &parent_path)
        }
        _ => exit_enclosing_compound_after(cursor, &parent_path),
    }
}

fn exit_enclosing_compound_after(cursor: &mut VisualCursor, compound_path: &[PathStep]) -> bool {
    if let Some((&PathStep::RowChild(idx), grand_path)) = compound_path.split_last() {
        cursor.row_path = grand_path.to_vec();
        cursor.index = idx + 1;
        return true;
    }
    if is_bare_slot_path(compound_path) {
        cursor.row_path = compound_path.to_vec();
        cursor.index = 1;
        return true;
    }
    false
}

/// Returns `true` when the closest enclosing table container is a `Matrix` (NOT an `AlignedArray`).
#[must_use]
pub(crate) fn is_inside_matrix_cell(cursor: &VisualCursor) -> bool {
    cursor
        .row_path
        .iter()
        .rev()
        .find(|s| matches!(s, PathStep::MatrixCell(..) | PathStep::ArrayCell(..)))
        .is_some_and(|s| matches!(s, PathStep::MatrixCell(..)))
}

/// Multi-line document `Enter` operation:
/// - Single-line equation -> splits root `Row` at cursor into a 2-row `MathNode::AlignedArray`
///   with caret at `(row 1, index 0)`.
/// - Directly inside an `AlignedArray` row -> splits that row at cursor, inserts a new row
///   directly below with trailing items, and places caret at start of the new row.
/// - Inside a nested construct (fraction, delimiter, text, etc.) -> inserts a clean new line
///   directly below the current equation line and places caret at its start.
pub(crate) fn split_equation_line(
    ast: &mut MathNode,
    cursor: &mut VisualCursor,
    selection: Option<&VisualRange>,
) {
    if let Some(range) = selection {
        range.remove(ast, cursor);
    }
    normalize_ast_preserving_cursor(ast, cursor);

    // Case 1: Directly inside an `AlignedArray` cell -> split current cell at cursor.
    if let Some((&PathStep::ArrayCell(r, c), array_slice)) = cursor.row_path.split_last() {
        let array_path = array_slice.to_vec();
        if let Some(MathNode::AlignedArray { rows, .. }) = node_at_path_mut(ast, &array_path)
            && let Some(row) = rows.get_mut(r)
        {
            let col_count = row.len().max(1);
            if let Some(cell) = row.get_mut(c) {
                if !matches!(cell, MathNode::Row(_)) {
                    let prev = std::mem::replace(cell, MathNode::Row(Vec::new()));
                    *cell = MathNode::Row(vec![prev]);
                }
                let trailing = if let MathNode::Row(items) = cell {
                    let split_at = cursor.index.min(items.len());
                    items.split_off(split_at)
                } else {
                    Vec::new()
                };
                let mut new_row: Vec<MathNode> =
                    (0..col_count).map(|_| MathNode::Row(Vec::new())).collect();
                if c < new_row.len() {
                    new_row[c] = MathNode::Row(trailing);
                }
                let insert_at = (r + 1).min(rows.len());
                rows.insert(insert_at, new_row);
                cursor.row_path = array_path;
                cursor.row_path.push(PathStep::ArrayCell(insert_at, c));
                cursor.index = 0;
                return;
            }
        }
    }

    // Case 2: Nested inside a construct within an enclosing `AlignedArray` -> insert clean new line below.
    if let Some(pos) = cursor
        .row_path
        .iter()
        .rposition(|s| matches!(s, PathStep::ArrayCell(_, _)))
        && let PathStep::ArrayCell(r, _) = cursor.row_path[pos]
    {
        let array_path = cursor.row_path[..pos].to_vec();
        if let Some(MathNode::AlignedArray { rows, .. }) = node_at_path_mut(ast, &array_path) {
            let col_count = rows.first().map_or(1, Vec::len).max(1);
            let insert_at = (r + 1).min(rows.len());
            rows.insert(
                insert_at,
                (0..col_count).map(|_| MathNode::Row(Vec::new())).collect(),
            );
            cursor.row_path = array_path;
            cursor.row_path.push(PathStep::ArrayCell(insert_at, 0));
            cursor.index = 0;
            return;
        }
    }

    // Case 3: Root level `Row` (single-line equation, or cursor outside sole root `AlignedArray`).
    if cursor.row_path.is_empty() {
        let items = ensure_row_mut_at_path(ast, &[]);
        if items.len() == 1
            && let MathNode::AlignedArray { rows, .. } = &mut items[0]
        {
            let col_count = rows.first().map_or(1, Vec::len).max(1);
            let new_row: Vec<MathNode> =
                (0..col_count).map(|_| MathNode::Row(Vec::new())).collect();
            let target_row = if cursor.index == 0 {
                rows.insert(0, new_row);
                0
            } else {
                let idx = rows.len();
                rows.push(new_row);
                idx
            };
            cursor.row_path = vec![PathStep::RowChild(0), PathStep::ArrayCell(target_row, 0)];
            cursor.index = 0;
            return;
        }

        let split_at = cursor.index.min(items.len());
        let trailing = items.split_off(split_at);
        let leading = std::mem::take(items);
        *ast = MathNode::Row(vec![MathNode::AlignedArray {
            alignments: vec![ColumnAlign::Left],
            rows: vec![vec![MathNode::Row(leading)], vec![MathNode::Row(trailing)]],
        }]);
        cursor.row_path = vec![PathStep::RowChild(0), PathStep::ArrayCell(1, 0)];
        cursor.index = 0;
        return;
    }

    // Case 4: Inside a nested construct on a single-line equation -> promote root to 2-line AlignedArray
    // keeping line 0 intact and placing cursor on a fresh line 1 below.
    let items = ensure_row_mut_at_path(ast, &[]);
    let leading = std::mem::take(items);
    *ast = MathNode::Row(vec![MathNode::AlignedArray {
        alignments: vec![ColumnAlign::Left],
        rows: vec![
            vec![MathNode::Row(leading)],
            vec![MathNode::Row(Vec::new())],
        ],
    }]);
    cursor.row_path = vec![PathStep::RowChild(0), PathStep::ArrayCell(1, 0)];
    cursor.index = 0;
}

/// Inserts a new empty row directly below the current row in the closest enclosing matrix/array
/// and places the cursor in column 0 of the new row.
pub(crate) fn insert_matrix_row_below(ast: &mut MathNode, cursor: &mut VisualCursor) -> bool {
    normalize_ast_preserving_cursor(ast, cursor);
    let Some(pos) = cursor
        .row_path
        .iter()
        .rposition(|s| matches!(s, PathStep::MatrixCell(_, _) | PathStep::ArrayCell(_, _)))
    else {
        return false;
    };
    let (cur_row, is_matrix) = match cursor.row_path[pos] {
        PathStep::MatrixCell(r, _) => (r, true),
        PathStep::ArrayCell(r, _) => (r, false),
        _ => return false,
    };
    let matrix_path = cursor.row_path[..pos].to_vec();
    let Some(target) = node_at_path_mut(ast, &matrix_path) else {
        return false;
    };
    let (MathNode::Matrix { rows, .. } | MathNode::AlignedArray { rows, .. }) = target else {
        return false;
    };
    let col_count = rows.first().map_or(1, Vec::len).max(1);
    let insert_at = (cur_row + 1).min(rows.len());
    rows.insert(
        insert_at,
        (0..col_count).map(|_| MathNode::Row(Vec::new())).collect(),
    );
    cursor.row_path.truncate(pos + 1);
    cursor.row_path[pos] = if is_matrix {
        PathStep::MatrixCell(insert_at, 0)
    } else {
        PathStep::ArrayCell(insert_at, 0)
    };
    cursor.index = 0;
    true
}

/// Advances to the next cell in an enclosing matrix or aligned array (used when typing `&`).
pub(crate) fn advance_matrix_cell(ast: &MathNode, cursor: &mut VisualCursor) -> bool {
    normalize_cursor(ast, cursor);
    let Some(pos) = cursor
        .row_path
        .iter()
        .rposition(|s| matches!(s, PathStep::MatrixCell(_, _) | PathStep::ArrayCell(_, _)))
    else {
        return false;
    };
    let (r, c, is_matrix) = match cursor.row_path[pos] {
        PathStep::MatrixCell(r, c) => (r, c, true),
        PathStep::ArrayCell(r, c) => (r, c, false),
        _ => return false,
    };
    let Some(target) = node_at_path(ast, &cursor.row_path[..pos]) else {
        return false;
    };
    let (MathNode::Matrix { rows, .. } | MathNode::AlignedArray { rows, .. }) = target else {
        return false;
    };
    let next_cell = if rows.get(r).is_some_and(|row| c + 1 < row.len()) {
        Some((r, c + 1))
    } else if r + 1 < rows.len() && !rows[r + 1].is_empty() {
        Some((r + 1, 0))
    } else {
        None
    };
    let Some((nr, nc)) = next_cell else {
        return false;
    };
    cursor.row_path.truncate(pos + 1);
    cursor.row_path[pos] = if is_matrix {
        PathStep::MatrixCell(nr, nc)
    } else {
        PathStep::ArrayCell(nr, nc)
    };
    cursor.index = 0;
    true
}

/// Inserts a typed character at `cursor` in WYSIWYG style (`/`, `^`, `_`, auto-delimiters,
/// ligatures, keywords, or atom).
#[allow(dead_code)]
pub(crate) fn insert_char(ast: &mut MathNode, cursor: &mut VisualCursor, ch: char) {
    let _ = insert_char_live(ast, cursor, ch, None);
}

/// Full live typing entry point supporting selection wrapping, auto-closing delimiters,
/// closing-delimiter overtype, operator ligatures, keyword `AutoCorrect`, and syntax-breaker blocking.
#[allow(clippy::too_many_lines)]
pub(crate) fn insert_char_live(
    ast: &mut MathNode,
    cursor: &mut VisualCursor,
    ch: char,
    selection: Option<&VisualRange>,
) -> Option<AutoCorrectUndo> {
    normalize_ast_preserving_cursor(ast, cursor);

    // Direct 2D editing inside a `Text` box (`\text{}`, `\mathbf{}`, `\mathrm{}`, `\textit{}`)
    // or a `\mathbb{}` placeholder. Allows spaces, punctuation, and Vietnamese characters directly.
    if cursor.row_path.last() == Some(&PathStep::TextContent)
        && let Some(target) = node_at_path_mut(ast, &cursor.row_path)
    {
        if is_bb_placeholder(target) {
            if ch.is_ascii_alphanumeric() {
                let mapped = to_blackboard_bold_char(ch.to_ascii_uppercase());
                *target = MathNode::Identifier(mapped.to_string());
                let parent_slice = cursor.row_path[..cursor.row_path.len() - 1].to_vec();
                let _ = exit_enclosing_compound_after(cursor, &parent_slice);
            }
            return None;
        }
        if let MathNode::Text { content, .. } | MathNode::Chemistry(content) = target {
            if matches!(ch, '{' | '}' | '\\') {
                return None;
            }
            let char_len = content.chars().count();
            let pos = cursor.index.min(char_len);
            let byte_idx = char_index_to_byte(content, pos);
            content.insert(byte_idx, ch);
            cursor.index = pos + 1;
            return None;
        }
    }

    // Block raw syntax-breaking characters from ever entering the AST as raw Identifiers.
    if matches!(ch, '\\' | '%' | '$' | '#') {
        return None;
    }

    if ch == '&' {
        let _ = advance_matrix_cell(ast, cursor);
        return None;
    }

    if ch == '/' {
        insert_fraction(ast, cursor, selection);
        return None;
    }
    if ch == '^' {
        insert_script(ast, cursor, true, selection);
        return None;
    }
    if ch == '_' {
        insert_script(ast, cursor, false, selection);
        return None;
    }

    // Auto-closing stretchy delimiters + selection wrapping + IDE-like closing-delimiter overtype.
    match ch {
        '(' => {
            insert_delimiter(
                ast,
                cursor,
                DelimiterKind::ParenOpen,
                DelimiterKind::ParenClose,
                selection,
            );
            return None;
        }
        '[' => {
            insert_delimiter(
                ast,
                cursor,
                DelimiterKind::BracketOpen,
                DelimiterKind::BracketClose,
                selection,
            );
            return None;
        }
        '{' => {
            insert_delimiter(
                ast,
                cursor,
                DelimiterKind::BraceOpen,
                DelimiterKind::BraceClose,
                selection,
            );
            return None;
        }
        '|' => {
            if selection.is_none()
                && try_overtype_closing_delimiter(ast, cursor, DelimiterKind::Pipe)
            {
                return None;
            }
            insert_delimiter(
                ast,
                cursor,
                DelimiterKind::Pipe,
                DelimiterKind::Pipe,
                selection,
            );
            return None;
        }
        ')' => {
            if selection.is_none()
                && try_overtype_closing_delimiter(ast, cursor, DelimiterKind::ParenClose)
            {
                return None;
            }
            if let Some(range) = selection {
                range.remove(ast, cursor);
            }
            insert_node_at_cursor(ast, cursor, MathNode::Operator(")".to_string()));
            return None;
        }
        ']' => {
            if selection.is_none()
                && try_overtype_closing_delimiter(ast, cursor, DelimiterKind::BracketClose)
            {
                return None;
            }
            if let Some(range) = selection {
                range.remove(ast, cursor);
            }
            insert_node_at_cursor(ast, cursor, MathNode::Operator("]".to_string()));
            return None;
        }
        '}' => {
            if selection.is_none() {
                let _ = try_overtype_closing_delimiter(ast, cursor, DelimiterKind::BraceClose);
            }
            // Never insert a raw `}` that breaks LaTeX parsing.
            return None;
        }
        _ => {}
    }

    // Space = AutoCorrect first, otherwise Smart Exit Slot (never inserts `\u{2009}` garbage!).
    if ch.is_whitespace() {
        if let Some(range) = selection {
            range.remove(ast, cursor);
            return None;
        }
        if let Some(ac) = try_autocorrect_keyword(ast, cursor) {
            return Some(ac);
        }
        let _ = smart_exit_slot(ast, cursor);
        return None;
    }

    if let Some(range) = selection {
        range.remove(ast, cursor);
    }

    let atom = if ch.is_ascii_digit() {
        MathNode::Number(ch.to_string())
    } else if ch == '~' {
        MathNode::Operator("∼".to_string())
    } else if matches!(
        ch,
        '+' | '-' | '=' | '<' | '>' | ',' | ';' | ':' | '!' | '*'
    ) {
        MathNode::Operator(ch.to_string())
    } else {
        MathNode::Identifier(ch.to_string())
    };

    insert_node_at_cursor(ast, cursor, atom);

    // Check operator ligatures first (`<=`, `>=`, `!=`, `->`, `=>`, `+-`, `~=`, `...`).
    if let Some(undo) = try_autocorrect_ligature(ast, cursor) {
        return Some(undo);
    }

    // Check keyword AutoCorrect when typing ASCII letters.
    if ch.is_ascii_alphabetic() {
        return try_autocorrect_keyword(ast, cursor);
    }

    None
}

fn try_overtype_closing_delimiter(
    ast: &MathNode,
    cursor: &mut VisualCursor,
    closing: DelimiterKind,
) -> bool {
    let Some((&PathStep::DelimBody, parent_slice)) = cursor.row_path.split_last() else {
        return false;
    };
    let parent_path = parent_slice.to_vec();
    let Some(MathNode::Delimiter { right, body, .. }) = node_at_path(ast, &parent_path) else {
        return false;
    };
    if *right != closing || cursor.index < row_len(body) {
        return false;
    }
    exit_enclosing_compound_after(cursor, &parent_path)
}

fn try_autocorrect_ligature(
    ast: &mut MathNode,
    cursor: &mut VisualCursor,
) -> Option<AutoCorrectUndo> {
    let MathNode::Row(items_ref) = node_at_path(ast, &cursor.row_path)? else {
        return None;
    };
    let end = cursor.index.min(items_ref.len());

    // 3-char ligature: `...` -> `⋯`
    if end >= 3
        && matches!(&items_ref[end - 3], MathNode::Identifier(a) if a == ".")
        && matches!(&items_ref[end - 2], MathNode::Identifier(b) if b == ".")
        && matches!(&items_ref[end - 1], MathNode::Identifier(c) if c == ".")
    {
        let before = VisualSnapshot {
            ast: ast.clone(),
            cursor: cursor.clone(),
            anchor: None,
        };
        let items = ensure_row_mut_at_path(ast, &cursor.row_path);
        items.splice(end - 3..end, [MathNode::Operator("⋯".to_string())]);
        cursor.index = end - 2;
        return Some(AutoCorrectUndo {
            before,
            after_cursor: cursor.clone(),
        });
    }

    // 2-char ligatures
    if end < 2 {
        return None;
    }
    let pair = match (&items_ref[end - 2], &items_ref[end - 1]) {
        (MathNode::Operator(a), MathNode::Operator(b)) => (a.as_str(), b.as_str()),
        _ => return None,
    };
    let replacement = match pair {
        ("<", "=") => "≤",
        (">", "=") => "≥",
        ("!", "=") => "≠",
        ("-", ">") => "→",
        ("=", ">") => "⇒",
        ("+", "-") => "±",
        ("∼" | "~", "=") => "≈",
        _ => return None,
    };

    let before = VisualSnapshot {
        ast: ast.clone(),
        cursor: cursor.clone(),
        anchor: None,
    };
    let items = ensure_row_mut_at_path(ast, &cursor.row_path);
    items.splice(end - 2..end, [MathNode::Operator(replacement.to_string())]);
    cursor.index = end - 1;
    Some(AutoCorrectUndo {
        before,
        after_cursor: cursor.clone(),
    })
}

/// Attempts to convert a math keyword (`alpha`, `sin`, `sqrt`, `sum`, `int`, `pi`, etc.)
/// immediately preceding `cursor` into its 2D math AST representation.
pub(crate) fn try_autocorrect_keyword(
    ast: &mut MathNode,
    cursor: &mut VisualCursor,
) -> Option<AutoCorrectUndo> {
    let MathNode::Row(items_ref) = node_at_path(ast, &cursor.row_path)? else {
        return None;
    };
    let end = cursor.index.min(items_ref.len());
    if end < 2 {
        return None;
    }

    // Collect trailing contiguous run of single-ASCII-letter `Identifier`s.
    let mut start = end;
    while start > 0 {
        if let MathNode::Identifier(s) = &items_ref[start - 1]
            && s.len() == 1
            && s.as_bytes()[0].is_ascii_alphabetic()
        {
            start -= 1;
        } else {
            break;
        }
    }
    let run_len = end - start;
    if run_len < 2 {
        return None;
    }

    let mut word = String::with_capacity(run_len);
    for node in &items_ref[start..end] {
        if let MathNode::Identifier(s) = node {
            word.push_str(s);
        }
    }

    // Check full run first (handles 2-letter keywords like `pi`, `mu`, `pm`, `ln`),
    // then suffix matches of length >= 3 (so e.g. `xalpha` -> `xα`, `xsin` -> `x\sin`).
    let (match_len, replacement) = if let Some(node) = keyword_to_node(&word) {
        (word.len(), node)
    } else {
        let mut found = None;
        for suf_len in (3..word.len()).rev() {
            let suffix = &word[word.len() - suf_len..];
            if let Some(node) = keyword_to_node(suffix) {
                found = Some((suf_len, node));
                break;
            }
        }
        found?
    };

    let before = VisualSnapshot {
        ast: ast.clone(),
        cursor: cursor.clone(),
        anchor: None,
    };

    let replace_start = end - match_len;
    let items = ensure_row_mut_at_path(ast, &cursor.row_path);
    items.drain(replace_start..end);
    cursor.index = replace_start;
    insert_node_at_cursor(ast, cursor, replacement);

    Some(AutoCorrectUndo {
        before,
        after_cursor: cursor.clone(),
    })
}

fn keyword_to_node(word: &str) -> Option<MathNode> {
    let greek_or_sym = match word {
        "alpha" => Some("α"),
        "beta" => Some("β"),
        "gamma" => Some("γ"),
        "delta" => Some("δ"),
        "epsilon" | "varepsilon" => Some("ε"),
        "theta" => Some("θ"),
        "lambda" => Some("λ"),
        "mu" => Some("μ"),
        "pi" => Some("π"),
        "rho" => Some("ρ"),
        "sigma" => Some("σ"),
        "phi" | "varphi" => Some("φ"),
        "psi" => Some("ψ"),
        "omega" => Some("ω"),
        "inf" | "infty" => Some("∞"),
        _ => None,
    };
    if let Some(sym) = greek_or_sym {
        return Some(MathNode::Identifier(sym.to_string()));
    }

    match word {
        "pm" => return Some(MathNode::Operator("±".to_string())),
        "sqrt" => {
            return Some(MathNode::Radical {
                index: None,
                radicand: Box::new(MathNode::Row(Vec::new())),
            });
        }
        "sum" => {
            return Some(MathNode::Nary {
                operator: NaryOperator::Sum,
                lower: Some(Box::new(MathNode::Row(Vec::new()))),
                upper: Some(Box::new(MathNode::Row(Vec::new()))),
                body: Box::new(MathNode::Row(Vec::new())),
            });
        }
        "int" => {
            return Some(MathNode::Nary {
                operator: NaryOperator::Integral,
                lower: Some(Box::new(MathNode::Row(Vec::new()))),
                upper: Some(Box::new(MathNode::Row(Vec::new()))),
                body: Box::new(MathNode::Row(Vec::new())),
            });
        }
        "prod" => {
            return Some(MathNode::Nary {
                operator: NaryOperator::Product,
                lower: Some(Box::new(MathNode::Row(Vec::new()))),
                upper: Some(Box::new(MathNode::Row(Vec::new()))),
                body: Box::new(MathNode::Row(Vec::new())),
            });
        }
        "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "ln" | "log" | "lim" | "exp" | "max"
        | "min" | "det" => {
            return Some(MathNode::Text {
                content: word.to_string(),
                style: TextStyle::Normal,
            });
        }
        _ => {}
    }

    None
}

/// Fallback resolver for inline `\command` mode when a command is not directly parsed by a template.
#[must_use]
pub(crate) fn resolve_builtin_command(query: &str) -> Option<MathNode> {
    let trimmed = query.trim().trim_start_matches('\\');
    if let Some(node) = keyword_to_node(trimmed) {
        return Some(node);
    }
    match trimmed {
        "frac" => Some(MathNode::Fraction {
            numerator: Box::new(MathNode::Row(Vec::new())),
            denominator: Box::new(MathNode::Row(Vec::new())),
            show_bar: true,
        }),
        "sfrac" => Some(MathNode::BevelledFraction {
            numerator: Box::new(MathNode::Row(Vec::new())),
            denominator: Box::new(MathNode::Row(Vec::new())),
        }),
        "binom" => Some(MathNode::Delimiter {
            left: DelimiterKind::ParenOpen,
            right: DelimiterKind::ParenClose,
            body: Box::new(MathNode::Fraction {
                numerator: Box::new(MathNode::Row(Vec::new())),
                denominator: Box::new(MathNode::Row(Vec::new())),
                show_bar: false,
            }),
        }),
        "le" | "leq" => Some(MathNode::Operator("≤".to_string())),
        "ge" | "geq" => Some(MathNode::Operator("≥".to_string())),
        "ne" | "neq" => Some(MathNode::Operator("≠".to_string())),
        "approx" => Some(MathNode::Operator("≈".to_string())),
        "to" | "rightarrow" => Some(MathNode::Operator("→".to_string())),
        "Rightarrow" => Some(MathNode::Operator("⇒".to_string())),
        "times" => Some(MathNode::Operator("×".to_string())),
        "cdot" => Some(MathNode::Operator("·".to_string())),
        "div" => Some(MathNode::Operator("÷".to_string())),
        "mp" => Some(MathNode::Operator("∓".to_string())),
        "in" => Some(MathNode::Operator("∈".to_string())),
        "notin" => Some(MathNode::Operator("∉".to_string())),
        "subset" => Some(MathNode::Operator("⊂".to_string())),
        "subseteq" => Some(MathNode::Operator("⊆".to_string())),
        "cup" => Some(MathNode::Operator("∪".to_string())),
        "cap" => Some(MathNode::Operator("∩".to_string())),
        "forall" => Some(MathNode::Operator("∀".to_string())),
        "exists" => Some(MathNode::Operator("∃".to_string())),
        "partial" => Some(MathNode::Operator("∂".to_string())),
        "nabla" => Some(MathNode::Operator("∇".to_string())),
        "vec" => Some(MathNode::Accent {
            symbol: "\u{20D7}".to_string(),
            base: Box::new(MathNode::Row(Vec::new())),
        }),
        "hat" | "widehat" => Some(MathNode::Accent {
            symbol: "\u{0302}".to_string(),
            base: Box::new(MathNode::Row(Vec::new())),
        }),
        "bar" | "overline" => Some(MathNode::Accent {
            symbol: "\u{0305}".to_string(),
            base: Box::new(MathNode::Row(Vec::new())),
        }),
        "underline" => Some(MathNode::Accent {
            symbol: "\u{0332}".to_string(),
            base: Box::new(MathNode::Row(Vec::new())),
        }),
        "tilde" | "widetilde" => Some(MathNode::Accent {
            symbol: "\u{0303}".to_string(),
            base: Box::new(MathNode::Row(Vec::new())),
        }),
        "dot" => Some(MathNode::Accent {
            symbol: "\u{0307}".to_string(),
            base: Box::new(MathNode::Row(Vec::new())),
        }),
        "ddot" => Some(MathNode::Accent {
            symbol: "\u{0308}".to_string(),
            base: Box::new(MathNode::Row(Vec::new())),
        }),
        "overarc" | "wideparen" => Some(MathNode::Accent {
            symbol: "⌒".to_string(),
            base: Box::new(MathNode::Row(Vec::new())),
        }),
        "xrightarrow" => Some(MathNode::LabeledArrow {
            arrow: "→".to_string(),
            above: Box::new(MathNode::Row(Vec::new())),
            below: Some(Box::new(MathNode::Row(Vec::new()))),
        }),
        "xleftarrow" => Some(MathNode::LabeledArrow {
            arrow: "←".to_string(),
            above: Box::new(MathNode::Row(Vec::new())),
            below: Some(Box::new(MathNode::Row(Vec::new()))),
        }),
        "xleftrightarrow" => Some(MathNode::LabeledArrow {
            arrow: "↔".to_string(),
            above: Box::new(MathNode::Row(Vec::new())),
            below: Some(Box::new(MathNode::Row(Vec::new()))),
        }),
        "xRightarrow" => Some(MathNode::LabeledArrow {
            arrow: "⇒".to_string(),
            above: Box::new(MathNode::Row(Vec::new())),
            below: Some(Box::new(MathNode::Row(Vec::new()))),
        }),
        "xLeftarrow" => Some(MathNode::LabeledArrow {
            arrow: "⇐".to_string(),
            above: Box::new(MathNode::Row(Vec::new())),
            below: Some(Box::new(MathNode::Row(Vec::new()))),
        }),
        "xLeftrightarrow" => Some(MathNode::LabeledArrow {
            arrow: "⇔".to_string(),
            above: Box::new(MathNode::Row(Vec::new())),
            below: Some(Box::new(MathNode::Row(Vec::new()))),
        }),
        "triangle" => Some(MathNode::Operator("△".to_string())),
        "angle" => Some(MathNode::Operator("∠".to_string())),
        "perp" => Some(MathNode::Operator("⊥".to_string())),
        "parallel" => Some(MathNode::Operator("∥".to_string())),
        "measuredangle" => Some(MathNode::Operator("∡".to_string())),
        "sphericalangle" => Some(MathNode::Operator("∢".to_string())),
        "boxed" => Some(MathNode::Enclosure {
            kind: EnclosureKind::Boxed,
            body: Box::new(MathNode::Row(Vec::new())),
            label: None,
        }),
        "cancel" => Some(MathNode::Enclosure {
            kind: EnclosureKind::Cancel,
            body: Box::new(MathNode::Row(Vec::new())),
            label: None,
        }),
        "overbrace" => Some(MathNode::Enclosure {
            kind: EnclosureKind::Overbrace,
            body: Box::new(MathNode::Row(Vec::new())),
            label: Some(Box::new(MathNode::Row(Vec::new()))),
        }),
        "underbrace" => Some(MathNode::Enclosure {
            kind: EnclosureKind::Underbrace,
            body: Box::new(MathNode::Row(Vec::new())),
            label: Some(Box::new(MathNode::Row(Vec::new()))),
        }),
        "overset" => Some(MathNode::Stacked {
            base: Box::new(MathNode::Row(Vec::new())),
            annotation: Box::new(MathNode::Row(Vec::new())),
            position: StackPosition::Over,
        }),
        "underset" => Some(MathNode::Stacked {
            base: Box::new(MathNode::Row(Vec::new())),
            annotation: Box::new(MathNode::Row(Vec::new())),
            position: StackPosition::Under,
        }),
        "text" | "mathrm" | "textrm" => Some(MathNode::Text {
            content: String::new(),
            style: TextStyle::Normal,
        }),
        "mathbf" | "textbf" => Some(MathNode::Text {
            content: String::new(),
            style: TextStyle::Bold,
        }),
        "textit" => Some(MathNode::Text {
            content: String::new(),
            style: TextStyle::Italic,
        }),
        "mathbb" => Some(MathNode::Identifier("\\mathbb{}".to_string())),
        "ce" => Some(MathNode::Chemistry(String::new())),
        _ => None,
    }
}

/// Inserts a parsed template or symbol node at `cursor`, jumping into its first empty slot if any.
pub(crate) fn insert_node_at_cursor(
    ast: &mut MathNode,
    cursor: &mut VisualCursor,
    mut node: MathNode,
) {
    normalize_ast_preserving_cursor(ast, cursor);
    // If cursor is currently inside a `TextContent` box, exit right after it before inserting a node.
    if cursor.row_path.last() == Some(&PathStep::TextContent) {
        let parent_slice = cursor.row_path[..cursor.row_path.len() - 1].to_vec();
        let _ = exit_enclosing_compound_after(cursor, &parent_slice);
    }
    normalize_node_children(&mut node);

    let items = ensure_row_mut_at_path(ast, &cursor.row_path);
    let insert_idx = cursor.index.min(items.len());
    let mut incoming = Vec::new();
    flatten_into_row(node, &mut incoming);
    let count = incoming.len();
    for (offset, child) in incoming.into_iter().enumerate() {
        items.insert(insert_idx + offset, child);
    }

    // Automatically place the caret inside the first empty editable slot across ALL inserted items
    // (handles both single constructs like `\frac{}{}`, `\vec{}`, `\text{}` and multi-item
    // templates like `\int_{}^{} \, dx`).
    for offset in 0..count {
        let idx = insert_idx + offset;
        let Some(inserted_item) = node_at_path(ast, &cursor.row_path).and_then(|row| match row {
            MathNode::Row(row_items) => row_items.get(idx),
            _ => None,
        }) else {
            continue;
        };
        if is_compound_node(inserted_item) {
            let mut child_path = cursor.row_path.clone();
            child_path.push(PathStep::RowChild(idx));
            let mut nested = Vec::new();
            collect_slots(inserted_item, &mut child_path, &mut nested);
            if let Some(empty_slot) = nested
                .iter()
                .find(|p| node_at_path(ast, p).is_some_and(is_empty_node))
                .cloned()
            {
                cursor.row_path = empty_slot;
                cursor.index = 0;
                return;
            }
        }
    }

    cursor.index = insert_idx + count;
}

/// Inserts a template node while wrapping any active 2D selection into the template's primary empty slot.
pub(crate) fn insert_node_wrapping_selection(
    ast: &mut MathNode,
    cursor: &mut VisualCursor,
    selection: Option<&VisualRange>,
    mut node: MathNode,
) {
    normalize_ast_preserving_cursor(ast, cursor);
    normalize_node_children(&mut node);

    let selected_items = selection.and_then(|range| {
        let content = range.contents(ast)?;
        range.remove(ast, cursor);
        let mut flat = Vec::new();
        flatten_into_row(content, &mut flat);
        (!flat.is_empty()).then_some(flat)
    });

    if let Some(selected) = selected_items {
        if let MathNode::Text { content, .. } | MathNode::Chemistry(content) = &mut node
            && content.is_empty()
        {
            *content = extract_plain_text(&selected);
        } else if is_bb_placeholder(&node) {
            let plain = extract_plain_text(&selected);
            let mapped: String = plain
                .chars()
                .filter(|c| !c.is_whitespace())
                .map(|c| to_blackboard_bold_char(c.to_ascii_uppercase()))
                .collect();
            if !mapped.is_empty() {
                node = MathNode::Identifier(mapped);
            }
        } else {
            let target_slot = primary_wrap_slot(&node);
            if let Some(slot_path) = target_slot
                && let Some(slot_node) = node_at_path_mut(&mut node, &slot_path)
            {
                *slot_node = MathNode::Row(selected);
            }
        }
    }

    insert_node_at_cursor(ast, cursor, node);
}

/// Wraps active 2D selection into a styled text node (`\mathrm`, `\mathbf`, `\text`, `\textit`)
/// or inserts an empty editable text box at caret with cursor placed inside.
pub(crate) fn apply_text_style(
    ast: &mut MathNode,
    cursor: &mut VisualCursor,
    selection: Option<&VisualRange>,
    command: &str,
) {
    let style = match command.trim().trim_start_matches('\\') {
        "mathbf" | "textbf" => TextStyle::Bold,
        "textit" => TextStyle::Italic,
        _ => TextStyle::Normal,
    };
    let node = MathNode::Text {
        content: String::new(),
        style,
    };
    insert_node_wrapping_selection(ast, cursor, selection, node);
}

/// Wraps active 2D selection in `\textcolor{color}{...}` or inserts an empty colored slot `□`.
pub(crate) fn apply_color(
    ast: &mut MathNode,
    cursor: &mut VisualCursor,
    selection: Option<&VisualRange>,
    color: &str,
) {
    let node = MathNode::Colored {
        color: color.trim().to_owned(),
        body: Box::new(MathNode::Row(Vec::new())),
    };
    insert_node_wrapping_selection(ast, cursor, selection, node);
}

fn extract_plain_text(nodes: &[MathNode]) -> String {
    let mut out = String::new();
    for node in nodes {
        match node {
            MathNode::Identifier(s) | MathNode::Number(s) | MathNode::Operator(s) => {
                out.push_str(s);
            }
            MathNode::Text { content, .. } => out.push_str(content),
            MathNode::Row(items) => out.push_str(&extract_plain_text(items)),
            MathNode::Delimiter { left, right, body } => {
                out.push_str(left.as_str());
                out.push_str(&extract_plain_text(std::slice::from_ref(body)));
                out.push_str(right.as_str());
            }
            MathNode::Chemistry(expr) => out.push_str(expr),
            _ => {}
        }
    }
    out
}

fn primary_wrap_slot(node: &MathNode) -> Option<Vec<PathStep>> {
    match node {
        MathNode::Row(items) => items
            .iter()
            .enumerate()
            .find_map(|(idx, item)| match item {
                MathNode::Delimiter { body, .. } if is_empty_node(body) => {
                    Some(vec![PathStep::RowChild(idx), PathStep::DelimBody])
                }
                _ => None,
            })
            .or_else(|| {
                list_editable_slots(node)
                    .into_iter()
                    .find(|p| !p.is_empty() && node_at_path(node, p).is_some_and(is_empty_node))
            }),
        MathNode::Radical { radicand, .. } if is_empty_node(radicand) => {
            Some(vec![PathStep::RadBody])
        }
        MathNode::Fraction { numerator, .. } if is_empty_node(numerator) => {
            Some(vec![PathStep::FracNum])
        }
        MathNode::Delimiter { body, .. } if is_empty_node(body) => Some(vec![PathStep::DelimBody]),
        MathNode::Accent { base, .. } if is_empty_node(base) => Some(vec![PathStep::AccentBase]),
        MathNode::Enclosure { body, .. } if is_empty_node(body) => {
            Some(vec![PathStep::EnclosureBody])
        }
        MathNode::Stacked { base, .. } if is_empty_node(base) => Some(vec![PathStep::StackedBase]),
        MathNode::Colored { body, .. } if is_empty_node(body) => Some(vec![PathStep::ColorBody]),
        MathNode::LabeledArrow { above, .. } if is_empty_node(above) => {
            Some(vec![PathStep::ArrowAbove])
        }
        MathNode::BevelledFraction { numerator, .. } if is_empty_node(numerator) => {
            Some(vec![PathStep::BevelNum])
        }
        MathNode::Script { base, .. } if is_empty_node(base) => Some(vec![PathStep::ScriptBase]),
        MathNode::Nary { body, .. } if is_empty_node(body) => Some(vec![PathStep::NaryBody]),
        _ => list_editable_slots(node)
            .into_iter()
            .find(|p| !p.is_empty() && node_at_path(node, p).is_some_and(is_empty_node)),
    }
}

/// 2-step safe Backspace:
/// - If `selection` is present: deletes selection cleanly.
/// - If immediately after a compound node: returns [`BackspaceOutcome::Select`] highlighting it.
/// - If immediately after a simple atom: deletes it (or trims 1 digit from multi-digit `Number`).
/// - If at `index == 0` inside a child slot: cleanly unwraps/flattens remaining content into parent.
pub(crate) fn safe_backspace(
    ast: &mut MathNode,
    cursor: &mut VisualCursor,
    selection: Option<&VisualRange>,
) -> BackspaceOutcome {
    if let Some(range) = selection {
        range.remove(ast, cursor);
        normalize_ast_preserving_cursor(ast, cursor);
        return BackspaceOutcome::Mutated;
    }

    normalize_ast_preserving_cursor(ast, cursor);

    if cursor.row_path.last() == Some(&PathStep::TextContent) {
        if cursor.index > 0
            && let Some(MathNode::Text { content, .. } | MathNode::Chemistry(content)) =
                node_at_path_mut(ast, &cursor.row_path)
        {
            let char_len = content.chars().count();
            let remove_char = (cursor.index - 1).min(char_len.saturating_sub(1));
            if remove_char < char_len {
                let start_byte = char_index_to_byte(content, remove_char);
                let end_byte = char_index_to_byte(content, remove_char + 1);
                content.replace_range(start_byte..end_byte, "");
                cursor.index = remove_char;
                return BackspaceOutcome::Mutated;
            }
        }
        return unwrap_at_slot_start(ast, cursor);
    }

    if cursor.index > 0 {
        let remove_idx = cursor.index - 1;
        let is_compound = node_at_path(ast, &cursor.row_path).is_some_and(|slot| match slot {
            MathNode::Row(items) => items.get(remove_idx).is_some_and(is_deletable_compound),
            other => is_deletable_compound(other),
        });
        if is_compound {
            let start = VisualCursor {
                row_path: cursor.row_path.clone(),
                index: remove_idx,
            };
            let end = VisualCursor {
                row_path: cursor.row_path.clone(),
                index: remove_idx + 1,
            };
            return BackspaceOutcome::Select(start, end);
        }

        let items = ensure_row_mut_at_path(ast, &cursor.row_path);
        let idx = remove_idx.min(items.len().saturating_sub(1));
        if idx < items.len() {
            if let MathNode::Number(digits) = &mut items[idx]
                && digits.chars().count() > 1
            {
                digits.pop();
                return BackspaceOutcome::Mutated;
            }
            items.remove(idx);
            cursor.index = idx;
            return BackspaceOutcome::Mutated;
        }
        return BackspaceOutcome::NoOp;
    }

    unwrap_at_slot_start(ast, cursor)
}

/// 2-step safe forward Delete:
/// - If `selection` is present: deletes selection cleanly.
/// - If immediately before a compound node: returns [`BackspaceOutcome::Select`] highlighting it.
/// - Otherwise deletes the atom immediately after `cursor.index`.
pub(crate) fn safe_delete_forward(
    ast: &mut MathNode,
    cursor: &mut VisualCursor,
    selection: Option<&VisualRange>,
) -> BackspaceOutcome {
    if let Some(range) = selection {
        range.remove(ast, cursor);
        normalize_ast_preserving_cursor(ast, cursor);
        return BackspaceOutcome::Mutated;
    }

    normalize_ast_preserving_cursor(ast, cursor);
    if cursor.row_path.last() == Some(&PathStep::TextContent) {
        if let Some(MathNode::Text { content, .. } | MathNode::Chemistry(content)) =
            node_at_path_mut(ast, &cursor.row_path)
        {
            let char_len = content.chars().count();
            if cursor.index < char_len {
                let start_byte = char_index_to_byte(content, cursor.index);
                let end_byte = char_index_to_byte(content, cursor.index + 1);
                content.replace_range(start_byte..end_byte, "");
                return BackspaceOutcome::Mutated;
            }
        }
        return BackspaceOutcome::NoOp;
    }
    let Some(slot) = node_at_path(ast, &cursor.row_path) else {
        return BackspaceOutcome::NoOp;
    };
    if cursor.index >= row_len(slot) {
        return BackspaceOutcome::NoOp;
    }
    let is_compound = match slot {
        MathNode::Row(items) => items.get(cursor.index).is_some_and(is_deletable_compound),
        other => is_deletable_compound(other),
    };
    if is_compound {
        let start = VisualCursor {
            row_path: cursor.row_path.clone(),
            index: cursor.index,
        };
        let end = VisualCursor {
            row_path: cursor.row_path.clone(),
            index: cursor.index + 1,
        };
        return BackspaceOutcome::Select(start, end);
    }

    delete_forward_at_cursor(ast, cursor);
    BackspaceOutcome::Mutated
}

/// Deletes the atom before `cursor.index`, or unwraps an enclosing compound wrapper cleanly.
#[allow(dead_code)]
pub(crate) fn backspace_at_cursor(ast: &mut MathNode, cursor: &mut VisualCursor) {
    match safe_backspace(ast, cursor, None) {
        BackspaceOutcome::Mutated | BackspaceOutcome::NoOp => {}
        BackspaceOutcome::Select(start, end) => {
            if let Some(range) = VisualRange::between(ast, &start, &end) {
                range.remove(ast, cursor);
                normalize_ast_preserving_cursor(ast, cursor);
            }
        }
    }
}

#[allow(clippy::too_many_lines)]
fn unwrap_at_slot_start(ast: &mut MathNode, cursor: &mut VisualCursor) -> BackspaceOutcome {
    let Some((&last_step, parent_path)) = cursor.row_path.split_last() else {
        return BackspaceOutcome::NoOp;
    };
    let parent_path = parent_path.to_vec();

    // Handle TextContent backspace at index 0: remove empty text / `\mathbb{}` placeholder,
    // or step cleanly before a non-empty text run without losing characters.
    if last_step == PathStep::TextContent {
        let is_empty_text = node_at_path(ast, &parent_path).is_some_and(is_empty_node);
        if let Some((&PathStep::RowChild(row_idx), grand_path)) = parent_path.split_last() {
            let grand = grand_path.to_vec();
            if is_empty_text {
                let parent_items = ensure_row_mut_at_path(ast, &grand);
                if row_idx < parent_items.len() {
                    parent_items.remove(row_idx);
                    cursor.row_path = grand;
                    cursor.index = row_idx;
                    return BackspaceOutcome::Mutated;
                }
            } else {
                cursor.row_path = grand;
                cursor.index = row_idx;
                return BackspaceOutcome::Mutated;
            }
        }
        return BackspaceOutcome::NoOp;
    }

    // Handle AlignedArray backspace at index 0 of row `r > 0`:
    // Merge row `r` cleanly onto the end of row `r - 1` (cursor at join point);
    // if only 1 row remains after merging, unwrap `AlignedArray` back to a plain `Row`!
    if let PathStep::ArrayCell(r, c) = last_step {
        let Some(MathNode::AlignedArray { rows, .. }) = node_at_path_mut(ast, &parent_path) else {
            return BackspaceOutcome::NoOp;
        };
        if c > 0 {
            let prev_len = rows
                .get(r)
                .and_then(|row| row.get(c - 1))
                .map_or(0, row_len);
            cursor.row_path = parent_path;
            cursor.row_path.push(PathStep::ArrayCell(r, c - 1));
            cursor.index = prev_len;
            return BackspaceOutcome::Mutated;
        }
        if r > 0 {
            let single_col_pair = rows.get(r).is_some_and(|row| row.len() == 1)
                && rows.get(r - 1).is_some_and(|row| row.len() == 1);
            if single_col_pair {
                let removed = rows.remove(r);
                let trailing = removed.first().map(flatten_clone).unwrap_or_default();
                let prev_cell = &mut rows[r - 1][0];
                if !matches!(prev_cell, MathNode::Row(_)) {
                    let prev = std::mem::replace(prev_cell, MathNode::Row(Vec::new()));
                    *prev_cell = MathNode::Row(vec![prev]);
                }
                let join_index = if let MathNode::Row(prev_items) = prev_cell {
                    let seam = prev_items.len();
                    prev_items.extend(trailing);
                    seam
                } else {
                    0
                };

                if rows.len() == 1 {
                    let merged_items = rows
                        .first()
                        .and_then(|row| row.first())
                        .map(flatten_clone)
                        .unwrap_or_default();
                    if let Some((&PathStep::RowChild(row_idx), grand_path)) =
                        parent_path.split_last()
                    {
                        let grand = grand_path.to_vec();
                        let parent_items = ensure_row_mut_at_path(ast, &grand);
                        if row_idx < parent_items.len() {
                            parent_items.splice(row_idx..=row_idx, merged_items);
                            cursor.row_path = grand;
                            cursor.index = row_idx + join_index;
                            normalize_editable_ast(ast);
                            normalize_cursor(ast, cursor);
                            return BackspaceOutcome::Mutated;
                        }
                    } else if parent_path.is_empty() {
                        *ast = MathNode::Row(merged_items);
                        cursor.row_path.clear();
                        cursor.index = join_index;
                        normalize_editable_ast(ast);
                        normalize_cursor(ast, cursor);
                        return BackspaceOutcome::Mutated;
                    }
                }

                cursor.row_path = parent_path;
                cursor.row_path.push(PathStep::ArrayCell(r - 1, 0));
                cursor.index = join_index;
                normalize_editable_ast(ast);
                normalize_cursor(ast, cursor);
                return BackspaceOutcome::Mutated;
            }

            let row_empty = rows.get(r).is_some_and(|row| row.iter().all(is_empty_node));
            if row_empty && rows.len() > 1 {
                rows.remove(r);
            }
            let prev_col = rows[r - 1].len().saturating_sub(1);
            let prev_len = rows[r - 1].get(prev_col).map_or(0, row_len);
            cursor.row_path = parent_path;
            cursor.row_path.push(PathStep::ArrayCell(r - 1, prev_col));
            cursor.index = prev_len;
            return BackspaceOutcome::Mutated;
        }
        let all_empty = rows.iter().all(|row| row.iter().all(is_empty_node));
        if all_empty
            && let Some((&PathStep::RowChild(row_idx), grand_path)) = parent_path.split_last()
        {
            let grand = grand_path.to_vec();
            let parent_items = ensure_row_mut_at_path(ast, &grand);
            if row_idx < parent_items.len() {
                parent_items.remove(row_idx);
                cursor.row_path = grand;
                cursor.index = row_idx;
                return BackspaceOutcome::Mutated;
            }
        }
        return BackspaceOutcome::NoOp;
    }

    // Handle matrix cell backspace at start of cell: step back or delete empty trailing row.
    if let PathStep::MatrixCell(r, c) = last_step {
        let Some(MathNode::Matrix { rows, .. }) = node_at_path_mut(ast, &parent_path) else {
            return BackspaceOutcome::NoOp;
        };
        if c > 0 {
            let prev_len = rows
                .get(r)
                .and_then(|row| row.get(c - 1))
                .map_or(0, row_len);
            cursor.row_path = parent_path;
            cursor.row_path.push(PathStep::MatrixCell(r, c - 1));
            cursor.index = prev_len;
            return BackspaceOutcome::Mutated;
        }
        if r > 0 {
            let row_empty = rows.get(r).is_some_and(|row| row.iter().all(is_empty_node));
            if row_empty && rows.len() > 1 {
                rows.remove(r);
                let prev_col = rows[r - 1].len().saturating_sub(1);
                let prev_len = rows[r - 1].get(prev_col).map_or(0, row_len);
                cursor.row_path = parent_path;
                cursor.row_path.push(PathStep::MatrixCell(r - 1, prev_col));
                cursor.index = prev_len;
                return BackspaceOutcome::Mutated;
            }
            let prev_col = rows[r - 1].len().saturating_sub(1);
            let prev_len = rows[r - 1].get(prev_col).map_or(0, row_len);
            cursor.row_path = parent_path;
            cursor.row_path.push(PathStep::MatrixCell(r - 1, prev_col));
            cursor.index = prev_len;
            return BackspaceOutcome::Mutated;
        }
        let all_empty = rows.iter().all(|row| row.iter().all(is_empty_node));
        if all_empty
            && let Some((&PathStep::RowChild(row_idx), grand_path)) = parent_path.split_last()
        {
            let grand = grand_path.to_vec();
            let parent_items = ensure_row_mut_at_path(ast, &grand);
            if row_idx < parent_items.len() {
                parent_items.remove(row_idx);
                cursor.row_path = grand;
                cursor.index = row_idx;
                return BackspaceOutcome::Mutated;
            }
        }
        return BackspaceOutcome::NoOp;
    }

    // Handle slot-internal mutations that do NOT remove the enclosing compound node.
    if let Some(compound) = node_at_path_mut(ast, &parent_path) {
        match (compound, last_step) {
            // `\sqrt[3]{x}` at start of `RadBody`: NEVER silently drop `3`; step to end of `RadIndex`!
            (
                MathNode::Radical {
                    index: Some(deg), ..
                },
                PathStep::RadBody,
            ) if !is_empty_node(deg) => {
                let deg_len = row_len(deg);
                cursor.row_path = parent_path;
                cursor.row_path.push(PathStep::RadIndex);
                cursor.index = deg_len;
                return BackspaceOutcome::Mutated;
            }
            // `\sqrt[]{x}` at start of empty `RadIndex`: drop optional index cleanly, keep `x`.
            (MathNode::Radical { index, .. }, PathStep::RadIndex)
                if index.as_deref().is_some_and(is_empty_node) =>
            {
                *index = None;
                cursor.row_path = parent_path;
                cursor.row_path.push(PathStep::RadBody);
                cursor.index = 0;
                return BackspaceOutcome::Mutated;
            }
            // `\xrightarrow[]{a}` at start of empty `ArrowBelow`: drop optional `below`, keep `above`.
            (MathNode::LabeledArrow { above, below, .. }, PathStep::ArrowBelow)
                if below.as_deref().is_some_and(is_empty_node) =>
            {
                *below = None;
                let above_len = row_len(above);
                cursor.row_path = parent_path;
                cursor.row_path.push(PathStep::ArrowAbove);
                cursor.index = above_len;
                return BackspaceOutcome::Mutated;
            }
            // `x_i^{}` at start of empty `ScriptSup`: only remove superscript, keep `x_i`!
            (
                MathNode::Script {
                    subscript: Some(sub),
                    superscript,
                    ..
                },
                PathStep::ScriptSup,
            ) if superscript.as_deref().is_some_and(is_empty_node) && !is_empty_node(sub) => {
                let sub_len = row_len(sub);
                *superscript = None;
                cursor.row_path = parent_path;
                cursor.row_path.push(PathStep::ScriptSub);
                cursor.index = sub_len;
                return BackspaceOutcome::Mutated;
            }
            // `x_{}^{2}` at start of empty `ScriptSub`: only remove subscript, keep `x^{2}`!
            (
                MathNode::Script {
                    subscript,
                    superscript: Some(sup),
                    ..
                },
                PathStep::ScriptSub,
            ) if subscript.as_deref().is_some_and(is_empty_node) && !is_empty_node(sup) => {
                *subscript = None;
                cursor.row_path = parent_path;
                cursor.row_path.push(PathStep::ScriptSup);
                cursor.index = 0;
                return BackspaceOutcome::Mutated;
            }
            // `Nary` empty limit removal or stepping back from body into limits.
            (
                MathNode::Nary {
                    lower, upper, body, ..
                },
                PathStep::NaryLower,
            ) if lower.as_deref().is_some_and(is_empty_node)
                && (upper.as_deref().is_some_and(|u| !is_empty_node(u))
                    || !is_empty_node(body)) =>
            {
                *lower = None;
                let target_step = if upper.is_some() {
                    PathStep::NaryUpper
                } else {
                    PathStep::NaryBody
                };
                cursor.row_path = parent_path;
                cursor.row_path.push(target_step);
                cursor.index = 0;
                return BackspaceOutcome::Mutated;
            }
            (
                MathNode::Nary {
                    lower, upper, body, ..
                },
                PathStep::NaryUpper,
            ) if upper.as_deref().is_some_and(is_empty_node)
                && (lower.as_deref().is_some_and(|l| !is_empty_node(l))
                    || !is_empty_node(body)) =>
            {
                let lower_len = lower.as_deref().map(row_len);
                *upper = None;
                cursor.row_path = parent_path;
                if let Some(len) = lower_len {
                    cursor.row_path.push(PathStep::NaryLower);
                    cursor.index = len;
                } else {
                    cursor.row_path.push(PathStep::NaryBody);
                    cursor.index = 0;
                }
                return BackspaceOutcome::Mutated;
            }
            (MathNode::Nary { lower, upper, .. }, PathStep::NaryBody)
                if upper.is_some() || lower.is_some() =>
            {
                let (step, len) = if let Some(u) = upper.as_deref() {
                    (PathStep::NaryUpper, row_len(u))
                } else if let Some(l) = lower.as_deref() {
                    (PathStep::NaryLower, row_len(l))
                } else {
                    return BackspaceOutcome::NoOp;
                };
                cursor.row_path = parent_path;
                cursor.row_path.push(step);
                cursor.index = len;
                return BackspaceOutcome::Mutated;
            }
            (MathNode::Enclosure { label, body, .. }, PathStep::EnclosureLabel)
                if label.as_deref().is_some_and(is_empty_node) =>
            {
                let body_len = row_len(body);
                *label = None;
                cursor.row_path = parent_path;
                cursor.row_path.push(PathStep::EnclosureBody);
                cursor.index = body_len;
                return BackspaceOutcome::Mutated;
            }
            (MathNode::Enclosure { body, .. }, PathStep::EnclosureLabel) => {
                let body_len = row_len(body);
                cursor.row_path = parent_path;
                cursor.row_path.push(PathStep::EnclosureBody);
                cursor.index = body_len;
                return BackspaceOutcome::Mutated;
            }
            _ => {}
        }
    }

    // Compound unwrap + flatten directly into parent `Row`.
    let Some((&PathStep::RowChild(row_idx), grand_path)) = parent_path.split_last() else {
        return BackspaceOutcome::NoOp;
    };
    let grand = grand_path.to_vec();
    let parent_items = ensure_row_mut_at_path(ast, &grand);
    if row_idx >= parent_items.len() {
        return BackspaceOutcome::NoOp;
    }

    let unwrap_result = unwrap_compound_flat(&parent_items[row_idx], last_step);
    let Some((replacement_items, caret_offset)) = unwrap_result else {
        return BackspaceOutcome::NoOp;
    };

    parent_items.splice(row_idx..=row_idx, replacement_items);
    cursor.row_path = grand;
    cursor.index = row_idx + caret_offset;
    normalize_editable_ast(ast);
    normalize_cursor(ast, cursor);
    BackspaceOutcome::Mutated
}

/// Extracts flattened replacement items and cursor offset (relative to `row_idx`) when unwrapping
/// `node` from `last_step` at index 0. Never produces nested `Row(vec![Row(...)])`.
#[allow(clippy::too_many_lines)]
fn unwrap_compound_flat(node: &MathNode, last_step: PathStep) -> Option<(Vec<MathNode>, usize)> {
    match (node, last_step) {
        (
            MathNode::Fraction {
                numerator,
                denominator,
                ..
            },
            PathStep::FracDen,
        ) => {
            let mut items = flatten_clone(numerator);
            let seam = items.len();
            items.extend(flatten_clone(denominator));
            Some((items, seam))
        }
        (
            MathNode::Fraction {
                numerator,
                denominator,
                ..
            },
            PathStep::FracNum,
        ) => {
            let mut items = flatten_clone(numerator);
            items.extend(flatten_clone(denominator));
            Some((items, 0))
        }
        (
            MathNode::Script {
                base,
                subscript,
                superscript,
            },
            PathStep::ScriptSup,
        ) => {
            if let Some(sub) = subscript.as_deref()
                && !is_empty_node(sub)
            {
                let mut items = vec![MathNode::Script {
                    base: base.clone(),
                    subscript: subscript.clone(),
                    superscript: None,
                }];
                if let Some(sup) = superscript.as_deref() {
                    items.extend(flatten_clone(sup));
                }
                return Some((items, 1));
            }
            let mut items = flatten_clone(base);
            let seam = items.len();
            if let Some(sup) = superscript.as_deref() {
                items.extend(flatten_clone(sup));
            }
            Some((items, seam))
        }
        (
            MathNode::Script {
                base,
                subscript,
                superscript,
            },
            PathStep::ScriptSub,
        ) => {
            if let Some(sup) = superscript.as_deref()
                && !is_empty_node(sup)
            {
                let mut items = vec![MathNode::Script {
                    base: base.clone(),
                    subscript: None,
                    superscript: superscript.clone(),
                }];
                if let Some(sub) = subscript.as_deref() {
                    items.extend(flatten_clone(sub));
                }
                return Some((items, 1));
            }
            let mut items = flatten_clone(base);
            let seam = items.len();
            if let Some(sub) = subscript.as_deref() {
                items.extend(flatten_clone(sub));
            }
            Some((items, seam))
        }
        (
            MathNode::Script {
                base,
                subscript,
                superscript,
            },
            PathStep::ScriptBase,
        ) if is_empty_node(base)
            && subscript.as_deref().is_none_or(is_empty_node)
            && superscript.as_deref().is_none_or(is_empty_node) =>
        {
            Some((Vec::new(), 0))
        }
        (MathNode::Radical { radicand, .. }, PathStep::RadBody) => {
            Some((flatten_clone(radicand), 0))
        }
        (MathNode::Delimiter { body, .. }, PathStep::DelimBody) => Some((flatten_clone(body), 0)),
        (MathNode::Accent { base, .. }, PathStep::AccentBase) => Some((flatten_clone(base), 0)),
        (MathNode::Enclosure { body, label, .. }, PathStep::EnclosureBody)
            if label.as_deref().is_none_or(is_empty_node) =>
        {
            Some((flatten_clone(body), 0))
        }
        (
            MathNode::Stacked {
                base, annotation, ..
            },
            PathStep::StackedBase | PathStep::StackedAnn,
        ) if is_empty_node(annotation) => Some((flatten_clone(base), 0)),
        (MathNode::Colored { body, .. }, PathStep::ColorBody) => Some((flatten_clone(body), 0)),
        (
            MathNode::LabeledArrow { above, below, .. },
            PathStep::ArrowAbove | PathStep::ArrowBelow,
        ) if below.as_deref().is_none_or(is_empty_node) => Some((flatten_clone(above), 0)),
        (
            MathNode::BevelledFraction {
                numerator,
                denominator,
            },
            PathStep::BevelDen,
        ) => {
            let mut items = flatten_clone(numerator);
            let seam = items.len();
            items.extend(flatten_clone(denominator));
            Some((items, seam))
        }
        (
            MathNode::BevelledFraction {
                numerator,
                denominator,
            },
            PathStep::BevelNum,
        ) => {
            let mut items = flatten_clone(numerator);
            items.extend(flatten_clone(denominator));
            Some((items, 0))
        }
        (
            MathNode::Nary {
                lower, upper, body, ..
            },
            PathStep::NaryLower | PathStep::NaryUpper | PathStep::NaryBody,
        ) if lower.as_deref().is_none_or(is_empty_node)
            && upper.as_deref().is_none_or(is_empty_node) =>
        {
            Some((flatten_clone(body), 0))
        }
        _ => None,
    }
}

fn flatten_clone(node: &MathNode) -> Vec<MathNode> {
    let mut out = Vec::new();
    flatten_into_row(node.clone(), &mut out);
    out
}

/// Returns `true` when `cursor` sits inside a `Matrix` or `AlignedArray` cell.
#[must_use]
pub(crate) fn is_inside_matrix(cursor: &VisualCursor) -> bool {
    cursor
        .row_path
        .iter()
        .any(|s| matches!(s, PathStep::MatrixCell(_, _) | PathStep::ArrayCell(_, _)))
}

/// Adds or removes a row/column on the closest enclosing `Matrix` or `AlignedArray`.
pub(crate) fn mutate_enclosing_matrix(
    ast: &mut MathNode,
    cursor: &mut VisualCursor,
    op: MatrixEditOp,
) -> bool {
    let Some(pos) = cursor
        .row_path
        .iter()
        .rposition(|s| matches!(s, PathStep::MatrixCell(_, _) | PathStep::ArrayCell(_, _)))
    else {
        return false;
    };

    let matrix_path = cursor.row_path[..pos].to_vec();
    let Some(target) = node_at_path_mut(ast, &matrix_path) else {
        return false;
    };

    let changed = match target {
        MathNode::Matrix { rows, kind } => {
            if let MatrixEditOp::SetKind(next) = op {
                let changed = *kind != next;
                *kind = next;
                changed
            } else {
                apply_table_op(rows, None, op)
            }
        }
        MathNode::AlignedArray { alignments, rows } => apply_table_op(rows, Some(alignments), op),
        _ => false,
    };

    if changed {
        normalize_cursor(ast, cursor);
    }
    changed
}

fn apply_table_op(
    rows: &mut Vec<Vec<MathNode>>,
    mut alignments: Option<&mut Vec<ColumnAlign>>,
    op: MatrixEditOp,
) -> bool {
    let col_count = rows.first().map_or(1, Vec::len).max(1);
    match op {
        MatrixEditOp::SetKind(_) => false,
        MatrixEditOp::AddRow => {
            rows.push((0..col_count).map(|_| MathNode::Row(Vec::new())).collect());
            true
        }
        MatrixEditOp::RemoveRow => {
            if rows.len() > 1 {
                rows.pop();
                true
            } else {
                false
            }
        }
        MatrixEditOp::AddCol => {
            for row in rows.iter_mut() {
                row.push(MathNode::Row(Vec::new()));
            }
            if let Some(ref mut aligns) = alignments {
                aligns.push(ColumnAlign::Center);
            }
            true
        }
        MatrixEditOp::RemoveCol => {
            if col_count > 1 {
                for row in rows.iter_mut() {
                    if row.len() > 1 {
                        row.pop();
                    }
                }
                if let Some(ref mut aligns) = alignments
                    && aligns.len() > 1
                {
                    aligns.pop();
                }
                true
            } else {
                false
            }
        }
    }
}

/// Slash uses the selected expression, or captures the full preceding operand (stripping
/// redundant outer parentheses like `(x+1)/2` -> `\frac{x+1}{2}`).
pub(crate) fn insert_fraction(
    ast: &mut MathNode,
    cursor: &mut VisualCursor,
    selection: Option<&VisualRange>,
) {
    normalize_ast_preserving_cursor(ast, cursor);
    let selected = selection.and_then(|range| {
        let node = range.contents(ast)?;
        range.remove(ast, cursor);
        Some(node)
    });
    let items = ensure_row_mut_at_path(ast, &cursor.row_path);
    let end = cursor.index.min(items.len());
    let (insert_at, numerator_items) = if let Some(node) = selected {
        (end, strip_redundant_outer_parens(flatten_clone(&node)))
    } else {
        let start = operand_start(&items[..end]);
        let operand: Vec<_> = items.drain(start..end).collect();
        (start, strip_redundant_outer_parens(operand))
    };
    let numerator = MathNode::Row(numerator_items);
    let slot = if is_empty_node(&numerator) {
        PathStep::FracNum
    } else {
        PathStep::FracDen
    };
    items.insert(
        insert_at,
        MathNode::Fraction {
            numerator: Box::new(numerator),
            denominator: Box::new(MathNode::Row(Vec::new())),
            show_bar: true,
        },
    );
    cursor.row_path.push(PathStep::RowChild(insert_at));
    cursor.row_path.push(slot);
    cursor.index = 0;
}

/// Inserts a superscript (`^`) or subscript (`_`), capturing the full preceding operand
/// (multi-digit numbers like `10^3`, delimited groups like `(x+1)^2`, functions, or selection).
/// When placed right after a `Nary` (`\int`, `\sum`, `\prod`), enters its lower/upper limit directly.
pub(crate) fn insert_script(
    ast: &mut MathNode,
    cursor: &mut VisualCursor,
    is_sup: bool,
    selection: Option<&VisualRange>,
) {
    normalize_ast_preserving_cursor(ast, cursor);
    let selected = selection.and_then(|range| {
        let node = range.contents(ast)?;
        range.remove(ast, cursor);
        Some(flatten_clone(&node))
    });

    let items = ensure_row_mut_at_path(ast, &cursor.row_path);
    let end = cursor.index.min(items.len());

    // Special case: `^` or `_` immediately after a Nary (`\int`, `\sum`, `\prod`) edits its limit directly!
    if selected.is_none()
        && end > 0
        && let Some(MathNode::Nary { lower, upper, .. }) = items.get_mut(end - 1)
    {
        let (step, len) = if is_sup {
            let slot = upper.get_or_insert_with(|| Box::new(MathNode::Row(Vec::new())));
            (PathStep::NaryUpper, row_len(slot))
        } else {
            let slot = lower.get_or_insert_with(|| Box::new(MathNode::Row(Vec::new())));
            (PathStep::NaryLower, row_len(slot))
        };
        cursor.row_path.push(PathStep::RowChild(end - 1));
        cursor.row_path.push(step);
        cursor.index = len;
        return;
    }

    // Special case: adding missing sub/sup to an existing preceding `Script` node.
    if selected.is_none()
        && end > 0
        && let Some(MathNode::Script {
            subscript,
            superscript,
            ..
        }) = items.get_mut(end - 1)
    {
        let (step, len) = if is_sup {
            let slot = superscript.get_or_insert_with(|| Box::new(MathNode::Row(Vec::new())));
            (PathStep::ScriptSup, row_len(slot))
        } else {
            let slot = subscript.get_or_insert_with(|| Box::new(MathNode::Row(Vec::new())));
            (PathStep::ScriptSub, row_len(slot))
        };
        cursor.row_path.push(PathStep::RowChild(end - 1));
        cursor.row_path.push(step);
        cursor.index = len;
        return;
    }

    let (insert_at, base_items) = if let Some(nodes) = selected {
        (end, nodes)
    } else {
        let start = operand_start(&items[..end]);
        let operand: Vec<_> = items.drain(start..end).collect();
        (start, operand)
    };

    let base_node = if base_items.len() == 1 && is_limit_operator_node(&base_items[0]) {
        base_items[0].clone()
    } else {
        MathNode::Row(base_items)
    };

    let (sub, sup, step) = if is_sup {
        (
            None,
            Some(Box::new(MathNode::Row(Vec::new()))),
            PathStep::ScriptSup,
        )
    } else {
        (
            Some(Box::new(MathNode::Row(Vec::new()))),
            None,
            PathStep::ScriptSub,
        )
    };

    items.insert(
        insert_at,
        MathNode::Script {
            base: Box::new(base_node),
            subscript: sub,
            superscript: sup,
        },
    );
    cursor.row_path.push(PathStep::RowChild(insert_at));
    cursor.row_path.push(step);
    cursor.index = 0;
}

/// Inserts a stretchy delimiter pair (`\left( \right)`, `\left[ \right]`, `\left| \right|`, etc.),
/// wrapping any active selection or placing the caret inside if no selection is active.
pub(crate) fn insert_delimiter(
    ast: &mut MathNode,
    cursor: &mut VisualCursor,
    left: DelimiterKind,
    right: DelimiterKind,
    selection: Option<&VisualRange>,
) {
    normalize_ast_preserving_cursor(ast, cursor);
    let selected = selection.and_then(|range| {
        let node = range.contents(ast)?;
        range.remove(ast, cursor);
        Some(flatten_clone(&node))
    });
    let items = ensure_row_mut_at_path(ast, &cursor.row_path);
    let insert_at = cursor.index.min(items.len());
    let wrapped = selected.is_some();
    let body = MathNode::Row(selected.unwrap_or_default());

    items.insert(
        insert_at,
        MathNode::Delimiter {
            left,
            right,
            body: Box::new(body),
        },
    );
    if wrapped {
        cursor.index = insert_at + 1;
    } else {
        cursor.row_path.push(PathStep::RowChild(insert_at));
        cursor.row_path.push(PathStep::DelimBody);
        cursor.index = 0;
    }
}

fn strip_redundant_outer_parens(mut operand: Vec<MathNode>) -> Vec<MathNode> {
    if operand.len() == 1
        && let MathNode::Delimiter {
            left: DelimiterKind::ParenOpen,
            right: DelimiterKind::ParenClose,
            body,
        } = &operand[0]
    {
        return flatten_clone(body);
    }
    if operand.len() >= 2
        && matches!(operand.first(), Some(MathNode::Operator(op)) if op == "(")
        && matches!(operand.last(), Some(MathNode::Operator(op)) if op == ")")
        && outer_parens_wrap_entire_slice(&operand)
    {
        operand.pop();
        operand.remove(0);
    }
    operand
}

fn outer_parens_wrap_entire_slice(items: &[MathNode]) -> bool {
    let mut depth = 0usize;
    for (idx, node) in items.iter().enumerate() {
        if let MathNode::Operator(op) = node {
            match op.as_str() {
                "(" => depth += 1,
                ")" => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 && idx + 1 < items.len() {
                        return false;
                    }
                }
                _ => {}
            }
        }
    }
    depth == 0
}

fn operand_start(prefix: &[MathNode]) -> usize {
    let end = prefix.len();
    match prefix.last() {
        Some(MathNode::Number(_)) => prefix
            .iter()
            .rposition(|node| {
                !matches!(node, MathNode::Number(_))
                    && !matches!(node, MathNode::Identifier(value) if value == ".")
            })
            .map_or(0, |index| index + 1),
        Some(MathNode::Operator(op)) if matches!(op.as_str(), ")" | "]") => {
            let mut expected = Vec::new();
            for (index, node) in prefix.iter().enumerate().rev() {
                if let MathNode::Operator(symbol) = node {
                    match symbol.as_str() {
                        ")" => expected.push("("),
                        "]" => expected.push("["),
                        "(" | "[" => {
                            if expected.pop() != Some(symbol.as_str()) {
                                break;
                            }
                            if expected.is_empty() {
                                // Also include an immediately preceding upright function name (e.g. `\sin(x)`).
                                if index > 0 && is_math_function_node(&prefix[index - 1]) {
                                    return index - 1;
                                }
                                return index;
                            }
                        }
                        _ => {}
                    }
                }
            }
            end
        }
        Some(MathNode::Delimiter { .. } | MathNode::Identifier(_)) => {
            // Capture upright function application like `\sin x` or `\cos(x)`.
            if end >= 2 && is_math_function_node(&prefix[end - 2]) {
                end - 2
            } else {
                end - 1
            }
        }
        None | Some(MathNode::Operator(_)) => end,
        Some(_) => end - 1,
    }
}

fn is_math_function_node(node: &MathNode) -> bool {
    matches!(
        node,
        MathNode::Text {
            content,
            style: TextStyle::Normal
        } if matches!(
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
                | "max"
                | "min"
                | "det"
        )
    )
}

/// Builds clickable localized structural breadcrumbs from the root down to `cursor`.
#[must_use]
#[allow(dead_code)]
pub(crate) fn cursor_breadcrumbs_for(
    ast: &MathNode,
    cursor: &VisualCursor,
    locale: crate::i18n::Locale,
) -> Vec<BreadcrumbItem> {
    let b = &crate::i18n::tr_for(locale).breadcrumbs;
    let mut items = vec![BreadcrumbItem {
        label: b.root.as_str(),
        target_cursor: VisualCursor {
            row_path: Vec::new(),
            index: row_len(ast),
        },
        is_current: false,
    }];

    let mut cur: &MathNode = ast;
    let mut prefix: Vec<PathStep> = Vec::new();

    for &step in &cursor.row_path {
        let Some(next) = step_child(cur, step) else {
            break;
        };
        let parent_prefix = prefix.clone();
        prefix.push(step);

        match step {
            PathStep::RowChild(idx) => {
                let container_label = match next {
                    MathNode::Fraction { .. } => Some(b.fraction.as_str()),
                    MathNode::Radical { .. } => Some(b.radical.as_str()),
                    MathNode::Nary { operator, .. } => {
                        if matches!(
                            operator,
                            NaryOperator::Integral
                                | NaryOperator::DoubleIntegral
                                | NaryOperator::TripleIntegral
                                | NaryOperator::ContourIntegral
                                | NaryOperator::SurfaceIntegral
                        ) {
                            Some(b.integral.as_str())
                        } else {
                            Some(b.big_operator.as_str())
                        }
                    }
                    MathNode::Matrix { .. } | MathNode::AlignedArray { .. } => {
                        Some(b.matrix.as_str())
                    }
                    MathNode::Enclosure { .. } => Some(b.enclosure.as_str()),
                    MathNode::Colored { .. } => Some(b.colored.as_str()),
                    MathNode::LabeledArrow { .. } => Some(b.labeled_arrow.as_str()),
                    MathNode::BevelledFraction { .. } => Some(b.fraction.as_str()),
                    _ => None,
                };
                if let Some(label) = container_label {
                    items.push(BreadcrumbItem {
                        label,
                        target_cursor: VisualCursor {
                            row_path: parent_prefix,
                            index: idx,
                        },
                        is_current: false,
                    });
                }
            }
            slot_step => {
                let label = match slot_step {
                    PathStep::FracNum | PathStep::BevelNum => b.numerator.as_str(),
                    PathStep::FracDen | PathStep::BevelDen => b.denominator.as_str(),
                    PathStep::RadIndex => b.radical_index.as_str(),
                    PathStep::RadBody
                    | PathStep::NaryBody
                    | PathStep::AccentBase
                    | PathStep::EnclosureBody
                    | PathStep::StackedBase
                    | PathStep::ColorBody
                    | PathStep::ScriptBase
                    | PathStep::EnclosureLabel
                    | PathStep::StackedAnn
                    | PathStep::TextContent => b.body.as_str(),
                    PathStep::ArrowAbove => b.above.as_str(),
                    PathStep::ArrowBelow => b.below.as_str(),
                    PathStep::ScriptSub => b.subscript.as_str(),
                    PathStep::ScriptSup => b.superscript.as_str(),
                    PathStep::NaryLower => b.lower_limit.as_str(),
                    PathStep::NaryUpper => b.upper_limit.as_str(),
                    PathStep::MatrixCell(_, _) | PathStep::ArrayCell(_, _) => b.row.as_str(),
                    PathStep::DelimBody => b.delimiter.as_str(),
                    PathStep::RowChild(_) => unreachable!(),
                };
                items.push(BreadcrumbItem {
                    label,
                    target_cursor: VisualCursor {
                        row_path: prefix.clone(),
                        index: slot_len(next, &prefix),
                    },
                    is_current: false,
                });
            }
        }

        cur = next;
    }

    if let Some(last) = items.last_mut() {
        last.is_current = true;
    }
    items
}

/// Builds clickable Vietnamese structural breadcrumbs from the root down to `cursor`.
#[must_use]
#[allow(dead_code)]
pub(crate) fn cursor_breadcrumbs(ast: &MathNode, cursor: &VisualCursor) -> Vec<BreadcrumbItem> {
    cursor_breadcrumbs_for(ast, cursor, crate::i18n::Locale::Vi)
}

/// Selects the logical math token at `cursor` (for double-click selection):
/// contiguous digits/decimal numbers, contiguous ASCII variable letters, or a single compound/symbol.
#[must_use]
pub(crate) fn select_token_at_cursor(
    ast: &MathNode,
    cursor: &VisualCursor,
) -> Option<(VisualCursor, VisualCursor)> {
    let slot = node_at_path(ast, &cursor.row_path)?;
    let len = row_len(slot);
    if len == 0 {
        return None;
    }
    let idx = if cursor.index < len {
        cursor.index
    } else {
        len - 1
    };

    let (start, end) = if let MathNode::Row(items) = slot {
        if is_number_part(&items[idx]) {
            let mut s = idx;
            while s > 0 && is_number_part(&items[s - 1]) {
                s -= 1;
            }
            let mut e = idx + 1;
            while e < items.len() && is_number_part(&items[e]) {
                e += 1;
            }
            (s, e)
        } else if is_ascii_letter_ident(&items[idx]) {
            let mut s = idx;
            while s > 0 && is_ascii_letter_ident(&items[s - 1]) {
                s -= 1;
            }
            let mut e = idx + 1;
            while e < items.len() && is_ascii_letter_ident(&items[e]) {
                e += 1;
            }
            (s, e)
        } else {
            (idx, idx + 1)
        }
    } else {
        (0, 1)
    };

    Some((
        VisualCursor {
            row_path: cursor.row_path.clone(),
            index: start,
        },
        VisualCursor {
            row_path: cursor.row_path.clone(),
            index: end,
        },
    ))
}

/// Selects the entire active slot at `cursor` (for triple-click selection),
/// falling back to the root equation if the current slot is empty.
#[must_use]
pub(crate) fn select_slot_at_cursor(
    ast: &MathNode,
    cursor: &VisualCursor,
) -> Option<(VisualCursor, VisualCursor)> {
    if let Some(slot) = node_at_path(ast, &cursor.row_path) {
        let len = slot_len(slot, &cursor.row_path);
        if len > 0 {
            return Some((
                VisualCursor {
                    row_path: cursor.row_path.clone(),
                    index: 0,
                },
                VisualCursor {
                    row_path: cursor.row_path.clone(),
                    index: len,
                },
            ));
        }
    }
    let root_len = row_len(ast);
    (root_len > 0).then(|| {
        (
            VisualCursor {
                row_path: Vec::new(),
                index: 0,
            },
            VisualCursor {
                row_path: Vec::new(),
                index: root_len,
            },
        )
    })
}

fn is_number_part(node: &MathNode) -> bool {
    matches!(node, MathNode::Number(_)) || matches!(node, MathNode::Identifier(text) if text == ".")
}

fn is_ascii_letter_ident(node: &MathNode) -> bool {
    matches!(node, MathNode::Identifier(text) if !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphabetic()))
}

fn is_empty_node(node: &MathNode) -> bool {
    if is_bb_placeholder(node) {
        return true;
    }
    match node {
        MathNode::Row(items) => items.is_empty(),
        MathNode::Text { content, .. } | MathNode::Chemistry(content) => content.is_empty(),
        _ => false,
    }
}

fn row_len(node: &MathNode) -> usize {
    match node {
        MathNode::Row(items) => items.len(),
        _ => 1,
    }
}

fn ensure_row_mut_at_path<'a>(ast: &'a mut MathNode, path: &[PathStep]) -> &'a mut Vec<MathNode> {
    let valid_path = if node_at_path(ast, path).is_some() {
        path
    } else {
        &[]
    };
    let target = if valid_path.is_empty() {
        ast
    } else {
        match node_at_path_mut(ast, valid_path) {
            Some(node) => node,
            None => unreachable!("valid_path checked via node_at_path"),
        }
    };
    if !matches!(target, MathNode::Row(_)) {
        let prev = std::mem::replace(target, MathNode::Row(Vec::new()));
        *target = MathNode::Row(vec![prev]);
    }
    match target {
        MathNode::Row(items) => items,
        _ => unreachable!("target normalized to MathNode::Row above"),
    }
}

pub(crate) fn node_at_path<'a>(ast: &'a MathNode, path: &[PathStep]) -> Option<&'a MathNode> {
    let mut cur = ast;
    for step in path {
        cur = step_child(cur, *step)?;
    }
    Some(cur)
}

pub(crate) fn node_at_path_mut<'a>(
    ast: &'a mut MathNode,
    path: &[PathStep],
) -> Option<&'a mut MathNode> {
    let mut cur = ast;
    for step in path {
        cur = match (*step, cur) {
            (PathStep::RowChild(idx), MathNode::Row(items)) => items.get_mut(idx)?,
            (PathStep::FracNum, MathNode::Fraction { numerator, .. }) => numerator,
            (PathStep::FracDen, MathNode::Fraction { denominator, .. }) => denominator,
            (
                PathStep::RadIndex,
                MathNode::Radical {
                    index: Some(deg), ..
                },
            ) => deg,
            (PathStep::RadBody, MathNode::Radical { radicand, .. }) => radicand,
            (PathStep::ScriptBase, MathNode::Script { base, .. })
            | (PathStep::AccentBase, MathNode::Accent { base, .. })
            | (PathStep::StackedBase, MathNode::Stacked { base, .. }) => base,
            (
                PathStep::ScriptSub,
                MathNode::Script {
                    subscript: Some(s), ..
                },
            ) => s,
            (
                PathStep::ScriptSup,
                MathNode::Script {
                    superscript: Some(p),
                    ..
                },
            ) => p,
            (PathStep::NaryLower, MathNode::Nary { lower: Some(l), .. }) => l,
            (PathStep::NaryUpper, MathNode::Nary { upper: Some(u), .. }) => u,
            (PathStep::NaryBody, MathNode::Nary { body, .. })
            | (PathStep::DelimBody, MathNode::Delimiter { body, .. })
            | (PathStep::EnclosureBody, MathNode::Enclosure { body, .. }) => body,
            (PathStep::MatrixCell(r, c), MathNode::Matrix { rows, .. })
            | (PathStep::ArrayCell(r, c), MathNode::AlignedArray { rows, .. }) => {
                rows.get_mut(r)?.get_mut(c)?
            }
            (
                PathStep::EnclosureLabel,
                MathNode::Enclosure {
                    label: Some(lbl), ..
                },
            ) => lbl,
            (PathStep::StackedAnn, MathNode::Stacked { annotation, .. }) => annotation,
            (PathStep::ColorBody, MathNode::Colored { body, .. }) => body,
            (PathStep::ArrowAbove, MathNode::LabeledArrow { above, .. }) => above,
            (
                PathStep::ArrowBelow,
                MathNode::LabeledArrow {
                    below: Some(low), ..
                },
            ) => low,
            (PathStep::BevelNum, MathNode::BevelledFraction { numerator, .. }) => numerator,
            (PathStep::BevelDen, MathNode::BevelledFraction { denominator, .. }) => denominator,
            (PathStep::TextContent, node) if is_editable_text_node(node) => node,
            _ => return None,
        };
    }
    Some(cur)
}

#[cfg(test)]
mod tests {
    use openmath_domain::{DelimiterKind, EnclosureKind, MatrixKind, NaryOperator, StackPosition};

    use super::*;

    fn id(text: &str) -> MathNode {
        MathNode::Identifier(text.into())
    }

    fn num(text: &str) -> MathNode {
        MathNode::Number(text.into())
    }

    fn op(text: &str) -> MathNode {
        MathNode::Operator(text.into())
    }

    fn has_nested_row(node: &MathNode) -> bool {
        match node {
            MathNode::Row(items) => items
                .iter()
                .any(|item| matches!(item, MathNode::Row(_)) || has_nested_row(item)),
            MathNode::Fraction {
                numerator,
                denominator,
                ..
            } => has_nested_row(numerator) || has_nested_row(denominator),
            MathNode::Radical { index, radicand } => {
                index.as_deref().is_some_and(has_nested_row) || has_nested_row(radicand)
            }
            MathNode::Script {
                base,
                subscript,
                superscript,
            } => {
                has_nested_row(base)
                    || subscript.as_deref().is_some_and(has_nested_row)
                    || superscript.as_deref().is_some_and(has_nested_row)
            }
            MathNode::Nary {
                lower, upper, body, ..
            } => {
                lower.as_deref().is_some_and(has_nested_row)
                    || upper.as_deref().is_some_and(has_nested_row)
                    || has_nested_row(body)
            }
            MathNode::Matrix { rows, .. } | MathNode::AlignedArray { rows, .. } => {
                rows.iter().flatten().any(has_nested_row)
            }
            MathNode::Delimiter { body, .. } | MathNode::Accent { base: body, .. } => {
                has_nested_row(body)
            }
            MathNode::Enclosure { body, label, .. } => {
                has_nested_row(body) || label.as_deref().is_some_and(has_nested_row)
            }
            MathNode::Stacked {
                base, annotation, ..
            } => has_nested_row(base) || has_nested_row(annotation),
            MathNode::Colored { body, .. } => has_nested_row(body),
            MathNode::LabeledArrow { above, below, .. } => {
                has_nested_row(above) || below.as_deref().is_some_and(has_nested_row)
            }
            MathNode::BevelledFraction {
                numerator,
                denominator,
            } => has_nested_row(numerator) || has_nested_row(denominator),
            _ => false,
        }
    }

    #[test]
    fn types_fraction_and_superscript_live_on_ast() {
        let mut ast = MathNode::Row(Vec::new());
        let mut cursor = VisualCursor::default();

        insert_char(&mut ast, &mut cursor, 'a');
        insert_char(&mut ast, &mut cursor, '/');
        insert_char(&mut ast, &mut cursor, 'b');
        insert_char(&mut ast, &mut cursor, '^');
        insert_char(&mut ast, &mut cursor, '2');

        assert_eq!(
            cursor.row_path,
            vec![
                PathStep::RowChild(0),
                PathStep::FracDen,
                PathStep::RowChild(0),
                PathStep::ScriptSup
            ]
        );
        assert!(matches!(ast, MathNode::Row(ref items) if items.len() == 1));
    }

    #[test]
    fn filling_fraction_in_middle_keeps_following_terms_in_place() {
        let mut ast = MathNode::Row(Vec::new());
        let mut cursor = VisualCursor::default();
        for ch in "a+b".chars() {
            insert_char(&mut ast, &mut cursor, ch);
        }
        cursor.index = 2;
        insert_char(&mut ast, &mut cursor, '/');
        assert_eq!(cursor.row_path.last(), Some(&PathStep::FracNum));
        insert_char(&mut ast, &mut cursor, '1');
        assert!(tab_step(&ast, &mut cursor, true));
        assert_eq!(cursor.row_path.last(), Some(&PathStep::FracDen));
        insert_char(&mut ast, &mut cursor, '2');
        assert!(tab_step(&ast, &mut cursor, true));
        assert_eq!(
            cursor,
            VisualCursor {
                row_path: vec![],
                index: 3
            }
        );
        assert!(!tab_step(&ast, &mut cursor, true));
        assert!(tab_step(&ast, &mut cursor, false));
        assert_eq!(cursor.row_path.last(), Some(&PathStep::FracDen));
    }

    #[test]
    fn slash_captures_number_and_strips_outer_parens_without_preceding_sum() {
        // Number operand `12.5`
        let mut ast = MathNode::Row(Vec::new());
        let mut cursor = VisualCursor::default();
        for ch in "x+12.5/2".chars() {
            insert_char(&mut ast, &mut cursor, ch);
        }
        assert_eq!(cursor.row_path, [PathStep::RowChild(2), PathStep::FracDen]);
        assert_eq!(
            node_at_path(&ast, &[PathStep::RowChild(2), PathStep::FracNum]),
            Some(&MathNode::Row(vec![num("1"), num("2"), id("."), num("5")]))
        );

        // Parenthesized group `(x+1)/2` strips redundant outer parens into numerator `x+1`.
        let mut ast = MathNode::Row(Vec::new());
        let mut cursor = VisualCursor::default();
        for ch in "(x+1)/2".chars() {
            insert_char(&mut ast, &mut cursor, ch);
        }
        assert_eq!(cursor.row_path, [PathStep::RowChild(0), PathStep::FracDen]);
        assert_eq!(
            node_at_path(&ast, &[PathStep::RowChild(0), PathStep::FracNum]),
            Some(&MathNode::Row(vec![id("x"), op("+"), num("1")]))
        );
        assert_eq!(
            node_at_path(&ast, &[PathStep::RowChild(0), PathStep::FracDen]),
            Some(&MathNode::Row(vec![num("2")]))
        );
    }

    #[test]
    fn script_captures_multi_digit_number_and_delimited_group_and_nary_limits() {
        // `10^3` captures full `10` as base.
        let mut ast = MathNode::Row(Vec::new());
        let mut cursor = VisualCursor::default();
        for ch in "10^3".chars() {
            insert_char(&mut ast, &mut cursor, ch);
        }
        assert_eq!(
            node_at_path(&ast, &[PathStep::RowChild(0), PathStep::ScriptBase]),
            Some(&MathNode::Row(vec![num("1"), num("0")]))
        );
        assert_eq!(
            node_at_path(&ast, &[PathStep::RowChild(0), PathStep::ScriptSup]),
            Some(&MathNode::Row(vec![num("3")]))
        );

        // `(x+1)^2` keeps delimited `(x+1)` as base.
        let mut ast = MathNode::Row(Vec::new());
        let mut cursor = VisualCursor::default();
        for ch in "(x+1)^2".chars() {
            insert_char(&mut ast, &mut cursor, ch);
        }
        assert_eq!(
            node_at_path(&ast, &[PathStep::RowChild(0), PathStep::ScriptBase]),
            Some(&MathNode::Row(vec![MathNode::Delimiter {
                left: DelimiterKind::ParenOpen,
                right: DelimiterKind::ParenClose,
                body: Box::new(MathNode::Row(vec![id("x"), op("+"), num("1")])),
            }]))
        );

        // `\int` + `_` enters `NaryLower` instead of wrapping Script around Nary!
        let mut ast = MathNode::Row(vec![MathNode::Nary {
            operator: NaryOperator::Integral,
            lower: None,
            upper: None,
            body: Box::new(MathNode::Row(Vec::new())),
        }]);
        let mut cursor = VisualCursor {
            row_path: Vec::new(),
            index: 1,
        };
        insert_char(&mut ast, &mut cursor, '_');
        assert_eq!(
            cursor.row_path,
            vec![PathStep::RowChild(0), PathStep::NaryLower]
        );
        insert_char(&mut ast, &mut cursor, '0');
        assert_eq!(
            node_at_path(&ast, &[PathStep::RowChild(0), PathStep::NaryLower]),
            Some(&MathNode::Row(vec![num("0")]))
        );
    }

    #[test]
    fn normalized_nested_slots_never_skip_before_or_after_radical_in_fraction() {
        // Test BOTH bare AST and normalized AST for `\frac{\sqrt{x}}{2}`.
        let bare = MathNode::Row(vec![MathNode::Fraction {
            numerator: Box::new(MathNode::Radical {
                index: None,
                radicand: Box::new(id("x")),
            }),
            denominator: Box::new(num("2")),
            show_bar: true,
        }]);

        let mut normalized = bare.clone();
        normalize_editable_ast(&mut normalized);
        assert!(!has_nested_row(&normalized));

        // Walk normalized `\frac{\sqrt{x}}{2}` right from start to end, then left back to start.
        let mut cursor = VisualCursor::default();
        let expected_forward = [
            (vec![PathStep::RowChild(0), PathStep::FracNum], 0),
            (
                vec![
                    PathStep::RowChild(0),
                    PathStep::FracNum,
                    PathStep::RowChild(0),
                    PathStep::RadBody,
                ],
                0,
            ),
            (
                vec![
                    PathStep::RowChild(0),
                    PathStep::FracNum,
                    PathStep::RowChild(0),
                    PathStep::RadBody,
                ],
                1,
            ),
            (vec![PathStep::RowChild(0), PathStep::FracNum], 1),
            (vec![PathStep::RowChild(0), PathStep::FracDen], 0),
            (vec![PathStep::RowChild(0), PathStep::FracDen], 1),
            (vec![], 1),
        ];
        for (path, index) in &expected_forward {
            move_horizontal(&normalized, &mut cursor, 1);
            assert_eq!(&cursor.row_path, path);
            assert_eq!(cursor.index, *index);
        }
        for (path, index) in expected_forward[..expected_forward.len() - 1].iter().rev() {
            move_horizontal(&normalized, &mut cursor, -1);
            assert_eq!(&cursor.row_path, path);
            assert_eq!(cursor.index, *index);
        }
        move_horizontal(&normalized, &mut cursor, -1);
        assert_eq!(cursor, VisualCursor::default());

        // Bare un-normalized AST must ALSO visit before/after `\sqrt{x}` in `FracNum`.
        let mut bare_cursor = VisualCursor::default();
        move_horizontal(&bare, &mut bare_cursor, 1);
        assert_eq!(
            bare_cursor,
            VisualCursor {
                row_path: vec![PathStep::RowChild(0), PathStep::FracNum],
                index: 0,
            }
        );
        move_horizontal(&bare, &mut bare_cursor, 1);
        assert_eq!(
            bare_cursor,
            VisualCursor {
                row_path: vec![PathStep::RowChild(0), PathStep::FracNum, PathStep::RadBody],
                index: 0,
            }
        );
        move_horizontal(&bare, &mut bare_cursor, 1);
        move_horizontal(&bare, &mut bare_cursor, 1);
        assert_eq!(
            bare_cursor,
            VisualCursor {
                row_path: vec![PathStep::RowChild(0), PathStep::FracNum],
                index: 1,
            }
        );
    }

    #[test]
    fn tab_visits_every_deeply_nested_slot_including_nary_body_fraction_radical() {
        let mut ast = MathNode::Row(vec![MathNode::Nary {
            operator: NaryOperator::Integral,
            lower: Some(Box::new(num("0"))),
            upper: Some(Box::new(id("∞"))),
            body: Box::new(MathNode::Fraction {
                numerator: Box::new(MathNode::Radical {
                    index: None,
                    radicand: Box::new(id("x")),
                }),
                denominator: Box::new(num("2")),
                show_bar: true,
            }),
        }]);
        normalize_editable_ast(&mut ast);

        let mut cursor = VisualCursor::default();
        let mut visited_last_steps = Vec::new();
        while tab_step(&ast, &mut cursor, true) {
            if let Some(last) = cursor.row_path.last().copied() {
                visited_last_steps.push(last);
            }
        }
        assert_eq!(
            visited_last_steps,
            vec![
                PathStep::NaryLower,
                PathStep::NaryUpper,
                PathStep::NaryBody,
                PathStep::FracNum,
                PathStep::RadBody,
                PathStep::FracDen,
            ]
        );
        assert_eq!(
            cursor,
            VisualCursor {
                row_path: vec![],
                index: 1,
            }
        );
    }

    #[test]
    fn space_performs_smart_exit_and_never_inserts_thin_space_garbage() {
        // `a/b +1` using Space to exit denominator.
        let mut ast = MathNode::Row(Vec::new());
        let mut cursor = VisualCursor::default();
        for ch in "a/b +1".chars() {
            insert_char(&mut ast, &mut cursor, ch);
        }
        assert_eq!(cursor.row_path, Vec::<PathStep>::new());
        assert_eq!(cursor.index, 3); // [Fraction(a, b), '+', '1']
        assert_eq!(
            ast,
            MathNode::Row(vec![
                MathNode::Fraction {
                    numerator: Box::new(MathNode::Row(vec![id("a")])),
                    denominator: Box::new(MathNode::Row(vec![id("b")])),
                    show_bar: true,
                },
                op("+"),
                num("1"),
            ])
        );

        // Inside empty-denominator fraction numerator: Space jumps to denominator!
        let mut ast = MathNode::Row(vec![MathNode::Fraction {
            numerator: Box::new(MathNode::Row(vec![id("x")])),
            denominator: Box::new(MathNode::Row(Vec::new())),
            show_bar: true,
        }]);
        let mut cursor = VisualCursor {
            row_path: vec![PathStep::RowChild(0), PathStep::FracNum],
            index: 1,
        };
        insert_char(&mut ast, &mut cursor, ' ');
        assert_eq!(
            cursor,
            VisualCursor {
                row_path: vec![PathStep::RowChild(0), PathStep::FracDen],
                index: 0,
            }
        );
    }

    #[test]
    fn navigates_slots_with_tab_and_vertical_arrows_across_all_structures() {
        // Fraction
        let ast = MathNode::Row(vec![MathNode::Fraction {
            numerator: Box::new(MathNode::Row(vec![id("x")])),
            denominator: Box::new(MathNode::Row(vec![num("2")])),
            show_bar: true,
        }]);
        let mut cursor = VisualCursor {
            row_path: vec![PathStep::RowChild(0), PathStep::FracNum],
            index: 1,
        };
        move_vertical(&ast, &mut cursor, 1);
        assert_eq!(cursor.row_path.last(), Some(&PathStep::FracDen));
        move_vertical(&ast, &mut cursor, -1);
        assert_eq!(cursor.row_path.last(), Some(&PathStep::FracNum));

        // Nary: upper <-> body <-> lower
        let nary = MathNode::Row(vec![MathNode::Nary {
            operator: NaryOperator::Sum,
            lower: Some(Box::new(MathNode::Row(vec![id("i")]))),
            upper: Some(Box::new(MathNode::Row(vec![id("n")]))),
            body: Box::new(MathNode::Row(vec![id("x")])),
        }]);
        let mut nc = VisualCursor {
            row_path: vec![PathStep::RowChild(0), PathStep::NaryUpper],
            index: 0,
        };
        move_vertical(&nary, &mut nc, 1);
        assert_eq!(nc.row_path.last(), Some(&PathStep::NaryBody));
        move_vertical(&nary, &mut nc, 1);
        assert_eq!(nc.row_path.last(), Some(&PathStep::NaryLower));
        move_vertical(&nary, &mut nc, -1);
        assert_eq!(nc.row_path.last(), Some(&PathStep::NaryBody));
        move_vertical(&nary, &mut nc, -1);
        assert_eq!(nc.row_path.last(), Some(&PathStep::NaryUpper));

        // Radical: index <-> radicand
        let rad = MathNode::Row(vec![MathNode::Radical {
            index: Some(Box::new(MathNode::Row(vec![num("3")]))),
            radicand: Box::new(MathNode::Row(vec![id("x")])),
        }]);
        let mut rc = VisualCursor {
            row_path: vec![PathStep::RowChild(0), PathStep::RadIndex],
            index: 0,
        };
        move_vertical(&rad, &mut rc, 1);
        assert_eq!(rc.row_path.last(), Some(&PathStep::RadBody));
        move_vertical(&rad, &mut rc, -1);
        assert_eq!(rc.row_path.last(), Some(&PathStep::RadIndex));

        // Stacked Over/Under
        let stacked = MathNode::Row(vec![MathNode::Stacked {
            base: Box::new(MathNode::Row(vec![op("=")])),
            annotation: Box::new(MathNode::Row(vec![id("d")])),
            position: StackPosition::Over,
        }]);
        let mut sc = VisualCursor {
            row_path: vec![PathStep::RowChild(0), PathStep::StackedBase],
            index: 0,
        };
        move_vertical(&stacked, &mut sc, -1);
        assert_eq!(sc.row_path.last(), Some(&PathStep::StackedAnn));
        move_vertical(&stacked, &mut sc, 1);
        assert_eq!(sc.row_path.last(), Some(&PathStep::StackedBase));

        // Enclosure Overbrace
        let enc = MathNode::Row(vec![MathNode::Enclosure {
            kind: EnclosureKind::Overbrace,
            body: Box::new(MathNode::Row(vec![id("x")])),
            label: Some(Box::new(MathNode::Row(vec![id("n")]))),
        }]);
        let mut ec = VisualCursor {
            row_path: vec![PathStep::RowChild(0), PathStep::EnclosureBody],
            index: 0,
        };
        move_vertical(&enc, &mut ec, -1);
        assert_eq!(ec.row_path.last(), Some(&PathStep::EnclosureLabel));
        move_vertical(&enc, &mut ec, 1);
        assert_eq!(ec.row_path.last(), Some(&PathStep::EnclosureBody));
    }

    #[test]
    fn horizontal_arrows_cross_both_fraction_slots_without_wrapping() {
        let fraction = MathNode::Fraction {
            numerator: Box::new(id("a")),
            denominator: Box::new(id("b")),
            show_bar: true,
        };
        let ast = MathNode::Row(vec![id("x"), fraction]);
        let numerator = [PathStep::RowChild(1), PathStep::FracNum];
        let denominator = [PathStep::RowChild(1), PathStep::FracDen];
        let mut cursor = VisualCursor::default();
        for (direction, path, index) in [
            (-1, [].as_slice(), 0),
            (1, [].as_slice(), 1),
            (1, numerator.as_slice(), 0),
            (1, numerator.as_slice(), 1),
            (1, denominator.as_slice(), 0),
            (1, denominator.as_slice(), 1),
            (1, [].as_slice(), 2),
            (1, [].as_slice(), 2),
            (-1, denominator.as_slice(), 1),
            (-1, denominator.as_slice(), 0),
            (-1, numerator.as_slice(), 1),
            (-1, numerator.as_slice(), 0),
            (-1, [].as_slice(), 1),
        ] {
            move_horizontal(&ast, &mut cursor, direction);
            assert_eq!(cursor.row_path, path);
            assert_eq!(cursor.index, index);
        }
    }

    #[test]
    fn vertical_arrow_leaves_nested_script_for_enclosing_matrix_if_needed() {
        let script = MathNode::Script {
            base: Box::new(id("x")),
            subscript: None,
            superscript: Some(Box::new(num("2"))),
        };
        let ast = MathNode::Row(vec![MathNode::Matrix {
            kind: MatrixKind::Brackets,
            rows: vec![vec![MathNode::Row(vec![script])], vec![id("y")]],
        }]);
        let mut cursor = VisualCursor {
            row_path: vec![
                PathStep::RowChild(0),
                PathStep::MatrixCell(0, 0),
                PathStep::RowChild(0),
                PathStep::ScriptSup,
            ],
            index: 1,
        };
        move_vertical(&ast, &mut cursor, 1);
        assert_eq!(cursor.row_path.last(), Some(&PathStep::ScriptBase));
        move_vertical(&ast, &mut cursor, 1);
        assert_eq!(
            cursor.row_path,
            [PathStep::RowChild(0), PathStep::MatrixCell(1, 0)]
        );
        assert_eq!(cursor.index, 1);
        move_vertical(&ast, &mut cursor, 1);
        assert_eq!(cursor.row_path.last(), Some(&PathStep::MatrixCell(1, 0)));
    }

    #[test]
    fn two_step_safe_backspace_and_delete_selects_compound_before_deleting()
    -> Result<(), &'static str> {
        let mut ast = MathNode::Row(vec![
            id("a"),
            MathNode::Fraction {
                numerator: Box::new(MathNode::Row(vec![id("x")])),
                denominator: Box::new(MathNode::Row(vec![id("y")])),
                show_bar: true,
            },
        ]);
        let mut cursor = VisualCursor {
            row_path: vec![],
            index: 2,
        };

        // Step 1: Backspace right after Fraction selects it instead of deleting.
        let outcome = safe_backspace(&mut ast, &mut cursor, None);
        let BackspaceOutcome::Select(anchor, head) = outcome else {
            return Err("expected Step 1 selection for compound");
        };
        assert_eq!(anchor.index, 1);
        assert_eq!(head.index, 2);
        assert_eq!(row_len(&ast), 2);

        // Step 2: Backspace while selected deletes the Fraction cleanly.
        let range = VisualRange::between(&ast, &anchor, &head).ok_or("missing range")?;
        let second = safe_backspace(&mut ast, &mut cursor, Some(&range));
        assert_eq!(second, BackspaceOutcome::Mutated);
        assert_eq!(ast, MathNode::Row(vec![id("a")]));
        assert_eq!(cursor.index, 1);

        // Forward Delete immediately before a Radical also uses 2-step selection.
        let mut ast2 = MathNode::Row(vec![MathNode::Radical {
            index: None,
            radicand: Box::new(MathNode::Row(vec![id("x")])),
        }]);
        let mut cur2 = VisualCursor::default();
        let del_step1 = safe_delete_forward(&mut ast2, &mut cur2, None);
        assert!(matches!(del_step1, BackspaceOutcome::Select(_, _)));
        assert_eq!(row_len(&ast2), 1);
        Ok(())
    }

    #[test]
    fn clean_unwrap_handles_empty_num_double_script_nested_radical_and_cube_root() {
        // 1. `\frac{}{2}` at start of FracNum unwraps cleanly to `2` (never stuck!).
        let mut ast = MathNode::Row(vec![MathNode::Fraction {
            numerator: Box::new(MathNode::Row(Vec::new())),
            denominator: Box::new(MathNode::Row(vec![num("2")])),
            show_bar: true,
        }]);
        let mut cursor = VisualCursor {
            row_path: vec![PathStep::RowChild(0), PathStep::FracNum],
            index: 0,
        };
        assert_eq!(
            safe_backspace(&mut ast, &mut cursor, None),
            BackspaceOutcome::Mutated
        );
        assert_eq!(ast, MathNode::Row(vec![num("2")]));
        assert!(!has_nested_row(&ast));

        // 2. `x_i^{}` at start of empty ScriptSup drops only superscript, preserving `x_i`.
        let mut ast = MathNode::Row(vec![MathNode::Script {
            base: Box::new(MathNode::Row(vec![id("x")])),
            subscript: Some(Box::new(MathNode::Row(vec![id("i")]))),
            superscript: Some(Box::new(MathNode::Row(Vec::new()))),
        }]);
        let mut cursor = VisualCursor {
            row_path: vec![PathStep::RowChild(0), PathStep::ScriptSup],
            index: 0,
        };
        assert_eq!(
            safe_backspace(&mut ast, &mut cursor, None),
            BackspaceOutcome::Mutated
        );
        assert_eq!(
            ast,
            MathNode::Row(vec![MathNode::Script {
                base: Box::new(MathNode::Row(vec![id("x")])),
                subscript: Some(Box::new(MathNode::Row(vec![id("i")]))),
                superscript: None,
            }])
        );

        // 3. `\frac{\sqrt{x}}{2}` (even bare!) unwraps `\sqrt{x}` to `x` inside `FracNum`.
        let mut ast = MathNode::Row(vec![MathNode::Fraction {
            numerator: Box::new(MathNode::Radical {
                index: None,
                radicand: Box::new(id("x")),
            }),
            denominator: Box::new(num("2")),
            show_bar: true,
        }]);
        let mut cursor = VisualCursor {
            row_path: vec![PathStep::RowChild(0), PathStep::FracNum, PathStep::RadBody],
            index: 0,
        };
        assert_eq!(
            safe_backspace(&mut ast, &mut cursor, None),
            BackspaceOutcome::Mutated
        );
        assert_eq!(
            node_at_path(&ast, &[PathStep::RowChild(0), PathStep::FracNum]),
            Some(&MathNode::Row(vec![id("x")]))
        );
        assert!(!has_nested_row(&ast));

        // 4. `\sqrt[3]{x}` at start of RadBody moves into RadIndex instead of losing `3`!
        let mut ast = MathNode::Row(vec![MathNode::Radical {
            index: Some(Box::new(MathNode::Row(vec![num("3")]))),
            radicand: Box::new(MathNode::Row(vec![id("x")])),
        }]);
        let mut cursor = VisualCursor {
            row_path: vec![PathStep::RowChild(0), PathStep::RadBody],
            index: 0,
        };
        assert_eq!(
            safe_backspace(&mut ast, &mut cursor, None),
            BackspaceOutcome::Mutated
        );
        assert_eq!(
            cursor,
            VisualCursor {
                row_path: vec![PathStep::RowChild(0), PathStep::RadIndex],
                index: 1,
            }
        );
        // Deleting `3`, then pressing Backspace at empty RadIndex drops index cleanly keeping `x`.
        assert_eq!(
            safe_backspace(&mut ast, &mut cursor, None),
            BackspaceOutcome::Mutated
        );
        assert_eq!(
            safe_backspace(&mut ast, &mut cursor, None),
            BackspaceOutcome::Mutated
        );
        assert_eq!(
            ast,
            MathNode::Row(vec![MathNode::Radical {
                index: None,
                radicand: Box::new(MathNode::Row(vec![id("x")])),
            }])
        );

        // 5. `\frac{a+b}{}` unwraps and flattens into parent row with NO nested `Row`.
        let mut ast = MathNode::Row(vec![MathNode::Fraction {
            numerator: Box::new(MathNode::Row(vec![id("a"), op("+"), id("b")])),
            denominator: Box::new(MathNode::Row(Vec::new())),
            show_bar: true,
        }]);
        let mut cursor = VisualCursor {
            row_path: vec![PathStep::RowChild(0), PathStep::FracDen],
            index: 0,
        };
        assert_eq!(
            safe_backspace(&mut ast, &mut cursor, None),
            BackspaceOutcome::Mutated
        );
        assert_eq!(ast, MathNode::Row(vec![id("a"), op("+"), id("b")]));
        assert_eq!(cursor.index, 3);
        assert!(!has_nested_row(&ast));
    }

    #[test]
    fn selection_wrapping_wraps_nodes_for_slash_script_and_delimiters() -> Result<(), &'static str>
    {
        let mut ast = MathNode::Row(vec![id("x"), op("+"), num("1")]);
        let anchor = VisualCursor {
            row_path: vec![],
            index: 0,
        };
        let mut cursor = VisualCursor {
            row_path: vec![],
            index: 3,
        };
        let range = VisualRange::between(&ast, &anchor, &cursor).ok_or("missing range")?;

        // Wrap selection with `^`
        let _ = insert_char_live(&mut ast, &mut cursor, '^', Some(&range));
        assert_eq!(
            node_at_path(&ast, &[PathStep::RowChild(0), PathStep::ScriptBase]),
            Some(&MathNode::Row(vec![id("x"), op("+"), num("1")]))
        );
        assert_eq!(cursor.row_path.last(), Some(&PathStep::ScriptSup));

        // Wrap selection with `(`
        let mut ast2 = MathNode::Row(vec![id("a"), op("+"), id("b")]);
        let mut cur2 = VisualCursor {
            row_path: vec![],
            index: 3,
        };
        let range2 = VisualRange::between(&ast2, &anchor, &cur2).ok_or("missing range")?;
        let _ = insert_char_live(&mut ast2, &mut cur2, '(', Some(&range2));
        assert_eq!(
            ast2,
            MathNode::Row(vec![MathNode::Delimiter {
                left: DelimiterKind::ParenOpen,
                right: DelimiterKind::ParenClose,
                body: Box::new(MathNode::Row(vec![id("a"), op("+"), id("b")])),
            }])
        );
        assert_eq!(cur2.index, 1);
        Ok(())
    }

    #[test]
    fn autocorrect_ligatures_and_keywords_revert_on_single_backspace() -> Result<(), &'static str> {
        // Keyword `alpha` -> `α`, reverted cleanly via AutoCorrectUndo
        let mut ast = MathNode::Row(Vec::new());
        let mut cursor = VisualCursor::default();
        let mut history = VisualHistory::default();
        for ch in "alpha".chars() {
            if let Some(ac) = insert_char_live(&mut ast, &mut cursor, ch, None) {
                history.record_autocorrect(ac);
            }
        }
        assert_eq!(ast, MathNode::Row(vec![id("α")]));
        let reverted = history
            .take_autocorrect_if_at(&cursor)
            .ok_or("missing autocorrect undo")?;
        assert_eq!(
            reverted.ast,
            MathNode::Row(vec![id("a"), id("l"), id("p"), id("h"), id("a")])
        );

        // Operator ligatures `<=`, `!=`, `->`, `~=` and `...`
        let mut ast2 = MathNode::Row(Vec::new());
        let mut cur2 = VisualCursor::default();
        for ch in "x<=5".chars() {
            let _ = insert_char_live(&mut ast2, &mut cur2, ch, None);
        }
        assert_eq!(ast2, MathNode::Row(vec![id("x"), op("≤"), num("5")]));

        let mut ast3 = MathNode::Row(Vec::new());
        let mut cur3 = VisualCursor::default();
        for ch in "sin".chars() {
            let _ = insert_char_live(&mut ast3, &mut cur3, ch, None);
        }
        assert_eq!(
            ast3,
            MathNode::Row(vec![MathNode::Text {
                content: "sin".to_string(),
                style: TextStyle::Normal,
            }])
        );

        // `sqrt` converts directly into Radical with cursor inside `RadBody`.
        let mut ast4 = MathNode::Row(Vec::new());
        let mut cur4 = VisualCursor::default();
        for ch in "sqrtx".chars() {
            let _ = insert_char_live(&mut ast4, &mut cur4, ch, None);
        }
        assert_eq!(
            ast4,
            MathNode::Row(vec![MathNode::Radical {
                index: None,
                radicand: Box::new(MathNode::Row(vec![id("x")])),
            }])
        );
        Ok(())
    }

    #[test]
    fn visual_history_undo_and_redo_preserve_exact_ast_and_cursor() -> Result<(), &'static str> {
        let mut history = VisualHistory::default();
        let s0 = VisualSnapshot {
            ast: MathNode::Row(vec![id("a")]),
            cursor: VisualCursor {
                row_path: vec![],
                index: 1,
            },
            anchor: None,
        };
        let s1 = VisualSnapshot {
            ast: MathNode::Row(vec![id("a"), op("+"), id("b")]),
            cursor: VisualCursor {
                row_path: vec![],
                index: 3,
            },
            anchor: None,
        };
        history.push(s0.clone());
        let undone = history.undo(s1.clone()).ok_or("expected undo snapshot")?;
        assert_eq!(undone, s0);
        let redone = history.redo(undone).ok_or("expected redo snapshot")?;
        assert_eq!(redone, s1);
        Ok(())
    }

    #[test]
    fn matrix_enter_inserts_row_below_and_places_cursor_in_col_zero() {
        let mut ast = MathNode::Row(vec![MathNode::Matrix {
            kind: MatrixKind::Brackets,
            rows: vec![vec![id("a"), id("b")], vec![id("c"), id("d")]],
        }]);
        let mut cursor = VisualCursor {
            row_path: vec![PathStep::RowChild(0), PathStep::MatrixCell(0, 1)],
            index: 1,
        };
        assert!(insert_matrix_row_below(&mut ast, &mut cursor));
        assert_eq!(
            cursor,
            VisualCursor {
                row_path: vec![PathStep::RowChild(0), PathStep::MatrixCell(1, 0)],
                index: 0,
            }
        );
        if let MathNode::Row(items) = &ast
            && let MathNode::Matrix { rows, .. } = &items[0]
        {
            assert_eq!(rows.len(), 3);
            assert_eq!(rows[1].len(), 2);
            assert_eq!(rows[2][0], MathNode::Row(vec![id("c")]));
        } else {
            panic!("expected matrix");
        }
    }

    #[test]
    fn breadcrumbs_report_vietnamese_structure_labels_and_targets() {
        let mut ast = MathNode::Row(vec![MathNode::Nary {
            operator: NaryOperator::Integral,
            lower: Some(Box::new(num("0"))),
            upper: Some(Box::new(id("∞"))),
            body: Box::new(MathNode::Fraction {
                numerator: Box::new(MathNode::Radical {
                    index: Some(Box::new(num("3"))),
                    radicand: Box::new(id("x")),
                }),
                denominator: Box::new(num("2")),
                show_bar: true,
            }),
        }]);
        normalize_editable_ast(&mut ast);

        let cursor = VisualCursor {
            row_path: vec![
                PathStep::RowChild(0),
                PathStep::NaryBody,
                PathStep::RowChild(0),
                PathStep::FracNum,
                PathStep::RowChild(0),
                PathStep::RadIndex,
            ],
            index: 0,
        };
        let crumbs = cursor_breadcrumbs(&ast, &cursor);
        let labels: Vec<&str> = crumbs.iter().map(|c| c.label).collect();
        assert_eq!(
            labels,
            vec![
                "Công thức",
                "Tích phân",
                "Biểu thức",
                "Phân số",
                "Tử số",
                "Căn thức",
                "Bậc căn",
            ]
        );
        assert!(crumbs.last().is_some_and(|c| c.is_current));
        assert!(crumbs[..crumbs.len() - 1].iter().all(|c| !c.is_current));

        let en_crumbs = cursor_breadcrumbs_for(&ast, &cursor, crate::i18n::Locale::En);
        let en_labels: Vec<&str> = en_crumbs.iter().map(|c| c.label).collect();
        assert_eq!(
            en_labels,
            vec![
                "Equation",
                "Integral",
                "Body",
                "Fraction",
                "Numerator",
                "Radical",
                "Radical index",
            ]
        );
    }

    #[test]
    fn home_end_and_double_triple_click_selection_helpers_work() -> Result<(), &'static str> {
        let ast = MathNode::Row(vec![
            MathNode::Fraction {
                numerator: Box::new(MathNode::Row(vec![num("1"), num("2"), op("+"), id("x")])),
                denominator: Box::new(MathNode::Row(vec![num("3")])),
                show_bar: true,
            },
            op("+"),
            num("5"),
        ]);
        let mut cursor = VisualCursor {
            row_path: vec![PathStep::RowChild(0), PathStep::FracNum],
            index: 1,
        };

        // Double-click inside `12` selects both digits `0..2`.
        let (tok_a, tok_b) = select_token_at_cursor(&ast, &cursor).ok_or("no token")?;
        assert_eq!(tok_a.index, 0);
        assert_eq!(tok_b.index, 2);

        // Triple-click selects whole numerator `0..4`.
        let (slot_a, slot_b) = select_slot_at_cursor(&ast, &cursor).ok_or("no slot")?;
        assert_eq!(slot_a.index, 0);
        assert_eq!(slot_b.index, 4);

        // First Home jumps to start of slot; second Home jumps to start of root equation.
        move_home_end(&ast, &mut cursor, false, false);
        assert_eq!(cursor.row_path.last(), Some(&PathStep::FracNum));
        assert_eq!(cursor.index, 0);
        move_home_end(&ast, &mut cursor, false, false);
        assert_eq!(cursor.row_path, Vec::<PathStep>::new());
        assert_eq!(cursor.index, 0);

        // End with to_root=true jumps to end of root equation.
        move_home_end(&ast, &mut cursor, true, true);
        assert_eq!(cursor.row_path, Vec::<PathStep>::new());
        assert_eq!(cursor.index, 3);
        Ok(())
    }

    #[test]
    fn mutates_enclosing_matrix_rows_and_cols() {
        let mut ast = MathNode::Row(vec![MathNode::Matrix {
            kind: MatrixKind::Parentheses,
            rows: vec![vec![id("a"), id("b")], vec![id("c"), id("d")]],
        }]);
        let mut cursor = VisualCursor {
            row_path: vec![PathStep::RowChild(0), PathStep::MatrixCell(0, 0)],
            index: 0,
        };

        assert!(is_inside_matrix(&cursor));
        assert!(mutate_enclosing_matrix(
            &mut ast,
            &mut cursor,
            MatrixEditOp::AddRow
        ));
        assert!(mutate_enclosing_matrix(
            &mut ast,
            &mut cursor,
            MatrixEditOp::AddCol
        ));
        assert!(mutate_enclosing_matrix(
            &mut ast,
            &mut cursor,
            MatrixEditOp::SetKind(MatrixKind::Brackets)
        ));
        assert_eq!(
            cursor.row_path,
            vec![PathStep::RowChild(0), PathStep::MatrixCell(0, 0)]
        );
        if let MathNode::Row(items) = &ast
            && let MathNode::Matrix { rows, kind } = &items[0]
        {
            assert_eq!(*kind, MatrixKind::Brackets);
            assert_eq!(rows.len(), 3);
            assert_eq!(rows[0].len(), 3);
        } else {
            panic!("expected matrix");
        }
    }

    #[test]
    fn backspace_removes_item_and_unwraps_empty_fraction() {
        let mut ast = MathNode::Row(Vec::new());
        let mut cursor = VisualCursor::default();
        insert_char(&mut ast, &mut cursor, 'x');
        insert_char(&mut ast, &mut cursor, '/');
        backspace_at_cursor(&mut ast, &mut cursor);

        assert_eq!(cursor.row_path, Vec::<PathStep>::new());
        assert_eq!(cursor.index, 1);
        assert_eq!(ast, MathNode::Row(vec![id("x")]));
    }

    #[test]
    fn blocks_raw_syntax_breaking_characters_from_ast() {
        let mut ast = MathNode::Row(Vec::new());
        let mut cursor = VisualCursor::default();
        for ch in ['\\', '%', '$', '#', '}'] {
            let _ = insert_char_live(&mut ast, &mut cursor, ch, None);
        }
        assert_eq!(ast, MathNode::Row(Vec::new()));
    }

    #[test]
    fn enter_splits_single_line_and_existing_aligned_array_rows() {
        // 1. Single-line `a+b=c` with cursor after `+` (index 2) splits into 2-row AlignedArray.
        let mut ast = MathNode::Row(vec![id("a"), op("+"), id("b"), op("="), id("c")]);
        let mut cursor = VisualCursor {
            row_path: vec![],
            index: 2,
        };
        split_equation_line(&mut ast, &mut cursor, None);
        assert_eq!(
            cursor,
            VisualCursor {
                row_path: vec![PathStep::RowChild(0), PathStep::ArrayCell(1, 0)],
                index: 0,
            }
        );
        assert_eq!(
            ast,
            MathNode::Row(vec![MathNode::AlignedArray {
                alignments: vec![ColumnAlign::Left],
                rows: vec![
                    vec![MathNode::Row(vec![id("a"), op("+")])],
                    vec![MathNode::Row(vec![id("b"), op("="), id("c")])],
                ],
            }])
        );

        // 2. Move cursor after `b` on row 1 and press Enter -> splits row 1 into rows 1 and 2.
        cursor.index = 1;
        split_equation_line(&mut ast, &mut cursor, None);
        assert_eq!(
            cursor,
            VisualCursor {
                row_path: vec![PathStep::RowChild(0), PathStep::ArrayCell(2, 0)],
                index: 0,
            }
        );
        assert_eq!(
            ast,
            MathNode::Row(vec![MathNode::AlignedArray {
                alignments: vec![ColumnAlign::Left],
                rows: vec![
                    vec![MathNode::Row(vec![id("a"), op("+")])],
                    vec![MathNode::Row(vec![id("b")])],
                    vec![MathNode::Row(vec![op("="), id("c")])],
                ],
            }])
        );
    }

    #[test]
    fn backspace_at_aligned_array_row_start_merges_and_unwraps_to_row() {
        let mut ast = MathNode::Row(vec![MathNode::AlignedArray {
            alignments: vec![ColumnAlign::Left],
            rows: vec![
                vec![MathNode::Row(vec![id("a"), op("+")])],
                vec![MathNode::Row(vec![id("b")])],
                vec![MathNode::Row(vec![id("c")])],
            ],
        }]);
        let mut cursor = VisualCursor {
            row_path: vec![PathStep::RowChild(0), PathStep::ArrayCell(2, 0)],
            index: 0,
        };

        // Backspace at start of row 2 merges row 2 onto row 1; 2 rows remain.
        assert_eq!(
            safe_backspace(&mut ast, &mut cursor, None),
            BackspaceOutcome::Mutated
        );
        assert_eq!(
            cursor,
            VisualCursor {
                row_path: vec![PathStep::RowChild(0), PathStep::ArrayCell(1, 0)],
                index: 1,
            }
        );
        assert_eq!(
            ast,
            MathNode::Row(vec![MathNode::AlignedArray {
                alignments: vec![ColumnAlign::Left],
                rows: vec![
                    vec![MathNode::Row(vec![id("a"), op("+")])],
                    vec![MathNode::Row(vec![id("b"), id("c")])],
                ],
            }])
        );

        // Move to start of row 1 and press Backspace -> merges onto row 0 and unwraps back to plain Row!
        cursor.index = 0;
        assert_eq!(
            safe_backspace(&mut ast, &mut cursor, None),
            BackspaceOutcome::Mutated
        );
        assert_eq!(
            cursor,
            VisualCursor {
                row_path: vec![],
                index: 2,
            }
        );
        assert_eq!(ast, MathNode::Row(vec![id("a"), op("+"), id("b"), id("c")]));
        assert!(!has_nested_row(&ast));
    }

    #[test]
    fn vertical_arrows_and_tab_navigate_aligned_array_lines_with_clamping() {
        let ast = MathNode::Row(vec![MathNode::AlignedArray {
            alignments: vec![ColumnAlign::Left],
            rows: vec![
                vec![MathNode::Row(vec![
                    id("a"),
                    op("+"),
                    id("b"),
                    op("+"),
                    id("c"),
                ])],
                vec![MathNode::Row(vec![id("x")])],
                vec![MathNode::Row(vec![id("y"), op("="), num("1")])],
            ],
        }]);
        let mut cursor = VisualCursor {
            row_path: vec![PathStep::RowChild(0), PathStep::ArrayCell(0, 0)],
            index: 4,
        };

        // Down from row 0 (index 4) to row 1 (len 1) clamps cursor to index 1.
        move_vertical(&ast, &mut cursor, 1);
        assert_eq!(
            cursor,
            VisualCursor {
                row_path: vec![PathStep::RowChild(0), PathStep::ArrayCell(1, 0)],
                index: 1,
            }
        );
        // Down to row 2 keeps index 1.
        move_vertical(&ast, &mut cursor, 1);
        assert_eq!(
            cursor,
            VisualCursor {
                row_path: vec![PathStep::RowChild(0), PathStep::ArrayCell(2, 0)],
                index: 1,
            }
        );
        // Up back to row 1, then row 0.
        move_vertical(&ast, &mut cursor, -1);
        assert_eq!(cursor.row_path.last(), Some(&PathStep::ArrayCell(1, 0)));
        move_vertical(&ast, &mut cursor, -1);
        assert_eq!(cursor.row_path.last(), Some(&PathStep::ArrayCell(0, 0)));

        // Tab steps smoothly through all rows of AlignedArray.
        assert!(tab_step(&ast, &mut cursor, true));
        assert_eq!(cursor.row_path.last(), Some(&PathStep::ArrayCell(1, 0)));
        assert!(tab_step(&ast, &mut cursor, true));
        assert_eq!(cursor.row_path.last(), Some(&PathStep::ArrayCell(2, 0)));
    }

    #[test]
    fn all_math_constructs_support_slot_entry_typing_and_navigation() {
        // 1. Accent (`\vec{}`) -> auto-enter AccentBase, type `v`, Right exits.
        let mut ast = MathNode::Row(Vec::new());
        let mut cur = VisualCursor::default();
        insert_node_at_cursor(
            &mut ast,
            &mut cur,
            MathNode::Accent {
                symbol: "\u{20D7}".into(),
                base: Box::new(MathNode::Row(Vec::new())),
            },
        );
        assert_eq!(
            cur.row_path,
            vec![PathStep::RowChild(0), PathStep::AccentBase]
        );
        insert_char(&mut ast, &mut cur, 'v');
        assert_eq!(
            node_at_path(&ast, &[PathStep::RowChild(0), PathStep::AccentBase]),
            Some(&MathNode::Row(vec![id("v")]))
        );
        move_horizontal(&ast, &mut cur, 1);
        assert_eq!(
            cur,
            VisualCursor {
                row_path: vec![],
                index: 1
            }
        );

        // 2. Enclosure (`\overbrace{}^{}`) -> auto-enter body, Tab/Up enters label, Down returns.
        let mut ast = MathNode::Row(Vec::new());
        let mut cur = VisualCursor::default();
        insert_node_at_cursor(
            &mut ast,
            &mut cur,
            MathNode::Enclosure {
                kind: EnclosureKind::Overbrace,
                body: Box::new(MathNode::Row(Vec::new())),
                label: Some(Box::new(MathNode::Row(Vec::new()))),
            },
        );
        assert_eq!(
            cur.row_path,
            vec![PathStep::RowChild(0), PathStep::EnclosureBody]
        );
        insert_char(&mut ast, &mut cur, 'x');
        assert!(tab_step(&ast, &mut cur, true));
        assert_eq!(
            cur.row_path,
            vec![PathStep::RowChild(0), PathStep::EnclosureLabel]
        );
        insert_char(&mut ast, &mut cur, 'n');
        move_vertical(&ast, &mut cur, 1);
        assert_eq!(
            cur.row_path,
            vec![PathStep::RowChild(0), PathStep::EnclosureBody]
        );

        // 3. Stacked (`\overset{}{}`) -> auto-enter base, Tab/Up enters annotation, Down returns.
        let mut ast = MathNode::Row(Vec::new());
        let mut cur = VisualCursor::default();
        insert_node_at_cursor(
            &mut ast,
            &mut cur,
            MathNode::Stacked {
                base: Box::new(MathNode::Row(Vec::new())),
                annotation: Box::new(MathNode::Row(Vec::new())),
                position: StackPosition::Over,
            },
        );
        assert_eq!(
            cur.row_path,
            vec![PathStep::RowChild(0), PathStep::StackedBase]
        );
        insert_char(&mut ast, &mut cur, '=');
        move_vertical(&ast, &mut cur, -1);
        assert_eq!(
            cur.row_path,
            vec![PathStep::RowChild(0), PathStep::StackedAnn]
        );
        insert_char(&mut ast, &mut cur, 'd');
        move_vertical(&ast, &mut cur, 1);
        assert_eq!(
            cur.row_path,
            vec![PathStep::RowChild(0), PathStep::StackedBase]
        );

        // 4. Text (`\text{}` & `\mathbf{}`) -> auto-enter TextContent, type with spaces, Backspace, exit.
        let mut ast = MathNode::Row(Vec::new());
        let mut cur = VisualCursor::default();
        apply_text_style(&mut ast, &mut cur, None, "\\text");
        assert_eq!(
            cur.row_path,
            vec![PathStep::RowChild(0), PathStep::TextContent]
        );
        for ch in "với x".chars() {
            let _ = insert_char_live(&mut ast, &mut cur, ch, None);
        }
        assert_eq!(
            ast,
            MathNode::Row(vec![MathNode::Text {
                content: "với x".into(),
                style: TextStyle::Normal,
            }])
        );
        assert_eq!(
            safe_backspace(&mut ast, &mut cur, None),
            BackspaceOutcome::Mutated
        );
        assert_eq!(
            ast,
            MathNode::Row(vec![MathNode::Text {
                content: "với ".into(),
                style: TextStyle::Normal,
            }])
        );
        move_horizontal(&ast, &mut cur, 1);
        assert_eq!(
            cur,
            VisualCursor {
                row_path: vec![],
                index: 1
            }
        );

        // 4b. `\mathbb{}` placeholder -> auto-enter TextContent, type `r` -> `ℝ` and exit!
        let mut ast = MathNode::Row(Vec::new());
        let mut cur = VisualCursor::default();
        insert_node_at_cursor(
            &mut ast,
            &mut cur,
            MathNode::Identifier("\\mathbb{}".into()),
        );
        assert_eq!(
            cur.row_path,
            vec![PathStep::RowChild(0), PathStep::TextContent]
        );
        let _ = insert_char_live(&mut ast, &mut cur, 'r', None);
        assert_eq!(ast, MathNode::Row(vec![MathNode::Identifier("ℝ".into())]));
        assert_eq!(
            cur,
            VisualCursor {
                row_path: vec![],
                index: 1
            }
        );

        // 5. Radical with index (`\sqrt[]{}`) -> auto-enter RadIndex, Tab -> RadBody, Up -> RadIndex.
        let mut ast = MathNode::Row(Vec::new());
        let mut cur = VisualCursor::default();
        insert_node_at_cursor(
            &mut ast,
            &mut cur,
            MathNode::Radical {
                index: Some(Box::new(MathNode::Row(Vec::new()))),
                radicand: Box::new(MathNode::Row(Vec::new())),
            },
        );
        assert_eq!(
            cur.row_path,
            vec![PathStep::RowChild(0), PathStep::RadIndex]
        );
        insert_char(&mut ast, &mut cur, '3');
        assert!(tab_step(&ast, &mut cur, true));
        assert_eq!(cur.row_path, vec![PathStep::RowChild(0), PathStep::RadBody]);
        insert_char(&mut ast, &mut cur, 'x');
        move_vertical(&ast, &mut cur, -1);
        assert_eq!(
            cur.row_path,
            vec![PathStep::RowChild(0), PathStep::RadIndex]
        );

        // 6. Nary with trailing `dx` (`\int_{}^{} \, dx` multi-item insert) -> auto-enter NaryLower!
        let mut ast = MathNode::Row(Vec::new());
        let mut cur = VisualCursor::default();
        insert_node_at_cursor(
            &mut ast,
            &mut cur,
            MathNode::Row(vec![
                MathNode::Nary {
                    operator: NaryOperator::Integral,
                    lower: Some(Box::new(MathNode::Row(Vec::new()))),
                    upper: Some(Box::new(MathNode::Row(Vec::new()))),
                    body: Box::new(MathNode::Row(Vec::new())),
                },
                id("d"),
                id("x"),
            ]),
        );
        assert_eq!(
            cur.row_path,
            vec![PathStep::RowChild(0), PathStep::NaryLower]
        );
        insert_char(&mut ast, &mut cur, '0');
        assert!(tab_step(&ast, &mut cur, true));
        assert_eq!(
            cur.row_path,
            vec![PathStep::RowChild(0), PathStep::NaryUpper]
        );
        insert_char(&mut ast, &mut cur, '1');
        assert!(tab_step(&ast, &mut cur, true));
        assert_eq!(
            cur.row_path,
            vec![PathStep::RowChild(0), PathStep::NaryBody]
        );

        // 7. Delimiter (`\left( \right)`) -> auto-enter DelimBody, type `x`, Tab exits.
        let mut ast = MathNode::Row(Vec::new());
        let mut cur = VisualCursor::default();
        insert_node_at_cursor(
            &mut ast,
            &mut cur,
            MathNode::Delimiter {
                left: DelimiterKind::ParenOpen,
                right: DelimiterKind::ParenClose,
                body: Box::new(MathNode::Row(Vec::new())),
            },
        );
        assert_eq!(
            cur.row_path,
            vec![PathStep::RowChild(0), PathStep::DelimBody]
        );
        insert_char(&mut ast, &mut cur, 'x');
        assert!(tab_step(&ast, &mut cur, true));
        assert_eq!(
            cur,
            VisualCursor {
                row_path: vec![],
                index: 1
            }
        );

        // 8. Matrix -> auto-enter (0, 0), Tab -> (0, 1), is_inside_matrix_cell is true.
        let mut ast = MathNode::Row(Vec::new());
        let mut cur = VisualCursor::default();
        insert_node_at_cursor(
            &mut ast,
            &mut cur,
            MathNode::Matrix {
                kind: MatrixKind::Brackets,
                rows: vec![
                    vec![MathNode::Row(Vec::new()), MathNode::Row(Vec::new())],
                    vec![MathNode::Row(Vec::new()), MathNode::Row(Vec::new())],
                ],
            },
        );
        assert_eq!(
            cur.row_path,
            vec![PathStep::RowChild(0), PathStep::MatrixCell(0, 0)]
        );
        assert!(is_inside_matrix_cell(&cur));
        insert_char(&mut ast, &mut cur, '1');
        assert!(tab_step(&ast, &mut cur, true));
        assert_eq!(
            cur.row_path,
            vec![PathStep::RowChild(0), PathStep::MatrixCell(0, 1)]
        );
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn every_upgraded_ribbon_template_enters_empty_slot_and_accepts_typing() {
        let empty = || Box::new(MathNode::Row(Vec::new()));

        // Verify every upgraded Ribbon construct enters an empty editable slot and accepts typing.
        let cases: Vec<(&str, MathNode, Vec<PathStep>, char)> = vec![
            (
                r"\frac{}{}",
                MathNode::Fraction {
                    numerator: empty(),
                    denominator: empty(),
                    show_bar: true,
                },
                vec![PathStep::RowChild(0), PathStep::FracNum],
                'a',
            ),
            (
                r"\sqrt{}",
                MathNode::Radical {
                    index: None,
                    radicand: empty(),
                },
                vec![PathStep::RowChild(0), PathStep::RadBody],
                'x',
            ),
            (
                r"\sqrt[]{}",
                MathNode::Radical {
                    index: Some(empty()),
                    radicand: empty(),
                },
                vec![PathStep::RowChild(0), PathStep::RadIndex],
                '3',
            ),
            (
                r"{}^{}_{}",
                MathNode::Script {
                    base: empty(),
                    subscript: Some(empty()),
                    superscript: Some(empty()),
                },
                vec![PathStep::RowChild(0), PathStep::ScriptBase],
                'x',
            ),
            (
                r"\int_{}^{}",
                MathNode::Nary {
                    operator: NaryOperator::Integral,
                    lower: Some(empty()),
                    upper: Some(empty()),
                    body: empty(),
                },
                vec![PathStep::RowChild(0), PathStep::NaryLower],
                '0',
            ),
            (
                r"\iiint_{}^{}",
                MathNode::Nary {
                    operator: NaryOperator::TripleIntegral,
                    lower: Some(empty()),
                    upper: Some(empty()),
                    body: empty(),
                },
                vec![PathStep::RowChild(0), PathStep::NaryLower],
                'V',
            ),
            (
                r"\sum_{}^{}",
                MathNode::Nary {
                    operator: NaryOperator::Sum,
                    lower: Some(empty()),
                    upper: Some(empty()),
                    body: empty(),
                },
                vec![PathStep::RowChild(0), PathStep::NaryLower],
                'i',
            ),
            (
                r"\bigoplus_{}^{}",
                MathNode::Nary {
                    operator: NaryOperator::DirectSum,
                    lower: Some(empty()),
                    upper: Some(empty()),
                    body: empty(),
                },
                vec![PathStep::RowChild(0), PathStep::NaryLower],
                'k',
            ),
            (
                r"\lim_{}",
                MathNode::Script {
                    base: Box::new(MathNode::Text {
                        content: "lim".into(),
                        style: TextStyle::Normal,
                    }),
                    subscript: Some(empty()),
                    superscript: None,
                },
                vec![PathStep::RowChild(0), PathStep::ScriptSub],
                'x',
            ),
            (
                r"\sin\left(  \right)",
                MathNode::Row(vec![
                    MathNode::Text {
                        content: "sin".into(),
                        style: TextStyle::Normal,
                    },
                    MathNode::Delimiter {
                        left: DelimiterKind::ParenOpen,
                        right: DelimiterKind::ParenClose,
                        body: empty(),
                    },
                ]),
                vec![PathStep::RowChild(1), PathStep::DelimBody],
                'x',
            ),
            (
                r"\log_{}\left(  \right)",
                MathNode::Row(vec![
                    MathNode::Script {
                        base: Box::new(MathNode::Text {
                            content: "log".into(),
                            style: TextStyle::Normal,
                        }),
                        subscript: Some(empty()),
                        superscript: None,
                    },
                    MathNode::Delimiter {
                        left: DelimiterKind::ParenOpen,
                        right: DelimiterKind::ParenClose,
                        body: empty(),
                    },
                ]),
                vec![PathStep::RowChild(0), PathStep::ScriptSub],
                '2',
            ),
            (
                r"\vec{}",
                MathNode::Accent {
                    symbol: "\u{20D7}".into(),
                    base: empty(),
                },
                vec![PathStep::RowChild(0), PathStep::AccentBase],
                'v',
            ),
            (
                r"\boxed{}",
                MathNode::Enclosure {
                    kind: EnclosureKind::Boxed,
                    body: empty(),
                    label: None,
                },
                vec![PathStep::RowChild(0), PathStep::EnclosureBody],
                'x',
            ),
            (
                r"\overbrace{}^{}",
                MathNode::Enclosure {
                    kind: EnclosureKind::Overbrace,
                    body: empty(),
                    label: Some(empty()),
                },
                vec![PathStep::RowChild(0), PathStep::EnclosureBody],
                'a',
            ),
            (
                r"\overset{}{}",
                MathNode::Stacked {
                    base: empty(),
                    annotation: empty(),
                    position: StackPosition::Over,
                },
                vec![PathStep::RowChild(0), PathStep::StackedBase],
                '=',
            ),
            (
                r"\left.  \right|_{}",
                MathNode::Script {
                    base: Box::new(MathNode::Delimiter {
                        left: DelimiterKind::Empty,
                        right: DelimiterKind::Pipe,
                        body: empty(),
                    }),
                    subscript: Some(empty()),
                    superscript: None,
                },
                vec![
                    PathStep::RowChild(0),
                    PathStep::ScriptBase,
                    PathStep::RowChild(0),
                    PathStep::DelimBody,
                ],
                'f',
            ),
            (
                r"\left( \frac{}{} \right)",
                MathNode::Delimiter {
                    left: DelimiterKind::ParenOpen,
                    right: DelimiterKind::ParenClose,
                    body: Box::new(MathNode::Fraction {
                        numerator: empty(),
                        denominator: empty(),
                        show_bar: true,
                    }),
                },
                vec![
                    PathStep::RowChild(0),
                    PathStep::DelimBody,
                    PathStep::RowChild(0),
                    PathStep::FracNum,
                ],
                '1',
            ),
            (
                r"\text{}",
                MathNode::Text {
                    content: String::new(),
                    style: TextStyle::Normal,
                },
                vec![PathStep::RowChild(0), PathStep::TextContent],
                'a',
            ),
            (
                r"\mathbf{}",
                MathNode::Text {
                    content: String::new(),
                    style: TextStyle::Bold,
                },
                vec![PathStep::RowChild(0), PathStep::TextContent],
                'v',
            ),
            (
                r"\mathbb{}",
                MathNode::Identifier("\\mathbb{}".into()),
                vec![PathStep::RowChild(0), PathStep::TextContent],
                'R',
            ),
            (
                r"\ce{}",
                MathNode::Chemistry(String::new()),
                vec![PathStep::RowChild(0), PathStep::TextContent],
                'H',
            ),
            (
                r"{}^{\top}",
                MathNode::Script {
                    base: empty(),
                    subscript: None,
                    superscript: Some(Box::new(op("⊤"))),
                },
                vec![PathStep::RowChild(0), PathStep::ScriptBase],
                'A',
            ),
            (
                r"I_{}",
                MathNode::Script {
                    base: Box::new(id("I")),
                    subscript: Some(empty()),
                    superscript: None,
                },
                vec![PathStep::RowChild(0), PathStep::ScriptSub],
                'n',
            ),
            (
                r"\det\left(  \right)",
                MathNode::Row(vec![
                    MathNode::Text {
                        content: "det".into(),
                        style: TextStyle::Normal,
                    },
                    MathNode::Delimiter {
                        left: DelimiterKind::ParenOpen,
                        right: DelimiterKind::ParenClose,
                        body: empty(),
                    },
                ]),
                vec![PathStep::RowChild(1), PathStep::DelimBody],
                'A',
            ),
            (
                r"\begin{cases}  \\  \end{cases}",
                MathNode::Matrix {
                    kind: MatrixKind::Cases,
                    rows: vec![
                        vec![MathNode::Row(Vec::new())],
                        vec![MathNode::Row(Vec::new())],
                    ],
                },
                vec![PathStep::RowChild(0), PathStep::MatrixCell(0, 0)],
                'x',
            ),
            (
                r"\begin{cases}  &  \\  &  \end{cases}",
                MathNode::Matrix {
                    kind: MatrixKind::Cases,
                    rows: vec![
                        vec![MathNode::Row(Vec::new()), MathNode::Row(Vec::new())],
                        vec![MathNode::Row(Vec::new()), MathNode::Row(Vec::new())],
                    ],
                },
                vec![PathStep::RowChild(0), PathStep::MatrixCell(0, 0)],
                'x',
            ),
        ];

        for (label, node, expected_path, typed) in cases {
            let mut ast = MathNode::Row(Vec::new());
            let mut cursor = VisualCursor::default();
            insert_node_at_cursor(&mut ast, &mut cursor, node);
            assert_eq!(
                cursor.row_path, expected_path,
                "template {label} did not enter expected first empty slot"
            );
            assert_eq!(cursor.index, 0, "template {label} cursor index should be 0");
            assert!(
                node_at_path(&ast, &cursor.row_path).is_some_and(is_empty_node),
                "template {label} should land in an empty slot"
            );

            let _ = insert_char_live(&mut ast, &mut cursor, typed, None);
            if label == r"\mathbb{}" {
                assert_eq!(ast, MathNode::Row(vec![id("ℝ")]));
                assert_eq!(
                    cursor,
                    VisualCursor {
                        row_path: vec![],
                        index: 1
                    }
                );
            } else {
                assert_eq!(
                    cursor.index, 1,
                    "template {label} should advance cursor after typing '{typed}'"
                );
                assert!(
                    node_at_path(&ast, &cursor.row_path).is_some_and(|n| !is_empty_node(n)),
                    "template {label} slot should be non-empty after typing '{typed}'"
                );
            }
        }

        // Verify multi-slot Tab flow for `\log_{}\left(  \right)`: ScriptSub -> Tab -> DelimBody!
        let mut ast = MathNode::Row(Vec::new());
        let mut cursor = VisualCursor::default();
        insert_node_at_cursor(
            &mut ast,
            &mut cursor,
            MathNode::Row(vec![
                MathNode::Script {
                    base: Box::new(MathNode::Text {
                        content: "log".into(),
                        style: TextStyle::Normal,
                    }),
                    subscript: Some(empty()),
                    superscript: None,
                },
                MathNode::Delimiter {
                    left: DelimiterKind::ParenOpen,
                    right: DelimiterKind::ParenClose,
                    body: empty(),
                },
            ]),
        );
        assert_eq!(
            cursor.row_path,
            vec![PathStep::RowChild(0), PathStep::ScriptSub]
        );
        insert_char(&mut ast, &mut cursor, '2');
        assert!(tab_step(&ast, &mut cursor, true));
        assert_eq!(
            cursor.row_path,
            vec![PathStep::RowChild(1), PathStep::DelimBody]
        );
        insert_char(&mut ast, &mut cursor, 'x');
        assert!(tab_step(&ast, &mut cursor, true));
        assert_eq!(
            cursor,
            VisualCursor {
                row_path: vec![],
                index: 2
            }
        );

        // Verify `\ce{}` full editing lifecycle: insert -> type "H2O" -> backspace -> Tab exit.
        let mut ast = MathNode::Row(Vec::new());
        let mut cursor = VisualCursor::default();
        insert_node_at_cursor(&mut ast, &mut cursor, MathNode::Chemistry(String::new()));
        assert_eq!(
            cursor.row_path,
            vec![PathStep::RowChild(0), PathStep::TextContent]
        );
        for ch in "H2O".chars() {
            let _ = insert_char_live(&mut ast, &mut cursor, ch, None);
        }
        assert_eq!(ast, MathNode::Row(vec![MathNode::Chemistry("H2O".into())]));
        assert_eq!(
            safe_backspace(&mut ast, &mut cursor, None),
            BackspaceOutcome::Mutated
        );
        assert_eq!(ast, MathNode::Row(vec![MathNode::Chemistry("H2".into())]));
        assert!(tab_step(&ast, &mut cursor, true));
        assert_eq!(
            cursor,
            VisualCursor {
                row_path: vec![],
                index: 1
            }
        );

        // Verify `\begin{aligned}  &=  \\  &=  \end{aligned}` enters (0,0), Tab lands after `=` in (0,1).
        let mut ast = MathNode::Row(Vec::new());
        let mut cursor = VisualCursor::default();
        insert_node_at_cursor(
            &mut ast,
            &mut cursor,
            MathNode::Matrix {
                kind: MatrixKind::Plain,
                rows: vec![
                    vec![MathNode::Row(Vec::new()), op("=")],
                    vec![MathNode::Row(Vec::new()), op("=")],
                ],
            },
        );
        assert_eq!(
            cursor.row_path,
            vec![PathStep::RowChild(0), PathStep::MatrixCell(0, 0)]
        );
        insert_char(&mut ast, &mut cursor, 'x');
        assert!(tab_step(&ast, &mut cursor, true));
        assert_eq!(
            cursor,
            VisualCursor {
                row_path: vec![PathStep::RowChild(0), PathStep::MatrixCell(0, 1)],
                index: 1,
            }
        );
        insert_char(&mut ast, &mut cursor, '1');
        assert_eq!(
            node_at_path(&ast, &[PathStep::RowChild(0), PathStep::MatrixCell(0, 1)]),
            Some(&MathNode::Row(vec![op("="), num("1")]))
        );

        // Verify derivative `\frac{d}{d\left.  \right.}\left(  \right)` enters variable slot, Tab -> `()`.
        let mut ast = MathNode::Row(Vec::new());
        let mut cursor = VisualCursor::default();
        insert_node_at_cursor(
            &mut ast,
            &mut cursor,
            MathNode::Row(vec![
                MathNode::Fraction {
                    numerator: Box::new(id("d")),
                    denominator: Box::new(MathNode::Row(vec![
                        id("d"),
                        MathNode::Delimiter {
                            left: DelimiterKind::Empty,
                            right: DelimiterKind::Empty,
                            body: empty(),
                        },
                    ])),
                    show_bar: true,
                },
                MathNode::Delimiter {
                    left: DelimiterKind::ParenOpen,
                    right: DelimiterKind::ParenClose,
                    body: empty(),
                },
            ]),
        );
        assert_eq!(
            cursor.row_path,
            vec![
                PathStep::RowChild(0),
                PathStep::FracDen,
                PathStep::RowChild(1),
                PathStep::DelimBody,
            ]
        );
        insert_char(&mut ast, &mut cursor, 'x');
        assert!(tab_step(&ast, &mut cursor, true));
        assert_eq!(
            cursor.row_path,
            vec![PathStep::RowChild(1), PathStep::DelimBody]
        );
        insert_char(&mut ast, &mut cursor, 'f');

        // Verify Bra-ket `\left\langle  \right|\left.  \right\rangle` enters bra slot, Tab -> ket slot.
        let mut ast = MathNode::Row(Vec::new());
        let mut cursor = VisualCursor::default();
        insert_node_at_cursor(
            &mut ast,
            &mut cursor,
            MathNode::Row(vec![
                MathNode::Delimiter {
                    left: DelimiterKind::AngleOpen,
                    right: DelimiterKind::Pipe,
                    body: empty(),
                },
                MathNode::Delimiter {
                    left: DelimiterKind::Empty,
                    right: DelimiterKind::AngleClose,
                    body: empty(),
                },
            ]),
        );
        assert_eq!(
            cursor.row_path,
            vec![PathStep::RowChild(0), PathStep::DelimBody]
        );
        insert_char(&mut ast, &mut cursor, 'a');
        assert!(tab_step(&ast, &mut cursor, true));
        assert_eq!(
            cursor.row_path,
            vec![PathStep::RowChild(1), PathStep::DelimBody]
        );
        insert_char(&mut ast, &mut cursor, 'b');
    }

    #[test]
    fn colored_labeled_arrow_sfrac_and_binom_support_slot_navigation_and_wrapping()
    -> Result<(), &'static str> {
        // 1. Colored wrapping selection and slot navigation
        let mut ast = MathNode::Row(vec![id("x"), op("+"), num("1")]);
        let anchor = VisualCursor {
            row_path: Vec::new(),
            index: 0,
        };
        let mut cursor = VisualCursor {
            row_path: Vec::new(),
            index: 3,
        };
        let range = VisualRange::between(&ast, &anchor, &cursor);
        apply_color(&mut ast, &mut cursor, range.as_ref(), "red");
        assert!(matches!(
            &ast,
            MathNode::Row(items) if matches!(&items[0], MathNode::Colored { color, .. } if color == "red")
        ));

        // 2. Empty Colored node jumps directly into ColorBody
        let mut ast = MathNode::Row(Vec::new());
        let mut cursor = VisualCursor::default();
        apply_color(&mut ast, &mut cursor, None, "blue");
        assert_eq!(
            cursor.row_path,
            vec![PathStep::RowChild(0), PathStep::ColorBody]
        );
        insert_char(&mut ast, &mut cursor, 'y');
        assert_eq!(
            node_at_path(&ast, &[PathStep::RowChild(0), PathStep::ColorBody]),
            Some(&MathNode::Row(vec![id("y")]))
        );

        // 3. LabeledArrow enters ArrowAbove, Tab -> ArrowBelow, Tab -> root after
        let mut ast = MathNode::Row(Vec::new());
        let mut cursor = VisualCursor::default();
        let arrow = resolve_builtin_command("xrightarrow").ok_or("xrightarrow missing")?;
        insert_node_at_cursor(&mut ast, &mut cursor, arrow);
        assert_eq!(
            cursor.row_path,
            vec![PathStep::RowChild(0), PathStep::ArrowAbove]
        );
        insert_char(&mut ast, &mut cursor, 't');
        assert!(tab_step(&ast, &mut cursor, true));
        assert_eq!(
            cursor.row_path,
            vec![PathStep::RowChild(0), PathStep::ArrowBelow]
        );
        insert_char(&mut ast, &mut cursor, 'p');
        assert!(tab_step(&ast, &mut cursor, true));
        assert_eq!(cursor.row_path, Vec::<PathStep>::new());
        assert_eq!(cursor.index, 1);

        // 4. BevelledFraction (\sfrac) enters BevelNum, Tab -> BevelDen
        let mut ast = MathNode::Row(Vec::new());
        let mut cursor = VisualCursor::default();
        let sfrac = resolve_builtin_command("sfrac").ok_or("sfrac missing")?;
        insert_node_at_cursor(&mut ast, &mut cursor, sfrac);
        assert_eq!(
            cursor.row_path,
            vec![PathStep::RowChild(0), PathStep::BevelNum]
        );
        insert_char(&mut ast, &mut cursor, '1');
        assert!(tab_step(&ast, &mut cursor, true));
        assert_eq!(
            cursor.row_path,
            vec![PathStep::RowChild(0), PathStep::BevelDen]
        );
        insert_char(&mut ast, &mut cursor, '2');

        // 5. Binomial (\binom) enters DelimBody -> FracNum, Tab -> DelimBody -> FracDen
        let mut ast = MathNode::Row(Vec::new());
        let mut cursor = VisualCursor::default();
        let binom = resolve_builtin_command("binom").ok_or("binom missing")?;
        insert_node_at_cursor(&mut ast, &mut cursor, binom);
        assert_eq!(
            cursor.row_path,
            vec![
                PathStep::RowChild(0),
                PathStep::DelimBody,
                PathStep::FracNum
            ]
        );
        insert_char(&mut ast, &mut cursor, 'n');
        assert!(tab_step(&ast, &mut cursor, true));
        assert_eq!(
            cursor.row_path,
            vec![
                PathStep::RowChild(0),
                PathStep::DelimBody,
                PathStep::FracDen
            ]
        );
        insert_char(&mut ast, &mut cursor, 'k');
        Ok(())
    }
}
