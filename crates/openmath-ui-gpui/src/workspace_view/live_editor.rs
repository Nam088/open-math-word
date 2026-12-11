use gpui_kit::{
    ClipboardItem, Context, Focusable as _, KeyDownEvent, Keystroke, Pixels, Point, Subscription,
    Window,
};
use openmath_app::AppError;
use openmath_domain::{CopyFormat, DomainError, MathNode};

use crate::latex_assist::{find_next_placeholder, find_previous_placeholder};
use crate::latex_editor::{CommandSuggestion, suggest_latex_commands};
use crate::preview_view::PreviewTab;
use crate::tool_dialogs::ActiveDialog;
use crate::visual_editor::{
    AutoCorrectUndo, BackspaceOutcome, EditorAlign, InlineCommandState, MatrixEditOp, PathStep,
    VisualCursor, VisualRange, VisualSnapshot, apply_color, apply_text_style, extend_horizontal,
    insert_char_live, insert_fraction, insert_matrix_row_below, insert_node_at_cursor,
    insert_node_wrapping_selection, is_inside_matrix_cell, is_inside_text_content, move_home_end,
    move_horizontal, move_vertical, mutate_enclosing_matrix, node_at_path, normalize_cursor,
    normalize_editable_ast, resolve_builtin_command, safe_backspace, safe_delete_forward,
    select_slot_at_cursor, select_token_at_cursor, split_equation_line, tab_step,
};

use super::{EquationWorkspace, StatusLevel};

const DEFAULT_INLINE_SUGGESTIONS: &[CommandSuggestion] = &[
    CommandSuggestion {
        command: "\\frac",
        preview: "a/b",
        insert_latex: "\\frac{}{}",
    },
    CommandSuggestion {
        command: "\\sqrt",
        preview: "√□",
        insert_latex: "\\sqrt{}",
    },
    CommandSuggestion {
        command: "\\sum",
        preview: "∑",
        insert_latex: "\\sum_{}^{}",
    },
    CommandSuggestion {
        command: "\\int",
        preview: "∫",
        insert_latex: "\\int_{}^{}",
    },
    CommandSuggestion {
        command: "\\alpha",
        preview: "α",
        insert_latex: "\\alpha",
    },
    CommandSuggestion {
        command: "\\begin{bmatrix}",
        preview: "[a b]",
        insert_latex: "\\begin{bmatrix} {} & {} \\\\ {} & {} \\end{bmatrix}",
    },
];

pub(super) struct VisualDrag {
    origin: Point<Pixels>,
    anchor: VisualCursor,
    active: bool,
}

pub(crate) fn suggestions_for_inline_query(query: &str) -> Vec<CommandSuggestion> {
    if query.is_empty() {
        return DEFAULT_INLINE_SUGGESTIONS.to_vec();
    }
    suggest_latex_commands(&format!("\\{query}"))
}

impl EquationWorkspace {
    pub(super) fn watch_editor_shortcuts(window: &Window, cx: &mut Context<Self>) -> Subscription {
        let workspace_window = window.window_handle().window_id();
        let workspace = cx.entity().downgrade();
        cx.intercept_keystrokes(move |event, window, cx| {
            let key = &event.keystroke;
            if window.window_handle().window_id() != workspace_window
                || !matches!(
                    key.key.as_str(),
                    "a" | "c"
                        | "x"
                        | "k"
                        | "tab"
                        | "enter"
                        | "v"
                        | "z"
                        | "y"
                        | "escape"
                        | "home"
                        | "end"
                        | "1"
                        | "2"
                        | "3"
                        | "g"
                        | "f1"
                        | "s"
                        | "r"
                        | "="
                        | "+"
                        | "-"
                        | "0"
                )
            {
                return;
            }
            if let Some(workspace) = workspace.upgrade()
                && workspace.update(cx, |workspace, cx| {
                    workspace.handle_shortcut(key, window, cx)
                })
            {
                cx.stop_propagation();
            }
        })
    }

