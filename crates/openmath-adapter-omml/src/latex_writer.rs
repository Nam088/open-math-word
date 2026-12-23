//! Canonical LaTeX serializer converting [`MathNode`] AST trees back into LaTeX source.

use openmath_domain::{
    ColumnAlign, DelimiterKind, EnclosureKind, MathNode, MatrixKind, NaryOperator, StackPosition,
    TextStyle,
};

/// Serializes a [`MathNode`] AST into clean LaTeX source.
#[must_use]
pub fn ast_to_latex(node: &MathNode) -> String {
    let mut out = String::new();
    write_node(node, &mut out);
    trim_unescaped_whitespace(&out).to_string()
}

fn trim_unescaped_whitespace(s: &str) -> &str {
    let mut trimmed = s.trim_start();
    while let Some(ch) = trimmed.chars().next_back() {
        if !ch.is_whitespace() {
            break;
        }
        let without_last = &trimmed[..trimmed.len() - ch.len_utf8()];
        if ch == ' ' && ends_with_odd_backslashes(without_last) {
            break;
        }
        trimmed = without_last;
    }
    trimmed
}

fn ends_with_odd_backslashes(s: &str) -> bool {
    let count = s.bytes().rev().take_while(|&b| b == b'\\').count();
    count % 2 == 1
}

fn write_node(node: &MathNode, out: &mut String) {
    match node {
        MathNode::Row(items) => write_row(items, out),
        MathNode::Identifier(id) => write_identifier(id, out),
        MathNode::Number(n) => out.push_str(n),
        MathNode::Operator(op) => write_operator(op, out),
        MathNode::Text { content, style } => write_text(content, *style, out),
        MathNode::Fraction {
            numerator,
            denominator,
            show_bar,
        } => {
            out.push_str(if *show_bar { "\\frac{" } else { "\\binom{" });
            write_node(numerator, out);
            out.push_str("}{");
            write_node(denominator, out);
            out.push('}');
        }
        MathNode::Radical { index, radicand } => {
            out.push_str("\\sqrt");
            if let Some(deg) = index {
                out.push('[');
                write_node(deg, out);
                out.push(']');
            }
            out.push('{');
            write_node(radicand, out);
            out.push('}');
        }
        MathNode::Script {
            base,
            subscript,
            superscript,
        } => write_script(base, subscript.as_deref(), superscript.as_deref(), out),
        MathNode::Nary {
            operator,
            lower,
            upper,
            body,
        } => write_nary(*operator, lower.as_deref(), upper.as_deref(), body, out),
        MathNode::Matrix { kind, rows } => write_matrix(*kind, rows, out),
        MathNode::Delimiter { left, right, body } => write_delimited(*left, *right, body, out),
        MathNode::Accent { symbol, base } => write_accent(symbol, base, out),
        MathNode::Chemistry(expr) => {
            out.push_str("\\ce{");
            out.push_str(expr);
            out.push('}');
        }
        MathNode::Enclosure { kind, body, label } => {
            write_enclosure(*kind, body, label.as_deref(), out);
        }
        MathNode::Stacked {
            base,
            annotation,
            position,
        } => {
            out.push_str(match position {
                StackPosition::Over => "\\overset{",
                StackPosition::Under => "\\underset{",
            });
            write_node(annotation, out);
            out.push_str("}{");
            write_node(base, out);
            out.push('}');
        }
        MathNode::AlignedArray { alignments, rows } => write_array(alignments, rows, out),
        MathNode::Colored { color, body } => {
            out.push_str("\\textcolor{");
            out.push_str(color);
            out.push_str("}{");
            write_node(body, out);
            out.push('}');
        }
        MathNode::LabeledArrow {
            arrow,
            above,
            below,
        } => {
            let cmd = match arrow.as_str() {
                "←" => "\\xleftarrow",
                "↔" => "\\xleftrightarrow",
                "⇒" => "\\xRightarrow",
                "⇐" => "\\xLeftarrow",
                "⇔" => "\\xLeftrightarrow",
                _ => "\\xrightarrow",
            };
            out.push_str(cmd);
            if let Some(b) = below {
                out.push('[');
                write_node(b, out);
                out.push(']');
            }
            out.push('{');
            write_node(above, out);
            out.push('}');
        }
        MathNode::RedoxMark(_) | MathNode::RedoxLink { .. } => write_redox(node, out),
        MathNode::BevelledFraction {
            numerator,
            denominator,
        } => {
            out.push_str("\\sfrac{");
            write_node(numerator, out);
            out.push_str("}{");
            write_node(denominator, out);
            out.push('}');
        }
    }
}

fn write_row(items: &[MathNode], out: &mut String) {
    for (idx, item) in items.iter().enumerate() {
        if idx > 0
            && !out.ends_with(' ')
            && (needs_space_before(item, out) || needs_space_after_prev(items, idx, item))
        {
            out.push(' ');
        }
        let next = items.get(idx + 1);
        if let MathNode::Nary {
            operator,
            lower,
            upper,
            body,
        } = item
            && nary_needs_outer_braces(body, next)
        {
            out.push('{');
            write_nary(*operator, lower.as_deref(), upper.as_deref(), body, out);
            out.push('}');
        } else {
            write_node(item, out);
        }
    }
}

fn needs_space_after_prev(items: &[MathNode], idx: usize, next: &MathNode) -> bool {
    if matches!(
        next,
        MathNode::Operator(op) if matches!(op.as_str(), ")" | "]" | "}" | "," | ";" | ":" | "!")
    ) {
        return false;
    }
    match &items[idx - 1] {
        MathNode::LabeledArrow { .. } => true,
        MathNode::Operator(op) => {
            if matches!(op.as_str(), "+" | "-" | "±" | "∓") {
                idx >= 2
                    && !matches!(
                        &items[idx - 2],
                        MathNode::Operator(prev_op)
                            if !matches!(prev_op.as_str(), ")" | "]" | "}" | "!" | "′" | "°")
                    )
            } else {
                is_binary_or_relation_operator(op)
            }
        }
        _ => false,
    }
}

fn is_binary_or_relation_operator(op: &str) -> bool {
    matches!(
        op,
        "=" | "<"
            | ">"
            | "×"
            | "·"
            | "÷"
            | "∗"
            | "⋆"
            | "⊕"
            | "⊗"
            | "⊙"
            | "•"
            | "≤"
            | "≥"
            | "≠"
            | "≈"
            | "≡"
            | "∼"
            | "≃"
            | "≅"
            | "∝"
            | "→"
            | "←"
            | "↔"
            | "⇒"
            | "⇐"
            | "⇔"
            | "⟺"
            | "⟹"
            | "⟸"
            | "↦"
            | "∈"
            | "∉"
            | "⊂"
            | "⊆"
            | "⊃"
            | "⊇"
            | "∪"
            | "∩"
            | "∖"
            | "∧"
            | "∨"
            | "⊥"
            | "∥"
            | "∽"
    )
}

