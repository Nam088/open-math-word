//! Several equations open at once, one per tab, and the right-click menus for the tabs and
//! the 2D editor.
//!
//! Only the active tab lives in the editor. Switching tabs stashes the editor's LaTeX and the
//! 2D undo history into the tab being left and loads the other tab's, so every existing
//! action keeps working on "the current equation" unchanged.

use gpui_kit::assets::IconName;
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::{Icon, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, WeakEntity, Window, div, px,
};
use openmath_domain::CopyFormat;

use super::EditorVAlign;
use super::EquationWorkspace;
use crate::design::Design;
use crate::i18n::{fmt as tr_fmt, tr};
use crate::preview_view::PreviewTab;
use crate::tool_dialogs::ActiveDialog;
use crate::visual_editor::{EditorAlign, VisualHistory};
use openmath_domain::MathFontChoice;

/// How a tab shows its equation: the canvas toolbar settings that belong to one equation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TabView {
    preview_tab: PreviewTab,
    math_font: MathFontChoice,
    zoom_percent: u16,
    align: EditorAlign,
    valign: EditorVAlign,
    eq_number: bool,
    vertical_rail: bool,
}

/// One open equation. The active tab's content is in the editor, not here.
#[derive(Debug, Clone, Default)]
pub(crate) struct DocTab {
    /// Number shown in the tab title ("Công thức 3"); never reused while the app runs.
    pub(crate) number: usize,
    pub(crate) latex: String,
    pub(crate) history: VisualHistory,
    /// `None` until the tab is first left; it then opens the way it was shown.
    pub(crate) view: Option<TabView>,
}

impl DocTab {
    pub(crate) fn first() -> Self {
        Self {
            number: 1,
            ..Self::default()
        }
    }
}

type WsAction = fn(&mut EquationWorkspace, &mut Window, &mut Context<EquationWorkspace>);

/// Menu entry that runs `action` on the workspace.
fn ws_item(
    ws: &WeakEntity<EquationWorkspace>,
    label: &'static str,
    icon: Option<IconName>,
    action: impl Fn(&mut EquationWorkspace, &mut Window, &mut Context<EquationWorkspace>) + 'static,
) -> PopupMenuItem {
    let ws = ws.clone();
    let item = PopupMenuItem::new(label).on_click(move |_, window, cx| {
        let _ = ws.update(cx, |this, cx| action(this, window, cx));
    });
    match icon {
        Some(icon) => item.icon(Icon::new(icon)),
        None => item,
    }
}

impl EquationWorkspace {
    fn current_view(&self) -> TabView {
        TabView {
            preview_tab: self.preview_tab,
            math_font: self.math_font,
            zoom_percent: self.preview_zoom_percent,
            align: self.editor_align,
            valign: self.editor_valign,
            eq_number: self.show_eq_number,
            vertical_rail: self.vertical_rail_visible,
        }
    }

    /// Shows a tab the way it was left. Not written to preferences: those keep the
    /// defaults new windows start with.
    fn apply_view(&mut self, view: TabView, window: &mut Window, cx: &mut Context<Self>) {
        self.math_font = view.math_font;
        self.preview_zoom_percent = view.zoom_percent;
        self.editor_align = view.align;
        self.editor_valign = view.valign;
        self.show_eq_number = view.eq_number;
        self.vertical_rail_visible = view.vertical_rail;
        self.select_preview_tab(view.preview_tab, window, cx);
    }

    /// Saves the editor's equation, 2D history and view settings into the active tab.
    fn stash_active_doc(&mut self, cx: &mut Context<Self>) {
        let latex = self.current_latex(cx);
        let view = self.current_view();
        if let Some(tab) = self.doc_tabs.get_mut(self.active_doc) {
            tab.latex = latex;
            tab.history = std::mem::take(&mut self.visual_history);
            tab.view = Some(view);
        }
    }