    #[allow(clippy::too_many_lines)]
    fn handle_shortcut(
        &mut self,
        key: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let modifiers = key.modifiers;
        if modifiers.alt {
            return false;
        }
        let visual = self.visual_focus.is_focused(window);
        let platform_shortcut = if cfg!(target_os = "macos") {
            modifiers.platform && !modifiers.control
        } else {
            modifiers.control && !modifiers.platform
        };

        match key.key.as_str() {
            "escape" if self.active_dialog != ActiveDialog::None => {
                self.close_dialog(cx);
                true
            }
            "escape" if visual && self.inline_command.is_some() => {
                self.cancel_inline_command(cx);
                true
            }
            "a" if visual && (platform_shortcut || modifiers.control) && !modifiers.shift => {
                self.select_all_visual(cx);
                true
            }
            "c" if platform_shortcut && modifiers.shift => {
                self.trigger_copy(CopyFormat::Omml, cx);
                true
            }
            "c" | "x" if visual && platform_shortcut && !modifiers.shift => {
                self.copy_visual_selection(key.key == "x", window, cx);
                true
            }
            "escape" if visual && self.visual_anchor.is_some() => {
                self.visual_anchor = None;
                cx.notify();
                true
            }
            "t" if platform_shortcut && !modifiers.shift => {
                self.new_doc(String::new(), window, cx);
                true
            }
            "1" if platform_shortcut && !modifiers.shift => {
                self.select_preview_tab(PreviewTab::Visual, window, cx);
                true
            }
            "2" if platform_shortcut && !modifiers.shift => {
                self.select_preview_tab(PreviewTab::Omml, window, cx);
                true
            }
            "3" if platform_shortcut && !modifiers.shift => {
                self.select_preview_tab(PreviewTab::MathMl, window, cx);
                true
            }
            "g" if platform_shortcut && !modifiers.shift => {
                self.toggle_graph_view(window, cx);
                true
            }
            "=" | "+" if platform_shortcut => {
                self.adjust_zoom(15, window, cx);
                true
            }
            "-" if platform_shortcut && !modifiers.shift => {
                self.adjust_zoom(-15, window, cx);
                true
            }
            "0" if platform_shortcut && !modifiers.shift => {
                self.reset_zoom(window, cx);
                true
            }
            "f1" if platform_shortcut && !modifiers.shift => {
                self.ribbon_collapsed = !self.ribbon_collapsed;
                cx.notify();
                true
            }
            "s" if platform_shortcut && !modifiers.shift => {
                self.open_dialog(ActiveDialog::SaveTemplate, window, cx);
                true
            }
            "r" if platform_shortcut && modifiers.shift => {
                self.trigger_read_from_office_or_clipboard(window, cx);
                true
            }
            "k" if platform_shortcut && !modifiers.shift => {
                self.ribbon_collapsed = false;
                self.symbol_search_input
                    .update(cx, |state, cx| state.focus(window, cx));
                cx.notify();
                true
            }
            "enter" if platform_shortcut && modifiers.shift && self.chemistry_edit.is_none() => {
                self.trigger_office_update(cx);
                true
            }
            "enter" if platform_shortcut && !modifiers.shift && self.chemistry_edit.is_none() => {
                self.trigger_primary_insert(cx);
                true
            }
            "enter"
                if visual
                    && !modifiers.platform
                    && !modifiers.control
                    && !modifiers.shift
                    && self.chemistry_edit.is_none() =>
            {
                if let Some(cmd) = &self.inline_command {
                    let idx = cmd.selected_idx;
                    self.commit_inline_command(idx, window, cx);
                    return true;
                }
                if self.can_edit_visual(cx) {
                    if is_inside_matrix_cell(&self.visual_cursor) {
                        self.apply_visual_mutation(
                            |ast, cursor| {
                                let _ = insert_matrix_row_below(ast, cursor);
                            },
                            window,
                            cx,
                        );
                    } else {
                        self.insert_new_equation_line(window, cx);
                    }
                    return true;
                }
                false
            }
            "tab" if !modifiers.platform && !modifiers.control => {
                if visual {
                    if let Some(cmd) = &self.inline_command {
                        let idx = cmd.selected_idx;
                        self.commit_inline_command(idx, window, cx);
                        return true;
                    }
                    let _ = self.navigate_visual_slot(modifiers.shift, cx);
                    // Always keep focus inside the 2D live equation canvas!
                    true
                } else if self.editor.read(cx).focus_handle(cx).is_focused(window) {
                    self.navigate_source_placeholder(modifiers.shift, cx)
                } else {
                    false
                }
            }
            "home" | "end" if visual && self.inline_command.is_none() => {
                if self.can_edit_visual(cx)
                    && let Some(ast) = &self.preview_ast
                {
                    let to_end = key.key == "end";
                    let to_root = platform_shortcut || modifiers.control;
                    if modifiers.shift {
                        self.visual_anchor
                            .get_or_insert_with(|| self.visual_cursor.clone());
                    } else {
                        self.visual_anchor = None;
                    }
                    move_home_end(ast, &mut self.visual_cursor, to_end, to_root);
                    self.visual_history.clear_autocorrect();
                    cx.notify();
                    return true;
                }
                false
            }
            "z" if visual && platform_shortcut => {
                if modifiers.shift {
                    self.redo_visual(window, cx);
                } else {
                    self.undo_visual(window, cx);
                }
                true
            }
            "y" if visual && (platform_shortcut || modifiers.control) && !modifiers.shift => {
                self.redo_visual(window, cx);
                true
            }
            "v" if visual && platform_shortcut && !modifiers.shift => {
                self.paste_in_visual_editor(window, cx);
                true
            }
            _ => false,
        }
    }

