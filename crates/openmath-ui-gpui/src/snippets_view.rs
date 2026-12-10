use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::scroll::{Scrollable, ScrollableElement as _};
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, Context, Div, ElementId, Entity, Focusable as _, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Role,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, Window, div, px, relative,
};
use openmath_app::AppServices;
use openmath_domain::{HistoryEntry, MathNode, OfficeTarget, Snippet};

use crate::design::{Design, MATH_FONT, MONO_FONT};
use crate::i18n::{Messages, fmt, tr};
use crate::math_render::{MathRenderStyle, fit_font_px, render_math_ast};
use crate::palette_view::{RibbonTab, ensure_preset_preview_cache};
use crate::preview_view::WorkspaceChromeSnapshot;
use crate::text_util::truncate_chars;
use crate::tool_dialogs::ActiveDialog;
use crate::workspace_view::{EquationWorkspace, StatusLevel};

const HISTORY_EMPTY_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor">
  <path d="M10 4a6 6 0 1 1-5.98 5.54.5.5 0 1 0-1-.08L3 10a7 7 0 1 0 2-4.9V3.5a.5.5 0 0 0-1 0v3c0 .28.22.5.5.5h3a.5.5 0 0 0 0-1H5.53c1.1-1.23 2.7-2 4.47-2m0 2.5a.5.5 0 0 0-1 0v4c0 .28.22.5.5.5h3a.5.5 0 0 0 0-1H10z"/>
</svg>"#;

const LIBRARY_EMPTY_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor">
  <path d="M2 3.5C2 2.67 2.67 2 3.5 2h1C5.33 2 6 2.67 6 3.5v12.98c0 .83-.67 1.5-1.5 1.5h-1a1.5 1.5 0 0 1-1.5-1.5zM3.5 3a.5.5 0 0 0-.5.5v12.98c0 .28.22.5.5.5h1a.5.5 0 0 0 .5-.5V3.5a.5.5 0 0 0-.5-.5zm3.5.5C7 2.67 7.67 2 8.5 2h1c.83 0 1.5.67 1.5 1.5v12.98c0 .83-.67 1.5-1.5 1.5h-1a1.5 1.5 0 0 1-1.5-1.5zM8.5 3a.5.5 0 0 0-.5.5v12.98c0 .28.22.5.5.5h1a.5.5 0 0 0 .5-.5V3.5a.5.5 0 0 0-.5-.5zm7.22 3.16a1.5 1.5 0 0 0-1.87-1.1l-.75.2A1.5 1.5 0 0 0 12.04 7l2 9.8c.18.84 1.02 1.36 1.84 1.15l.99-.25c.79-.2 1.27-1 1.1-1.78zM14.12 6a.5.5 0 0 1 .62.37L17 16.14a.5.5 0 0 1-.37.6l-.98.25a.5.5 0 0 1-.61-.39l-2-9.8a.5.5 0 0 1 .35-.58z"/>
</svg>"#;

const UPLOAD_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor">
  <path d="M15 3a.5.5 0 0 0 .09-.99H4a.5.5 0 0 0-.09.98L4 3zM9.5 18a.5.5 0 0 0 .5-.41V5.7l3.64 3.65c.17.18.44.2.64.06l.07-.06a.5.5 0 0 0 .06-.63l-.06-.07-4.5-4.5A.5.5 0 0 0 9.6 4h-.1a.5.5 0 0 0-.4.19L4.64 8.65a.5.5 0 0 0 .64.76l.07-.06L9 5.71V17.5c0 .28.22.5.5.5"/>
</svg>"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SidebarTab {
    Snippets,
    History,
}

impl SidebarTab {
    const fn id(self) -> &'static str {
        match self {
            Self::Snippets => "sidebar-tab-snippets",
            Self::History => "sidebar-tab-history",
        }
    }

    fn label(self, m: &'static Messages) -> &'static str {
        match self {
            Self::Snippets => m.snippets.tab_templates.as_str(),
            Self::History => m.snippets.tab_history.as_str(),
        }
    }
}

pub(crate) struct SidebarHandlers<T> {
    pub(crate) select_tab: fn(&mut T, SidebarTab, &mut Window, &mut Context<T>),
    pub(crate) close: fn(&mut T, &mut Window, &mut Context<T>),
    pub(crate) save: fn(&mut T, &mut Window, &mut Context<T>),
    pub(crate) load: fn(&mut T, &str, &mut Window, &mut Context<T>),
    pub(crate) delete: fn(&mut T, &str, &mut Context<T>),
    pub(crate) export_json: fn(&mut T, &mut Window, &mut Context<T>),
    pub(crate) import_json: fn(&mut T, &mut Window, &mut Context<T>),
}