fn needs_space_before(next: &MathNode, current_out: &str) -> bool {
    if current_out.is_empty()
        || current_out.ends_with([' ', '{', '(', '[', '^', '_'])
    {
        return false;
    }
    if matches!(
        next,
        MathNode::LabeledArrow { .. }
            | MathNode::Operator(_)
                if !matches!(
                    next,
                    MathNode::Operator(op)
                        if matches!(op.as_str(), ")" | "]" | "}" | "," | ";" | ":" | "!")
                )
    ) {
        return true;
    }
    // A control word must end before the next letter. This is especially
    // common when typing a variable or scripted variable immediately after
    // a Greek symbol, function name, or spacing command in 2D.
    if starts_with_ascii_letter(next) && ends_with_control_word(current_out) {
        return true;
    }
    current_out.ends_with(|ch: char| ch.is_ascii_alphanumeric())
        && match next {
            MathNode::Identifier(id) => id.starts_with('\\'),
            MathNode::Nary { .. } | MathNode::Text { .. } => true,
            _ => false,
        }
}

fn ends_with_control_word(s: &str) -> bool {
    let bytes = s.as_bytes();
    let mut i = bytes.len();
    while i > 0 && bytes[i - 1].is_ascii_alphabetic() {
        i -= 1;
    }
    if i == bytes.len() {
        return false;
    }
    ends_with_odd_backslashes(&s[..i])
}

fn starts_with_ascii_letter(node: &MathNode) -> bool {
    match node {
        MathNode::Row(items) => items.first().is_some_and(starts_with_ascii_letter),
        MathNode::Identifier(id) => {
            unicode_greek_or_special_to_latex(id).is_none()
                && !is_all_blackboard_bold(id)
                && id.starts_with(|ch: char| ch.is_ascii_alphabetic())
        }
        MathNode::Operator(op) => {
            unicode_operator_to_latex(op).is_none()
                && op.starts_with(|ch: char| ch.is_ascii_alphabetic())
        }
        MathNode::Script { base, .. } => {
            !script_base_needs_braces(base) && starts_with_ascii_letter(base)
        }
        _ => false,
    }
}

fn is_empty_node(node: &MathNode) -> bool {
    match node {
        MathNode::Row(items) => items.iter().all(is_empty_node),
        _ => false,
    }
}

fn is_all_blackboard_bold(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|ch| from_blackboard_bold(ch).is_some())
}

fn is_control_word(s: &str) -> bool {
    s.strip_prefix('\\')
        .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_alphabetic()))
}

fn write_identifier(id: &str, out: &mut String) {
    if let Some(cmd) = unicode_greek_or_special_to_latex(id) {
        out.push_str(cmd);
        return;
    }
    let mut bb_chars = String::new();
    let mut all_bb = !id.is_empty();
    for ch in id.chars() {
        if let Some(ascii) = from_blackboard_bold(ch) {
            bb_chars.push(ascii);
        } else {
            all_bb = false;
            break;
        }
    }
    if all_bb {
        out.push_str("\\mathbb{");
        out.push_str(&bb_chars);
        out.push('}');
        return;
    }
    out.push_str(id);
}

fn write_operator(op: &str, out: &mut String) {
    if let Some(cmd) = unicode_operator_to_latex(op) {
        out.push_str(cmd);
        return;
    }
    out.push_str(op);
}

fn write_text(content: &str, style: TextStyle, out: &mut String) {
    if matches!(
        content,
        "sin"
            | "cos"
            | "tan"
            | "cot"
            | "sec"
            | "csc"
            | "arcsin"
            | "arccos"
            | "arctan"
            | "sinh"
            | "cosh"
            | "tanh"
            | "ln"
            | "log"
            | "exp"
            | "lim"
            | "limsup"
            | "liminf"
            | "max"
            | "min"
            | "sup"
            | "inf"
            | "det"
            | "gcd"
            | "argmax"
            | "argmin"
    ) && style == TextStyle::Normal
    {
        out.push('\\');
        out.push_str(content);
        return;
    }
    let cmd = match style {
        TextStyle::Bold | TextStyle::BoldItalic => "\\mathbf{",
        TextStyle::Italic => "\\textit{",
        TextStyle::Normal | TextStyle::Monospace => "\\text{",
    };
    out.push_str(cmd);
    out.push_str(content);
    out.push('}');
}

fn write_script(
    base: &MathNode,
    sub: Option<&MathNode>,
    sup: Option<&MathNode>,
    out: &mut String,
) {
    if script_base_needs_braces(base) {
        out.push('{');
        write_node(base, out);
        out.push('}');
    } else {
        write_node(base, out);
    }
    if let Some(s) = sub {
        out.push_str("_{");
        write_node(s, out);
        out.push('}');
    }
    if let Some(p) = sup {
        out.push_str("^{");
        write_node(p, out);
        out.push('}');
    }
}

fn write_redox(node: &MathNode, out: &mut String) {
    match node {
        MathNode::RedoxMark(id) => {
            out.push_str("\\redoxmark{");
            out.push_str(id);
            out.push('}');
        }
        MathNode::RedoxLink {
            from,
            to,
            label,
            position,
        } => {
            out.push_str(match position {
                StackPosition::Over => "\\redoxover{",
                StackPosition::Under => "\\redoxunder{",
            });
            out.push_str(from);
            out.push_str("}{");
            out.push_str(to);
            out.push_str("}{");
            out.push_str(label);
            out.push('}');
        }
        _ => {}
    }
}

fn script_base_needs_braces(base: &MathNode) -> bool {
    match base {
        MathNode::Row(items) => match items.as_slice() {
            [single] => script_base_needs_braces(single),
            _ => true,
        },
        MathNode::Script { .. }
        | MathNode::Nary { .. }
        | MathNode::Enclosure {
            kind: EnclosureKind::Overbrace | EnclosureKind::Underbrace,
            ..
        } => true,
        MathNode::Number(n) => n.len() != 1,
        MathNode::Identifier(id) => {
            if unicode_greek_or_special_to_latex(id).is_some()
                || is_all_blackboard_bold(id)
                || is_control_word(id)
            {
                false
            } else {
                id.chars().count() != 1
            }
        }
        MathNode::Operator(op) => {
            unicode_operator_to_latex(op).is_none() && op.chars().count() != 1
        }
        MathNode::Text { .. }
        | MathNode::Fraction { .. }
        | MathNode::Radical { .. }
        | MathNode::Matrix { .. }
        | MathNode::Delimiter { .. }
        | MathNode::Accent { .. }
        | MathNode::Chemistry(_)
        | MathNode::Enclosure { .. }
        | MathNode::Stacked { .. }
        | MathNode::AlignedArray { .. }
        | MathNode::Colored { .. }
        | MathNode::LabeledArrow { .. }
        | MathNode::BevelledFraction { .. }
        | MathNode::RedoxMark(_)
        | MathNode::RedoxLink { .. } => false,
    }
}

