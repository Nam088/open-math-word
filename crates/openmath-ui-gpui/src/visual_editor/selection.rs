use std::ops::Range;

use openmath_domain::MathNode;

use super::{
    PathStep, VisualCursor, ensure_row_mut_at_path, move_horizontal, node_at_path,
    normalize_cursor, row_len,
};

/// A contiguous selection in a mathematical row or slot. A range spanning separate
/// slots selects their enclosing structures in the nearest common row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VisualRange {
    pub(crate) path: Vec<PathStep>,
    pub(crate) items: Range<usize>,
}

impl VisualRange {
    pub(crate) fn between(
        ast: &MathNode,
        anchor: &VisualCursor,
        head: &VisualCursor,
    ) -> Option<Self> {
        if anchor.row_path == head.row_path {
            let path = &anchor.row_path;
            let limit = row_len(node_at_path(ast, path)?);
            let a = anchor.index.min(limit);
            let b = head.index.min(limit);
            return Self::nonempty(path, a.min(b)..a.max(b));
        }

        let common_len = anchor
            .row_path
            .iter()
            .zip(&head.row_path)
            .take_while(|(a, b)| a == b)
            .count();
        for depth in (0..=common_len).rev() {
            let path = &anchor.row_path[..depth];
            let Some(MathNode::Row(items)) = node_at_path(ast, path) else {
                continue;
            };
            let Some(a) = endpoint_span(anchor, depth, items.len()) else {
                continue;
            };
            let Some(b) = endpoint_span(head, depth, items.len()) else {
                continue;
            };
            return Self::nonempty(path, a.start.min(b.start)..a.end.max(b.end));
        }
        None
    }

    fn nonempty(path: &[PathStep], items: Range<usize>) -> Option<Self> {
        (!items.is_empty()).then(|| Self {
            path: path.to_vec(),
            items,
        })
    }

    pub(crate) fn contents(&self, ast: &MathNode) -> Option<MathNode> {
        let node = node_at_path(ast, &self.path)?;
        match node {
            MathNode::Row(items) => Some(MathNode::Row(items.get(self.items.clone())?.to_vec())),
            _ if self.items == (0..1) => Some(node.clone()),
            _ => None,
        }
    }

    pub(crate) fn remove(&self, ast: &mut MathNode, cursor: &mut VisualCursor) {
        let Some(node) = node_at_path(ast, &self.path) else {
            return;
        };
        if self.items.end > row_len(node) {
            return;
        }
        ensure_row_mut_at_path(ast, &self.path).drain(self.items.clone());
        cursor.row_path.clone_from(&self.path);
        cursor.index = self.items.start;
    }

    pub(crate) fn collapse(self, cursor: &mut VisualCursor, forward: bool) {
        cursor.row_path = self.path;
        cursor.index = if forward {
            self.items.end
        } else {
            self.items.start
        };
    }
}

fn endpoint_span(cursor: &VisualCursor, depth: usize, limit: usize) -> Option<Range<usize>> {
    match cursor.row_path.get(depth) {
        None => {
            let point = cursor.index.min(limit);
            Some(point..point)
        }
        Some(PathStep::RowChild(index)) if *index < limit => Some(*index..*index + 1),
        _ => None,
    }
}

pub(crate) fn extend_horizontal(ast: &MathNode, cursor: &mut VisualCursor, forward: bool) {
    normalize_cursor(ast, cursor);
    if let Some(slot) = node_at_path(ast, &cursor.row_path) {
        if forward && cursor.index < row_len(slot) {
            cursor.index += 1;
            return;
        }
        if !forward && cursor.index > 0 {
            cursor.index -= 1;
            return;
        }
    }
    move_horizontal(ast, cursor, if forward { 1 } else { -1 });
}

pub(crate) fn delete_forward_at_cursor(ast: &mut MathNode, cursor: &mut VisualCursor) {
    normalize_cursor(ast, cursor);
    if node_at_path(ast, &cursor.row_path).is_some_and(|slot| cursor.index < row_len(slot)) {
        ensure_row_mut_at_path(ast, &cursor.row_path).remove(cursor.index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(text: &str) -> MathNode {
        MathNode::Identifier(text.into())
    }

    #[test]
    fn deletes_reverse_selection_and_leaves_caret_at_its_start() -> Result<(), &'static str> {
        let mut ast = MathNode::Row(vec![id("a"), id("b"), id("c")]);
        let cursor = |index| VisualCursor {
            row_path: vec![],
            index,
        };
        let mut head = cursor(0);
        let range = VisualRange::between(&ast, &cursor(2), &head).ok_or("selection is empty")?;
        assert_eq!(
            range.contents(&ast),
            Some(MathNode::Row(vec![id("a"), id("b")]))
        );
        range.remove(&mut ast, &mut head);
        assert_eq!(ast, MathNode::Row(vec![id("c")]));
        assert_eq!(head, cursor(0));
        Ok(())
    }

    #[test]
    fn deletes_range_inside_fraction_without_changing_other_slots() -> Result<(), &'static str> {
        let fraction = |numerator| MathNode::Fraction {
            numerator: Box::new(numerator),
            denominator: Box::new(id("d")),
            show_bar: true,
        };
        let mut ast = MathNode::Row(vec![fraction(MathNode::Row(vec![id("a"), id("b")]))]);
        let cursor = |index| VisualCursor {
            row_path: vec![PathStep::RowChild(0), PathStep::FracNum],
            index,
        };
        let mut head = cursor(1);
        VisualRange::between(&ast, &cursor(0), &head)
            .ok_or("selection is empty")?
            .remove(&mut ast, &mut head);
        assert_eq!(
            ast,
            MathNode::Row(vec![fraction(MathNode::Row(vec![id("b")]))])
        );
        assert_eq!(head, cursor(0));
        Ok(())
    }

    #[test]
    fn selection_across_fraction_slots_promotes_to_enclosing_atom() -> Result<(), &'static str> {
        let fraction = MathNode::Fraction {
            numerator: Box::new(id("x")),
            denominator: Box::new(id("y")),
            show_bar: true,
        };
        let ast = MathNode::Row(vec![id("a"), fraction, id("b")]);
        let numerator = VisualCursor {
            row_path: vec![PathStep::RowChild(1), PathStep::FracNum],
            index: 0,
        };
        let denominator = VisualCursor {
            row_path: vec![PathStep::RowChild(1), PathStep::FracDen],
            index: 1,
        };
        let range =
            VisualRange::between(&ast, &numerator, &denominator).ok_or("selection is empty")?;
        assert!(range.path.is_empty());
        assert_eq!(range.items, 1..2);
        Ok(())
    }
}