#[derive(Default)]
pub(crate) struct SidebarPreviews {
    formulas: HashMap<String, Option<MathNode>>,
    save_open: Rc<Cell<bool>>,
    selected_snippet: Rc<RefCell<Option<String>>>,
    selected_history: Rc<RefCell<Option<String>>>,
}

impl SidebarPreviews {
    pub(crate) fn dismiss_save(&self) {
        self.save_open.set(false);
    }

    fn retain_current(&mut self, snippets: &[Snippet], history: &[HistoryEntry]) {
        if self.formulas.len() <= snippets.len() + history.len() {
            return;
        }
        let current: HashSet<&str> = snippets
            .iter()
            .map(|item| item.latex.as_str())
            .chain(history.iter().map(|item| item.latex.as_str()))
            .collect();
        self.formulas
            .retain(|latex, _| current.contains(latex.as_str()));
    }

    fn render(&mut self, latex: &str, services: &AppServices, design: Design) -> AnyElement {
        self.render_sized(latex, services, design, None)
    }

    /// Like `render`, but shrinks the formula to fit `fit_px` when given (library cards).
    fn render_sized(
        &mut self,
        latex: &str,
        services: &AppServices,
        design: Design,
        fit_px: Option<f32>,
    ) -> AnyElement {
        if !self.formulas.contains_key(latex) {
            let ast = services
                .build_live_preview(latex)
                .ok()
                .and_then(|preview| preview.ast);
            self.formulas.insert(latex.to_owned(), ast);
        }

        let preview = match self.formulas.get(latex).and_then(Option::as_ref) {
            Some(ast) => {
                let font_px = fit_px.map_or(17.0, |w| fit_font_px(ast, w, 15.0, 9.5));
                render_math_ast(ast, MathRenderStyle::new(design, font_px, MATH_FONT))
            }
            None => div()
                .font_family(MONO_FONT)
                .text_size(px(12.0))
                .text_color(design.text2)
                .child(truncate_chars(latex, 44))
                .into_any_element(),
        };
        div()
            .w_full()
            .min_w_0()
            // Clips long formulas horizontally; the vertical padding leaves room for glyph ink
            // (integral tails, radical hooks) that overshoots its layout box.
            .overflow_hidden()
            .py(px(3.0))
            .font_family(MATH_FONT)
            .flex()
            .when(fit_px.is_some(), |el| el.justify_center())
            .child(preview)
            .into_any_element()
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_sidebar_panel<T: Render>(
    active_tab: SidebarTab,
    snippets: &[Snippet],
    history: &[HistoryEntry],
    title_input: &Entity<InputState>,
    history_search_input: &Entity<InputState>,
    snippet_search_input: &Entity<InputState>,
    previews: &mut SidebarPreviews,
    services: &AppServices,
    current_latex: &str,
    handlers: &SidebarHandlers<T>,
    cx: &mut Context<T>,
) -> impl IntoElement {
    ensure_preset_preview_cache(services, cx);
    let design = Design::get(cx);
    let m = tr(cx);
    let chrome = cx
        .try_global::<WorkspaceChromeSnapshot>()
        .copied()
        .unwrap_or_default();
    let host_label = match chrome.office_target {
        OfficeTarget::Word => m.common.word.as_str(),
        OfficeTarget::PowerPoint => m.common.powerpoint.as_str(),
    };
    previews.retain_current(snippets, history);

    let select_tab = handlers.select_tab;
    let close = handlers.close;
    let tabs = h_flex()
        .id("library-tabs")
        .role(Role::TabList)
        .flex_shrink_0()
        .px(px(8.0))
        .pt(px(4.0))
        .gap(px(4.0))
        .children(
            [SidebarTab::Snippets, SidebarTab::History]
                .into_iter()
                .map(|tab| {
                    let selected = tab == active_tab;
                    let label = tab.label(m);
                    div()
                        .relative()
                        .child(
                            sidebar_button(tab.id(), design, cx)
                                .role(Role::Tab)
                                .accessibility_label(label)
                                .h(px(36.0))
                                .px(px(10.0))
                                .text_color(if selected { design.text } else { design.text2 })
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(if selected {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .child(label),
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    select_tab(this, tab, window, cx);
                                })),
                        )
                        .when(selected, |tab| {
                            tab.child(
                                div()
                                    .absolute()
                                    .left(px(10.0))
                                    .right(px(10.0))
                                    .bottom_0()
                                    .h(px(3.0))
                                    .rounded(px(2.0))
                                    .bg(design.accent_text),
                            )
                        })
                }),
        );

    let body = if chrome.library_loading {
        v_flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .border_t_1()
            .border_color(design.stroke)
            .child(render_library_skeleton(design))
    } else {
        match active_tab {
            SidebarTab::Snippets => {
                let query = snippet_search_input.read(cx).value().trim().to_lowercase();
                let matches: Vec<_> = snippets
                    .iter()
                    .filter(|snippet| {
                        query.is_empty()
                            || snippet.title.to_lowercase().contains(&query)
                            || snippet.latex.to_lowercase().contains(&query)
                    })
                    .collect();
                let selected_snippet = Rc::clone(&previews.selected_snippet);
                let selected_id = selected_snippet
                    .borrow()
                    .as_ref()
                    .and_then(|id| matches.iter().find(|item| *id == item.id))
                    .or_else(|| matches.iter().find(|item| item.latex == current_latex))
                    .or_else(|| matches.first())
                    .map(|item| item.id.as_str());
                let controls = sidebar_controls(design)
                    .child(search_input(
                        snippet_search_input,
                        m.snippets.search_templates.as_str(),
                        design,
                    ))
                    .child(render_save_control(
                        title_input,
                        previews,
                        handlers,
                        design,
                        cx,
                    ));

                let rows = if matches.is_empty() {
                    if snippets.is_empty() && query.is_empty() {
                        render_empty_snippets_state(handlers, design, cx)
                    } else {
                        empty_sidebar_list(m.snippets.empty_search_templates.as_str(), design)
                            .into_any_element()
                    }
                } else {
                    // Two-column grid of formula cards (AxMath-style gallery).
                    sidebar_list("snippets-scroll")
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap(px(6.0))
                                .children(matches.into_iter().map(|snippet| {
                                    render_snippet_row(
                                        snippet,
                                        selected_id == Some(snippet.id.as_str()),
                                        &selected_snippet,
                                        previews.render_sized(
                                            &snippet.latex,
                                            services,
                                            design,
                                            Some(CARD_FORMULA_PX),
                                        ),
                                        handlers,
                                        design,
                                        cx,
                                    )
                                })),
                        )
                        .into_any_element()
                };
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(controls)
                    .child(rows)
            }
            SidebarTab::History => {
                let query = history_search_input.read(cx).value().trim().to_string();
                let rows = if history.is_empty() {
                    if query.is_empty() {
                        render_empty_history_state(handlers, design, cx)
                    } else {
                        empty_sidebar_list(m.snippets.empty_search_history.as_str(), design)
                            .into_any_element()
                    }
                } else {
                    let now_secs = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map_or(0, |d| d.as_secs());
                    let selected_history = Rc::clone(&previews.selected_history);
                    let selected_id = selected_history
                        .borrow()
                        .as_ref()
                        .and_then(|id| history.iter().find(|item| *id == item.id))
                        .or_else(|| history.iter().find(|item| item.latex == current_latex))
                        .or_else(|| history.first())
                        .map(|item| item.id.clone());

                    let mut list = sidebar_list("history-scroll");
                    let mut current_group: Option<&'static str> = None;

                    for (index, item) in history.iter().enumerate() {
                        let group = history_date_group(item.timestamp_unix_secs, now_secs, m);
                        if current_group != Some(group) {
                            current_group = Some(group);
                            list = list.child(
                                div()
                                    .flex_shrink_0()
                                    .px(px(10.0))
                                    .pt(px(8.0))
                                    .pb(px(2.0))
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(design.text2)
                                    .child(group),
                            );
                        }
                        let is_selected = selected_id.as_deref() == Some(item.id.as_str());
                        let preview = previews.render(&item.latex, services, design);
                        list = list.child(render_history_row(
                            index,
                            item,
                            host_label,
                            is_selected,
                            &selected_history,
                            preview,
                            handlers,
                            design,
                            cx,
                        ));
                    }
                    list.into_any_element()
                };
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(sidebar_controls(design).child(search_input(
                        history_search_input,
                        m.snippets.search_history.as_str(),
                        design,
                    )))
                    .child(rows)
            }
        }
    };