    /// Returns the active suggestions for the open inline `\command` popup.
    #[must_use]
    #[allow(dead_code)]
    pub(crate) fn inline_command_suggestions(&self) -> Vec<CommandSuggestion> {
        let Some(state) = &self.inline_command else {
            return Vec::new();
        };
        suggestions_for_inline_query(&state.query)
    }

    /// Jumps the 2D cursor to a clickable structural breadcrumb target and keeps 2D focus.
    #[allow(dead_code)]
    pub(crate) fn jump_to_breadcrumb(
        &mut self,
        target: VisualCursor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_edit_visual(cx) {
            return;
        }
        self.inline_command = None;
        self.visual_anchor = None;
        self.visual_cursor = target;
        self.last_edit_was_visual = true;
        self.visual_history.clear_autocorrect();
        if let Some(ast) = &self.preview_ast {
            normalize_cursor(ast, &mut self.visual_cursor);
        }
        self.visual_focus.focus(window, cx);
        cx.notify();
    }

    /// Commits the selected inline `\command` (or exact `\query`) as a 2D AST node at cursor.
    pub(crate) fn commit_inline_command(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(state) = self.inline_command.take() else {
            return;
        };
        let suggestions = suggestions_for_inline_query(&state.query);
        let template = if let Some(item) = suggestions.get(index) {
            item.insert_latex.to_owned()
        } else if !state.query.is_empty() {
            format!("\\{}", state.query)
        } else {
            cx.notify();
            return;
        };

        let resolved = if state.query.trim() == "mathbb" {
            resolve_builtin_command("mathbb")
        } else {
            self.services
                .build_live_preview(&template)
                .ok()
                .and_then(|preview| preview.ast)
                .or_else(|| resolve_builtin_command(&state.query))
        };

        let Some(mut node) = resolved else {
            let m = crate::i18n::tr(cx);
            self.status_level = StatusLevel::Error;
            self.status_message =
                format!("{}: \\{}", m.preview.inline_cmd_empty, state.query).into();
            self.visual_focus.focus(window, cx);
            cx.notify();
            return;
        };

        normalize_editable_ast(&mut node);
        let inserted = match node {
            MathNode::Row(mut items) if items.len() == 1 => items.remove(0),
            other => other,
        };
        let is_empty_chem =
            matches!(&inserted, MathNode::Chemistry(expr) if expr.trim().is_empty());
        let range = self.visual_range();
        self.apply_visual_mutation(
            |ast, cursor| insert_node_wrapping_selection(ast, cursor, range.as_ref(), inserted),
            window,
            cx,
        );
        if is_empty_chem {
            self.maybe_open_empty_chemistry_at_cursor(window, cx);
        } else {
            self.visual_focus.focus(window, cx);
        }
    }

    /// Cancels the active inline `\command` mode without mutating the equation.
    pub(crate) fn cancel_inline_command(&mut self, cx: &mut Context<Self>) {
        if self.inline_command.take().is_some() {
            cx.notify();
        }
    }

    /// Handles double-click on a 2D slot by selecting the logical token at `cursor`.
    #[allow(dead_code)]
    pub(crate) fn handle_visual_double_click(
        &mut self,
        cursor: &VisualCursor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_edit_visual(cx) {
            return;
        }
        self.inline_command = None;
        self.visual_history.clear_autocorrect();
        if let Some(ast) = &self.preview_ast
            && let Some((start, end)) = select_token_at_cursor(ast, cursor)
        {
            self.visual_anchor = Some(start);
            self.visual_cursor = end;
            self.last_edit_was_visual = true;
            self.visual_focus.focus(window, cx);
            cx.notify();
        }
    }

    /// Handles triple-click on a 2D slot by selecting the entire enclosing slot (or root equation).
    #[allow(dead_code)]
    pub(crate) fn handle_visual_triple_click(
        &mut self,
        cursor: &VisualCursor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_edit_visual(cx) {
            return;
        }
        self.inline_command = None;
        self.visual_history.clear_autocorrect();
        if let Some(ast) = &self.preview_ast
            && let Some((start, end)) = select_slot_at_cursor(ast, cursor)
        {
            self.visual_anchor = Some(start);
            self.visual_cursor = end;
            self.last_edit_was_visual = true;
            self.visual_focus.focus(window, cx);
            cx.notify();
        }
    }

    pub(super) fn visual_range(&self) -> Option<VisualRange> {
        VisualRange::between(
            self.preview_ast.as_ref()?,
            self.visual_anchor.as_ref()?,
            &self.visual_cursor,
        )
    }

