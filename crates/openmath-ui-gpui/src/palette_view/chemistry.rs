use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{AnyElement, IntoElement as _, ParentElement as _, Styled as _, div, px};

use crate::design::Design;
use crate::i18n::Messages;

use super::common::{
    InsertFn, grid_2_rows, insert_cb, large_struct_btn, rb_btn, ribbon_divider, ribbon_group,
    sym_btn,
};

use crate::design::UI_FONT;

pub(super) fn render(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> Vec<AnyElement> {
    let chem_struct = render_chemistry_group(on_insert, design, m);
    let reactions = render_reactions_group(on_insert, design, m);
    let particles = render_particles_group(on_insert, design, m);
    let physics = render_physics_group(on_insert, design, m);

    vec![
        chem_struct,
        ribbon_divider(design),
        reactions,
        ribbon_divider(design),
        particles,
        ribbon_divider(design),
        physics,
    ]
}

/// Iron displacing copper, with the electron each atom gives or takes bracketed: the usual
/// first example of electron balancing, ready for the teacher to edit.
const REDOX_TEMPLATE: &str = r"\redoxmark{a}\overset{0}{\ce{Fe}} + \redoxmark{b}\overset{+2}{\ce{Cu}}\ce{SO4} \to \redoxmark{c}\overset{+2}{\ce{Fe}}\ce{SO4} + \redoxmark{d}\overset{0}{\ce{Cu}}\redoxover{a}{c}{nhường 2e}\redoxunder{b}{d}{nhận 2e}";

/// Two atoms joined by a bracket, the shape the template draws.
fn redox_preview(design: &Design) -> AnyElement {
    v_flex()
        .items_center()
        .font_family(UI_FONT)
        .text_color(design.text)
        .child(div().text_size(px(8.0)).line_height(px(9.0)).child("2e"))
        .child(
            div()
                .w(px(26.0))
                .h(px(4.0))
                .border_l_1()
                .border_r_1()
                .border_t_1()
                .border_color(design.text2),
        )
        .child(
            div()
                .text_size(px(11.0))
                .line_height(px(13.0))
                .child("Fe → Fe"),
        )
        .into_any_element()
}

fn render_chemistry_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let ce_preview = h_flex()
        .items_center()
        .font_family(UI_FONT)
        .text_size(px(15.0))
        .line_height(px(18.0))
        .text_color(design.text)
        .child("H")
        .child(
            div()
                .text_size(px(10.0))
                .line_height(px(10.0))
                .mt(px(6.0))
                .child("2"),
        )
        .child("O");

    let si_preview = h_flex()
        .items_center()
        .font_family(UI_FONT)
        .text_size(px(13.0))
        .line_height(px(16.0))
        .text_color(design.text)
        .child("kg·m")
        .child(
            div()
                .text_size(px(9.0))
                .line_height(px(9.0))
                .mb(px(6.0))
                .child("2"),
        );

    let row = h_flex()
        .gap(px(super::common::LARGE_BTN_GAP))
        .child(large_struct_btn(
            "chem-ce-struct",
            m.ribbon.chem_ce_tip.as_str(),
            m.ribbon.chem_ce_label.as_str(),
            ce_preview,
            design,
            insert_cb(on_insert, "H₂O", r"\ce{}"),
        ))
        .child(large_struct_btn(
            "chem-si-unit",
            m.ribbon.chem_si_label.as_str(),
            m.ribbon.chem_si_label.as_str(),
            si_preview,
            design,
            insert_cb(on_insert, "kg·m²", r"\,\mathrm{}"),
        ))
        .child(large_struct_btn(
            "chem-redox",
            m.ribbon.chem_redox_tip.as_str(),
            m.ribbon.chem_redox_label.as_str(),
            redox_preview(&design),
            design,
            insert_cb(on_insert, "Fe + Cu²⁺", REDOX_TEMPLATE),
        ));

    ribbon_group(design, m.ribbon.grp_chemistry.as_str(), true, row)
}

fn render_reactions_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let cond_arrow = v_flex()
        .items_center()
        .justify_center()
        .child(div().text_size(px(9.0)).line_height(px(8.0)).child("t°"))
        .child(div().text_size(px(15.0)).line_height(px(11.0)).child("→"));

    let items = vec![
        sym_btn(
            "chem-rxn-oneway",
            m.ribbon.rxn_oneway.as_str(),
            "→",
            design,
            insert_cb(on_insert, "→", r"\ce{->}"),
        ),
        sym_btn(
            "chem-rxn-reversible",
            m.ribbon.rxn_reversible.as_str(),
            "⇌",
            design,
            insert_cb(on_insert, "⇌", r"\ce{<=>}"),
        ),
        sym_btn(
            "chem-rxn-condition",
            m.ribbon.rxn_condition.as_str(),
            cond_arrow,
            design,
            insert_cb(on_insert, "t°→", r"\ce{->[t^\circ]}"),
        ),
        sym_btn(
            "chem-rxn-gas",
            m.ribbon.rxn_gas.as_str(),
            "↑",
            design,
            insert_cb(on_insert, "↑", r"\uparrow"),
        ),
        sym_btn(
            "chem-rxn-precipitate",
            m.ribbon.rxn_precipitate.as_str(),
            "↓",
            design,
            insert_cb(on_insert, "↓", r"\downarrow"),
        ),
        sym_btn(
            "chem-rxn-hydrate",
            m.ribbon.rxn_hydrate.as_str(),
            "·",
            design,
            insert_cb(on_insert, "·", r"\cdot"),
        ),
    ];

    ribbon_group(
        design,
        m.ribbon.grp_reactions.as_str(),
        false,
        grid_2_rows(3, 2.0, items),
    )
}