    design
        .card()
        .size_full()
        .flex()
        .flex_col()
        .min_h_0()
        .min_w_0()
        .overflow_hidden()
        .child(
            h_flex()
                .flex_shrink_0()
                .pl(px(14.0))
                .pr(px(6.0))
                .pt(px(10.0))
                .gap(px(4.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(15.0))
                        .line_height(px(22.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(m.snippets.title.as_str()),
                )
                .child(render_library_menu(handlers, design, cx))
                .child(
                    sidebar_icon_button(
                        "close-sidebar",
                        include_bytes!("snippets_view/icons/close.svg"),
                        m.snippets.close_sidebar.as_str(),
                        32.0,
                        design,
                        cx,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| close(this, window, cx))),
                ),
        )
        .child(tabs)
        .child(body)
}

fn sidebar_button(id: impl Into<ElementId>, design: Design, cx: &gpui_kit::App) -> Button {
    Button::new(id)
        .custom(
            ButtonCustomVariant::new(cx)
                .foreground(design.text.into())
                .hover(design.hover.into())
                .active(design.subtle.into()),
        )
        .rounded(px(4.0))
}

fn library_icon(svg: &[u8]) -> Icon {
    Icon::default().data(svg).size(px(16.0))
}

fn sidebar_icon_button(
    id: impl Into<ElementId>,
    icon: &[u8],
    label: &'static str,
    edge: f32,
    design: Design,
    cx: &gpui_kit::App,
) -> Button {
    sidebar_button(id, design, cx)
        .size(px(edge))
        .p_0()
        .child(library_icon(icon).text_color(design.text2))
        .tooltip(label)
        .accessibility_label(label)
}

fn render_library_menu<T: Render>(
    handlers: &SidebarHandlers<T>,
    design: Design,
    cx: &mut Context<T>,
) -> impl IntoElement {
    let m = tr(cx);
    let import = handlers.import_json;
    let export = handlers.export_json;
    let weak = cx.entity().downgrade();

    let trigger = sidebar_button("snippets-more", design, cx)
        .size(px(32.0))
        .p_0()
        .child(
            Icon::default()
                .data(include_bytes!("snippets_view/icons/more.svg"))
                .size(px(18.0))
                .text_color(design.text2),
        )
        .tooltip(m.snippets.more_tooltip.as_str())
        .accessibility_label(m.snippets.more_tooltip.as_str());

    Popover::new("snippets-more-popover")
        .appearance(false)
        .anchor(Anchor::TopRight)
        .offset(px(6.0))
        .trigger(trigger)
        .content(move |_, _, cx| {
            let popover = cx.entity().downgrade();
            let design = Design::get(cx);
            let m = tr(cx);
            let weak_import = weak.clone();
            let weak_export = weak.clone();
            let weak_clear = weak.clone();
            let p_import = popover.clone();
            let p_export = popover.clone();
            let p_clear = popover;

            v_flex()
                .id("library-more-menu")
                .w(px(250.0))
                .p(px(4.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(design.stroke)
                .bg(design.surface)
                .shadow(design.shadow16())
                .text_size(px(13.0))
                .line_height(px(20.0))
                .text_color(design.text)
                .role(Role::Menu)
                .aria_label(m.snippets.menu_aria.as_str())
                .child(
                    sidebar_button("library-menu-import", design, cx)
                        .role(Role::MenuItem)
                        .w_full()
                        .h(px(32.0))
                        .px(px(10.0))
                        .accessibility_label(m.snippets.menu_import_json.as_str())
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    library_icon(include_bytes!(
                                        "snippets_view/icons/import.svg"
                                    ))
                                    .text_color(design.text),
                                )
                                .child(div().flex_1().child(m.snippets.menu_import_json.as_str())),
                        )
                        .on_click(move |_, window, cx| {
                            if let Some(p) = p_import.upgrade() {
                                p.update(cx, |s, cx| s.dismiss(window, cx));
                            }
                            if let Some(view) = weak_import.upgrade() {
                                view.update(cx, |this, cx| import(this, window, cx));
                            }
                        }),
                )
                .child(
                    sidebar_button("library-menu-export", design, cx)
                        .role(Role::MenuItem)
                        .w_full()
                        .h(px(32.0))
                        .px(px(10.0))
                        .accessibility_label(m.snippets.menu_export_json.as_str())
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    library_icon(include_bytes!(
                                        "snippets_view/icons/export.svg"
                                    ))
                                    .text_color(design.text),
                                )
                                .child(div().flex_1().child(m.snippets.menu_export_json.as_str())),
                        )
                        .on_click(move |_, window, cx| {
                            if let Some(p) = p_export.upgrade() {
                                p.update(cx, |s, cx| s.dismiss(window, cx));
                            }
                            if let Some(view) = weak_export.upgrade() {
                                view.update(cx, |this, cx| export(this, window, cx));
                            }
                        }),
                )
                .child(div().w_full().h(px(1.0)).my(px(4.0)).bg(design.stroke))
                .child(
                    Button::new("library-menu-clear-history")
                        .custom(
                            ButtonCustomVariant::new(cx)
                                .foreground(design.destructive.into())
                                .hover(design.hover.into())
                                .active(design.subtle.into()),
                        )
                        .rounded(px(4.0))
                        .role(Role::MenuItem)
                        .w_full()
                        .h(px(32.0))
                        .px(px(10.0))
                        .text_color(design.destructive)
                        .accessibility_label(m.snippets.menu_clear_history.as_str())
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    library_icon(include_bytes!(
                                        "snippets_view/icons/delete.svg"
                                    ))
                                    .text_color(design.destructive),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .text_color(design.destructive)
                                        .child(m.snippets.menu_clear_history.as_str()),
                                ),
                        )
                        .on_click(move |_, window, cx| {
                            if let Some(p) = p_clear.upgrade() {
                                p.update(cx, |s, cx| s.dismiss(window, cx));
                            }
                            if let Some(view) = weak_clear.upgrade() {
                                view.update(cx, |this, cx| {
                                    if let Some(ws) =
                                        (this as &mut dyn Any).downcast_mut::<EquationWorkspace>()
                                    {
                                        ws.recent_history.clear();
                                        ws.status_level = StatusLevel::Ready;
                                        ws.status_message = tr(cx).status.cleared_history.as_str().into();
                                        cx.notify();
                                    }
                                });
                            }
                        }),
                )
        })
}