fn write_nary(
    operator: NaryOperator,
    lower: Option<&MathNode>,
    upper: Option<&MathNode>,
    body: &MathNode,
    out: &mut String,
) {
    let cmd = match operator {
        NaryOperator::Integral => "\\int",
        NaryOperator::DoubleIntegral => "\\iint",
        NaryOperator::TripleIntegral => "\\iiint",
        NaryOperator::ContourIntegral => "\\oint",
        NaryOperator::SurfaceIntegral => "\\oiint",
        NaryOperator::Sum => "\\sum",
        NaryOperator::Product => "\\prod",
        NaryOperator::Coproduct => "\\coprod",
        NaryOperator::Union => "\\bigcup",
        NaryOperator::Intersection => "\\bigcap",
        NaryOperator::DirectSum => "\\bigoplus",
    };
    out.push_str(cmd);
    if let Some(l) = lower {
        out.push_str("_{");
        write_node(l, out);
        out.push('}');
    }
    if let Some(u) = upper {
        out.push_str("^{");
        write_node(u, out);
        out.push('}');
    }
    if !is_empty_node(body) {
        out.push(' ');
        if nary_body_needs_braces(body) {
            out.push('{');
            write_node(body, out);
            out.push('}');
        } else {
            write_node(body, out);
        }
    }
}

fn nary_needs_outer_braces(body: &MathNode, next: Option<&MathNode>) -> bool {
    let Some(next_node) = next else {
        return false;
    };
    let has_body = !is_empty_node(body);
    !node_starts_with_nary_boundary(next_node, has_body)
}

fn nary_body_needs_braces(body: &MathNode) -> bool {
    let mut paren_depth: usize = 0;
    let mut seen_any = false;
    if check_nary_body_nodes(body, &mut paren_depth, &mut seen_any) {
        return true;
    }
    paren_depth > 0
}

fn check_nary_body_nodes(node: &MathNode, paren_depth: &mut usize, seen_any: &mut bool) -> bool {
    match node {
        MathNode::Row(items) => {
            for item in items {
                if check_nary_body_nodes(item, paren_depth, seen_any) {
                    return true;
                }
            }
            false
        }
        other => {
            if *paren_depth == 0 && node_starts_with_nary_boundary(other, *seen_any) {
                return true;
            }
            if let MathNode::Operator(op) = other {
                match op.as_str() {
                    "(" | "[" => *paren_depth += 1,
                    ")" | "]" => *paren_depth = paren_depth.saturating_sub(1),
                    _ => {}
                }
            }
            *seen_any = true;
            false
        }
    }
}

fn node_starts_with_nary_boundary(node: &MathNode, has_body: bool) -> bool {
    match node {
        MathNode::Row(items) => items
            .first()
            .is_some_and(|first| node_starts_with_nary_boundary(first, has_body)),
        MathNode::Operator(op) => is_nary_boundary_operator(op, has_body),
        MathNode::LabeledArrow { .. } => true,
        MathNode::Script { base, .. } => {
            !script_base_needs_braces(base) && node_starts_with_nary_boundary(base, has_body)
        }
        _ => false,
    }
}

fn is_nary_boundary_operator(op: &str, has_body: bool) -> bool {
    if matches!(
        op,
        ")" | "]"
            | "="
            | "<"
            | ">"
            | ","
            | ";"
            | "≤"
            | "≥"
            | "≠"
            | "≈"
            | "≡"
            | "∼"
            | "≅"
            | "∝"
            | "→"
            | "←"
            | "↔"
            | "⇒"
            | "⇐"
            | "⇔"
            | "⟺"
            | "⟹"
            | "⟸"
            | "↦"
            | "∈"
            | "∉"
            | "⊂"
            | "⊆"
            | "⊃"
            | "⊇"
            | "∴"
            | "∵"
    ) {
        return true;
    }
    has_body && matches!(op, "+" | "-" | "±" | "∓")
}

fn write_matrix(kind: MatrixKind, rows: &[Vec<MathNode>], out: &mut String) {
    let env = match kind {
        MatrixKind::Plain => "aligned",
        MatrixKind::Parentheses => "pmatrix",
        MatrixKind::Brackets => "bmatrix",
        MatrixKind::Braces => "Bmatrix",
        MatrixKind::VerticalBars => "vmatrix",
        MatrixKind::DoubleVerticalBars => "Vmatrix",
        MatrixKind::Cases => "cases",
    };
    out.push_str("\\begin{");
    out.push_str(env);
    out.push_str("} ");
    write_rows_body(rows, out);
    out.push_str(" \\end{");
    out.push_str(env);
    out.push('}');
}

fn write_array(alignments: &[ColumnAlign], rows: &[Vec<MathNode>], out: &mut String) {
    out.push_str("\\begin{array}{");
    if alignments.is_empty() {
        out.push('c');
    } else {
        for align in alignments {
            out.push(match align {
                ColumnAlign::Left => 'l',
                ColumnAlign::Center => 'c',
                ColumnAlign::Right => 'r',
            });
        }
    }
    out.push_str("} ");
    write_rows_body(rows, out);
    out.push_str(" \\end{array}");
}

fn write_rows_body(rows: &[Vec<MathNode>], out: &mut String) {
    for (r_idx, row) in rows.iter().enumerate() {
        if r_idx > 0 {
            out.push_str(" \\\\ ");
        }
        for (c_idx, cell) in row.iter().enumerate() {
            if c_idx > 0 {
                out.push_str(" & ");
            }
            if is_empty_node(cell) {
                out.push_str("{}");
            } else {
                write_node(cell, out);
            }
        }
    }
}

fn write_delimited(
    left: DelimiterKind,
    right: DelimiterKind,
    body: &MathNode,
    out: &mut String,
) {
    if left == DelimiterKind::ParenOpen
        && right == DelimiterKind::ParenClose
        && let MathNode::Fraction {
            numerator,
            denominator,
            show_bar: false,
        } = body
    {
        out.push_str("\\binom{");
        write_node(numerator, out);
        out.push_str("}{");
        write_node(denominator, out);
        out.push('}');
        return;
    }
    out.push_str("\\left");
    out.push_str(delimiter_to_latex(left));
    if is_empty_node(body) {
        out.push_str(" \\right");
    } else {
        out.push(' ');
        write_node(body, out);
        out.push_str(" \\right");
    }
    out.push_str(delimiter_to_latex(right));
}

fn write_accent(symbol: &str, base: &MathNode, out: &mut String) {
    let wide = matches!(base, MathNode::Row(items) if items.len() > 1);
    let cmd = match symbol {
        "\u{20D7}" => "\\vec",
        "\u{20D6}" => "\\overleftarrow",
        "\u{0302}" => if wide { "\\widehat" } else { "\\hat" },
        "\u{0303}" => if wide { "\\widetilde" } else { "\\tilde" },
        "\u{0307}" => "\\dot",
        "\u{0308}" => "\\ddot",
        "\u{0305}" => "\\overline",
        "\u{0332}" => "\\underline",
        "⌒" => "\\overarc",
        _ => "\\bar",
    };
    out.push_str(cmd);
    out.push('{');
    write_node(base, out);
    out.push('}');
}

fn write_enclosure(
    kind: EnclosureKind,
    body: &MathNode,
    label: Option<&MathNode>,
    out: &mut String,
) {
    let (cmd, script_char) = match kind {
        EnclosureKind::Boxed => ("\\boxed", None),
        EnclosureKind::Cancel => ("\\cancel", None),
        EnclosureKind::Overbrace => ("\\overbrace", Some('^')),
        EnclosureKind::Underbrace => ("\\underbrace", Some('_')),
    };
    out.push_str(cmd);
    out.push('{');
    write_node(body, out);
    out.push('}');
    if let (Some(ch), Some(lbl)) = (script_char, label) {
        out.push(ch);
        out.push('{');
        write_node(lbl, out);
        out.push('}');
    }
}

