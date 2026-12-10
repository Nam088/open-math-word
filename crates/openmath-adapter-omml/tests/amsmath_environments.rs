//! amsmath display environments people paste from LaTeX documents.

use openmath_adapter_omml::parse_latex_ast;
use openmath_domain::{DomainError, MathNode};

#[test]
fn multline_with_long_reaction_becomes_lines() -> Result<(), DomainError> {
    let src = r"\begin{multline*}
  \ce{10 [Cr(N2H4CO)6]4[Cr(CN)6]3 + 1176 KMnO4 + 1399 H2SO4 ->} \\
  \ce{35 K2Cr2O7 + 1176 MnSO4 + 420 CO2 + 660 KNO3 + 223 K2SO4 + 1879 H2O}
\end{multline*}";
    let ast = parse_latex_ast(src)?;
    let MathNode::AlignedArray { rows, .. } = ast else {
        panic!("expected one line per row, got {ast:?}");
    };
    assert_eq!(rows.len(), 2);
    assert!(matches!(&rows[0][0], MathNode::Chemistry(c) if c.ends_with("->")));
    Ok(())
}

#[test]
fn split_gather_and_equation_parse() {
    for src in [
        r"\begin{split} a &= b \\ &= c \end{split}",
        r"\begin{gather*} a = b \\ c = d \end{gather*}",
        r"\begin{multline} a + b \\ + c \end{multline}",
    ] {
        assert!(parse_latex_ast(src).is_ok(), "failed: {src}");
    }
    assert_eq!(
        parse_latex_ast(r"\begin{equation*} x \end{equation*}").ok(),
        Some(MathNode::Identifier("x".into()))
    );
}

#[test]
fn spacing_and_relation_commands_round_trip() -> Result<(), DomainError> {
    for src in [r"\int\!\!\int f", r"P(A\mid B)"] {
        let latex = openmath_adapter_omml::ast_to_latex(&parse_latex_ast(src)?);
        let again = openmath_adapter_omml::ast_to_latex(&parse_latex_ast(&latex)?);
        assert_eq!(latex, again, "unstable round trip for {src}");
        assert!(!latex.contains('!') || latex.contains(r"\!"), "{src} -> {latex}");
    }
    assert!(parse_latex_ast(r"\tbinom{n}{k} + \dbinom{n}{k} + \stackrel{?}{=}").is_ok());
    Ok(())
}