    /// Loads tab `idx` into the editor without stashing anything first.
    fn open_doc(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some((latex, view)) = self.doc_tabs.get(idx).map(|t| (t.latex.clone(), t.view)) else {
            return;
        };
        self.active_doc = idx;
        // A tab never shown yet keeps the current settings, so a new tab looks like its opener.
        if let Some(view) = view {
            self.apply_view(view, window, cx);
        }
        self.load_latex(&latex, window, cx);
        // `load_latex` may record the previous tab's formula as an undo step: drop it.
        self.visual_history = std::mem::take(&mut self.doc_tabs[idx].history);
        cx.notify();
    }

    pub(crate) fn switch_doc(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        if idx == self.active_doc || idx >= self.doc_tabs.len() {
            return;
        }
        self.stash_active_doc(cx);
        self.open_doc(idx, window, cx);
    }

    /// Opens a new tab holding `latex`, right after the current one.
    pub(crate) fn new_doc(&mut self, latex: String, window: &mut Window, cx: &mut Context<Self>) {
        self.doc_counter += 1;
        let at = (self.active_doc + 1).min(self.doc_tabs.len());
        self.doc_tabs.insert(
            at,
            DocTab {
                number: self.doc_counter,
                latex,
                history: VisualHistory::default(),
                view: None,
            },
        );
        self.switch_doc(at, window, cx);
    }

    fn duplicate_doc(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        let latex = if idx == self.active_doc {
            self.current_latex(cx)
        } else {
            self.doc_tabs
                .get(idx)
                .map(|t| t.latex.clone())
                .unwrap_or_default()
        };
        self.new_doc(latex, window, cx);
    }

    pub(crate) fn close_doc(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        if idx >= self.doc_tabs.len() {
            return;
        }
        if self.doc_tabs.len() == 1 {
            // Closing the last tab leaves one empty equation, as editors do.
            self.load_latex("", window, cx);
            self.visual_history = VisualHistory::default();
            return;
        }
        self.doc_tabs.remove(idx);
        if idx == self.active_doc {
            let next = idx.min(self.doc_tabs.len() - 1);
            self.open_doc(next, window, cx);
        } else {
            if idx < self.active_doc {
                self.active_doc -= 1;
            }
            cx.notify();
        }
    }

    fn close_other_docs(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.switch_doc(idx, window, cx);
        let keep = self.doc_tabs.remove(self.active_doc);
        self.doc_tabs = vec![keep];
        self.active_doc = 0;
        cx.notify();
    }

    fn close_docs_right(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_doc > idx {
            self.switch_doc(idx, window, cx);
        }
        self.doc_tabs.truncate(idx + 1);
        cx.notify();
    }

    /// The open equations as a row of segment-style tabs: the same shape, height and type as the
    /// canvas view switcher below it, so the editor's headers read as one family.
    pub(super) fn render_doc_tabs(&self, cx: &mut Context<Self>) -> AnyElement {
        let m = tr(cx);
        let design = Design::get(cx);
        let ws = cx.entity().downgrade();
        let hover = design.hover;
        let single = self.doc_tabs.len() == 1;

        let mut strip = h_flex()
            .id("doc-tabs")
            .flex_1()
            .min_w_0()
            .gap(px(2.))
            .overflow_x_scroll();

        for (idx, tab) in self.doc_tabs.iter().enumerate() {
            let selected = idx == self.active_doc;
            let group: SharedString = format!("doc-tab-{idx}").into();
            let number = tab.number.to_string();
            let title = tr_fmt(&m.editor.tab_title_fmt, &[("n", number.as_str())]);

            let close = div()
                .id(("doc-tab-close", idx))
                .flex_shrink_0()
                .size(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.))
                .text_color(design.text3)
                // Shown on the current tab and on hover, like editor tabs: the row stays quiet.
                .when(!selected, |c| c.opacity(0.))
                .group_hover(group.clone(), |s| s.opacity(1.))
                .hover(move |s| s.bg(hover))
                .child(Icon::new(IconName::Close).with_size(px(12.)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.close_doc(idx, window, cx);
                }));