const fn delimiter_to_latex(kind: DelimiterKind) -> &'static str {
    match kind {
        DelimiterKind::ParenOpen => "(",
        DelimiterKind::ParenClose => ")",
        DelimiterKind::BracketOpen => "[",
        DelimiterKind::BracketClose => "]",
        DelimiterKind::BraceOpen => "\\{",
        DelimiterKind::BraceClose => "\\}",
        DelimiterKind::Pipe => "|",
        DelimiterKind::DoublePipe => "\\|",
        DelimiterKind::AngleOpen => "\\langle",
        DelimiterKind::AngleClose => "\\rangle",
        DelimiterKind::FloorOpen => "\\lfloor",
        DelimiterKind::FloorClose => "\\rfloor",
        DelimiterKind::CeilOpen => "\\lceil",
        DelimiterKind::CeilClose => "\\rceil",
        DelimiterKind::Empty => ".",
    }
}

fn unicode_greek_or_special_to_latex(s: &str) -> Option<&'static str> {
    match s {
        "α" => Some("\\alpha"),
        "β" => Some("\\beta"),
        "γ" => Some("\\gamma"),
        "δ" => Some("\\delta"),
        "ε" => Some("\\varepsilon"),
        "ζ" => Some("\\zeta"),
        "η" => Some("\\eta"),
        "θ" => Some("\\theta"),
        "ι" => Some("\\iota"),
        "κ" => Some("\\kappa"),
        "λ" => Some("\\lambda"),
        "μ" => Some("\\mu"),
        "ν" => Some("\\nu"),
        "ξ" => Some("\\xi"),
        "π" => Some("\\pi"),
        "ϖ" => Some("\\varpi"),
        "ρ" => Some("\\rho"),
        "ϱ" => Some("\\varrho"),
        "σ" => Some("\\sigma"),
        "ς" => Some("\\varsigma"),
        "τ" => Some("\\tau"),
        "υ" => Some("\\upsilon"),
        "φ" => Some("\\varphi"),
        "χ" => Some("\\chi"),
        "ψ" => Some("\\psi"),
        "ω" => Some("\\omega"),
        "Γ" => Some("\\Gamma"),
        "Δ" => Some("\\Delta"),
        "Θ" => Some("\\Theta"),
        "Λ" => Some("\\Lambda"),
        "Ξ" => Some("\\Xi"),
        "Π" => Some("\\Pi"),
        "Σ" => Some("\\Sigma"),
        "Υ" => Some("\\Upsilon"),
        "Φ" => Some("\\Phi"),
        "Ψ" => Some("\\Psi"),
        "Ω" => Some("\\Omega"),
        "∅" => Some("\\emptyset"),
        "∞" => Some("\\infty"),
        "ℏ" => Some("\\hbar"),
        "ℓ" => Some("\\ell"),
        "ℵ" => Some("\\aleph"),
        "ℜ" => Some("\\Re"),
        "ℑ" => Some("\\Im"),
        _ => None,
    }
}

fn unicode_operator_to_latex(op: &str) -> Option<&'static str> {
    match op {
        "×" => Some("\\times"),
        "·" => Some("\\cdot"),
        "÷" => Some("\\div"),
        "±" => Some("\\pm"),
        "∓" => Some("\\mp"),
        "∗" => Some("\\ast"),
        "⋆" => Some("\\star"),
        "⊕" => Some("\\oplus"),
        "⊗" => Some("\\otimes"),
        "⊙" => Some("\\odot"),
        "•" => Some("\\bullet"),
        "≤" => Some("\\le"),
        "≥" => Some("\\ge"),
        "≠" => Some("\\neq"),
        "≈" => Some("\\approx"),
        "≡" => Some("\\equiv"),
        "∼" => Some("\\sim"),
        "≃" => Some("\\simeq"),
        "≅" => Some("\\cong"),
        "∝" => Some("\\propto"),
        "→" => Some("\\to"),
        "←" => Some("\\leftarrow"),
        "↔" => Some("\\leftrightarrow"),
        "⇒" => Some("\\Rightarrow"),
        "⇐" => Some("\\Leftarrow"),
        "⇔" => Some("\\Leftrightarrow"),
        "⟺" => Some("\\iff"),
        "⟹" => Some("\\implies"),
        "⟸" => Some("\\impliedby"),
        "↦" => Some("\\mapsto"),
        "↗" => Some("\\nearrow"),
        "↘" => Some("\\searrow"),
        "↖" => Some("\\nwarrow"),
        "↙" => Some("\\swarrow"),
        "∈" => Some("\\in"),
        "∉" => Some("\\notin"),
        "⊂" => Some("\\subset"),
        "⊆" => Some("\\subseteq"),
        "⊃" => Some("\\supset"),
        "⊇" => Some("\\supseteq"),
        "∪" => Some("\\cup"),
        "∩" => Some("\\cap"),
        "∖" => Some("\\setminus"),
        "∀" => Some("\\forall"),
        "∃" => Some("\\exists"),
        "∄" => Some("\\nexists"),
        "¬" => Some("\\neg"),
        "∧" => Some("\\land"),
        "∨" => Some("\\lor"),
        "⊤" => Some("\\top"),
        "∴" => Some("\\therefore"),
        "∵" => Some("\\because"),
        "∂" => Some("\\partial"),
        "∇" => Some("\\nabla"),
        "′" => Some("\\prime"),
        "°" => Some("\\degree"),
        "∘" => Some("\\circ"),
        "△" => Some("\\triangle"),
        "□" => Some("\\square"),
        "◇" => Some("\\diamond"),
        "∠" => Some("\\angle"),
        "∡" => Some("\\measuredangle"),
        "∢" => Some("\\sphericalangle"),
        "⊥" => Some("\\perp"),
        "∥" => Some("\\parallel"),
        "∽" => Some("\\backsim"),
        "⌢" => Some("\\frown"),
        "⌣" => Some("\\smile"),
        "⌊" => Some("\\lfloor"),
        "⌋" => Some("\\rfloor"),
        "⌈" => Some("\\lceil"),
        "⌉" => Some("\\rceil"),
        "⟨" => Some("\\langle"),
        "⟩" => Some("\\rangle"),
        "…" => Some("\\ldots"),
        "⋯" => Some("\\cdots"),
        "⋮" => Some("\\vdots"),
        "∣" => Some("\\mid"),
        "⋱" => Some("\\ddots"),
        "∭" => Some("\\iiint"),
        "∯" => Some("\\oiint"),
        "⨁" => Some("\\bigoplus"),
        "\u{2009}" => Some("\\,"),
        "\u{200B}" => Some("\\!"),
        "\u{205F}" => Some("\\:"),
        "\u{2004}" => Some("\\;"),
        "\u{00A0}" => Some("\\ "),
        "\u{2001}" => Some("\\quad"),
        "\u{2001}\u{2001}" => Some("\\qquad"),
        "{" => Some("\\{"),
        "}" => Some("\\}"),
        "%" => Some("\\%"),
        "&" => Some("\\&"),
        "$" => Some("\\$"),
        "#" => Some("\\#"),
        "_" => Some("\\_"),
        _ => None,
    }
}