fn render_particles_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let h_plus = rb_btn(
        "chem-ion-h-plus",
        m.ribbon.part_h_plus.as_str(),
        38.0,
        false,
        h_flex()
            .items_center()
            .font_family(UI_FONT)
            .text_size(px(12.0))
            .line_height(px(14.0))
            .child("H")
            .child(
                div()
                    .text_size(px(8.0))
                    .line_height(px(8.0))
                    .mb(px(6.0))
                    .child("+"),
            ),
        design,
        insert_cb(on_insert, "H⁺", r"\ce{H+}"),
    );

    let oh_minus = rb_btn(
        "chem-ion-oh-minus",
        m.ribbon.part_oh_minus.as_str(),
        38.0,
        false,
        h_flex()
            .items_center()
            .font_family(UI_FONT)
            .text_size(px(12.0))
            .line_height(px(14.0))
            .child("OH")
            .child(
                div()
                    .text_size(px(8.0))
                    .line_height(px(8.0))
                    .mb(px(6.0))
                    .child("−"),
            ),
        design,
        insert_cb(on_insert, "OH⁻", r"\ce{OH-}"),
    );

    let electron = rb_btn(
        "chem-particle-electron",
        m.ribbon.part_electron.as_str(),
        38.0,
        false,
        h_flex()
            .items_center()
            .child(
                div()
                    .italic()
                    .text_size(px(14.0))
                    .line_height(px(16.0))
                    .child("e"),
            )
            .child(
                div()
                    .text_size(px(8.0))
                    .line_height(px(8.0))
                    .mb(px(6.0))
                    .child("−"),
            ),
        design,
        insert_cb(on_insert, "e⁻", r"\ce{e-}"),
    );

    let isotope = rb_btn(
        "chem-particle-isotope",
        m.ribbon.part_isotope.as_str(),
        38.0,
        false,
        h_flex()
            .items_center()
            .font_family(UI_FONT)
            .text_size(px(12.0))
            .line_height(px(14.0))
            .child(
                v_flex()
                    .items_end()
                    .text_size(px(7.0))
                    .line_height(px(7.0))
                    .child("4")
                    .child("2"),
            )
            .child("He"),
        design,
        insert_cb(on_insert, "⁴₂He", r"\ce{^4_2He}"),
    );

    let sulfate = rb_btn(
        "chem-ion-sulfate",
        m.ribbon.part_sulfate.as_str(),
        38.0,
        false,
        h_flex()
            .items_center()
            .font_family(UI_FONT)
            .text_size(px(11.0))
            .line_height(px(14.0))
            .child("SO")
            .child(
                div()
                    .text_size(px(7.0))
                    .line_height(px(7.0))
                    .mt(px(5.0))
                    .child("4"),
            )
            .child(
                div()
                    .text_size(px(7.0))
                    .line_height(px(7.0))
                    .mb(px(6.0))
                    .child("2−"),
            ),
        design,
        insert_cb(on_insert, "SO₄²⁻", r"\ce{SO4^2-}"),
    );

    let neutrino = rb_btn(
        "chem-particle-neutrino",
        m.ribbon.part_neutrino.as_str(),
        38.0,
        false,
        div().italic().child("ν"),
        design,
        insert_cb(on_insert, "ν", r"\nu"),
    );

    let items = vec![h_plus, oh_minus, electron, isotope, sulfate, neutrino];
    ribbon_group(
        design,
        m.ribbon.grp_particles.as_str(),
        false,
        grid_2_rows(3, 2.0, items),
    )
}

