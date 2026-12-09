use openmath_domain::{
    DelimiterKind, DomainError, MathNode, MatrixKind, NaryOperator, TextStyle,
};

/// Parses a LaTeX math string into a structured `MathNode` AST.
pub fn parse_latex_ast(input: &str) -> Result<MathNode, DomainError> {
    let mut parser = Parser::new(input);
    let nodes = parser.parse_sequence(StopCondition::Eof)?;
    Ok(collapse_row(nodes))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StopCondition {
    Eof,
    ClosingBrace,
    ClosingBracket,
    RightDelimiter,
    EndEnvironment,
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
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

    fn skip_ws(&mut self) {
        while let Some(ch) = self.peek_char() {
            if ch.is_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn parse_sequence(&mut self, stop: StopCondition) -> Result<Vec<MathNode>, DomainError> {
        let mut items = Vec::new();
        loop {
            self.skip_ws();
            if self.at_stop(stop) {
                break;
            }
            if stop == StopCondition::EndEnvironment
                && (self.rest().starts_with("\\\\") || self.rest().starts_with('&'))
            {
                break;
            }
            let atom = self.parse_atom_with_scripts(stop)?;
            items.push(atom);
        }
        Ok(items)
    }

    fn at_stop(&self, stop: StopCondition) -> bool {
        let rest = self.rest();
        if rest.is_empty() {
            return true;
        }
        match stop {
            StopCondition::Eof => false,
            StopCondition::ClosingBrace => rest.starts_with('}'),
            StopCondition::ClosingBracket => rest.starts_with(']'),
            StopCondition::RightDelimiter => rest.starts_with("\\right"),
            StopCondition::EndEnvironment => rest.starts_with("\\end{"),
        }
    }

    fn parse_atom_with_scripts(&mut self, stop: StopCondition) -> Result<MathNode, DomainError> {
        let base = self.parse_atom()?;
        self.skip_limits_modifiers();

        let mut subscript: Option<Box<MathNode>> = None;
        let mut superscript: Option<Box<MathNode>> = None;

        while let Some(ch) = self.peek_char() {
            if ch == '_' && subscript.is_none() {
                self.advance_char();
                subscript = Some(Box::new(self.parse_script_arg()?));
                self.skip_limits_modifiers();
            } else if ch == '^' && superscript.is_none() {
                self.advance_char();
                superscript = Some(Box::new(self.parse_script_arg()?));
                self.skip_limits_modifiers();
            } else {
                break;
            }
        }

        if let MathNode::Nary {
            operator,
            lower,
            upper,
            ..
        } = base
        {
            let body = self.parse_nary_body(stop)?;
            return Ok(MathNode::Nary {
                operator,
                lower: subscript.or(lower),
                upper: superscript.or(upper),
                body: Box::new(body),
            });
        }

        if subscript.is_some() || superscript.is_some() {
            return Ok(MathNode::Script {
                base: Box::new(base),
                subscript,
                superscript,
            });
        }

        Ok(base)
    }

    fn skip_limits_modifiers(&mut self) {
        loop {
            self.skip_ws();
            let rest = self.rest();
            let mut matched = false;
            for kw in ["\\limits", "\\nolimits"] {
                if let Some(after) = rest.strip_prefix(kw)
                    && !after.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                {
                    self.pos += kw.len();
                    matched = true;
                    break;
                }
            }
            if !matched {
                break;
            }
        }
    }

    fn parse_nary_body(&mut self, stop: StopCondition) -> Result<MathNode, DomainError> {
        let mut body_nodes = Vec::new();
        let mut paren_depth: usize = 0;

        loop {
            self.skip_ws();
            if self.at_stop(stop) {
                break;
            }
            if stop == StopCondition::EndEnvironment
                && (self.rest().starts_with("\\\\") || self.rest().starts_with('&'))
            {
                break;
            }
            if paren_depth == 0 && self.at_nary_body_boundary(!body_nodes.is_empty()) {
                break;
            }

            let atom = self.parse_atom_with_scripts(stop)?;
            if let MathNode::Operator(op) = &atom {
                match op.as_str() {
                    "(" | "[" => paren_depth += 1,
                    ")" | "]" => paren_depth = paren_depth.saturating_sub(1),
                    _ => {}
                }
            }
            body_nodes.push(atom);
        }

        Ok(collapse_row(body_nodes))
    }

    fn at_nary_body_boundary(&self, has_body: bool) -> bool {
        let rest = self.rest();
        let Some(ch) = rest.chars().next() else {
            return true;
        };

        if matches!(ch, ')' | ']' | '=' | '<' | '>' | ',' | ';') {
            return true;
        }
        if has_body && matches!(ch, '+' | '-') {
            return true;
        }

        if let Some(cmd) = peek_command_name(rest) {
            if is_relation_command(cmd) {
                return true;
            }
            if has_body && matches!(cmd, "pm" | "mp") {
                return true;
            }
        }
        false
    }

    fn parse_script_arg(&mut self) -> Result<MathNode, DomainError> {
        self.skip_ws();
        if self.peek_char() == Some('{') {
            self.parse_brace_group()
        } else {
            self.parse_atom()
        }
    }

    fn parse_atom(&mut self) -> Result<MathNode, DomainError> {
        self.skip_ws();
        let Some(ch) = self.peek_char() else {
            return Err(DomainError::SyntaxError {
                position: self.pos,
                message: "Thiếu thành phần công thức".into(),
            });
        };

        match ch {
            '{' => self.parse_brace_group(),
            '\\' => self.parse_command(),
            '0'..='9' => Ok(self.parse_number()),
            '+' | '-' | '=' | '<' | '>' | ',' | ';' | ':' | '!' | '*' | '/' | '(' | ')'
            | '[' | ']' | '|' => {
                self.advance_char();
                Ok(MathNode::Operator(ch.to_string()))
            }
            _ => {
                self.advance_char();
                Ok(MathNode::Identifier(ch.to_string()))
            }
        }
    }

    fn parse_number(&mut self) -> MathNode {
        let start = self.pos;
        while let Some(ch) = self.peek_char() {
            if ch.is_ascii_digit() || ch == '.' {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        MathNode::Number(self.src[start..self.pos].to_string())
    }

    fn parse_brace_group(&mut self) -> Result<MathNode, DomainError> {
        let open_pos = self.pos;
        if self.advance_char() != Some('{') {
            return Err(DomainError::SyntaxError {
                position: open_pos,
                message: "Kỳ vọng '{'".into(),
            });
        }
        let nodes = self.parse_sequence(StopCondition::ClosingBrace)?;
        if self.advance_char() != Some('}') {
            return Err(DomainError::SyntaxError {
                position: open_pos,
                message: "Thiếu dấu đóng '}'".into(),
            });
        }
        Ok(collapse_row(nodes))
    }

    fn parse_bracket_group(&mut self) -> Result<MathNode, DomainError> {
        let open_pos = self.pos;
        self.advance_char(); // '['
        let nodes = self.parse_sequence(StopCondition::ClosingBracket)?;
        if self.advance_char() != Some(']') {
            return Err(DomainError::SyntaxError {
                position: open_pos,
                message: "Thiếu dấu đóng ']'".into(),
            });
        }
        Ok(collapse_row(nodes))
    }

    fn read_raw_brace_text(&mut self) -> Result<String, DomainError> {
        self.skip_ws();
        let open_pos = self.pos;
        if self.advance_char() != Some('{') {
            return Err(DomainError::SyntaxError {
                position: open_pos,
                message: "Kỳ vọng '{...}'".into(),
            });
        }
        let start = self.pos;
        let mut depth = 1usize;
        while let Some(ch) = self.advance_char() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(self.src[start..self.pos - 1].to_string());
                    }
                }
                _ => {}
            }
        }
        Err(DomainError::SyntaxError {
            position: open_pos,
            message: "Thiếu dấu đóng '}'".into(),
        })
    }

    fn parse_command(&mut self) -> Result<MathNode, DomainError> {
        let cmd_pos = self.pos;
        self.advance_char(); // '\'

        let Some(first) = self.peek_char() else {
            return Err(DomainError::SyntaxError {
                position: cmd_pos,
                message: "Lệnh LaTeX rỗng sau '\\'".into(),
            });
        };

        if !first.is_ascii_alphabetic() {
            self.advance_char();
            let sym = match first {
                '{' => "{",
                '}' => "}",
                '%' => "%",
                '&' => "&",
                '$' => "$",
                '#' => "#",
                '_' => "_",
                ' ' | ',' | ';' | ':' => "\u{2009}",
                '\\' => "\\\\",
                _ => return Ok(MathNode::Operator(first.to_string())),
            };
            return Ok(MathNode::Operator(sym.to_string()));
        }

        let start = self.pos;
        while let Some(ch) = self.peek_char() {
            if ch.is_ascii_alphabetic() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        let name = &self.src[start..self.pos];

        match name {
            "frac" | "dfrac" | "tfrac" => self.parse_fraction(true),
            "binom" => self.parse_binom(),
            "sqrt" => self.parse_radical(),
            "text" | "textrm" | "mbox" | "mathrm" => self.parse_styled_text(TextStyle::Normal),
            "operatorname" => self.parse_operator_name(),
            "textbf" | "mathbf" => self.parse_styled_text(TextStyle::Bold),
            "textit" => self.parse_styled_text(TextStyle::Italic),
            "mathbb" => self.parse_mathbb(),
            "ce" => Ok(MathNode::Chemistry(self.read_raw_brace_text()?)),
            "vec" | "overrightarrow" | "hat" | "widehat" | "bar" | "tilde" | "widetilde"
            | "dot" | "ddot" | "overline" | "underline" => self.parse_accent(name),
            "left" => self.parse_delimited_group(cmd_pos),
            "begin" => self.parse_environment(cmd_pos),
            "limits" | "nolimits" => Ok(MathNode::Row(Vec::new())),
            "int" | "iint" | "oint" | "sum" | "prod" | "coprod" | "bigcup" | "bigcap" => {
                Ok(build_nary_node(name))
            }
            "iiint" => Ok(MathNode::Operator("∭".to_string())),
            _ => Ok(map_symbol_command(name)),
        }
    }

    fn parse_fraction(&mut self, show_bar: bool) -> Result<MathNode, DomainError> {
        let num = self.parse_script_arg()?;
        let den = self.parse_script_arg()?;
        Ok(MathNode::Fraction {
            numerator: Box::new(num),
            denominator: Box::new(den),
            show_bar,
        })
    }

    fn parse_binom(&mut self) -> Result<MathNode, DomainError> {
        Ok(MathNode::Delimiter {
            left: DelimiterKind::ParenOpen,
            right: DelimiterKind::ParenClose,
            body: Box::new(self.parse_fraction(false)?),
        })
    }

    fn parse_radical(&mut self) -> Result<MathNode, DomainError> {
        self.skip_ws();
        let index = if self.peek_char() == Some('[') {
            Some(Box::new(self.parse_bracket_group()?))
        } else {
            None
        };
        let radicand = self.parse_script_arg()?;
        Ok(MathNode::Radical {
            index,
            radicand: Box::new(radicand),
        })
    }

    fn parse_styled_text(&mut self, style: TextStyle) -> Result<MathNode, DomainError> {
        let content = self.read_raw_brace_text()?;
        Ok(MathNode::Text { content, style })
    }

    fn parse_operator_name(&mut self) -> Result<MathNode, DomainError> {
        self.skip_ws();
        if self.peek_char() == Some('*') {
            self.advance_char();
        }
        let content = self.read_raw_brace_text()?;
        Ok(MathNode::Text {
            content,
            style: TextStyle::Normal,
        })
    }

    fn parse_mathbb(&mut self) -> Result<MathNode, DomainError> {
        let content = self.read_raw_brace_text()?;
        let mapped: String = content.chars().map(to_blackboard_bold).collect();
        Ok(MathNode::Identifier(mapped))
    }

    fn parse_accent(&mut self, name: &str) -> Result<MathNode, DomainError> {
        let base = self.parse_script_arg()?;
        let symbol = match name {
            "vec" | "overrightarrow" => "\u{20D7}",
            "hat" | "widehat" => "\u{0302}",
            "tilde" | "widetilde" => "\u{0303}",
            "dot" => "\u{0307}",
            "ddot" => "\u{0308}",
            "overline" => "\u{0305}",
            "underline" => "\u{0332}",
            _ => "\u{0304}",
        };
        Ok(MathNode::Accent {
            symbol: symbol.to_string(),
            base: Box::new(base),
        })
    }

    fn parse_delimited_group(&mut self, start_pos: usize) -> Result<MathNode, DomainError> {
        let left = self.parse_delimiter_token()?;
        let body_nodes = self.parse_sequence(StopCondition::RightDelimiter)?;
        if !self.rest().starts_with("\\right") {
            return Err(DomainError::SyntaxError {
                position: start_pos,
                message: "Thiếu '\\right' tương ứng với '\\left'".into(),
            });
        }
        self.pos += "\\right".len();
        let right = self.parse_delimiter_token()?;
        Ok(MathNode::Delimiter {
            left,
            right,
            body: Box::new(collapse_row(body_nodes)),
        })
    }

    fn parse_delimiter_token(&mut self) -> Result<DelimiterKind, DomainError> {
        self.skip_ws();
        let pos = self.pos;
        if self.rest().starts_with("\\{") {
            self.pos += 2;
            return Ok(DelimiterKind::BraceOpen);
        }
        if self.rest().starts_with("\\}") {
            self.pos += 2;
            return Ok(DelimiterKind::BraceClose);
        }
        if self.rest().starts_with("\\|") {
            self.pos += 2;
            return Ok(DelimiterKind::DoublePipe);
        }
        if self.rest().starts_with("\\langle") {
            self.pos += "\\langle".len();
            return Ok(DelimiterKind::AngleOpen);
        }
        if self.rest().starts_with("\\rangle") {
            self.pos += "\\rangle".len();
            return Ok(DelimiterKind::AngleClose);
        }
        match self.advance_char() {
            Some('(') => Ok(DelimiterKind::ParenOpen),
            Some(')') => Ok(DelimiterKind::ParenClose),
            Some('[') => Ok(DelimiterKind::BracketOpen),
            Some(']') => Ok(DelimiterKind::BracketClose),
            Some('|') => Ok(DelimiterKind::Pipe),
            Some('.') => Ok(DelimiterKind::Empty),
            _ => Err(DomainError::SyntaxError {
                position: pos,
                message: "Dấu ngoặc không hợp lệ sau '\\left' / '\\right'".into(),
            }),
        }
    }

    fn parse_environment(&mut self, start_pos: usize) -> Result<MathNode, DomainError> {
        let env_name = self.read_raw_brace_text()?;
        let kind = match env_name.as_str() {
            "matrix" | "aligned" | "align" | "align*" | "gathered" => MatrixKind::Plain,
            "pmatrix" => MatrixKind::Parentheses,
            "bmatrix" => MatrixKind::Brackets,
            "Bmatrix" => MatrixKind::Braces,
            "vmatrix" => MatrixKind::VerticalBars,
            "Vmatrix" => MatrixKind::DoubleVerticalBars,
            "cases" => MatrixKind::Cases,
            other => {
                return Err(DomainError::UnsupportedConstruct(format!(
                    "\\begin{{{other}}}"
                )));
            }
        };

        let mut rows = Vec::new();
        let mut current_row = Vec::new();
        loop {
            let cell_nodes = self.parse_sequence(StopCondition::EndEnvironment)?;
            current_row.push(collapse_row(cell_nodes));
            self.skip_ws();
            if self.rest().starts_with('&') {
                self.pos += 1;
            } else if self.rest().starts_with("\\\\") {
                self.pos += 2;
                rows.push(current_row);
                current_row = Vec::new();
                self.skip_ws();
                if self.rest().starts_with("\\end{") {
                    self.consume_end_environment(&env_name, start_pos)?;
                    break;
                }
            } else if self.rest().starts_with("\\end{") {
                rows.push(current_row);
                self.consume_end_environment(&env_name, start_pos)?;
                break;
            } else {
                return Err(DomainError::SyntaxError {
                    position: start_pos,
                    message: format!("Thiếu '\\end{{{env_name}}}'"),
                });
            }
        }

        Ok(MathNode::Matrix { kind, rows })
    }

    fn consume_end_environment(
        &mut self,
        expected_env: &str,
        start_pos: usize,
    ) -> Result<(), DomainError> {
        self.pos += "\\end".len();
        let closing_tag = self.read_raw_brace_text()?;
        if closing_tag != expected_env {
            return Err(DomainError::SyntaxError {
                position: start_pos,
                message: format!(
                    "Môi trường '\\begin{{{expected_env}}}' đóng bằng '\\end{{{closing_tag}}}'"
                ),
            });
        }
        Ok(())
    }
}

fn peek_command_name(rest: &str) -> Option<&str> {
    let after_slash = rest.strip_prefix('\\')?;
    let end = after_slash
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(after_slash.len());
    if end == 0 {
        None
    } else {
        Some(&after_slash[..end])
    }
}

fn is_relation_command(cmd: &str) -> bool {
    matches!(
        cmd,
        "le" | "leq"
            | "ge"
            | "geq"
            | "ne"
            | "neq"
            | "approx"
            | "equiv"
            | "sim"
            | "cong"
            | "propto"
            | "to"
            | "rightarrow"
            | "leftarrow"
            | "leftrightarrow"
            | "Rightarrow"
            | "Leftarrow"
            | "Leftrightarrow"
            | "iff"
            | "implies"
            | "impliedby"
            | "mapsto"
            | "in"
            | "notin"
            | "subset"
            | "subseteq"
            | "supset"
            | "supseteq"
            | "therefore"
            | "because"
    )
}

const fn to_blackboard_bold(ch: char) -> char {
    match ch {
        'R' => 'ℝ',
        'N' => 'ℕ',
        'Z' => 'ℤ',
        'Q' => 'ℚ',
        'C' => 'ℂ',
        'H' => 'ℍ',
        'P' => 'ℙ',
        'A' => '𝔸',
        'B' => '𝔹',
        'D' => '𝔻',
        'E' => '𝔼',
        'F' => '𝔽',
        'G' => '𝔾',
        'I' => '𝕀',
        'J' => '𝕁',
        'K' => '𝕂',
        'L' => '𝕃',
        'M' => '𝕄',
        'O' => '𝕆',
        'S' => '𝕊',
        'T' => '𝕋',
        'U' => '𝕌',
        'V' => '𝕍',
        'W' => '𝕎',
        'X' => '𝕏',
        'Y' => '𝕐',
        '1' => '𝟙',
        other => other,
    }
}

fn build_nary_node(name: &str) -> MathNode {
    let operator = match name {
        "int" => NaryOperator::Integral,
        "iint" => NaryOperator::DoubleIntegral,
        "oint" => NaryOperator::ContourIntegral,
        "sum" => NaryOperator::Sum,
        "prod" => NaryOperator::Product,
        "coprod" => NaryOperator::Coproduct,
        "bigcup" => NaryOperator::Union,
        _ => NaryOperator::Intersection,
    };
    MathNode::Nary {
        operator,
        lower: None,
        upper: None,
        body: Box::new(MathNode::Row(Vec::new())),
    }
}

fn collapse_row(mut nodes: Vec<MathNode>) -> MathNode {
    if nodes.len() == 1 {
        nodes.remove(0)
    } else {
        MathNode::Row(nodes)
    }
}

#[allow(clippy::too_many_lines)]
fn map_symbol_command(name: &str) -> MathNode {
    let op = |s: &str| MathNode::Operator(s.to_string());
    let id = |s: &str| MathNode::Identifier(s.to_string());

    match name {
        // Greek lowercase
        "alpha" => id("α"),
        "beta" => id("β"),
        "gamma" => id("γ"),
        "delta" => id("δ"),
        "epsilon" | "varepsilon" => id("ε"),
        "zeta" => id("ζ"),
        "eta" => id("η"),
        "theta" | "vartheta" => id("θ"),
        "iota" => id("ι"),
        "kappa" => id("κ"),
        "lambda" => id("λ"),
        "mu" => id("μ"),
        "nu" => id("ν"),
        "xi" => id("ξ"),
        "pi" => id("π"),
        "rho" => id("ρ"),
        "sigma" => id("σ"),
        "tau" => id("τ"),
        "upsilon" => id("υ"),
        "phi" | "varphi" => id("φ"),
        "chi" => id("χ"),
        "psi" => id("ψ"),
        "omega" => id("ω"),
        // Greek uppercase
        "Gamma" => id("Γ"),
        "Delta" => id("Δ"),
        "Theta" => id("Θ"),
        "Lambda" => id("Λ"),
        "Xi" => id("Ξ"),
        "Pi" => id("Π"),
        "Sigma" => id("Σ"),
        "Phi" => id("Φ"),
        "Psi" => id("Ψ"),
        "Omega" => id("Ω"),
        // Operators & relations
        "times" => op("×"),
        "cdot" => op("·"),
        "div" => op("÷"),
        "pm" => op("±"),
        "mp" => op("∓"),
        "le" | "leq" => op("≤"),
        "ge" | "geq" => op("≥"),
        "ne" | "neq" => op("≠"),
        "approx" => op("≈"),
        "equiv" => op("≡"),
        "sim" => op("∼"),
        "cong" => op("≅"),
        "propto" => op("∝"),
        "to" | "rightarrow" => op("→"),
        "leftarrow" => op("←"),
        "leftrightarrow" => op("↔"),
        "Rightarrow" => op("⇒"),
        "Leftarrow" => op("⇐"),
        "Leftrightarrow" => op("⇔"),
        "iff" => op("⟺"),
        "implies" => op("⟹"),
        "impliedby" => op("⟸"),
        "mapsto" => op("↦"),
        "in" => op("∈"),
        "notin" => op("∉"),
        "subset" => op("⊂"),
        "subseteq" => op("⊆"),
        "supset" => op("⊃"),
        "supseteq" => op("⊇"),
        "cup" => op("∪"),
        "cap" => op("∩"),
        "setminus" => op("∖"),
        "emptyset" | "varnothing" => id("∅"),
        "forall" => op("∀"),
        "exists" => op("∃"),
        "therefore" => op("∴"),
        "because" => op("∵"),
        "partial" => op("∂"),
        "nabla" => op("∇"),
        "infty" => id("∞"),
        "hbar" => id("ℏ"),
        "ell" => id("ℓ"),
        "degree" => op("°"),
        "circ" => op("∘"),
        "triangle" => op("△"),
        "angle" => op("∠"),
        "perp" => op("⊥"),
        "parallel" => op("∥"),
        "ldots" | "dots" => op("…"),
        "cdots" => op("⋯"),
        "vdots" => op("⋮"),
        "ddots" => op("⋱"),
        "quad" => op("\u{2001}"),
        "qquad" => op("\u{2001}\u{2001}"),
        // Standard functions
        "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "arcsin" | "arccos" | "arctan"
        | "sinh" | "cosh" | "tanh" | "ln" | "log" | "exp" | "lim" | "limsup" | "liminf"
        | "max" | "min" | "sup" | "inf" | "det" | "gcd" | "argmax" | "argmin" => MathNode::Text {
            content: name.to_string(),
            style: TextStyle::Normal,
        },
        _ => MathNode::Identifier(format!("\\{name}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_aligned_align_and_gathered_environments() -> Result<(), DomainError> {
        for env in ["aligned", "align", "align*", "gathered"] {
            let latex = format!("\\begin{{{env}}} a &= b \\\\ c &= d \\end{{{env}}}");
            let ast = parse_latex_ast(&latex)?;
            match ast {
                MathNode::Matrix { kind, rows } => {
                    assert_eq!(kind, MatrixKind::Plain);
                    assert_eq!(rows.len(), 2);
                    assert_eq!(rows[0].len(), 2);
                }
                other => panic!("expected Matrix for {env}, got {other:?}"),
            }
        }
        Ok(())
    }

    #[test]
    fn parses_blackboard_bold_and_text_commands() -> Result<(), DomainError> {
        assert_eq!(
            parse_latex_ast("\\mathbb{R}")?,
            MathNode::Identifier("ℝ".to_string())
        );
        assert_eq!(
            parse_latex_ast("\\mathbb{NZQC}")?,
            MathNode::Identifier("ℕℤℚℂ".to_string())
        );
        assert_eq!(
            parse_latex_ast("\\mathrm{d}x")?,
            MathNode::Row(vec![
                MathNode::Text {
                    content: "d".to_string(),
                    style: TextStyle::Normal,
                },
                MathNode::Identifier("x".to_string()),
            ])
        );
        assert_eq!(
            parse_latex_ast("\\operatorname*{argmax}_{x}")?,
            MathNode::Script {
                base: Box::new(MathNode::Text {
                    content: "argmax".to_string(),
                    style: TextStyle::Normal,
                }),
                subscript: Some(Box::new(MathNode::Identifier("x".to_string()))),
                superscript: None,
            }
        );
        Ok(())
    }

    #[test]
    fn parses_limits_modifier_and_nary_body() -> Result<(), DomainError> {
        let ast = parse_latex_ast("\\sum\\limits_{i=1}^{n} i^2 = S")?;
        let MathNode::Row(items) = ast else {
            panic!("expected top-level Row");
        };
        assert_eq!(items.len(), 3);
        match &items[0] {
            MathNode::Nary {
                operator,
                lower,
                upper,
                body,
            } => {
                assert_eq!(*operator, NaryOperator::Sum);
                assert!(lower.is_some());
                assert!(upper.is_some());
                assert_eq!(
                    **body,
                    MathNode::Script {
                        base: Box::new(MathNode::Identifier("i".to_string())),
                        subscript: None,
                        superscript: Some(Box::new(MathNode::Number("2".to_string()))),
                    }
                );
            }
            other => panic!("expected Nary, got {other:?}"),
        }
        assert_eq!(items[1], MathNode::Operator("=".to_string()));
        assert_eq!(items[2], MathNode::Identifier("S".to_string()));
        Ok(())
    }

    #[test]
    fn parses_new_symbols_and_accents() -> Result<(), DomainError> {
        let expected_ops = [
            ("\\iiint", "∭"),
            ("\\iff", "⟺"),
            ("\\implies", "⟹"),
            ("\\impliedby", "⟸"),
            ("\\degree", "°"),
            ("\\circ", "∘"),
            ("\\triangle", "△"),
            ("\\cong", "≅"),
            ("\\propto", "∝"),
            ("\\supset", "⊃"),
            ("\\supseteq", "⊇"),
            ("\\setminus", "∖"),
            ("\\therefore", "∴"),
            ("\\because", "∵"),
            ("\\vdots", "⋮"),
            ("\\ddots", "⋱"),
            ("\\quad", "\u{2001}"),
            ("\\qquad", "\u{2001}\u{2001}"),
        ];
        for (latex, sym) in expected_ops {
            assert_eq!(parse_latex_ast(latex)?, MathNode::Operator(sym.to_string()));
        }

        assert_eq!(
            parse_latex_ast("\\hbar")?,
            MathNode::Identifier("ℏ".to_string())
        );
        assert_eq!(
            parse_latex_ast("\\ell")?,
            MathNode::Identifier("ℓ".to_string())
        );
        assert_eq!(
            parse_latex_ast("\\underline{x}")?,
            MathNode::Accent {
                symbol: "\u{0332}".to_string(),
                base: Box::new(MathNode::Identifier("x".to_string())),
            }
        );
        assert_eq!(
            parse_latex_ast("\\widehat{x}")?,
            MathNode::Accent {
                symbol: "\u{0302}".to_string(),
                base: Box::new(MathNode::Identifier("x".to_string())),
            }
        );
        assert_eq!(
            parse_latex_ast("\\widetilde{y}")?,
            MathNode::Accent {
                symbol: "\u{0303}".to_string(),
                base: Box::new(MathNode::Identifier("y".to_string())),
            }
        );
        assert_eq!(
            parse_latex_ast("\\overrightarrow{AB}")?,
            MathNode::Accent {
                symbol: "\u{20D7}".to_string(),
                base: Box::new(MathNode::Row(vec![
                    MathNode::Identifier("A".to_string()),
                    MathNode::Identifier("B".to_string()),
                ])),
            }
        );
        Ok(())
    }

    #[test]
    fn nary_body_respects_parentheses_and_additive_boundaries() -> Result<(), DomainError> {
        let wrapped = parse_latex_ast("(\\sum\\nolimits_{i=1}^{n} a_i)^2")?;
        let MathNode::Row(items) = wrapped else {
            panic!("expected Row");
        };
        assert_eq!(items.len(), 3);
        assert_eq!(items[0], MathNode::Operator("(".to_string()));
        assert!(matches!(items[1], MathNode::Nary { .. }));
        assert!(matches!(items[2], MathNode::Script { .. }));

        let with_sum = parse_latex_ast("\\int_0^1 (x + 1) dx + C")?;
        let MathNode::Row(sum_items) = with_sum else {
            panic!("expected Row");
        };
        assert_eq!(sum_items.len(), 3);
        assert!(matches!(sum_items[0], MathNode::Nary { .. }));
        assert_eq!(sum_items[1], MathNode::Operator("+".to_string()));
        assert_eq!(sum_items[2], MathNode::Identifier("C".to_string()));
        Ok(())
    }
}