fn sidebar_controls(design: Design) -> Div {
    v_flex()
        .flex_shrink_0()
        .gap(px(8.0))
        .px(px(12.0))
        .py(px(10.0))
        .border_t_1()
        .border_color(design.stroke)
}

fn search_input(
    state: &Entity<InputState>,
    label: &'static str,
    design: Design,
) -> impl IntoElement {
    div()
        .relative()
        .h(px(30.0))
        .flex_shrink_0()
        .child(
            Input::new(state)
                .aria_label(label)
                .small()
                .size_full()
                .px(px(8.0))
                .py_0()
                .rounded(px(4.0))
                .border_color(design.stroke2)
                .bg(design.surface)
                .text_size(px(13.0))
                .prefix(
                    library_icon(include_bytes!("snippets_view/icons/search.svg"))
                        .text_color(design.text2),
                )
                .cleanable(true),
        )

}

fn render_save_control<T: Render>(
    title_input: &Entity<InputState>,
    previews: &SidebarPreviews,
    handlers: &SidebarHandlers<T>,
    design: Design,
    cx: &Context<T>,
) -> impl IntoElement {
    let m = tr(cx);
    let title_input = title_input.clone();
    let weak = cx.entity().downgrade();
    let save = handlers.save;
    let save_open = Rc::clone(&previews.save_open);
    let focus = title_input.read(cx).focus_handle(cx);
    let trigger_style = StyleRefinement::default().w_full();

    let trigger = sidebar_button("save-snippet", design, cx)
        .w_full()
        .h(px(32.0))
        .border_1()
        .border_color(design.stroke2)
        .accessibility_label(m.snippets.save_current.as_str())
        .child(
            h_flex()
                .gap(px(6.0))
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(library_icon(include_bytes!(
                    "snippets_view/icons/bookmark.svg"
                )))
                .child(m.snippets.save_current.as_str()),
        );
    Popover::new("save-snippet-popover")
        .anchor(Anchor::TopRight)
        .rounded(px(8.0))
        .border_color(design.stroke)
        .shadow(design.shadow16())
        .trigger_style(trigger_style)
        .open(save_open.get())
        .on_open_change(move |open, window, _| {
            save_open.set(*open);
            window.refresh();
        })
        .track_focus(&focus)
        .trigger(trigger)
        .content(move |_, _, cx| {
            let m = tr(cx);
            let weak = weak.clone();
            v_flex()
                .w(px(240.0))
                .gap(px(8.0))
                .child(
                    Input::new(&title_input)
                        .aria_label(m.snippets.save_title_placeholder.as_str())
                        .small()
                        .rounded(px(4.0))
                        .bg(design.surface)
                        .border_color(design.stroke2),
                )
                .child(
                    sidebar_button("confirm-save-snippet", design, cx)
                        .h(px(32.0))
                        .border_1()
                        .border_color(design.stroke2)
                        .label(m.snippets.save_confirm.as_str())
                        .on_click(move |_, window, cx| {
                            if let Some(view) = weak.upgrade() {
                                view.update(cx, |this, cx| save(this, window, cx));
                            }
                        }),
                )
        })
}