    pub(super) fn begin_visual_drag(
        &mut self,
        origin: Point<Pixels>,
        cursor: Option<VisualCursor>,
    ) {
        self.visual_drag = cursor.map(|anchor| VisualDrag {
            origin,
            anchor,
            active: false,
        });
    }

    pub(super) fn extend_visual_drag(
        &mut self,
        position: Point<Pixels>,
        cursor: VisualCursor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = &mut self.visual_drag else {
            return;
        };
        if !drag.active {
            if (position - drag.origin).magnitude() < 3.0 {
                return;
            }
            drag.active = true;
            self.visual_anchor = Some(drag.anchor.clone());
        } else if cursor == self.visual_cursor {
            return;
        }
        self.handle_visual_slot_select(cursor, true, window, cx);
    }

    pub(super) fn finish_visual_drag(&mut self) -> bool {
        self.visual_drag.take().is_some_and(|drag| drag.active)
    }

    pub(crate) fn select_all_visual(&mut self, cx: &mut Context<Self>) {
        if !self.can_edit_visual(cx) {
            return;
        }
        self.inline_command = None;
        self.visual_history.clear_autocorrect();
        let count = if self.editor.read(cx).value().trim().is_empty() {
            0
        } else {
            match &self.preview_ast {
                Some(MathNode::Row(items)) => items.len(),
                Some(_) => 1,
                None => 0,
            }
        };
        self.visual_anchor = (count > 0).then(VisualCursor::default);
        self.visual_cursor = VisualCursor {
            row_path: Vec::new(),
            index: count,
        };
        cx.notify();
    }

    pub(crate) fn copy_visual_selection(
        &mut self,
        cut: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_edit_visual(cx) || self.editor.read(cx).value().trim().is_empty() {
            return;
        }
        let Some(range) = self.visual_range() else {
            return;
        };
        let Some(selection) = self
            .preview_ast
            .as_ref()
            .and_then(|ast| range.contents(ast))
        else {
            return;
        };
        match self.services.ast_to_latex(&selection) {
            Ok(latex) => {
                cx.write_to_clipboard(ClipboardItem::new_string(latex));
                if cut {
                    self.apply_visual_mutation(|ast, cursor| range.remove(ast, cursor), window, cx);
                }
            }
            Err(error) => {
                self.status_level = StatusLevel::Error;
                self.status_message = error.to_string().into();
                cx.notify();
            }
        }
    }

    fn current_visual_snapshot(&self, cx: &Context<Self>) -> VisualSnapshot {
        let empty = self.editor.read(cx).value().trim().is_empty();
        let ast = if empty {
            MathNode::Row(Vec::new())
        } else {
            self.preview_ast
                .clone()
                .unwrap_or_else(|| MathNode::Row(Vec::new()))
        };
        VisualSnapshot {
            ast,
            cursor: self.visual_cursor.clone(),
            anchor: self.visual_anchor.clone(),
        }
    }

    pub(crate) fn undo_visual(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.inline_command = None;
        let current = self.current_visual_snapshot(cx);
        if let Some(prev) = self.visual_history.undo(current) {
            self.restore_visual_snapshot(prev, window, cx);
        }
    }

    pub(crate) fn redo_visual(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.inline_command = None;
        let current = self.current_visual_snapshot(cx);
        if let Some(next) = self.visual_history.redo(current) {
            self.restore_visual_snapshot(next, window, cx);
        }
    }

    fn restore_visual_snapshot(
        &mut self,
        mut snapshot: VisualSnapshot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        normalize_editable_ast(&mut snapshot.ast);
        normalize_cursor(&snapshot.ast, &mut snapshot.cursor);
        let latex = match self.services.ast_to_latex(&snapshot.ast) {
            Ok(latex) => latex,
            Err(AppError::Domain(DomainError::EmptyEquation)) => String::new(),
            Err(error) => {
                self.status_level = StatusLevel::Error;
                self.status_message = error.to_string().into();
                cx.notify();
                return;
            }
        };
        let current_latex = self.editor.read(cx).value();
        self.visual_latex = Some(latex.clone());
        self.visual_cursor = snapshot.cursor;
        self.visual_anchor = snapshot.anchor;
        self.visual_drag = None;
        self.last_edit_was_visual = true;
        self.preview_ast = if latex.is_empty() {
            None
        } else {
            Some(snapshot.ast)
        };
        if current_latex.as_ref() != latex {
            self.editor.update(cx, |state, cx| {
                state.replace_all(latex, window, cx);
            });
        }
        self.refresh_preview(cx);
        self.visual_focus.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn paste_in_visual_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_edit_visual(cx) {
            return;
        }
        self.inline_command = None;
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        let latex = if text.trim_start().starts_with('<') {
            match self.services.import_omml_or_mathml(&text) {
                Ok(latex) => latex,
                Err(error) => {
                    self.status_level = StatusLevel::Error;
                    self.status_message = error.to_string().into();
                    cx.notify();
                    return;
                }
            }
        } else {
            text
        };

        match self.services.build_live_preview(&latex) {
            Ok(preview) => {
                if let Some(node) = preview.ast {
                    self.apply_visual_replacement(
                        |ast, cursor| insert_node_at_cursor(ast, cursor, node),
                        window,
                        cx,
                    );
                }
            }
            Err(error) => {
                self.status_level = StatusLevel::Error;
                self.status_message = error.to_string().into();
                cx.notify();
            }
        }
    }

