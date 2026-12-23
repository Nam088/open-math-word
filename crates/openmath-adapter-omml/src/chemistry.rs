//! Structured chemistry formula parser and formatter for `\ce{...}` expressions.
//!
//! Converts mhchem-style chemistry strings such as `2H2 + O2 -> 2H2O`,
//! `Fe^{2+} + 2OH- -> Fe(OH)2`, `A <=> B`, and `Ag+ + Cl- -> AgCl v`
//! into typed tokens consumed by the OMML, `MathML`, and Unicode preview writers.

/// Structured token within a parsed `\ce{...}` chemistry expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ChemToken {
    /// Stoichiometric coefficient or standalone numeric literal (e.g. `2` in `2H2O`).
    Number(String),
    /// Upright element symbol, text fragment, or bond (e.g. `Fe`, `H`, `O`, `aq`).
    Text(String),
    /// Parenthesized or bracketed chemical group (e.g. `(OH)`, `[Fe(CN)6]`).
    Group {
        open: char,
        close: char,
        inner: Vec<Self>,
    },
    /// Element or group with optional subscript count and/or superscript charge.
    Script {
        base: Box<Self>,
        subscript: Option<String>,
        superscript: Option<String>,
    },
    /// Reaction operator or arrow (`+`, `→`, `⇌`, `↔`, `←`, `↑`, `↓`, `·`).
    Operator(String),
    /// Explicit space between chemical tokens (for example before `↑` / `↓` or `(aq)`).
    Space,
    /// Reaction arrow with a condition written `->[t°]` (above) and optionally `[...]` below.
    LabeledArrow {
        arrow: String,
        above: String,
        below: Option<String>,
    },
    /// Fractional stoichiometric coefficient written as `\frac{3n+1}{2}`.
    Fraction {
        numerator: String,
        denominator: String,
    },
}

/// Returns `true` when the chemistry operator should carry surrounding binary spacing.
#[must_use]
pub(crate) fn is_binary_chem_operator(op: &str) -> bool {
    matches!(op, "+" | "-" | "=" | "→" | "←" | "↔" | "⇌" | "⇒" | "·")
}

/// Parses a raw `\ce{...}` formula body into structured [`ChemToken`] items.
#[must_use]
pub(crate) fn parse_chemistry(input: &str) -> Vec<ChemToken> {
    let mut parser = ChemParser::new(input);
    parser.parse_tokens(None)
}

/// Formats a raw `\ce{...}` formula into readable Unicode chemistry notation.
#[must_use]
pub(crate) fn format_chemistry_unicode(input: &str) -> String {
    let tokens = parse_chemistry(input);
    let mut out = String::new();
    format_tokens_unicode(&tokens, &mut out);
    out
}

fn format_tokens_unicode(tokens: &[ChemToken], out: &mut String) {
    for token in tokens {
        match token {
            ChemToken::Number(s) | ChemToken::Text(s) => out.push_str(s),
            ChemToken::Space => {
                if !out.ends_with(' ') && !out.is_empty() {
                    out.push(' ');
                }
            }
            ChemToken::Operator(op) => {
                if is_binary_chem_operator(op) {
                    if !out.is_empty() && !out.ends_with(' ') {
                        out.push(' ');
                    }
                    out.push_str(op);
                    out.push(' ');
                } else {
                    out.push_str(op);
                }
            }
            ChemToken::Group { open, close, inner } => {
                out.push(*open);
                format_tokens_unicode(inner, out);
                out.push(*close);
            }
            ChemToken::LabeledArrow { arrow, above, below } => {
                if !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
                out.push_str(arrow);
                out.push('(');
                out.push_str(above);
                if let Some(low) = below {
                    out.push_str(", ");
                    out.push_str(low);
                }
                out.push_str(") ");
            }
            ChemToken::Fraction {
                numerator,
                denominator,
            } => {
                if numerator.chars().all(char::is_alphanumeric) {
                    out.push_str(numerator);
                } else {
                    out.push('(');
                    out.push_str(numerator);
                    out.push(')');
                }
                out.push('/');
                out.push_str(denominator);
            }
            ChemToken::Script {
                base,
                subscript,
                superscript,
            } => {
                format_tokens_unicode(std::slice::from_ref(base.as_ref()), out);
                if let Some(sub) = subscript {
                    out.push_str(&crate::preview_adapter::format_subscript_text(sub));
                }
                if let Some(sup) = superscript {
                    out.push_str(&crate::preview_adapter::format_superscript_text(sup));
                }
            }
        }
    }
    while out.ends_with(' ') {
        out.pop();
    }
}

