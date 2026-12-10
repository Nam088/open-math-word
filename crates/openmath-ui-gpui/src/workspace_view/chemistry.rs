use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{AppContext as _, Context, Entity, SharedString, Subscription, Window};
use openmath_domain::MathNode;

use crate::preview_view::{ChemistryEditView, PreviewTab};
use crate::visual_editor::{PathStep, node_at_path, node_at_path_mut};

use super::EquationWorkspace;

pub(super) struct ChemistryEdit {
    path: Vec<PathStep>,
    source: SharedString,
    input: Entity<InputState>,
    rejected_input: Option<(SharedString, SharedString)>,
    _input_subscription: Subscription,
}

impl ChemistryEdit {
    pub(super) fn view(&self) -> ChemistryEditView<'_> {
        ChemistryEditView {
            path: &self.path,
            input: &self.input,
            error: self
                .rejected_input
                .as_ref()
                .map(|(_, message)| message.as_ref()),
        }
    }

    pub(super) fn is_for_source(&self, source: &str) -> bool {
        self.source.as_ref() == source
    }
}

impl EquationWorkspace {
    pub(super) fn edit_chemistry(
        &mut self,
        path: Vec<PathStep>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.chemistry_edit.is_some()
            || self.preview_tab != PreviewTab::Visual
            || !self.can_edit_visual(cx)
        {
            return;
        }
        let Some(MathNode::Chemistry(expression)) = self
            .preview_ast
            .as_ref()
            .and_then(|ast| node_at_path(ast, &path))
        else {
            return;
        };
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Ví dụ 2H2 + O2 -> 2H2O")
                .default_value(expression.as_str().to_owned())
        });
        let subscription =
            cx.subscribe_in(
                &input,
                window,
                |workspace, _, event, window, cx| match event {
                    InputEvent::PressEnter { .. } => workspace.save_chemistry(window, cx),
                    InputEvent::Change => {
                        if let Some(edit) = &mut workspace.chemistry_edit
                            && edit.rejected_input.as_ref().is_some_and(|(rejected, _)| {
                                edit.input.read(cx).value() != *rejected
                            })
                        {
                            edit.rejected_input = None;
                            cx.notify();
                        }
                    }
                    _ => {}
                },
            );
        self.chemistry_edit = Some(ChemistryEdit {
            path,
            source: self.editor.read(cx).value(),
            input: input.clone(),
            rejected_input: None,
            _input_subscription: subscription,
        });
        input.update(cx, |state, cx| {
            state.focus(window, cx);
            state.select_all(window, cx);
        });
        cx.notify();
    }

    pub(super) fn save_chemistry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.chemistry_edit.as_ref() else {
            return;
        };
        if !edit.is_for_source(&self.editor.read(cx).value()) || !self.can_edit_visual(cx) {
            self.cancel_chemistry(window, cx);
            return;
        }
        let value = edit.input.read(cx).value();
        let expression = value.trim();
        let Some(MathNode::Chemistry(original)) = self
            .preview_ast
            .as_ref()
            .and_then(|ast| node_at_path(ast, &edit.path))
        else {
            self.cancel_chemistry(window, cx);
            return;
        };
        if !expression.is_empty() && expression == original.trim() {
            self.cancel_chemistry(window, cx);
            return;
        }
        if let Err(error) = self.validate_chemistry(expression) {
            if let Some(edit) = &mut self.chemistry_edit {
                edit.rejected_input = Some((value, error));
            }
            cx.notify();
            return;
        }
        if let Some(edit) = self.chemistry_edit.take() {
            self.apply_visual_mutation(
                |ast, _| {
                    if let Some(MathNode::Chemistry(current)) = node_at_path_mut(ast, &edit.path) {
                        *current = expression.to_owned();
                    }
                },
                window,
                cx,
            );
        }
        self.visual_focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn cancel_chemistry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.chemistry_edit.take().is_some() {
            self.visual_focus.focus(window, cx);
            cx.notify();
        }
    }

    fn validate_chemistry(&self, expression: &str) -> Result<(), SharedString> {
        if expression.is_empty() {
            return Err("Nhập công thức hóa học".into());
        }
        let source = format!(r"\ce{{{expression}}}");
        let preview = self
            .services
            .build_live_preview(&source)
            .map_err(|error| SharedString::from(error.to_string()))?;
        if matches!(preview.ast, Some(MathNode::Chemistry(parsed)) if parsed == expression) {
            Ok(())
        } else {
            Err("Kiểm tra các dấu ngoặc trong công thức hóa học".into())
        }
    }
}