    pub(super) fn can_edit_visual(&self, cx: &Context<Self>) -> bool {
        let latex = self.editor.read(cx).value();
        latex.trim().is_empty()
            || self.visual_latex.as_deref() == Some(latex.as_ref())
            || (self.preview_error.is_none()
                && self.preview_ast.is_some()
                && self.requested_latex.as_deref() == Some(latex.as_ref()))
            || (!self.preview_pending
                && self.preview_error.is_none()
                && self.requested_latex.as_deref() == Some(latex.as_ref()))
    }

    pub(super) fn apply_visual_replacement(
        &mut self,
        insert: impl FnOnce(&mut MathNode, &mut VisualCursor),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.visual_range();
        self.apply_visual_mutation(
            |ast, cursor| {
                if let Some(range) = range {
                    range.remove(ast, cursor);
                }
                insert(ast, cursor);
            },
            window,
            cx,
        );
    }

    pub(super) fn apply_visual_mutation(
        &mut self,
        mutate: impl FnOnce(&mut MathNode, &mut VisualCursor),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_visual_mutation_with_result(
            |ast, cursor| {
                mutate(ast, cursor);
                None
            },
            window,
            cx,
        );
    }

    fn apply_visual_mutation_with_result(
        &mut self,
        mutate: impl FnOnce(&mut MathNode, &mut VisualCursor) -> Option<AutoCorrectUndo>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_edit_visual(cx) {
            return;
        }
        let current = self.editor.read(cx).value();
        let blank = || MathNode::Row(Vec::new());
        let mut ast = if current.trim().is_empty() {
            blank()
        } else {
            self.preview_ast.clone().unwrap_or_else(blank)
        };
        let before = VisualSnapshot {
            ast: ast.clone(),
            cursor: self.visual_cursor.clone(),
            anchor: self.visual_anchor.clone(),
        };
        let mut cursor = self.visual_cursor.clone();
        let autocorrect = mutate(&mut ast, &mut cursor);
        normalize_cursor(&ast, &mut cursor);

        if ast == before.ast && cursor == before.cursor && self.visual_anchor.is_none() {
            return;
        }

        let latex = match self.services.ast_to_latex(&ast) {
            Ok(latex) => latex,
            Err(AppError::Domain(DomainError::EmptyEquation)) => String::new(),
            Err(error) => {
                self.status_level = StatusLevel::Error;
                self.status_message = error.to_string().into();
                cx.notify();
                return;
            }
        };

        if ast != before.ast {
            self.visual_history.push(before);
        }
        if let Some(ac) = autocorrect {
            self.visual_history.record_autocorrect(ac);
        } else {
            self.visual_history.clear_autocorrect();
        }

        self.visual_latex = Some(latex.clone());
        self.visual_cursor = cursor;
        self.visual_anchor = None;
        self.visual_drag = None;
        self.last_edit_was_visual = true;
        self.preview_ast = if latex.is_empty() { None } else { Some(ast) };
        if current.as_ref() != latex {
            self.editor.update(cx, |state, cx| {
                state.replace_all(latex, window, cx);
            });
        }
        self.refresh_preview(cx);
        cx.notify();
    }