fn sidebar_list(id: &'static str) -> Scrollable<Div> {
    v_flex()
        .flex_1()
        .w_full()
        .min_h_0()
        .min_w_0()
        .gap(px(2.0))
        .px(px(6.0))
        .pb(px(6.0))
        .overflow_y_scrollbar()
        .id(id)
}

fn empty_sidebar_list(message: &'static str, design: Design) -> Div {
    div()
        .p(px(16.0))
        .text_size(px(13.0))
        .text_color(design.text3)
        .child(message)
}

fn render_empty_badge(svg: &[u8], design: Design) -> Div {
    div()
        .size(px(56.0))
        .rounded(px(28.0))
        .bg(design.subtle)
        .when(design.is_hc, |badge| {
            badge.border_1().border_color(design.stroke)
        })
        .mb(px(6.0))
        .flex()
        .items_center()
        .justify_center()
        .child(Icon::default().data(svg).size(px(32.0)).text_color(design.text2))
}

fn render_empty_history_state<T: Render>(
    handlers: &SidebarHandlers<T>,
    design: Design,
    cx: &Context<T>,
) -> AnyElement {
    let m = tr(cx);
    let select_tab = handlers.select_tab;
    v_flex()
        .id("empty-history-scroll")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .child(
            v_flex()
                .flex_shrink_0()
                .w_full()
                .my_auto()
                .items_center()
                .gap(px(6.0))
                .px(px(16.0))
                .py(px(16.0))
                .child(render_empty_badge(HISTORY_EMPTY_ICON, design))
                .child(
                    div()
                        .text_center()
                        .text_size(px(14.0))
                        .line_height(px(20.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(design.text)
                        .child(m.snippets.empty_history_title.as_str()),
                )
                .child(
                    div()
                        .max_w(px(280.0))
                        .text_center()
                        .text_size(px(13.0))
                        .text_color(design.text2)
                        .child(m.snippets.empty_history_desc.as_str()),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .justify_center()
                        .gap(px(8.0))
                        .mt(px(10.0))
                        .child(
                            sidebar_button("empty-history-open-presets", design, cx)
                                .h(px(32.0))
                                .px(px(12.0))
                                .border_1()
                                .border_color(design.stroke2)
                                .bg(design.surface)
                                .label(m.snippets.btn_open_presets.as_str())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if let Some(ws) =
                                        (this as &mut dyn Any).downcast_mut::<EquationWorkspace>()
                                    {
                                        ws.active_ribbon_tab = RibbonTab::QuickPresets;
                                        ws.ribbon_collapsed = false;
                                        cx.notify();
                                    } else {
                                        select_tab(this, SidebarTab::Snippets, window, cx);
                                    }
                                })),
                        ),
                ),
        )
        .into_any_element()
}

