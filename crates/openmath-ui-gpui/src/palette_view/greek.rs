use gpui_kit::{AnyElement, IntoElement, ParentElement as _, Styled as _, div};

use crate::design::Design;
use crate::i18n::Messages;

use super::common::{InsertFn, grid_2_rows, insert_cb, ribbon_divider, ribbon_group, sym_btn};

struct GreekSymbol {
    glyph: &'static str,
    template: &'static str,
    tooltip: &'static str,
}

const LOWERCASE: [GreekSymbol; 24] = [
    GreekSymbol {
        glyph: "α",
        template: r"\alpha",
        tooltip: "alpha",
    },
    GreekSymbol {
        glyph: "β",
        template: r"\beta",
        tooltip: "beta",
    },
    GreekSymbol {
        glyph: "γ",
        template: r"\gamma",
        tooltip: "gamma",
    },
    GreekSymbol {
        glyph: "δ",
        template: r"\delta",
        tooltip: "delta",
    },
    GreekSymbol {
        glyph: "ε",
        template: r"\epsilon",
        tooltip: "epsilon",
    },
    GreekSymbol {
        glyph: "ζ",
        template: r"\zeta",
        tooltip: "zeta",
    },
    GreekSymbol {
        glyph: "η",
        template: r"\eta",
        tooltip: "eta",
    },
    GreekSymbol {
        glyph: "θ",
        template: r"\theta",
        tooltip: "theta",
    },
    GreekSymbol {
        glyph: "ι",
        template: r"\iota",
        tooltip: "iota",
    },
    GreekSymbol {
        glyph: "κ",
        template: r"\kappa",
        tooltip: "kappa",
    },
    GreekSymbol {
        glyph: "λ",
        template: r"\lambda",
        tooltip: "lambda",
    },
    GreekSymbol {
        glyph: "μ",
        template: r"\mu",
        tooltip: "mu",
    },
    GreekSymbol {
        glyph: "ν",
        template: r"\nu",
        tooltip: "nu",
    },
    GreekSymbol {
        glyph: "ξ",
        template: r"\xi",
        tooltip: "xi",
    },
    GreekSymbol {
        glyph: "ο",
        template: "o",
        tooltip: "omicron",
    },
    GreekSymbol {
        glyph: "π",
        template: r"\pi",
        tooltip: "pi",
    },
    GreekSymbol {
        glyph: "ρ",
        template: r"\rho",
        tooltip: "rho",
    },
    GreekSymbol {
        glyph: "σ",
        template: r"\sigma",
        tooltip: "sigma",
    },
    GreekSymbol {
        glyph: "τ",
        template: r"\tau",
        tooltip: "tau",
    },
    GreekSymbol {
        glyph: "υ",
        template: r"\upsilon",
        tooltip: "upsilon",
    },
    GreekSymbol {
        glyph: "φ",
        template: r"\phi",
        tooltip: "phi",
    },
    GreekSymbol {
        glyph: "χ",
        template: r"\chi",
        tooltip: "chi",
    },
    GreekSymbol {
        glyph: "ψ",
        template: r"\psi",
        tooltip: "psi",
    },
    GreekSymbol {
        glyph: "ω",
        template: r"\omega",
        tooltip: "omega",
    },
];

const UPPERCASE: [GreekSymbol; 11] = [
    GreekSymbol {
        glyph: "Γ",
        template: r"\Gamma",
        tooltip: "Gamma",
    },
    GreekSymbol {
        glyph: "Δ",
        template: r"\Delta",
        tooltip: "Delta",
    },
    GreekSymbol {
        glyph: "Θ",
        template: r"\Theta",
        tooltip: "Theta",
    },
    GreekSymbol {
        glyph: "Λ",
        template: r"\Lambda",
        tooltip: "Lambda",
    },
    GreekSymbol {
        glyph: "Ξ",
        template: r"\Xi",
        tooltip: "Xi",
    },
    GreekSymbol {
        glyph: "Π",
        template: r"\Pi",
        tooltip: "Pi",
    },
    GreekSymbol {
        glyph: "Σ",
        template: r"\Sigma",
        tooltip: "Sigma",
    },
    GreekSymbol {
        glyph: "Υ",
        template: r"\Upsilon",
        tooltip: "Upsilon",
    },
    GreekSymbol {
        glyph: "Φ",
        template: r"\Phi",
        tooltip: "Phi",
    },
    GreekSymbol {
        glyph: "Ψ",
        template: r"\Psi",
        tooltip: "Psi",
    },
    GreekSymbol {
        glyph: "Ω",
        template: r"\Omega",
        tooltip: "Omega",
    },
];