    pub(super) fn handle_visual_slot_select(
        &mut self,
        cursor: VisualCursor,
        extend: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_edit_visual(cx) {
            return;
        }
        self.inline_command = None;
        self.visual_history.clear_autocorrect();
        if extend {
            self.visual_anchor
                .get_or_insert_with(|| self.visual_cursor.clone());
        } else {
            self.visual_anchor = None;
        }
        self.visual_cursor = cursor;
        self.last_edit_was_visual = true;
        if let Some(ast) = &self.preview_ast {
            normalize_cursor(ast, &mut self.visual_cursor);
        }
        self.visual_focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn handle_visual_stage_click(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(MathNode::Row(items)) = &self.preview_ast
            && items.len() == 1
            && let MathNode::AlignedArray { rows, .. } = &items[0]
            && !rows.is_empty()
        {
            let last_r = rows.len() - 1;
            let last_c = rows[last_r].len().saturating_sub(1);
            let index = match rows[last_r].get(last_c) {
                Some(MathNode::Row(cell_items)) => cell_items.len(),
                Some(_) => 1,
                None => 0,
            };
            self.handle_visual_slot_select(
                VisualCursor {
                    row_path: vec![PathStep::RowChild(0), PathStep::ArrayCell(last_r, last_c)],
                    index,
                },
                false,
                window,
                cx,
            );
            return;
        }
        let index = match &self.preview_ast {
            Some(MathNode::Row(items)) => items.len(),
            Some(_) => 1,
            None => 0,
        };
        self.handle_visual_slot_select(
            VisualCursor {
                row_path: Vec::new(),
                index,
            },
            false,
            window,
            cx,
        );
    }

    pub(super) fn navigate_visual_slot(&mut self, backwards: bool, cx: &mut Context<Self>) -> bool {
        if self.can_edit_visual(cx)
            && let Some(ast) = &self.preview_ast
        {
            self.visual_anchor = None;
            self.visual_history.clear_autocorrect();
            let moved = tab_step(ast, &mut self.visual_cursor, !backwards);
            cx.notify();
            return moved;
        }
        false
    }

    pub(super) fn navigate_source_placeholder(
        &mut self,
        backwards: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let state = self.editor.read(cx);
        let source = state.value();
        let offset = state.cursor();
        let next = if backwards {
            find_previous_placeholder(&source, offset)
        } else {
            find_next_placeholder(&source, offset)
        };
        if let Some(position) = next {
            self.editor.update(cx, |state, cx| {
                state.set_selected_range(position..position, cx);
            });
            self.refresh_suggestions(cx);
            cx.notify();
            return true;
        }
        false
    }

    pub(super) fn handle_visual_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = &event.keystroke;
        if !self.can_edit_visual(cx) {
            return;
        }

        // macOS Cmd+Left/Right acts as Home/End of current slot (or root on second press).
        if cfg!(target_os = "macos")
            && key.modifiers.platform
            && !key.modifiers.control
            && !key.modifiers.alt
            && matches!(key.key.as_str(), "left" | "right")
            && self.inline_command.is_none()
            && let Some(ast) = &self.preview_ast
        {
            let to_end = key.key == "right";
            if key.modifiers.shift {
                self.visual_anchor
                    .get_or_insert_with(|| self.visual_cursor.clone());
            } else {
                self.visual_anchor = None;
            }
            move_home_end(ast, &mut self.visual_cursor, to_end, false);
            self.visual_history.clear_autocorrect();
            cx.stop_propagation();
            cx.notify();
            return;
        }

        if key.modifiers.alt || key.modifiers.control || key.modifiers.platform {
            return;
        }

        if self.inline_command.is_some() {
            if self.handle_inline_command_key(key, window, cx) {
                cx.stop_propagation();
            }
            return;
        }

        if matches!(key.key.as_str(), "left" | "right" | "up" | "down")
            && let Some(ast) = &self.preview_ast
        {
            let horizontal = matches!(key.key.as_str(), "left" | "right");
            let forward = matches!(key.key.as_str(), "right" | "down");
            let direction = if forward { 1 } else { -1 };
            self.visual_history.clear_autocorrect();
            if key.modifiers.shift {
                self.visual_anchor
                    .get_or_insert_with(|| self.visual_cursor.clone());
            } else if let Some(range) = self.visual_range() {
                range.collapse(&mut self.visual_cursor, forward);
                self.visual_anchor = None;
                cx.stop_propagation();
                cx.notify();
                return;
            } else {
                self.visual_anchor = None;
            }
            if horizontal && key.modifiers.shift {
                extend_horizontal(ast, &mut self.visual_cursor, forward);
            } else if horizontal {
                move_horizontal(ast, &mut self.visual_cursor, direction);
            } else {
                move_vertical(ast, &mut self.visual_cursor, direction);
            }
            cx.stop_propagation();
            cx.notify();
        } else {
            self.edit_visual_from_key(key, window, cx);
        }
    }