fn render_empty_snippets_state<T: Render>(
    handlers: &SidebarHandlers<T>,
    design: Design,
    cx: &Context<T>,
) -> AnyElement {
    let m = tr(cx);
    let save = handlers.save;
    let import_json = handlers.import_json;
    v_flex()
        .id("empty-snippets-scroll")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .child(
            v_flex()
                .flex_shrink_0()
                .w_full()
                .my_auto()
                .items_center()
                .gap(px(6.0))
                .px(px(16.0))
                .py(px(16.0))
                .child(render_empty_badge(LIBRARY_EMPTY_ICON, design))
                .child(
                    div()
                        .text_center()
                        .text_size(px(14.0))
                        .line_height(px(20.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(design.text)
                        .child(m.snippets.empty_templates_title.as_str()),
                )
                .child(
                    div()
                        .max_w(px(280.0))
                        .text_center()
                        .text_size(px(13.0))
                        .text_color(design.text2)
                        .child(m.snippets.empty_templates_desc.as_str()),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .justify_center()
                        .gap(px(8.0))
                        .mt(px(10.0))
                        .child(
                            Button::new("empty-snippets-save-current")
                                .primary()
                                .with_size(px(32.0))
                                .h(px(32.0))
                                .px(px(12.0))
                                .rounded(px(4.0))
                                .bg(design.accent)
                                .text_color(design.on_accent)
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_size(px(13.0))
                                        .child(m.snippets.save_current.as_str()),
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if let Some(ws) =
                                        (this as &mut dyn Any).downcast_mut::<EquationWorkspace>()
                                    {
                                        ws.active_dialog = ActiveDialog::SaveTemplate;
                                        cx.notify();
                                    } else {
                                        save(this, window, cx);
                                    }
                                })),
                        )
                        .child(
                            sidebar_button("empty-snippets-import", design, cx)
                                .h(px(32.0))
                                .px(px(12.0))
                                .border_1()
                                .border_color(design.stroke2)
                                .bg(design.surface)
                                .child(
                                    h_flex()
                                        .gap(px(6.0))
                                        .child(library_icon(UPLOAD_ICON).text_color(design.text))
                                        .child(m.snippets.btn_import_file.as_str()),
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    import_json(this, window, cx);
                                })),
                        ),
                ),
        )
        .into_any_element()
}

