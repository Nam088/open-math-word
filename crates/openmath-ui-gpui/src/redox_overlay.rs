//! Redox electron-transfer brackets (`\redoxmark` anchors joined by `\redoxover` /
//! `\redoxunder`).
//!
//! Anchors only know where they are after layout, so each anchored atom carries an invisible
//! canvas that records its bounds during prepaint, and one overlay canvas laid over the whole
//! equation paints the brackets afterwards from those recorded bounds.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use gpui_kit::{
    AnyElement, App, Bounds, Hsla, IntoElement, ParentElement as _, PathBuilder, Pixels,
    SharedString, Styled as _, TextAlign, TextRun, Window, canvas, div, point, px,
};
use openmath_domain::{MathNode, StackPosition};

/// Bounds of every anchored atom, keyed by anchor id, filled while the equation prepaints.
pub(crate) type RedoxAnchors = Rc<RefCell<HashMap<String, Bounds<Pixels>>>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RedoxLinkSpec {
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) label: String,
    pub(crate) over: bool,
}

/// Every bracket in the equation, in source order.
pub(crate) fn collect_links(node: &MathNode) -> Vec<RedoxLinkSpec> {
    let mut out = Vec::new();
    collect_into(node, &mut out);
    out
}

fn collect_into(node: &MathNode, out: &mut Vec<RedoxLinkSpec>) {
    match node {
        MathNode::RedoxLink {
            from,
            to,
            label,
            position,
        } => out.push(RedoxLinkSpec {
            from: from.clone(),
            to: to.clone(),
            label: label.clone(),
            over: matches!(position, StackPosition::Over),
        }),
        MathNode::Row(items) => items.iter().for_each(|n| collect_into(n, out)),
        MathNode::AlignedArray { rows, .. } | MathNode::Matrix { rows, .. } => {
            rows.iter().flatten().for_each(|n| collect_into(n, out));
        }
        MathNode::Colored { body, .. } | MathNode::Delimiter { body, .. } => {
            collect_into(body, out);
        }
        _ => {}
    }
}

