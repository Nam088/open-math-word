use gpui_kit::component::v_flex;
use gpui_kit::{AnyElement, ParentElement as _, Styled as _, div, px};

use crate::design::Design;
use crate::i18n::Messages;

use super::common::{
    InsertFn, dashed_slot_sm, grid_2_rows, insert_cb, rb_btn, ribbon_divider, ribbon_group, sym_btn,
};

struct RelationSymbol {
    glyph: &'static str,
    template: &'static str,
    tooltip: fn(&'static Messages) -> &'static str,
}

const COMPARE: [RelationSymbol; 12] = [
    RelationSymbol {
        glyph: "<",
        template: "<",
        tooltip: |m| m.ribbon.rel_lt.as_str(),
    },
    RelationSymbol {
        glyph: ">",
        template: ">",
        tooltip: |m| m.ribbon.rel_gt.as_str(),
    },
    RelationSymbol {
        glyph: "≤",
        template: r"\le",
        tooltip: |m| m.ribbon.rel_le.as_str(),
    },
    RelationSymbol {
        glyph: "≥",
        template: r"\ge",
        tooltip: |m| m.ribbon.rel_ge.as_str(),
    },
    RelationSymbol {
        glyph: "≪",
        template: r"\ll",
        tooltip: |m| m.ribbon.rel_ll.as_str(),
    },
    RelationSymbol {
        glyph: "≫",
        template: r"\gg",
        tooltip: |m| m.ribbon.rel_gg.as_str(),
    },
    RelationSymbol {
        glyph: "≡",
        template: r"\equiv",
        tooltip: |m| m.ribbon.rel_equiv.as_str(),
    },
    RelationSymbol {
        glyph: "≅",
        template: r"\cong",
        tooltip: |m| m.ribbon.rel_cong.as_str(),
    },
    RelationSymbol {
        glyph: "∼",
        template: r"\sim",
        tooltip: |m| m.ribbon.rel_sim.as_str(),
    },
    RelationSymbol {
        glyph: "∝",
        template: r"\propto",
        tooltip: |m| m.ribbon.rel_propto.as_str(),
    },
    RelationSymbol {
        glyph: "≜",
        template: r"\triangleq",
        tooltip: |m| m.ribbon.rel_triangleq.as_str(),
    },
    RelationSymbol {
        glyph: "≺",
        template: r"\prec",
        tooltip: |m| m.ribbon.rel_prec.as_str(),
    },
];

const SETS: [RelationSymbol; 10] = [
    RelationSymbol {
        glyph: "∈",
        template: r"\in",
        tooltip: |m| m.ribbon.set_in.as_str(),
    },
    RelationSymbol {
        glyph: "∉",
        template: r"\notin",
        tooltip: |m| m.ribbon.set_notin.as_str(),
    },
    RelationSymbol {
        glyph: "⊂",
        template: r"\subset",
        tooltip: |m| m.ribbon.set_subset.as_str(),
    },
    RelationSymbol {
        glyph: "⊆",
        template: r"\subseteq",
        tooltip: |m| m.ribbon.set_subseteq.as_str(),
    },
    RelationSymbol {
        glyph: "∪",
        template: r"\cup",
        tooltip: |m| m.ribbon.set_cup.as_str(),
    },
    RelationSymbol {
        glyph: "∋",
        template: r"\ni",
        tooltip: |m| m.ribbon.set_ni.as_str(),
    },
    RelationSymbol {
        glyph: "⊃",
        template: r"\supset",
        tooltip: |m| m.ribbon.set_supset.as_str(),
    },
    RelationSymbol {
        glyph: "⊇",
        template: r"\supseteq",
        tooltip: |m| m.ribbon.set_supseteq.as_str(),
    },
    RelationSymbol {
        glyph: "∩",
        template: r"\cap",
        tooltip: |m| m.ribbon.set_cap.as_str(),
    },
    RelationSymbol {
        glyph: "∅",
        template: r"\emptyset",
        tooltip: |m| m.ribbon.set_empty.as_str(),
    },
];

const NUMBERS: [RelationSymbol; 6] = [
    RelationSymbol {
        glyph: "ℕ",
        template: r"\mathbb{N}",
        tooltip: |m| m.ribbon.num_natural.as_str(),
    },
    RelationSymbol {
        glyph: "ℤ",
        template: r"\mathbb{Z}",
        tooltip: |m| m.ribbon.num_integer.as_str(),
    },
    RelationSymbol {
        glyph: "ℚ",
        template: r"\mathbb{Q}",
        tooltip: |m| m.ribbon.num_rational.as_str(),
    },
    RelationSymbol {
        glyph: "ℝ",
        template: r"\mathbb{R}",
        tooltip: |m| m.ribbon.num_real.as_str(),
    },
    RelationSymbol {
        glyph: "ℂ",
        template: r"\mathbb{C}",
        tooltip: |m| m.ribbon.num_complex.as_str(),
    },
    RelationSymbol {
        glyph: "ℙ",
        template: r"\mathbb{P}",
        tooltip: |m| m.ribbon.num_prime.as_str(),
    },
];

const LOGIC: [RelationSymbol; 12] = [
    RelationSymbol {
        glyph: "∀",
        template: r"\forall",
        tooltip: |m| m.ribbon.log_forall.as_str(),
    },
    RelationSymbol {
        glyph: "∃",
        template: r"\exists",
        tooltip: |m| m.ribbon.log_exists.as_str(),
    },
    RelationSymbol {
        glyph: "∄",
        template: r"\nexists",
        tooltip: |m| m.ribbon.log_nexists.as_str(),
    },
    RelationSymbol {
        glyph: "¬",
        template: r"\neg",
        tooltip: |m| m.ribbon.log_neg.as_str(),
    },
    RelationSymbol {
        glyph: "∧",
        template: r"\land",
        tooltip: |m| m.ribbon.log_and.as_str(),
    },
    RelationSymbol {
        glyph: "∨",
        template: r"\lor",
        tooltip: |m| m.ribbon.log_or.as_str(),
    },
    RelationSymbol {
        glyph: "⇒",
        template: r"\Rightarrow",
        tooltip: |m| m.ribbon.log_implies.as_str(),
    },
    RelationSymbol {
        glyph: "⇔",
        template: r"\Leftrightarrow",
        tooltip: |m| m.ribbon.log_iff.as_str(),
    },
    RelationSymbol {
        glyph: "⊢",
        template: r"\vdash",
        tooltip: |m| m.ribbon.log_vdash.as_str(),
    },
    RelationSymbol {
        glyph: "⊨",
        template: r"\models",
        tooltip: |m| m.ribbon.log_models.as_str(),
    },
    RelationSymbol {
        glyph: "⊤",
        template: r"\top",
        tooltip: |m| m.ribbon.log_true.as_str(),
    },
    RelationSymbol {
        glyph: "⊥",
        template: r"\bot",
        tooltip: |m| m.ribbon.log_false.as_str(),
    },
];

const ARROWS: [RelationSymbol; 8] = [
    RelationSymbol {
        glyph: "→",
        template: r"\to",
        tooltip: |m| m.ribbon.arr_right.as_str(),
    },
    RelationSymbol {
        glyph: "←",
        template: r"\leftarrow",
        tooltip: |m| m.ribbon.arr_left.as_str(),
    },
    RelationSymbol {
        glyph: "↔",
        template: r"\leftrightarrow",
        tooltip: |m| m.ribbon.arr_leftright.as_str(),
    },
    RelationSymbol {
        glyph: "↦",
        template: r"\mapsto",
        tooltip: |m| m.ribbon.arr_mapsto.as_str(),
    },
    RelationSymbol {
        glyph: "⟶",
        template: r"\longrightarrow",
        tooltip: |m| m.ribbon.arr_longright.as_str(),
    },
    RelationSymbol {
        glyph: "↑",
        template: r"\uparrow",
        tooltip: |m| m.ribbon.arr_up.as_str(),
    },
    RelationSymbol {
        glyph: "↓",
        template: r"\downarrow",
        tooltip: |m| m.ribbon.arr_down.as_str(),
    },
    RelationSymbol {
        glyph: "⇐",
        template: r"\Leftarrow",
        tooltip: |m| m.ribbon.arr_doubleleft.as_str(),
    },
];

const LABELED_ARROWS: [RelationSymbol; 4] = [
    RelationSymbol {
        glyph: "→",
        template: r"\xrightarrow[]{}",
        tooltip: |m| m.ribbon.arr_xright.as_str(),
    },
    RelationSymbol {
        glyph: "←",
        template: r"\xleftarrow[]{}",
        tooltip: |m| m.ribbon.arr_xleft.as_str(),
    },
    RelationSymbol {
        glyph: "↔",
        template: r"\xleftrightarrow[]{}",
        tooltip: |m| m.ribbon.arr_xleftright.as_str(),
    },
    RelationSymbol {
        glyph: "⇒",
        template: r"\xRightarrow[]{}",
        tooltip: |m| m.ribbon.arr_xrightarrow_double.as_str(),
    },
];

pub(super) fn render(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> Vec<AnyElement> {
    vec![
        render_group(
            "rel-compare",
            m.ribbon.grp_compare.as_str(),
            6,
            &COMPARE,
            on_insert,
            design,
            m,
        ),
        ribbon_divider(design),
        render_group(
            "rel-sets",
            m.ribbon.grp_sets.as_str(),
            5,
            &SETS,
            on_insert,
            design,
            m,
        ),
        ribbon_divider(design),
        render_group(
            "rel-numbers",
            m.ribbon.grp_numbers.as_str(),
            3,
            &NUMBERS,
            on_insert,
            design,
            m,
        ),
        ribbon_divider(design),
        render_group(
            "rel-logic",
            m.ribbon.grp_logic.as_str(),
            6,
            &LOGIC,
            on_insert,
            design,
            m,
        ),
        ribbon_divider(design),
        render_group(
            "rel-arrows",
            m.ribbon.grp_arrows.as_str(),
            4,
            &ARROWS,
            on_insert,
            design,
            m,
        ),
        ribbon_divider(design),
        render_labeled_arrows_group(on_insert, design, m),
    ]
}

fn render_labeled_arrows_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let items: Vec<AnyElement> = LABELED_ARROWS
        .iter()
        .enumerate()
        .map(|(index, symbol)| {
            let preview = v_flex()
                .items_center()
                .justify_center()
                .gap(px(1.0))
                .child(dashed_slot_sm(design))
                .child(
                    div()
                        .text_size(px(13.0))
                        .line_height(px(10.0))
                        .child(symbol.glyph),
                );
            rb_btn(
                ("rel-xarrow", index),
                (symbol.tooltip)(m),
                36.0,
                false,
                preview,
                design,
                insert_cb(on_insert, symbol.glyph, symbol.template),
            )
        })
        .collect();
    ribbon_group(
        design,
        m.ribbon.grp_labeled_arrows.as_str(),
        false,
        grid_2_rows(2, 2.0, items),
    )
}

fn render_group(
    id_prefix: &'static str,
    caption: &'static str,
    cols: usize,
    symbols: &[RelationSymbol],
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let items: Vec<AnyElement> = symbols
        .iter()
        .enumerate()
        .map(|(index, symbol)| {
            sym_btn(
                (id_prefix, index),
                (symbol.tooltip)(m),
                symbol.glyph,
                design,
                insert_cb(on_insert, symbol.glyph, symbol.template),
            )
        })
        .collect();
    ribbon_group(design, caption, false, grid_2_rows(cols, 2.0, items))
}

#[cfg(test)]
mod tests {
    use openmath_domain::LatexSource;

    use super::{ARROWS, COMPARE, LABELED_ARROWS, LOGIC, NUMBERS, SETS};

    #[test]
    fn relations_tab_matches_spec_button_counts() {
        assert_eq!(COMPARE.len(), 12);
        assert_eq!(SETS.len(), 10);
        assert_eq!(NUMBERS.len(), 6);
        assert_eq!(LOGIC.len(), 12);
        assert_eq!(ARROWS.len(), 8);
        assert_eq!(LABELED_ARROWS.len(), 4);
        assert_eq!(
            COMPARE.len()
                + SETS.len()
                + NUMBERS.len()
                + LOGIC.len()
                + ARROWS.len()
                + LABELED_ARROWS.len(),
            52
        );
        for item in &LABELED_ARROWS {
            assert!(LatexSource::parse(item.template).is_ok());
        }
    }
}