fn render_library_skeleton(design: Design) -> AnyElement {
    const TITLE_WIDTHS: [f32; 4] = [0.72, 0.58, 0.66, 0.44];
    sidebar_list("library-skeleton")
        .px(px(12.0))
        .py(px(8.0))
        .children(TITLE_WIDTHS.into_iter().map(|width_frac| {
            h_flex()
                .items_center()
                .gap(px(10.0))
                .py(px(8.0))
                .child(
                    div()
                        .size(px(40.0))
                        .flex_shrink_0()
                        .rounded(px(6.0))
                        .bg(design.seg)
                        .when(design.is_hc, |sq| {
                            sq.border_1().border_color(design.stroke)
                        }),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(6.0))
                        .child(
                            div()
                                .w(relative(width_frac))
                                .h(px(12.0))
                                .rounded(px(3.0))
                                .bg(design.seg)
                                .when(design.is_hc, |bar| {
                                    bar.border_1().border_color(design.stroke)
                                }),
                        )
                        .child(
                            div()
                                .w(relative(0.48))
                                .h(px(10.0))
                                .rounded(px(3.0))
                                .bg(design.seg)
                                .when(design.is_hc, |bar| {
                                    bar.border_1().border_color(design.stroke)
                                }),
                        ),
                )
        }))
        .into_any_element()
}

fn history_date_group(
    timestamp_unix_secs: u64,
    now_unix_secs: u64,
    m: &'static Messages,
) -> &'static str {
    const SECS_PER_DAY: u64 = 86_400;
    if timestamp_unix_secs == 0 || now_unix_secs == 0 {
        return m.snippets.group_today.as_str();
    }
    let today = now_unix_secs / SECS_PER_DAY;
    let entry_day = timestamp_unix_secs / SECS_PER_DAY;
    if entry_day >= today {
        m.snippets.group_today.as_str()
    } else if today.saturating_sub(entry_day) == 1 {
        m.snippets.group_yesterday.as_str()
    } else {
        m.snippets.group_earlier.as_str()
    }
}

fn format_hh_mm(timestamp_unix_secs: u64) -> String {
    const SECS_PER_DAY: u64 = 86_400;
    let secs_in_day = timestamp_unix_secs % SECS_PER_DAY;
    let hours = secs_in_day / 3_600;
    let minutes = (secs_in_day % 3_600) / 60;
    format!("{hours:02}:{minutes:02}")
}

#[allow(clippy::too_many_arguments)]
fn render_history_row<T: Render>(
    index: usize,
    item: &HistoryEntry,
    host_label: &'static str,
    selected: bool,
    selected_history: &Rc<RefCell<Option<String>>>,
    preview: AnyElement,
    handlers: &SidebarHandlers<T>,
    design: Design,
    cx: &Context<T>,
) -> impl IntoElement {
    let m = tr(cx);
    let selection = Rc::clone(selected_history);
    let selection_restore = Rc::clone(selected_history);
    let id_for_row = item.id.clone();
    let id_for_restore = item.id.clone();
    let latex_for_row = item.latex.clone();
    let latex_for_restore = item.latex.clone();
    let load = handlers.load;
    let meta = format!("{} · {host_label}", format_hh_mm(item.timestamp_unix_secs));

    v_flex()
        .id(("history-item", index))
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .rounded(px(6.0))
        .gap(px(2.0))
        .py(px(8.0))
        .pl(px(10.0))
        .pr(px(8.0))
        .cursor_pointer()
        .when(selected, |row| {
            row.bg(design.accent_soft).when(design.is_hc, |r| {
                r.border_1().border_color(design.accent_line)
            })
        })
        .when(!selected && design.is_hc, |row| {
            row.border_1().border_color(design.bg)
        })
        .hover(move |row| {
            let hovered = row.bg(if selected {
                design.accent_soft
            } else {
                design.hover
            });
            if design.is_hc {
                hovered.border_color(design.hover_border())
            } else {
                hovered
            }
        })
        .on_click(cx.listener(move |this, _, window, cx| {
            selection.replace(Some(id_for_row.clone()));
            load(this, &latex_for_row, window, cx);
        }))
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .items_center()
                .gap(px(6.0))
                .text_size(px(12.0))
                .text_color(design.text2)
                .child(div().flex_1().min_w_0().truncate().child(meta))
                .when(selected, |row| {
                    row.child(
                        sidebar_button(("history-restore", index), design, cx)
                            .flex_shrink_0()
                            .h(px(24.0))
                            .px(px(8.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(design.stroke2)
                            .bg(design.surface)
                            .text_size(px(12.0))
                            .text_color(design.text)
                            .label(m.common.restore.as_str())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                selection_restore.replace(Some(id_for_restore.clone()));
                                load(this, &latex_for_restore, window, cx);
                            })),
                    )
                }),
        )
        .child(
            div()
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .mt(px(2.0))
                .child(preview),
        )
}