fn render_physics_group(on_insert: &InsertFn, design: Design, m: &'static Messages) -> AnyElement {
    let hbar = rb_btn(
        "phys-hbar",
        m.ribbon.phys_hbar.as_str(),
        36.0,
        false,
        div().italic().child("ħ"),
        design,
        insert_cb(on_insert, "ℏ", r"\hbar"),
    );

    let angstrom = rb_btn(
        "phys-angstrom",
        m.ribbon.phys_angstrom.as_str(),
        36.0,
        false,
        "Å",
        design,
        insert_cb(on_insert, "Å", r"\mathrm{Å}"),
    );

    let celsius = rb_btn(
        "phys-celsius",
        m.ribbon.phys_celsius.as_str(),
        36.0,
        false,
        div().text_size(px(13.0)).child("°C"),
        design,
        insert_cb(on_insert, "°C", r"^\circ\mathrm{C}"),
    );

    let ohm = rb_btn(
        "phys-ohm",
        m.ribbon.phys_ohm.as_str(),
        36.0,
        false,
        "Ω",
        design,
        insert_cb(on_insert, "Ω", r"\Omega"),
    );

    let mu0 = rb_btn(
        "phys-mu0",
        m.ribbon.phys_mu0.as_str(),
        36.0,
        false,
        h_flex()
            .items_center()
            .child(div().italic().child("μ"))
            .child(
                div()
                    .text_size(px(8.0))
                    .line_height(px(8.0))
                    .mt(px(6.0))
                    .child("0"),
            ),
        design,
        insert_cb(on_insert, "μ₀", r"\mu_0"),
    );

    let eps0 = rb_btn(
        "phys-eps0",
        m.ribbon.phys_eps0.as_str(),
        36.0,
        false,
        h_flex()
            .items_center()
            .child(div().italic().child("ε"))
            .child(
                div()
                    .text_size(px(8.0))
                    .line_height(px(8.0))
                    .mt(px(6.0))
                    .child("0"),
            ),
        design,
        insert_cb(on_insert, "ε₀", r"\varepsilon_0"),
    );

    let ket = rb_btn(
        "phys-ket",
        m.ribbon.phys_ket.as_str(),
        36.0,
        false,
        h_flex()
            .items_center()
            .text_size(px(13.0))
            .child("|")
            .child(div().italic().child("ψ"))
            .child("⟩"),
        design,
        insert_cb(on_insert, "|ψ⟩", r"\left|  \right\rangle"),
    );

    let bra = rb_btn(
        "phys-bra",
        m.ribbon.phys_bra.as_str(),
        36.0,
        false,
        h_flex()
            .items_center()
            .text_size(px(13.0))
            .child("⟨")
            .child(div().italic().child("ψ"))
            .child("|"),
        design,
        insert_cb(on_insert, "⟨ψ|", r"\left\langle  \right|"),
    );

    let braket = rb_btn(
        "phys-braket",
        m.ribbon.phys_braket.as_str(),
        36.0,
        false,
        h_flex()
            .items_center()
            .text_size(px(12.0))
            .child("⟨")
            .child(div().italic().child("a"))
            .child("|")
            .child(div().italic().child("b"))
            .child("⟩"),
        design,
        insert_cb(
            on_insert,
            "⟨a|b⟩",
            r"\left\langle  \right|\left.  \right\rangle",
        ),
    );

    let boltzmann = rb_btn(
        "phys-boltzmann",
        m.ribbon.phys_boltzmann.as_str(),
        36.0,
        false,
        h_flex()
            .items_center()
            .child(div().italic().child("k"))
            .child(
                div()
                    .text_size(px(8.0))
                    .line_height(px(8.0))
                    .mt(px(6.0))
                    .child("B"),
            ),
        design,
        insert_cb(on_insert, "k_B", r"k_{\mathrm{B}}"),
    );

    let items = vec![
        hbar, angstrom, celsius, ohm, mu0, eps0, ket, bra, braket, boltzmann,
    ];
    ribbon_group(
        design,
        m.ribbon.grp_physics.as_str(),
        false,
        grid_2_rows(5, 2.0, items),
    )
}

#[cfg(test)]
mod tests {
    use openmath_domain::LatexSource;

    #[test]
    fn all_chemistry_and_physics_templates_are_valid_latex() {
        let templates = [
            r"\ce{}",
            r"\,\mathrm{}",
            r"\ce{->}",
            r"\ce{<=>}",
            r"\ce{->[t^\circ]}",
            r"\uparrow",
            r"\downarrow",
            r"\cdot",
            r"\ce{H+}",
            r"\ce{OH-}",
            r"\ce{e-}",
            r"\ce{^4_2He}",
            r"\ce{SO4^2-}",
            r"\nu",
            r"\hbar",
            r"\mathrm{Å}",
            r"^\circ\mathrm{C}",
            r"\Omega",
            r"\mu_0",
            r"\varepsilon_0",
            r"\left|  \right\rangle",
            r"\left\langle  \right|",
            r"\left\langle  \right|\left.  \right\rangle",
            r"k_{\mathrm{B}}",
            super::REDOX_TEMPLATE,
        ];
        assert_eq!(templates.len(), 25);
        for template in templates {
            assert!(
                LatexSource::parse(template).is_ok(),
                "invalid science template: {template}"
            );
        }
    }
}