const fn from_blackboard_bold(ch: char) -> Option<char> {
    match ch {
        'ℝ' => Some('R'),
        'ℕ' => Some('N'),
        'ℤ' => Some('Z'),
        'ℚ' => Some('Q'),
        'ℂ' => Some('C'),
        'ℍ' => Some('H'),
        'ℙ' => Some('P'),
        '𝔸' => Some('A'),
        '𝔹' => Some('B'),
        '𝔻' => Some('D'),
        '𝔼' => Some('E'),
        '𝔽' => Some('F'),
        '𝔾' => Some('G'),
        '𝕀' => Some('I'),
        '𝕁' => Some('J'),
        '𝕂' => Some('K'),
        '𝕃' => Some('L'),
        '𝕄' => Some('M'),
        '𝕆' => Some('O'),
        '𝕊' => Some('S'),
        '𝕋' => Some('T'),
        '𝕌' => Some('U'),
        '𝕍' => Some('V'),
        '𝕎' => Some('W'),
        '𝕏' => Some('X'),
        '𝕐' => Some('Y'),
        '𝟙' => Some('1'),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn separates_a_control_word_from_a_following_variable() {
        let ast = MathNode::Row(vec![
            MathNode::Identifier("θ".into()),
            MathNode::Identifier("a".into()),
        ]);
        assert_eq!(ast_to_latex(&ast), r"\theta a");
    }

    use openmath_domain::DomainError;

    use crate::parser::parse_latex_ast;

    use super::*;

    #[test]
    fn diagonal_arrows_parse_and_round_trip() -> Result<(), DomainError> {
        for (cmd, glyph) in [
            ("\\nearrow", "↗"),
            ("\\searrow", "↘"),
            ("\\nwarrow", "↖"),
            ("\\swarrow", "↙"),
        ] {
            let ast = parse_latex_ast(cmd)?;
            assert_eq!(ast, MathNode::Operator(glyph.to_string()), "parse {cmd}");
            assert_eq!(ast_to_latex(&ast), cmd, "write {glyph}");
        }
        Ok(())
    }

    #[test]
    fn round_trips_core_structures_cleanly() -> Result<(), DomainError> {
        let samples = [
            "\\frac{-b \\pm \\sqrt{b^{2} - 4ac}}{2a}",
            "\\int_{0}^{\\infty} e^{-x^{2}} dx",
            "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}",
            "\\boxed{E = mc^{2}}",
            "\\overset{def}{=} \\underset{x}{\\min}",
            "\\begin{array}{lcr} a & b & c \\\\ 1 & 2 & 3 \\end{array}",
        ];
        for src in samples {
            let ast = parse_latex_ast(src)?;
            let generated = ast_to_latex(&ast);
            let reparsed = parse_latex_ast(&generated)?;
            assert_eq!(ast, reparsed, "mismatch on {src} -> {generated}");
        }
        Ok(())
    }

    #[test]
    fn round_trips_explicit_latex_spacing_without_raw_unicode() -> Result<(), DomainError> {
        let cases = [
            ("x \\, dx", "\\,"),
            ("a \\: b", "\\:"),
            ("a \\; b", "\\;"),
            ("a \\ b", "\\ "),
            ("a \\ ", "\\ "),
            ("a \\quad b", "\\quad"),
            ("a \\qquad b", "\\qquad"),
            ("\\int_{0}^{\\infty} x \\, dx", "\\,"),
            ("a \\, b \\: c \\; d \\quad e \\qquad f", "\\qquad"),
        ];
        for (src, expected_token) in cases {
            let ast = parse_latex_ast(src)?;
            let generated = ast_to_latex(&ast);
            assert!(
                generated.contains(expected_token),
                "expected {expected_token:?} in {generated:?} for {src:?}"
            );
            assert!(
                !generated.contains('\u{2009}')
                    && !generated.contains('\u{2001}')
                    && !generated.contains('\u{205F}')
                    && !generated.contains('\u{2004}')
                    && !generated.contains('\u{00A0}'),
                "raw unicode space leaked into {generated:?}"
            );
            let reparsed = parse_latex_ast(&generated)?;
            assert_eq!(ast, reparsed, "spacing mismatch on {src} -> {generated}");
        }
        Ok(())
    }

    #[test]
    fn wraps_multi_token_and_compound_script_bases() -> Result<(), DomainError> {
        let ten_cubed = MathNode::Script {
            base: Box::new(MathNode::Number("10".into())),
            subscript: None,
            superscript: Some(Box::new(MathNode::Number("3".into()))),
        };
        let ten_latex = ast_to_latex(&ten_cubed);
        assert_eq!(ten_latex, "{10}^{3}");
        assert_eq!(parse_latex_ast(&ten_latex)?, ten_cubed);

        let split_digits_ten_cubed = MathNode::Script {
            base: Box::new(MathNode::Row(vec![
                MathNode::Number("1".into()),
                MathNode::Number("0".into()),
            ])),
            subscript: None,
            superscript: Some(Box::new(MathNode::Number("3".into()))),
        };
        let split_latex = ast_to_latex(&split_digits_ten_cubed);
        assert_eq!(split_latex, "{10}^{3}");
        assert_eq!(parse_latex_ast(&split_latex)?, ten_cubed);

        let grouped_poly = MathNode::Script {
            base: Box::new(MathNode::Row(vec![
                MathNode::Operator("(".into()),
                MathNode::Identifier("x".into()),
                MathNode::Operator("+".into()),
                MathNode::Number("1".into()),
                MathNode::Operator(")".into()),
            ])),
            subscript: None,
            superscript: Some(Box::new(MathNode::Number("2".into()))),
        };
        let grouped_latex = ast_to_latex(&grouped_poly);
        assert!(grouped_latex.starts_with('{') && grouped_latex.ends_with("}^{2}"));
        assert_eq!(parse_latex_ast(&grouped_latex)?, grouped_poly);

        let scripted_nary = MathNode::Script {
            base: Box::new(MathNode::Nary {
                operator: NaryOperator::Integral,
                lower: Some(Box::new(MathNode::Number("0".into()))),
                upper: Some(Box::new(MathNode::Number("1".into()))),
                body: Box::new(MathNode::Identifier("x".into())),
            }),
            subscript: None,
            superscript: Some(Box::new(MathNode::Number("2".into()))),
        };
        let scripted_nary_latex = ast_to_latex(&scripted_nary);
        assert_eq!(scripted_nary_latex, "{\\int_{0}^{1} x}^{2}");
        assert_eq!(parse_latex_ast(&scripted_nary_latex)?, scripted_nary);

        let samples = [
            "{10}^{3}",
            "(x+1)^2",
            "{(x+1)}^{2}",
            "\\left(x + 1\\right)^{2}",
            "x_{1}^{2}",
            "{x^{2}}^{3}",
            "{x_{1}}^{2}",
            "{}^{2}",
            "{}^{}",
            "{}_{}",
            "{\\int_{0}^{1} x}^{2}",
            "{\\overbrace{x}}^{2}",
        ];
        for src in samples {
            let ast = parse_latex_ast(src)?;
            let generated = ast_to_latex(&ast);
            let reparsed = parse_latex_ast(&generated)?;
            assert_eq!(ast, reparsed, "script mismatch on {src} -> {generated}");
        }
        Ok(())
    }

    #[test]
    fn preserves_mathbf_and_table_environments_on_round_trip() -> Result<(), DomainError> {
        let bold_ast = parse_latex_ast("\\mathbf{M}")?;
        let bold_latex = ast_to_latex(&bold_ast);
        assert_eq!(bold_latex, "\\mathbf{M}");
        assert_eq!(parse_latex_ast(&bold_latex)?, bold_ast);

        let env_cases = [
            (
                "\\begin{aligned} x + y &= 1 \\\\ x - y &= 0 \\end{aligned}",
                "\\begin{aligned}",
                "\\end{aligned}",
            ),
            (
                "\\begin{cases} x^{2} & x \\ge 0 \\\\ -x & x < 0 \\end{cases}",
                "\\begin{cases}",
                "\\end{cases}",
            ),
            (
                "\\begin{bmatrix} 1 & 0 \\\\ 0 & 1 \\end{bmatrix}",
                "\\begin{bmatrix}",
                "\\end{bmatrix}",
            ),
            (
                "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}",
                "\\begin{pmatrix}",
                "\\end{pmatrix}",
            ),
            (
                "\\begin{vmatrix} a & b \\\\ c & d \\end{vmatrix}",
                "\\begin{vmatrix}",
                "\\end{vmatrix}",
            ),
            (
                "\\begin{Vmatrix} a & b \\\\ c & d \\end{Vmatrix}",
                "\\begin{Vmatrix}",
                "\\end{Vmatrix}",
            ),
            (
                "\\begin{Bmatrix} a & b \\\\ c & d \\end{Bmatrix}",
                "\\begin{Bmatrix}",
                "\\end{Bmatrix}",
            ),
        ];
        for (src, begin_tag, end_tag) in env_cases {
            let ast = parse_latex_ast(src)?;
            let generated = ast_to_latex(&ast);
            assert!(
                generated.contains(begin_tag) && generated.contains(end_tag),
                "lost environment in {src} -> {generated}"
            );
            let reparsed = parse_latex_ast(&generated)?;
            assert_eq!(ast, reparsed, "env mismatch on {src} -> {generated}");
        }

        let initial = "\\mathbf{M} = \\int_{0}^{\\infty} \\frac{\\sqrt{x^{2}+\\lambda}}{e^{x}+1}\\,dx \\cdot \\begin{bmatrix} \\cos\\theta & \\sin\\theta \\\\ \\sin\\theta & \\cos\\theta \\end{bmatrix}";
        let initial_ast = parse_latex_ast(initial)?;
        let initial_generated = ast_to_latex(&initial_ast);
        assert!(initial_generated.contains("\\mathbf{M}"));
        assert!(initial_generated.contains("\\,"));
        assert!(initial_generated.contains("\\begin{bmatrix}"));
        assert_eq!(parse_latex_ast(&initial_generated)?, initial_ast);
        Ok(())
    }

    #[test]
    fn preserves_nary_limits_and_body_boundaries() -> Result<(), DomainError> {
        let ast_cases = [
            // Additive expression inside Nary body followed by + C outside
            MathNode::Row(vec![
                MathNode::Nary {
                    operator: NaryOperator::Integral,
                    lower: Some(Box::new(MathNode::Number("0".into()))),
                    upper: Some(Box::new(MathNode::Number("1".into()))),
                    body: Box::new(MathNode::Row(vec![
                        MathNode::Identifier("x".into()),
                        MathNode::Operator("+".into()),
                        MathNode::Number("1".into()),
                    ])),
                },
                MathNode::Operator("+".into()),
                MathNode::Identifier("C".into()),
            ]),
            // Empty Nary body followed by variable outside
            MathNode::Row(vec![
                MathNode::Nary {
                    operator: NaryOperator::Integral,
                    lower: Some(Box::new(MathNode::Number("0".into()))),
                    upper: Some(Box::new(MathNode::Identifier("∞".into()))),
                    body: Box::new(MathNode::Row(Vec::new())),
                },
                MathNode::Identifier("x".into()),
            ]),
            // Empty Nary body followed by + C outside
            MathNode::Row(vec![
                MathNode::Nary {
                    operator: NaryOperator::Sum,
                    lower: Some(Box::new(MathNode::Row(Vec::new()))),
                    upper: Some(Box::new(MathNode::Row(Vec::new()))),
                    body: Box::new(MathNode::Row(Vec::new())),
                },
                MathNode::Operator("+".into()),
                MathNode::Identifier("C".into()),
            ]),
            // Non-empty Nary body followed by non-boundary token outside
            MathNode::Row(vec![
                MathNode::Nary {
                    operator: NaryOperator::Product,
                    lower: Some(Box::new(MathNode::Identifier("k".into()))),
                    upper: Some(Box::new(MathNode::Identifier("n".into()))),
                    body: Box::new(MathNode::Identifier("x".into())),
                },
                MathNode::Identifier("y".into()),
            ]),
            // Unclosed parenthesis inside Nary body followed by ) outside
            MathNode::Row(vec![
                MathNode::Nary {
                    operator: NaryOperator::Integral,
                    lower: None,
                    upper: None,
                    body: Box::new(MathNode::Row(vec![
                        MathNode::Operator("(".into()),
                        MathNode::Identifier("x".into()),
                    ])),
                },
                MathNode::Operator(")".into()),
            ]),
            // Empty limits with non-empty body
            MathNode::Nary {
                operator: NaryOperator::Sum,
                lower: Some(Box::new(MathNode::Row(Vec::new()))),
                upper: Some(Box::new(MathNode::Row(Vec::new()))),
                body: Box::new(MathNode::Identifier("a".into())),
            },
        ];

        for ast in ast_cases {
            let generated = ast_to_latex(&ast);
            let reparsed = parse_latex_ast(&generated)?;
            assert_eq!(ast, reparsed, "nary mismatch on {generated}");
        }
        Ok(())
    }

    #[test]
    fn round_trips_empty_placeholders_across_all_constructs() -> Result<(), DomainError> {
        let samples = [
            "\\frac{}{2}",
            "\\frac{1}{}",
            "\\frac{}{}",
            "\\binom{}{}",
            "\\sqrt{}",
            "\\sqrt[3]{}",
            "\\sqrt[]{x}",
            "\\sqrt[]{}",
            "\\sqrt[3]{x}",
            "x^{}",
            "x_{}",
            "x_{i}^{}",
            "x_{}^{}",
            "{}^{}",
            "{}_{}",
            "\\int_{}^{}",
            "\\sum_{}^{}",
            "\\begin{bmatrix} {} & {} \\\\ {} & {} \\end{bmatrix}",
            "\\begin{cases} {} \\\\ {} \\end{cases}",
            "\\begin{cases} x \\\\ {} \\end{cases}",
            "\\begin{aligned} {} & = {} \\\\ a & = {} \\end{aligned}",
            "\\begin{array}{lr} {} & {} \\\\ a & {} \\end{array}",
            "\\boxed{}",
            "\\cancel{}",
            "\\overbrace{}",
            "\\overbrace{}^{}",
            "\\underbrace{}_{}",
            "\\left( \\right)",
            "\\left[ \\right]",
            "\\left\\{ \\right\\}",
            "\\left\\langle \\right\\rangle",
            "\\left| \\right|",
            "\\vec{}",
            "\\hat{}",
            "\\overset{}{}",
            "\\underset{}{}",
            "\\text{}",
            "\\mathbf{}",
        ];
        for src in samples {
            let ast = parse_latex_ast(src)?;
            let generated = ast_to_latex(&ast);
            let reparsed = parse_latex_ast(&generated)?;
            assert_eq!(ast, reparsed, "empty slot mismatch on {src} -> {generated}");
        }
        Ok(())
    }

    #[test]
    fn separates_control_words_before_scripted_identifiers_and_escapes_operators()
    -> Result<(), DomainError> {
        let sin_x2 = MathNode::Row(vec![
            MathNode::Text {
                content: "sin".into(),
                style: TextStyle::Normal,
            },
            MathNode::Script {
                base: Box::new(MathNode::Identifier("x".into())),
                subscript: None,
                superscript: Some(Box::new(MathNode::Number("2".into()))),
            },
        ]);
        let generated = ast_to_latex(&sin_x2);
        assert_eq!(generated, "\\sin x^{2}");
        assert_eq!(parse_latex_ast(&generated)?, sin_x2);

        let escaped = "\\{ \\} \\% \\& \\$ \\# \\_";
        let escaped_ast = parse_latex_ast(escaped)?;
        let escaped_gen = ast_to_latex(&escaped_ast);
        assert_eq!(parse_latex_ast(&escaped_gen)?, escaped_ast);
        Ok(())
    }

    #[test]
    fn preserves_all_ribbon_empty_slot_templates_structure_and_round_trip()
    -> Result<(), DomainError> {
        let empty = || MathNode::Row(Vec::new());
        let empty_box = || Box::new(empty());

        let assert_round_trip = |src: &str, expected: MathNode| -> Result<(), DomainError> {
            let ast = parse_latex_ast(src)?;
            assert_eq!(ast, expected, "AST mismatch for {src:?}");
            let generated = ast_to_latex(&ast);
            let reparsed = parse_latex_ast(&generated)?;
            assert_eq!(
                reparsed, expected,
                "round-trip mismatch for {src:?} -> {generated:?}"
            );
            Ok(())
        };

        // Fractions & binomials
        assert_round_trip(
            "\\frac{}{}",
            MathNode::Fraction {
                numerator: empty_box(),
                denominator: empty_box(),
                show_bar: true,
            },
        )?;
        assert_round_trip(
            "\\binom{}{}",
            MathNode::Delimiter {
                left: DelimiterKind::ParenOpen,
                right: DelimiterKind::ParenClose,
                body: Box::new(MathNode::Fraction {
                    numerator: empty_box(),
                    denominator: empty_box(),
                    show_bar: false,
                }),
            },
        )?;

        // Radicals: index None vs Some(empty)
        assert_round_trip(
            "\\sqrt{}",
            MathNode::Radical {
                index: None,
                radicand: empty_box(),
            },
        )?;
        assert_round_trip(
            "\\sqrt[]{}",
            MathNode::Radical {
                index: Some(empty_box()),
                radicand: empty_box(),
            },
        )?;

        // Scripts preserving empty base, sub, sup
        assert_round_trip(
            "{}^{}",
            MathNode::Script {
                base: empty_box(),
                subscript: None,
                superscript: Some(empty_box()),
            },
        )?;
        assert_round_trip(
            "{}_{}",
            MathNode::Script {
                base: empty_box(),
                subscript: Some(empty_box()),
                superscript: None,
            },
        )?;
        assert_round_trip(
            "{}^{}_{}",
            MathNode::Script {
                base: empty_box(),
                subscript: Some(empty_box()),
                superscript: Some(empty_box()),
            },
        )?;

        // All 11 N-ary operators with empty lower/upper/body slots
        let nary_cases = [
            ("\\int_{}^{}", NaryOperator::Integral),
            ("\\iint_{}^{}", NaryOperator::DoubleIntegral),
            ("\\iiint_{}^{}", NaryOperator::TripleIntegral),
            ("\\oint_{}^{}", NaryOperator::ContourIntegral),
            ("\\oiint_{}^{}", NaryOperator::SurfaceIntegral),
            ("\\sum_{}^{}", NaryOperator::Sum),
            ("\\prod_{}^{}", NaryOperator::Product),
            ("\\coprod_{}^{}", NaryOperator::Coproduct),
            ("\\bigcup_{}^{}", NaryOperator::Union),
            ("\\bigcap_{}^{}", NaryOperator::Intersection),
            ("\\bigoplus_{}^{}", NaryOperator::DirectSum),
        ];
        for (src, operator) in nary_cases {
            assert_round_trip(
                src,
                MathNode::Nary {
                    operator,
                    lower: Some(empty_box()),
                    upper: Some(empty_box()),
                    body: empty_box(),
                },
            )?;
        }

        // Accents including \overline{} and \underline{}
        let accent_cases = [
            ("\\vec{}", "\u{20D7}"),
            ("\\hat{}", "\u{0302}"),
            ("\\bar{}", "\u{0304}"),
            ("\\tilde{}", "\u{0303}"),
            ("\\dot{}", "\u{0307}"),
            ("\\ddot{}", "\u{0308}"),
            ("\\overline{}", "\u{0305}"),
            ("\\underline{}", "\u{0332}"),
        ];
        for (src, symbol) in accent_cases {
            assert_round_trip(
                src,
                MathNode::Accent {
                    symbol: symbol.to_string(),
                    base: empty_box(),
                },
            )?;
        }

        // Enclosures preserving empty body and optional empty label
        assert_round_trip(
            "\\boxed{}",
            MathNode::Enclosure {
                kind: EnclosureKind::Boxed,
                body: empty_box(),
                label: None,
            },
        )?;
        assert_round_trip(
            "\\cancel{}",
            MathNode::Enclosure {
                kind: EnclosureKind::Cancel,
                body: empty_box(),
                label: None,
            },
        )?;
        assert_round_trip(
            "\\overbrace{}^{}",
            MathNode::Enclosure {
                kind: EnclosureKind::Overbrace,
                body: empty_box(),
                label: Some(empty_box()),
            },
        )?;
        assert_round_trip(
            "\\underbrace{}_{}",
            MathNode::Enclosure {
                kind: EnclosureKind::Underbrace,
                body: empty_box(),
                label: Some(empty_box()),
            },
        )?;

        // Stacked annotations preserving empty base and empty annotation
        assert_round_trip(
            "\\overset{}{}",
            MathNode::Stacked {
                base: empty_box(),
                annotation: empty_box(),
                position: StackPosition::Over,
            },
        )?;
        assert_round_trip(
            "\\underset{}{}",
            MathNode::Stacked {
                base: empty_box(),
                annotation: empty_box(),
                position: StackPosition::Under,
            },
        )?;

        // Limits: \lim_{} (empty lower slot) and \lim_{ \to } (arrow inside lower slot)
        assert_round_trip(
            "\\lim_{}",
            MathNode::Script {
                base: Box::new(MathNode::Text {
                    content: "lim".to_string(),
                    style: TextStyle::Normal,
                }),
                subscript: Some(empty_box()),
                superscript: None,
            },
        )?;
        assert_round_trip(
            "\\lim_{ \\to }",
            MathNode::Script {
                base: Box::new(MathNode::Text {
                    content: "lim".to_string(),
                    style: TextStyle::Normal,
                }),
                subscript: Some(Box::new(MathNode::Operator("→".to_string()))),
                superscript: None,
            },
        )?;

        // Styled text, blackboard bold placeholder, and chemistry
        assert_round_trip(
            "\\text{}",
            MathNode::Text {
                content: String::new(),
                style: TextStyle::Normal,
            },
        )?;
        assert_round_trip(
            "\\mathbf{}",
            MathNode::Text {
                content: String::new(),
                style: TextStyle::Bold,
            },
        )?;
        assert_round_trip(
            "\\mathrm{}",
            MathNode::Text {
                content: String::new(),
                style: TextStyle::Normal,
            },
        )?;
        assert_round_trip(
            "\\textit{}",
            MathNode::Text {
                content: String::new(),
                style: TextStyle::Italic,
            },
        )?;
        assert_round_trip("\\mathbb{}", MathNode::Identifier("\\mathbb{}".to_string()))?;
        assert_round_trip("\\ce{}", MathNode::Chemistry(String::new()))?;

        // Delimiters (all 8 pairs + one-sided + evaluation bar with empty subscript)
        let delimiter_cases = [
            ("\\left(  \\right)", DelimiterKind::ParenOpen, DelimiterKind::ParenClose),
            ("\\left[  \\right]", DelimiterKind::BracketOpen, DelimiterKind::BracketClose),
            ("\\left\\{  \\right\\}", DelimiterKind::BraceOpen, DelimiterKind::BraceClose),
            (
                "\\left\\langle  \\right\\rangle",
                DelimiterKind::AngleOpen,
                DelimiterKind::AngleClose,
            ),
            ("\\left|  \\right|", DelimiterKind::Pipe, DelimiterKind::Pipe),
            (
                "\\left\\|  \\right\\|",
                DelimiterKind::DoublePipe,
                DelimiterKind::DoublePipe,
            ),
            (
                "\\left\\lfloor  \\right\\rfloor",
                DelimiterKind::FloorOpen,
                DelimiterKind::FloorClose,
            ),
            (
                "\\left\\lceil  \\right\\rceil",
                DelimiterKind::CeilOpen,
                DelimiterKind::CeilClose,
            ),
            ("\\left\\{  \\right.", DelimiterKind::BraceOpen, DelimiterKind::Empty),
            ("\\left.  \\right\\}", DelimiterKind::Empty, DelimiterKind::BraceClose),
        ];
        for (src, left, right) in delimiter_cases {
            assert_round_trip(
                src,
                MathNode::Delimiter {
                    left,
                    right,
                    body: empty_box(),
                },
            )?;
        }
        assert_round_trip(
            "\\left.  \\right|_{}",
            MathNode::Script {
                base: Box::new(MathNode::Delimiter {
                    left: DelimiterKind::Empty,
                    right: DelimiterKind::Pipe,
                    body: empty_box(),
                }),
                subscript: Some(empty_box()),
                superscript: None,
            },
        )?;

        // Functions with editable delimiters (and subscript for \log_{})
        assert_round_trip(
            "\\sin\\left(  \\right)",
            MathNode::Row(vec![
                MathNode::Text {
                    content: "sin".to_string(),
                    style: TextStyle::Normal,
                },
                MathNode::Delimiter {
                    left: DelimiterKind::ParenOpen,
                    right: DelimiterKind::ParenClose,
                    body: empty_box(),
                },
            ]),
        )?;
        assert_round_trip(
            "\\log_{}\\left(  \\right)",
            MathNode::Row(vec![
                MathNode::Script {
                    base: Box::new(MathNode::Text {
                        content: "log".to_string(),
                        style: TextStyle::Normal,
                    }),
                    subscript: Some(empty_box()),
                    superscript: None,
                },
                MathNode::Delimiter {
                    left: DelimiterKind::ParenOpen,
                    right: DelimiterKind::ParenClose,
                    body: empty_box(),
                },
            ]),
        )?;
        assert_round_trip(
            "\\det\\left(  \\right)",
            MathNode::Row(vec![
                MathNode::Text {
                    content: "det".to_string(),
                    style: TextStyle::Normal,
                },
                MathNode::Delimiter {
                    left: DelimiterKind::ParenOpen,
                    right: DelimiterKind::ParenClose,
                    body: empty_box(),
                },
            ]),
        )?;

        // Matrix / cases / aligned environments with empty cells
        assert_round_trip(
            "\\begin{cases}  \\\\  \\end{cases}",
            MathNode::Matrix {
                kind: MatrixKind::Cases,
                rows: vec![vec![empty()], vec![empty()]],
            },
        )?;
        assert_round_trip(
            "\\begin{aligned}  &=  \\\\  &=  \\end{aligned}",
            MathNode::Matrix {
                kind: MatrixKind::Plain,
                rows: vec![
                    vec![empty(), MathNode::Operator("=".to_string())],
                    vec![empty(), MathNode::Operator("=".to_string())],
                ],
            },
        )?;

        Ok(())
    }

    #[test]
    fn round_trips_colored_labeled_arrows_and_school_geometry() -> Result<(), DomainError> {
        let samples = [
            "\\textcolor{red}{x + 1}",
            "\\textcolor{#0F6CBD}{\\frac{a}{b}}",
            "\\textcolor{blue}{}",
            "\\xrightarrow[t^{\\circ}]{\\text{xt}}",
            "\\xleftarrow[a]{b}",
            "\\xleftrightarrow[\\text{thuận}]{\\text{nghịch}}",
            "\\xRightarrow[\\text{điều kiện}]{\\text{suy ra}}",
            "\\xrightarrow[]{}",
            "\\xrightarrow{}",
            "\\widehat{ABC}",
            "\\overarc{AB}",
            "\\overarc{}",
            "\\sfrac{a}{b}",
            "\\sfrac{}{}",
            "\\binom{n}{k}",
            "\\triangle ABC",
            "\\angle ABC = 90^{\\circ}",
            "AB \\perp CD",
            "AB \\parallel CD",
            "\\measuredangle A + \\sphericalangle B",
        ];
        for src in samples {
            let ast = parse_latex_ast(src)?;
            let generated = ast_to_latex(&ast);
            let reparsed = parse_latex_ast(&generated)?;
            assert_eq!(ast, reparsed, "round-trip mismatch on {src} -> {generated}");
        }
        assert_eq!(ast_to_latex(&parse_latex_ast("\\widehat{ABC}")?), "\\widehat{ABC}");
        assert_eq!(ast_to_latex(&parse_latex_ast("\\overarc{AB}")?), "\\overarc{AB}");
        assert_eq!(ast_to_latex(&parse_latex_ast("\\sfrac{a}{b}")?), "\\sfrac{a}{b}");
        assert_eq!(ast_to_latex(&parse_latex_ast("\\binom{n}{k}")?), "\\binom{n}{k}");
        assert_eq!(
            ast_to_latex(&parse_latex_ast("\\color{red}{x+1}")?),
            "\\textcolor{red}{x + 1}"
        );
        Ok(())
    }
}