const VARIANTS: [GreekSymbol; 6] = [
    GreekSymbol {
        glyph: "ϵ",
        template: r"\varepsilon",
        tooltip: "varepsilon",
    },
    GreekSymbol {
        glyph: "ϑ",
        template: r"\vartheta",
        tooltip: "vartheta",
    },
    GreekSymbol {
        glyph: "ϰ",
        template: r"\varkappa",
        tooltip: "varkappa",
    },
    GreekSymbol {
        glyph: "ϖ",
        template: r"\varpi",
        tooltip: "varpi",
    },
    GreekSymbol {
        glyph: "ϱ",
        template: r"\varrho",
        tooltip: "varrho",
    },
    GreekSymbol {
        glyph: "ϕ",
        template: r"\varphi",
        tooltip: "varphi",
    },
];

struct LetterlikeSymbol {
    glyph: &'static str,
    template: &'static str,
    tooltip: fn(&'static Messages) -> &'static str,
}

const LETTERLIKE: [LetterlikeSymbol; 6] = [
    LetterlikeSymbol {
        glyph: "ℵ",
        template: r"\aleph",
        tooltip: |_| "aleph",
    },
    LetterlikeSymbol {
        glyph: "ℏ",
        template: r"\hbar",
        tooltip: |_| "hbar",
    },
    LetterlikeSymbol {
        glyph: "ℓ",
        template: r"\ell",
        tooltip: |_| "ell",
    },
    LetterlikeSymbol {
        glyph: "℘",
        template: r"\wp",
        tooltip: |_| "wp",
    },
    LetterlikeSymbol {
        glyph: "ℜ",
        template: r"\Re",
        tooltip: |m| m.ribbon.sym_real_part.as_str(),
    },
    LetterlikeSymbol {
        glyph: "ℑ",
        template: r"\Im",
        tooltip: |m| m.ribbon.sym_imag_part.as_str(),
    },
];

pub(super) fn render(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> Vec<AnyElement> {
    vec![
        render_group(
            "greek-lower",
            m.ribbon.grp_lowercase.as_str(),
            12,
            &LOWERCASE,
            true,
            on_insert,
            design,
        ),
        ribbon_divider(design),
        render_group(
            "greek-upper",
            m.ribbon.grp_uppercase.as_str(),
            6,
            &UPPERCASE,
            false,
            on_insert,
            design,
        ),
        ribbon_divider(design),
        render_group(
            "greek-variant",
            m.ribbon.grp_variants.as_str(),
            3,
            &VARIANTS,
            true,
            on_insert,
            design,
        ),
        ribbon_divider(design),
        render_letterlike_group(on_insert, design, m),
    ]
}

fn render_letterlike_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let items: Vec<AnyElement> = LETTERLIKE
        .iter()
        .enumerate()
        .map(|(index, symbol)| {
            sym_btn(
                ("greek-letterlike", index),
                (symbol.tooltip)(m),
                div().child(symbol.glyph).into_any_element(),
                design,
                insert_cb(on_insert, symbol.glyph, symbol.template),
            )
        })
        .collect();
    ribbon_group(
        design,
        m.ribbon.grp_letterlike.as_str(),
        false,
        grid_2_rows(3, 2.0, items),
    )
}

fn render_group(
    id_prefix: &'static str,
    caption: &'static str,
    cols: usize,
    symbols: &[GreekSymbol],
    italic: bool,
    on_insert: &InsertFn,
    design: Design,
) -> AnyElement {
    let items: Vec<AnyElement> = symbols
        .iter()
        .enumerate()
        .map(|(index, symbol)| {
            let content = if italic {
                div().italic().child(symbol.glyph).into_any_element()
            } else {
                div().child(symbol.glyph).into_any_element()
            };
            sym_btn(
                (id_prefix, index),
                symbol.tooltip,
                content,
                design,
                insert_cb(on_insert, symbol.glyph, symbol.template),
            )
        })
        .collect();
    ribbon_group(design, caption, false, grid_2_rows(cols, 2.0, items))
}

#[cfg(test)]
mod tests {
    use super::{LETTERLIKE, LOWERCASE, UPPERCASE, VARIANTS};

    #[test]
    fn greek_tab_matches_spec_button_counts() {
        assert_eq!(LOWERCASE.len(), 24);
        assert_eq!(UPPERCASE.len(), 11);
        assert_eq!(VARIANTS.len(), 6);
        assert_eq!(LETTERLIKE.len(), 6);
        assert_eq!(
            LOWERCASE.len() + UPPERCASE.len() + VARIANTS.len() + LETTERLIKE.len(),
            47
        );
    }
}