            let mut item = h_flex()
                .id(("doc-tab", idx))
                .group(group)
                .flex_shrink_0()
                .h(px(28.))
                .pl(px(12.))
                .pr(px(if single { 12. } else { 6. }))
                .gap(px(6.))
                .rounded(px(6.))
                .text_size(px(13.))
                .cursor_pointer()
                .child(div().whitespace_nowrap().child(title))
                // A lone tab has nothing to close into: no button, no empty slot.
                .when(!single, |row| row.child(close))
                .on_click(cx.listener(move |this, _, window, cx| this.switch_doc(idx, window, cx)));
            item = if selected {
                let item = item
                    .bg(design.surface)
                    .text_color(if design.is_hc {
                        design.accent_text
                    } else {
                        design.text
                    })
                    .font_weight(FontWeight::MEDIUM);
                if design.is_hc {
                    item.border_1().border_color(design.accent_line)
                } else if design.is_dark {
                    item
                } else {
                    item.shadow(vec![design.drop_shadow(1., 2.)])
                }
            } else {
                item.text_color(design.text2).hover(move |s| s.bg(hover))
            };

            let ws = ws.clone();
            strip = strip.child(item.context_menu(move |menu, _, _| {
                menu.item(ws_item(
                    &ws,
                    m.editor.tab_new.as_str(),
                    Some(IconName::Plus),
                    |t, w, cx| {
                        t.new_doc(String::new(), w, cx);
                    },
                ))
                .item(ws_item(
                    &ws,
                    m.editor.tab_duplicate.as_str(),
                    Some(IconName::CopyPlus),
                    move |t, w, cx| t.duplicate_doc(idx, w, cx),
                ))
                .separator()
                .item(ws_item(
                    &ws,
                    m.editor.tab_close.as_str(),
                    Some(IconName::Close),
                    move |t, w, cx| t.close_doc(idx, w, cx),
                ))
                .item(ws_item(
                    &ws,
                    m.editor.tab_close_others.as_str(),
                    None,
                    move |t, w, cx| t.close_other_docs(idx, w, cx),
                ))
                .item(ws_item(
                    &ws,
                    m.editor.tab_close_right.as_str(),
                    None,
                    move |t, w, cx| t.close_docs_right(idx, w, cx),
                ))
            }));
        }

        let add = design
            .icon_button(
                "doc-tab-new",
                IconName::Plus,
                m.editor.tab_new.as_str(),
                28.,
            )
            .on_click(cx.listener(|this, _, window, cx| this.new_doc(String::new(), window, cx)));

        h_flex()
            .w_full()
            .items_center()
            .gap(px(4.))
            .child(strip.child(add))
            .into_any_element()
    }

    /// Right-click menu of the 2D editor: every action on the current equation in one place.
    pub(super) fn editor_context_menu(
        &self,
        cx: &mut Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
        let ws = cx.entity().downgrade();
        let m = tr(cx);
        let e = &m.editor;
        let numbered = self.show_eq_number;
        let align = self.editor_align;
        move |menu, window, cx| {
            let copy_as = {
                let ws = ws.clone();
                move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
                    let copy = |label: &'static str, format: CopyFormat| {
                        ws_item(&ws, label, None, move |t, _, cx| t.trigger_copy(format, cx))
                    };
                    menu.item(copy("LaTeX", CopyFormat::Latex))
                        .item(copy("MathML", CopyFormat::MathMl))
                        .item(copy("OMML (Word)", CopyFormat::Omml))
                        .item(copy("SVG", CopyFormat::Svg))
                }
            };
            let align_menu = {
                let ws = ws.clone();
                move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
                    let pick = |label: &'static str, value: EditorAlign| {
                        ws_item(&ws, label, None, move |t, _, cx| {
                            t.set_editor_align(value, cx)
                        })
                        .checked(align == value)
                    };
                    menu.item(pick(e.ctx_align_left.as_str(), EditorAlign::Left))
                        .item(pick(e.ctx_align_center.as_str(), EditorAlign::Center))
                        .item(pick(e.ctx_align_right.as_str(), EditorAlign::Right))
                }
            };
            let actions: [(&'static str, Option<IconName>, WsAction); 6] = [
                (e.ctx_undo.as_str(), Some(IconName::Undo2), |t, w, cx| {
                    t.undo_visual(w, cx)
                }),
                (e.ctx_redo.as_str(), Some(IconName::Redo2), |t, w, cx| {
                    t.redo_visual(w, cx)
                }),
                (e.ctx_cut.as_str(), Some(IconName::Scissors), |t, w, cx| {
                    t.copy_visual_selection(true, w, cx);
                }),
                (e.ctx_copy.as_str(), Some(IconName::Copy), |t, w, cx| {
                    t.copy_visual_selection(false, w, cx);
                }),
                (
                    e.ctx_paste.as_str(),
                    Some(IconName::ClipboardPaste),
                    |t, w, cx| {
                        t.paste_in_visual_editor(w, cx);
                    },
                ),
                (
                    e.ctx_select_all.as_str(),
                    Some(IconName::SquareDashedMousePointer),
                    |t, _, cx| {
                        t.select_all_visual(cx);
                    },
                ),
            ];
            let mut menu = menu;
            for (idx, (label, icon, action)) in actions.into_iter().enumerate() {
                if idx == 2 {
                    menu = menu.separator();
                }
                menu = menu.item(ws_item(&ws, label, icon, action));
            }
            menu.separator()
                .submenu(e.ctx_copy_as.as_str(), window, cx, copy_as)
                .item(ws_item(
                    &ws,
                    e.ctx_insert_word.as_str(),
                    Some(IconName::FileInput),
                    |t, _, cx| {
                        t.trigger_primary_insert(cx);
                    },
                ))
                .item(ws_item(
                    &ws,
                    e.ctx_update_word.as_str(),
                    Some(IconName::RefreshCw),
                    |t, _, cx| {
                        t.trigger_office_update(cx);
                    },
                ))
                .item(ws_item(
                    &ws,
                    e.ctx_read_word.as_str(),
                    Some(IconName::FileOutput),
                    |t, w, cx| {
                        t.read_from_office(w, cx);
                    },
                ))
                .item(ws_item(
                    &ws,
                    e.ctx_paste_clipboard.as_str(),
                    Some(IconName::Clipboard),
                    |t, w, cx| {
                        t.read_from_clipboard(w, cx);
                    },
                ))
                .separator()
                .item(ws_item(&ws, e.ctx_new_line.as_str(), None, |t, w, cx| {
                    t.insert_new_equation_line(w, cx);
                }))
                .item(
                    ws_item(
                        &ws,
                        e.ctx_eq_number.as_str(),
                        Some(IconName::Hash),
                        |t, _, cx| {
                            t.toggle_eq_number(cx);
                        },
                    )
                    .checked(numbered),
                )
                .submenu(e.ctx_align.as_str(), window, cx, align_menu)
                .separator()
                .item(ws_item(
                    &ws,
                    e.ctx_save_snippet.as_str(),
                    Some(IconName::Bookmark),
                    |t, w, cx| {
                        t.open_dialog(ActiveDialog::SaveTemplate, w, cx);
                    },
                ))
                .item(ws_item(
                    &ws,
                    e.ctx_graph.as_str(),
                    Some(IconName::ChartSpline),
                    |t, w, cx| {
                        t.toggle_graph_view(w, cx);
                    },
                ))
                .item(ws_item(
                    &ws,
                    e.ctx_circuit.as_str(),
                    Some(IconName::CircuitBoard),
                    |t, w, cx| {
                        t.open_dialog(ActiveDialog::Circuit, w, cx);
                    },
                ))
                .item(ws_item(
                    &ws,
                    e.tab_new.as_str(),
                    Some(IconName::Plus),
                    |t, w, cx| {
                        t.new_doc(String::new(), w, cx);
                    },
                ))
                .separator()
                .item(
                    ws_item(
                        &ws,
                        e.ctx_clear.as_str(),
                        Some(IconName::Eraser),
                        |t, w, cx| {
                            t.load_latex("", w, cx);
                        },
                    )
                    .danger(),
                )
        }
    }
}