    fn handle_inline_command_key(
        &mut self,
        key: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match key.key.as_str() {
            "escape" => {
                self.cancel_inline_command(cx);
                true
            }
            "up" | "down" => {
                let count = self.inline_command_suggestions().len();
                if let Some(cmd) = &mut self.inline_command
                    && count > 0
                {
                    if key.key == "up" {
                        cmd.selected_idx = cmd.selected_idx.checked_sub(1).unwrap_or(count - 1);
                    } else {
                        cmd.selected_idx = (cmd.selected_idx + 1) % count;
                    }
                }
                cx.notify();
                true
            }
            "enter" | "tab" | "space" => {
                let idx = self
                    .inline_command
                    .as_ref()
                    .map_or(0, |cmd| cmd.selected_idx);
                self.commit_inline_command(idx, window, cx);
                true
            }
            "backspace" => {
                let should_close = if let Some(cmd) = &mut self.inline_command {
                    if cmd.query.is_empty() {
                        true
                    } else {
                        cmd.query.pop();
                        cmd.selected_idx = 0;
                        false
                    }
                } else {
                    false
                };
                if should_close {
                    self.inline_command = None;
                }
                cx.notify();
                true
            }
            _ => {
                if let Some(text) = &key.key_char
                    && !text.is_empty()
                {
                    if text == " " {
                        let idx = self
                            .inline_command
                            .as_ref()
                            .map_or(0, |cmd| cmd.selected_idx);
                        self.commit_inline_command(idx, window, cx);
                        return true;
                    }
                    if text
                        .chars()
                        .all(|ch| ch.is_ascii_alphabetic() || matches!(ch, '{' | '}' | '_'))
                    {
                        if let Some(cmd) = &mut self.inline_command {
                            cmd.query.push_str(text);
                            cmd.selected_idx = 0;
                        }
                        cx.notify();
                        return true;
                    }
                }
                false
            }
        }
    }

    fn edit_visual_from_key(
        &mut self,
        key: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(key.key.as_str(), "backspace" | "delete") {
            let is_backspace = key.key == "backspace";
            let range = self.visual_range();

            // Single Backspace immediately after AutoCorrect/ligature reverts it cleanly!
            if is_backspace
                && range.is_none()
                && let Some(reverted) = self
                    .visual_history
                    .take_autocorrect_if_at(&self.visual_cursor)
            {
                self.restore_visual_snapshot(reverted, window, cx);
                cx.stop_propagation();
                return;
            }

            let current = self.editor.read(cx).value();
            let mut ast = if current.trim().is_empty() {
                MathNode::Row(Vec::new())
            } else {
                self.preview_ast
                    .clone()
                    .unwrap_or_else(|| MathNode::Row(Vec::new()))
            };
            let before = VisualSnapshot {
                ast: ast.clone(),
                cursor: self.visual_cursor.clone(),
                anchor: self.visual_anchor.clone(),
            };
            let mut cursor = self.visual_cursor.clone();

            let outcome = if is_backspace {
                safe_backspace(&mut ast, &mut cursor, range.as_ref())
            } else {
                safe_delete_forward(&mut ast, &mut cursor, range.as_ref())
            };

            match outcome {
                BackspaceOutcome::Select(anchor, head) => {
                    self.visual_anchor = Some(anchor);
                    self.visual_cursor = head;
                    self.visual_history.clear_autocorrect();
                    cx.notify();
                }
                BackspaceOutcome::Mutated => {
                    self.commit_mutated_visual(ast, cursor, before, None, window, cx);
                }
                BackspaceOutcome::NoOp => {}
            }
            cx.stop_propagation();
        } else if key.key_char.as_deref() == Some("\\")
            && !is_inside_text_content(&self.visual_cursor)
        {
            self.inline_command = Some(InlineCommandState {
                query: String::new(),
                selected_idx: 0,
                anchor_cursor: self.visual_cursor.clone(),
            });
            self.visual_history.clear_autocorrect();
            cx.stop_propagation();
            cx.notify();
        } else if key.key == "space" || key.key_char.as_deref() == Some(" ") {
            let range = self.visual_range();
            self.apply_visual_mutation_with_result(
                |ast, cursor| insert_char_live(ast, cursor, ' ', range.as_ref()),
                window,
                cx,
            );
            cx.stop_propagation();
        } else if key.key_char.as_deref() == Some("/")
            && !is_inside_text_content(&self.visual_cursor)
        {
            self.insert_visual_fraction(window, cx);
            cx.stop_propagation();
        } else if let Some(text) = &key.key_char
            && !text.is_empty()
            && !text.chars().any(char::is_control)
        {
            let range = self.visual_range();
            self.apply_visual_mutation_with_result(
                |ast, cursor| {
                    let mut last_ac = None;
                    let mut pending_range = range;
                    for character in text.chars() {
                        let used_range = pending_range.take();
                        last_ac = insert_char_live(ast, cursor, character, used_range.as_ref());
                    }
                    last_ac
                },
                window,
                cx,
            );
            cx.stop_propagation();
        }
    }