struct ChemParser<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> ChemParser<'a> {
    const fn new(src: &'a str) -> Self {
        Self { src, pos: 0 }
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn peek_char(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn advance_char(&mut self) -> Option<char> {
        let ch = self.peek_char()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn skip_ws(&mut self) -> bool {
        let start = self.pos;
        while let Some(ch) = self.peek_char() {
            if ch.is_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        self.pos > start
    }

    fn parse_tokens(&mut self, closing: Option<char>) -> Vec<ChemToken> {
        let mut tokens = Vec::new();
        let mut pending_space = false;

        loop {
            let had_ws = self.skip_ws();
            if had_ws && !tokens.is_empty() {
                pending_space = true;
            }

            let Some(ch) = self.peek_char() else {
                break;
            };
            if closing == Some(ch) {
                self.advance_char();
                break;
            }

            if let Some(arrow) = self.try_consume_arrow() {
                pending_space = false;
                let mut conds = Vec::new();
                while conds.len() < 2 && let Some(cond) = self.read_arrow_condition() {
                    conds.push(cond);
                }
                let mut conds = conds.into_iter();
                tokens.push(match conds.next() {
                    Some(above) => ChemToken::LabeledArrow {
                        arrow: arrow.to_string(),
                        above,
                        below: conds.next(),
                    },
                    None => ChemToken::Operator(arrow.to_string()),
                });
                continue;
            }

            if ch == '\\' {
                self.parse_latex_command(&mut tokens, &mut pending_space);
                continue;
            }

            if self.try_consume_precipitate_or_gas(had_ws, &mut tokens, &mut pending_space) {
                continue;
            }

            self.parse_char_token(ch, had_ws, &mut tokens, &mut pending_space);
        }

        tokens
    }

    fn parse_char_token(
        &mut self,
        ch: char,
        had_ws: bool,
        tokens: &mut Vec<ChemToken>,
        pending_space: &mut bool,
    ) {
        match ch {
            '+' | '-' => self.parse_plus_or_minus(ch, had_ws, tokens, pending_space),
            '*' => {
                self.advance_char();
                *pending_space = false;
                tokens.push(ChemToken::Operator("·".to_string()));
            }
            '.' if had_ws || tokens.is_empty() => {
                self.advance_char();
                *pending_space = false;
                tokens.push(ChemToken::Operator("·".to_string()));
            }
            '=' | '→' | '←' | '↔' | '⇌' | '⇒' => {
                self.advance_char();
                *pending_space = false;
                tokens.push(ChemToken::Operator(ch.to_string()));
            }
            '↑' | '↓' => {
                self.advance_char();
                push_space_if_needed(tokens, pending_space);
                tokens.push(ChemToken::Operator(ch.to_string()));
            }
            '^' | '_' => self.parse_explicit_script(ch, had_ws, tokens, pending_space),
            '(' | '[' => {
                self.advance_char();
                push_space_if_needed(tokens, pending_space);
                let close = if ch == '(' { ')' } else { ']' };
                let inner = self.parse_tokens(Some(close));
                tokens.push(ChemToken::Group {
                    open: ch,
                    close,
                    inner,
                });
            }
            '0'..='9' => {
                let is_stoichiometric =
                    had_ws || tokens.is_empty() || last_is_binary_op_or_space(tokens);
                if is_stoichiometric {
                    push_space_if_needed(tokens, pending_space);
                    let num = self.read_number(true);
                    tokens.push(ChemToken::Number(num));
                } else {
                    let count = self.read_number(false);
                    attach_script(tokens, Some(count), None);
                }
            }
            'A'..='Z' => {
                push_space_if_needed(tokens, pending_space);
                let sym = self.read_element_symbol();
                tokens.push(ChemToken::Text(sym));
            }
            'a'..='z' => {
                push_space_if_needed(tokens, pending_space);
                let word = self.read_lowercase_word();
                tokens.push(ChemToken::Text(word));
            }
            _ => {
                self.advance_char();
                push_space_if_needed(tokens, pending_space);
                tokens.push(ChemToken::Text(ch.to_string()));
            }
        }
    }

    fn parse_explicit_script(
        &mut self,
        marker: char,
        had_ws: bool,
        tokens: &mut Vec<ChemToken>,
        pending_space: &mut bool,
    ) {
        self.advance_char();
        let (sub, sup) = if marker == '^' {
            (None, Some(self.read_superscript_arg()))
        } else {
            (Some(self.read_subscript_arg()), None)
        };
        if had_ws || tokens.is_empty() {
            push_space_if_needed(tokens, pending_space);
            tokens.push(ChemToken::Script {
                base: Box::new(ChemToken::Text(String::new())),
                subscript: sub,
                superscript: sup,
            });
        } else {
            attach_script(tokens, sub, sup);
        }
    }

    /// Reads a `[condition]` directly after an arrow (`->[t^\circ]`), as display text.
    fn read_arrow_condition(&mut self) -> Option<String> {
        let rest = self.rest().strip_prefix('[')?;
        let end = rest.find(']')?;
        let raw = &rest[..end];
        self.pos += end + 2;
        Some(
            raw.replace("\\text{", "")
                .replace("^\\circ", "°")
                .replace("^{\\circ}", "°")
                .replace("\\circ", "°")
                .replace("^{o}", "°")
                .replace("^o", "°")
                .replace(['{', '}'], "")
                .trim()
                .to_string(),
        )
    }

    fn try_consume_arrow(&mut self) -> Option<&'static str> {
        let rest = self.rest();
        for (pat, sym) in [
            ("<=>>", "⇌"),
            ("<<=>", "⇌"),
            ("<=>", "⇌"),
            ("<->", "↔"),
            ("->", "→"),
            ("<-", "←"),
            ("=>", "⇒"),
        ] {
            if rest.starts_with(pat) {
                self.pos += pat.len();
                return Some(sym);
            }
        }
        None
    }

    fn try_consume_precipitate_or_gas(
        &mut self,
        had_ws: bool,
        tokens: &mut Vec<ChemToken>,
        pending_space: &mut bool,
    ) -> bool {
        if !had_ws {
            return false;
        }
        let rest = self.rest();
        let Some(first) = rest.chars().next() else {
            return false;
        };
        let symbol = match first {
            '^' => "↑",
            'v' => "↓",
            _ => return false,
        };
        let after = &rest[first.len_utf8()..];
        let is_standalone = after
            .chars()
            .next()
            .is_none_or(|c| c.is_whitespace() || matches!(c, ',' | ';' | ')' | ']' | '}'));
        if !is_standalone {
            return false;
        }
        self.pos += first.len_utf8();
        push_space_if_needed(tokens, pending_space);
        tokens.push(ChemToken::Operator(symbol.to_string()));
        true
    }

    fn parse_plus_or_minus(
        &mut self,
        ch: char,
        had_ws: bool,
        tokens: &mut Vec<ChemToken>,
        pending_space: &mut bool,
    ) {
        self.advance_char();
        let is_binary_position =
            had_ws || tokens.is_empty() || last_is_binary_op_or_space(tokens);
        if is_binary_position {
            *pending_space = false;
            tokens.push(ChemToken::Operator(ch.to_string()));
            return;
        }

        let rest = self.rest();
        let is_trailing_charge = rest.is_empty()
            || rest.starts_with("->")
            || rest.starts_with("<-")
            || rest.starts_with("<=>")
            || rest.starts_with("<->")
            || rest
                .chars()
                .next()
                .is_some_and(|c| c.is_whitespace() || matches!(c, ',' | ';' | ')' | ']' | '}'));

        if is_trailing_charge {
            attach_script(tokens, None, Some(ch.to_string()));
        } else if ch == '-' {
            // Single covalent bond (for example H-O-H or CH3-CH3).
            tokens.push(ChemToken::Text("-".to_string()));
        } else {
            *pending_space = false;
            tokens.push(ChemToken::Operator("+".to_string()));
        }
    }

    fn parse_latex_command(&mut self, tokens: &mut Vec<ChemToken>, pending_space: &mut bool) {
        self.advance_char(); // '\'
        let Some(first) = self.peek_char() else {
            return;
        };
        if !first.is_ascii_alphabetic() {
            self.advance_char();
            match first {
                ' ' | ',' | ';' | ':' => {
                    if !tokens.is_empty() {
                        *pending_space = true;
                    }
                }
                _ => {
                    push_space_if_needed(tokens, pending_space);
                    tokens.push(ChemToken::Text(first.to_string()));
                }
            }
            return;
        }

        let start = self.pos;
        while let Some(c) = self.peek_char() {
            if c.is_ascii_alphabetic() {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
        let name = &self.src[start..self.pos];
        match name {
            "rightarrow" | "to" => {
                *pending_space = false;
                tokens.push(ChemToken::Operator("→".to_string()));
            }
            "leftarrow" => {
                *pending_space = false;
                tokens.push(ChemToken::Operator("←".to_string()));
            }
            "leftrightarrow" => {
                *pending_space = false;
                tokens.push(ChemToken::Operator("↔".to_string()));
            }
            "rightleftharpoons" => {
                *pending_space = false;
                tokens.push(ChemToken::Operator("⇌".to_string()));
            }
            "uparrow" => {
                push_space_if_needed(tokens, pending_space);
                tokens.push(ChemToken::Operator("↑".to_string()));
            }
            "downarrow" => {
                push_space_if_needed(tokens, pending_space);
                tokens.push(ChemToken::Operator("↓".to_string()));
            }
            "cdot" => {
                *pending_space = false;
                tokens.push(ChemToken::Operator("·".to_string()));
            }
            "Delta" => {
                push_space_if_needed(tokens, pending_space);
                tokens.push(ChemToken::Text("Δ".to_string()));
            }
            "alpha" => {
                push_space_if_needed(tokens, pending_space);
                tokens.push(ChemToken::Text("α".to_string()));
            }
            "beta" => {
                push_space_if_needed(tokens, pending_space);
                tokens.push(ChemToken::Text("β".to_string()));
            }
            "gamma" => {
                push_space_if_needed(tokens, pending_space);
                tokens.push(ChemToken::Text("γ".to_string()));
            }
            "frac" | "dfrac" | "tfrac" if self.peek_char() == Some('{') => {
                push_space_if_needed(tokens, pending_space);
                let numerator = self.read_braced();
                let denominator = if self.peek_char() == Some('{') {
                    self.read_braced()
                } else {
                    String::new()
                };
                tokens.push(ChemToken::Fraction {
                    numerator,
                    denominator,
                });
            }
            other => {
                push_space_if_needed(tokens, pending_space);
                tokens.push(ChemToken::Text(other.to_string()));
            }
        }
    }

    fn read_braced(&mut self) -> String {
        self.advance_char(); // '{'
        let start = self.pos;
        let mut depth = 1usize;
        while let Some(ch) = self.advance_char() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return self.src[start..self.pos - 1].to_string();
                    }
                }
                _ => {}
            }
        }
        self.src[start..self.pos].to_string()
    }

    fn read_superscript_arg(&mut self) -> String {
        if self.peek_char() == Some('{') {
            return self.read_braced();
        }
        let start = self.pos;
        while let Some(c) = self.peek_char() {
            if c.is_ascii_digit() {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
        if matches!(self.peek_char(), Some('+' | '-')) {
            self.advance_char();
        }
        if self.pos > start {
            return self.src[start..self.pos].to_string();
        }
        self.advance_char().map_or_else(String::new, |c| c.to_string())
    }

    fn read_subscript_arg(&mut self) -> String {
        if self.peek_char() == Some('{') {
            return self.read_braced();
        }
        let start = self.pos;
        while let Some(c) = self.peek_char() {
            if c.is_ascii_digit() {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
        if self.pos > start {
            return self.src[start..self.pos].to_string();
        }
        self.advance_char().map_or_else(String::new, |c| c.to_string())
    }

    fn read_number(&mut self, allow_decimal: bool) -> String {
        let start = self.pos;
        while let Some(c) = self.peek_char() {
            if c.is_ascii_digit() || (allow_decimal && c == '.') {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
        self.src[start..self.pos].to_string()
    }

    fn read_element_symbol(&mut self) -> String {
        let start = self.pos;
        self.advance_char(); // uppercase initial
        while let Some(c) = self.peek_char() {
            if c.is_ascii_lowercase() {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
        self.src[start..self.pos].to_string()
    }

    fn read_lowercase_word(&mut self) -> String {
        let start = self.pos;
        while let Some(c) = self.peek_char() {
            if c.is_ascii_lowercase() {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
        self.src[start..self.pos].to_string()
    }
}

fn last_is_binary_op_or_space(tokens: &[ChemToken]) -> bool {
    match tokens.last() {
        Some(ChemToken::Space) => true,
        Some(ChemToken::Operator(op)) => is_binary_chem_operator(op),
        _ => false,
    }
}

fn push_space_if_needed(tokens: &mut Vec<ChemToken>, pending_space: &mut bool) {
    if *pending_space {
        *pending_space = false;
        if !tokens.is_empty() && !last_is_binary_op_or_space(tokens) {
            tokens.push(ChemToken::Space);
        }
    }
}

fn attach_script(tokens: &mut Vec<ChemToken>, sub: Option<String>, sup: Option<String>) {
    if let Some(last) = tokens.pop() {
        let updated = match last {
            ChemToken::Script {
                base,
                subscript,
                superscript,
            } => ChemToken::Script {
                base,
                subscript: sub.or(subscript),
                superscript: sup.or(superscript),
            },
            other => ChemToken::Script {
                base: Box::new(other),
                subscript: sub,
                superscript: sup,
            },
        };
        tokens.push(updated);
    } else {
        tokens.push(ChemToken::Script {
            base: Box::new(ChemToken::Text(String::new())),
            subscript: sub,
            superscript: sup,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fractional_coefficient_as_fraction() {
        let tokens = parse_chemistry(r"C_{n}H_{2n+2} + \frac{3n+1}{2}O2 ->[t^\circ] nCO2");
        assert!(tokens.contains(&ChemToken::Fraction {
            numerator: "3n+1".to_string(),
            denominator: "2".to_string(),
        }));
        assert!(format_chemistry_unicode(r"\frac{3n+1}{2}O2").starts_with("(3n+1)/2"));
    }

    #[test]
    fn formats_water_synthesis() {
        assert_eq!(
            format_chemistry_unicode("2H2 + O2 -> 2H2O"),
            "2H₂ + O₂ → 2H₂O"
        );
    }

    #[test]
    fn formats_ionic_precipitation_and_charges() {
        assert_eq!(
            format_chemistry_unicode("Fe^{2+} + 2OH- -> Fe(OH)2"),
            "Fe²⁺ + 2OH⁻ → Fe(OH)₂"
        );
        assert_eq!(
            format_chemistry_unicode("SO4^{2-} + Ba^{2+} -> BaSO4 v"),
            "SO₄²⁻ + Ba²⁺ → BaSO₄ ↓"
        );
    }

    #[test]
    fn formats_equilibrium_and_gas_evolution() {
        assert_eq!(format_chemistry_unicode("A <=> B"), "A ⇌ B");
        assert_eq!(
            format_chemistry_unicode("CaCO3 -> CaO + CO2 ^"),
            "CaCO₃ → CaO + CO₂ ↑"
        );
    }

    #[test]
    fn handles_bonds_hydrates_and_isotopes() {
        assert_eq!(format_chemistry_unicode("H-O-H"), "H-O-H");
        assert_eq!(
            format_chemistry_unicode("CuSO4 * 5H2O"),
            "CuSO₄ · 5H₂O"
        );
        assert_eq!(format_chemistry_unicode("^{14}_{6}C"), "₆¹⁴C");
    }
}