/// Width a library card gives its formula preview, in pixels.
const CARD_FORMULA_PX: f32 = 128.0;

#[allow(clippy::too_many_arguments)]
fn render_snippet_row<T: Render>(
    snippet: &Snippet,
    selected: bool,
    selected_snippet: &Rc<RefCell<Option<String>>>,
    preview: AnyElement,
    handlers: &SidebarHandlers<T>,
    design: Design,
    cx: &Context<T>,
) -> impl IntoElement {
    let m = tr(cx);
    let selection = Rc::clone(selected_snippet);
    let selection_use = Rc::clone(selected_snippet);
    let id_to_load = snippet.id.clone();
    let id_for_use = snippet.id.clone();
    let latex_to_load = snippet.latex.clone();
    let latex_for_use = snippet.latex.clone();
    let id_to_delete = snippet.id.clone();
    let load = handlers.load;
    let delete = handlers.delete;
    let use_aria = fmt(
        &m.snippets.use_template_aria_fmt,
        &[("title", snippet.title.as_str())],
    );

    v_flex()
        .id(format!("snippet-{}", snippet.id))
        // Two cards per row: each takes at least 40% and they share what is left.
        .flex_basis(gpui_kit::relative(0.4))
        .flex_grow(1.0)
        .min_w_0()
        .overflow_hidden()
        .rounded(px(6.0))
        .border_1()
        .border_color(if selected { design.accent } else { design.stroke })
        .bg(design.surface)
        .cursor_pointer()
        .hover(move |card| card.border_color(design.accent_line))
        .on_click(cx.listener(move |this, _, window, cx| {
            selection.replace(Some(id_to_load.clone()));
            load(this, &latex_to_load, window, cx);
        }))
        .child(
            div()
                .w_full()
                .min_w_0()
                .h(px(54.0))
                .px(px(6.0))
                .flex()
                .items_center()
                .justify_center()
                .overflow_hidden()
                .child(preview),
        )
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .h(px(24.0))
                .px(px(6.0))
                .gap(px(4.0))
                .items_center()
                .border_t_1()
                .border_color(design.stroke)
                .bg(design.surface)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(11.0))
                        .text_color(if selected { design.accent_text } else { design.text2 })
                        .when(selected, |t| t.font_weight(FontWeight::SEMIBOLD))
                        .child(snippet.title.clone()),
                )
                .when(selected, |row| {
                    row.child(
                        Button::new(format!("snippet-use-{}", snippet.id))
                            .primary()
                            .flex_shrink_0()
                            .h(px(18.0))
                            .px(px(6.0))
                            .rounded(px(3.0))
                            .bg(design.accent)
                            .text_color(design.on_accent)
                            .accessibility_label(use_aria.clone())
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(m.common.use_btn.as_str()),
                            )
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                selection_use.replace(Some(id_for_use.clone()));
                                load(this, &latex_for_use, window, cx);
                            })),
                    )
                    .child(
                        sidebar_icon_button(
                            format!("snippet-delete-{}", snippet.id),
                            include_bytes!("snippets_view/icons/delete.svg"),
                            m.snippets.delete_template.as_str(),
                            18.0,
                            design,
                            cx,
                        )
                        .flex_shrink_0()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            delete(this, &id_to_delete, cx);
                        })),
                    )
                }),
        )
}

#[cfg(test)]
mod tests {
    use crate::i18n::{Locale, tr_for};

    use super::{format_hh_mm, history_date_group};

    #[test]
    fn groups_history_entries_by_day_bucket() {
        let now = 20_000 * 86_400 + 36_000;
        let vi = tr_for(Locale::Vi);
        assert_eq!(history_date_group(now - 300, now, vi), "Hôm nay");
        assert_eq!(history_date_group(now - 86_400, now, vi), "Hôm qua");
        assert_eq!(history_date_group(now - 3 * 86_400, now, vi), "Trước đó");
        assert_eq!(history_date_group(0, now, vi), "Hôm nay");

        let en = tr_for(Locale::En);
        assert_eq!(history_date_group(now - 300, now, en), "Today");
        assert_eq!(history_date_group(now - 86_400, now, en), "Yesterday");
        assert_eq!(history_date_group(now - 3 * 86_400, now, en), "Earlier");
    }

    #[test]
    fn formats_utc_hh_mm_for_history_timestamps() {
        assert_eq!(format_hh_mm(9 * 3_600 + 40 * 60), "09:40");
        assert_eq!(format_hh_mm(16 * 3_600 + 5 * 60), "16:05");
    }
}