    fn commit_mutated_visual(
        &mut self,
        ast: MathNode,
        mut cursor: VisualCursor,
        before: VisualSnapshot,
        autocorrect: Option<AutoCorrectUndo>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        normalize_cursor(&ast, &mut cursor);
        let latex = match self.services.ast_to_latex(&ast) {
            Ok(latex) => latex,
            Err(AppError::Domain(DomainError::EmptyEquation)) => String::new(),
            Err(error) => {
                self.status_level = StatusLevel::Error;
                self.status_message = error.to_string().into();
                cx.notify();
                return;
            }
        };
        if ast != before.ast {
            self.visual_history.push(before);
        }
        if let Some(ac) = autocorrect {
            self.visual_history.record_autocorrect(ac);
        } else {
            self.visual_history.clear_autocorrect();
        }
        let current = self.editor.read(cx).value();
        self.visual_latex = Some(latex.clone());
        self.visual_cursor = cursor;
        self.visual_anchor = None;
        self.visual_drag = None;
        self.last_edit_was_visual = true;
        self.preview_ast = if latex.is_empty() { None } else { Some(ast) };
        if current.as_ref() != latex {
            self.editor.update(cx, |state, cx| {
                state.replace_all(latex, window, cx);
            });
        }
        self.refresh_preview(cx);
        cx.notify();
    }

    pub(crate) fn insert_new_equation_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_edit_visual(cx) {
            return;
        }
        self.inline_command = None;
        let range = self.visual_range();
        self.apply_visual_mutation(
            |ast, cursor| split_equation_line(ast, cursor, range.as_ref()),
            window,
            cx,
        );
        self.visual_focus.focus(window, cx);
    }

    pub(crate) fn apply_visual_text_style(
        &mut self,
        command: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.preview_tab == PreviewTab::Visual && self.can_edit_visual(cx) {
            self.inline_command = None;
            let range = self.visual_range();
            self.apply_visual_mutation(
                |ast, cursor| apply_text_style(ast, cursor, range.as_ref(), command),
                window,
                cx,
            );
            self.visual_focus.focus(window, cx);
            return;
        }
        let template = format!("{command}{{}}");
        self.insert_symbol_template(command, &template, window, cx);
    }

    pub(crate) fn apply_visual_color(
        &mut self,
        color: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.preview_tab == PreviewTab::Visual && self.can_edit_visual(cx) {
            self.inline_command = None;
            let range = self.visual_range();
            self.apply_visual_mutation(
                |ast, cursor| apply_color(ast, cursor, range.as_ref(), color),
                window,
                cx,
            );
            self.visual_focus.focus(window, cx);
            return;
        }
        let template = format!("\\textcolor{{{color}}}{{}}");
        self.insert_symbol_template(color, &template, window, cx);
    }

    pub(crate) fn set_editor_align(&mut self, align: EditorAlign, cx: &mut Context<Self>) {
        if self.editor_align != align {
            self.editor_align = align;
            self.persist_preferences(cx);
            cx.notify();
        }
    }

    pub(crate) fn toggle_eq_number(&mut self, cx: &mut Context<Self>) {
        self.show_eq_number = !self.show_eq_number;
        self.persist_preferences(cx);
        cx.notify();
    }

    pub(crate) fn toggle_vertical_rail(&mut self, cx: &mut Context<Self>) {
        self.vertical_rail_visible = !self.vertical_rail_visible;
        self.persist_preferences(cx);
        cx.notify();
    }

    pub(super) fn maybe_open_empty_chemistry_at_cursor(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(prev_idx) = self.visual_cursor.index.checked_sub(1) else {
            self.visual_focus.focus(window, cx);
            return;
        };
        let mut chem_path = self.visual_cursor.row_path.clone();
        chem_path.push(PathStep::RowChild(prev_idx));
        let is_empty_chem = self
            .preview_ast
            .as_ref()
            .and_then(|ast| node_at_path(ast, &chem_path))
            .is_some_and(
                |node| matches!(node, MathNode::Chemistry(expr) if expr.trim().is_empty()),
            );
        if is_empty_chem {
            self.edit_chemistry(chem_path, window, cx);
        } else {
            self.visual_focus.focus(window, cx);
        }
    }

    pub(super) fn insert_visual_fraction(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let range = self.visual_range();
        self.apply_visual_mutation(
            |ast, cursor| insert_fraction(ast, cursor, range.as_ref()),
            window,
            cx,
        );
        self.visual_focus.focus(window, cx);
    }

    pub(super) fn handle_matrix_edit_op(
        &mut self,
        op: MatrixEditOp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.can_edit_visual(cx) {
            self.apply_visual_mutation(
                |ast, cursor| {
                    let _ = mutate_enclosing_matrix(ast, cursor, op);
                },
                window,
                cx,
            );
            self.visual_focus.focus(window, cx);
        }
    }
}