/// Invisible layer stretched over an anchored atom that records its window bounds.
pub(crate) fn anchor_recorder(id: String, anchors: RedoxAnchors) -> AnyElement {
    canvas(
        move |bounds, _, _| {
            anchors.borrow_mut().insert(id.clone(), bounds);
        },
        |_, (), _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// Geometry shared by layout (padding) and painting, all proportional to the font size.
#[derive(Debug, Clone, Copy)]
struct Metrics {
    label_px: f32,
    /// Vertical distance between stacked brackets on the same side.
    step: f32,
    /// Gap between an atom and the end of its tick.
    gap: f32,
    /// Shortest tick, from the atom's edge to the first bracket line.
    tick: f32,
    stroke: f32,
}

impl Metrics {
    fn new(base_px: f32) -> Self {
        let label_px = (base_px * 0.68).max(9.0);
        Self {
            label_px,
            step: label_px * 1.35,
            gap: base_px * 0.1,
            tick: base_px * 0.32,
            stroke: (base_px * 0.05).clamp(0.9, 2.0),
        }
    }

    /// Room one side needs for `count` stacked brackets and their labels.
    fn side_room(self, count: f32) -> f32 {
        if count <= 0.0 {
            0.0
        } else {
            self.gap + self.tick + self.step * count
        }
    }
}

/// Pads the equation so the brackets fit and lays the painting canvas over it.
pub(crate) fn wrap_with_overlay(
    inner: AnyElement,
    links: Vec<RedoxLinkSpec>,
    anchors: RedoxAnchors,
    ink: Hsla,
    base_px: f32,
    font_family: &'static str,
) -> AnyElement {
    let m = Metrics::new(base_px);
    let (over, under) = links.iter().fold((0.0_f32, 0.0_f32), |(o, u), l| {
        if l.over { (o + 1.0, u) } else { (o, u + 1.0) }
    });
    let overlay = canvas(
        |_, _, _| {},
        move |_, (), window, cx| {
            paint_links(&links, &anchors.borrow(), m, ink, font_family, window, cx);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    div()
        .relative()
        .flex()
        .flex_col()
        .items_center()
        .pt(px(m.side_room(over)))
        .pb(px(m.side_room(under)))
        .child(inner)
        .child(overlay)
        .into_any_element()
}

fn paint_links(
    links: &[RedoxLinkSpec],
    anchors: &HashMap<String, Bounds<Pixels>>,
    m: Metrics,
    ink: Hsla,
    font_family: &'static str,
    window: &mut Window,
    cx: &mut App,
) {
    let resolved: Vec<(&RedoxLinkSpec, Bounds<Pixels>, Bounds<Pixels>)> = links
        .iter()
        .filter_map(|l| Some((l, *anchors.get(&l.from)?, *anchors.get(&l.to)?)))
        .collect();
    // Every bracket on one side shares the outermost atom edge, so lines never cut an atom.
    let top_edge = resolved
        .iter()
        .filter(|(l, ..)| l.over)
        .map(|(_, a, b)| f32::from(a.top().min(b.top())))
        .fold(f32::INFINITY, f32::min);
    let bottom_edge = resolved
        .iter()
        .filter(|(l, ..)| !l.over)
        .map(|(_, a, b)| f32::from(a.bottom().max(b.bottom())))
        .fold(f32::NEG_INFINITY, f32::max);

    let (mut over_level, mut under_level) = (0.0_f32, 0.0_f32);
    for (link, a, b) in resolved {
        let xa = f32::from(a.center().x);
        let xb = f32::from(b.center().x);
        let (line_y, ya, yb, label_y) = if link.over {
            let y = top_edge - m.gap - m.tick - m.step * over_level;
            over_level += 1.0;
            (
                y,
                f32::from(a.top()) - m.gap,
                f32::from(b.top()) - m.gap,
                y - m.label_px * 0.62,
            )
        } else {
            let y = bottom_edge + m.gap + m.tick + m.step * under_level;
            under_level += 1.0;
            (
                y,
                f32::from(a.bottom()) + m.gap,
                f32::from(b.bottom()) + m.gap,
                y + m.label_px * 0.62,
            )
        };
        let mut path = PathBuilder::stroke(px(m.stroke));
        path.move_to(point(px(xa), px(ya)));
        path.line_to(point(px(xa), px(line_y)));
        path.line_to(point(px(xb), px(line_y)));
        path.line_to(point(px(xb), px(yb)));
        if let Ok(path) = path.build() {
            window.paint_path(path, ink);
        }
        paint_label(
            &display_label(&link.label),
            point(px(f32::midpoint(xa, xb)), px(label_y)),
            m.label_px,
            ink,
            font_family,
            window,
            cx,
        );
    }
}

/// Label source as typed (`nhường 2e^-`, `\text{+2e}`) turned into display text.
fn display_label(raw: &str) -> String {
    raw.replace("\\text", "")
        .replace("^{-}", "⁻")
        .replace("^-", "⁻")
        .replace("^{+}", "⁺")
        .replace("^+", "⁺")
        .replace("\\times", "×")
        .replace("\\cdot", "·")
        .replace('-', "−")
        .replace(['{', '}', '\\'], "")
        .replace('~', " ")
}

fn paint_label(
    text: &str,
    centre: gpui_kit::Point<Pixels>,
    font_px: f32,
    ink: Hsla,
    font_family: &'static str,
    window: &mut Window,
    cx: &mut App,
) {
    if text.trim().is_empty() {
        return;
    }
    let mut font = window.text_style().font();
    font.family = font_family.into();
    let label: SharedString = text.to_owned().into();
    let run = TextRun {
        len: label.len(),
        font,
        color: ink,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window
        .text_system()
        .shape_line(label, px(font_px), &[run], None);
    let width = f32::from(line.width);
    let origin = point(centre.x - px(width * 0.5), centre.y - px(font_px * 0.62));
    let _ = line.paint(
        origin,
        px(font_px * 1.25),
        TextAlign::Left,
        None,
        window,
        cx,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_read_like_textbook_notation() {
        assert_eq!(display_label(r"\text{nhường }2e^-"), "nhường 2e⁻");
        assert_eq!(display_label("-2e"), "−2e");
        assert_eq!(display_label(r"2\times 3e"), "2× 3e");
    }

    #[test]
    fn links_are_found_inside_rows_and_lines() {
        let node = MathNode::Row(vec![
            MathNode::RedoxMark("a".into()),
            MathNode::Identifier("Fe".into()),
            MathNode::RedoxLink {
                from: "a".into(),
                to: "b".into(),
                label: "-2e".into(),
                position: StackPosition::Under,
            },
        ]);
        let links = collect_links(&node);
        assert_eq!(links.len(), 1);
        assert!(!links[0].over);
    }
}
