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
    fn new(src: &'a str) -> Self {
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
            let atom = self.parse_atom_with_scripts()?;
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

    fn parse_atom_with_scripts(&mut self) -> Result<MathNode, DomainError> {
        let base = self.parse_atom()?;
        self.skip_ws();

        let mut subscript: Option<Box<MathNode>> = None;
        let mut superscript: Option<Box<MathNode>> = None;

        while let Some(ch) = self.peek_char() {
            if ch == '_' && subscript.is_none() {
                self.advance_char();
                subscript = Some(Box::new(self.parse_script_arg()?));
                self.skip_ws();
            } else if ch == '^' && superscript.is_none() {
                self.advance_char();
                superscript = Some(Box::new(self.parse_script_arg()?));
                self.skip_ws();
            } else {
                break;
            }
        }

        if let MathNode::Nary {
            operator,
            lower,
            upper,
            body,
        } = base
        {
            return Ok(MathNode::Nary {
                operator,
                lower: subscript.or(lower),
                upper: superscript.or(upper),
                body,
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
            "text" | "textrm" | "mbox" => self.parse_styled_text(TextStyle::Normal),
            "textbf" | "mathbf" => self.parse_styled_text(TextStyle::Bold),
            "textit" => self.parse_styled_text(TextStyle::Italic),
            "ce" => Ok(MathNode::Chemistry(self.read_raw_brace_text()?)),
            "vec" | "hat" | "bar" | "tilde" | "dot" | "ddot" | "overline" => {
                self.parse_accent(name)
            }
            "left" => self.parse_delimited_group(cmd_pos),
            "begin" => self.parse_environment(cmd_pos),
            "int" | "iint" | "oint" | "sum" | "prod" | "coprod" | "bigcup" | "bigcap" => {
                Ok(build_nary_node(name))
            }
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

    fn parse_accent(&mut self, name: &str) -> Result<MathNode, DomainError> {
        let base = self.parse_script_arg()?;
        let symbol = match name {
            "vec" => "\u{20D7}",
            "hat" => "\u{0302}",
            "tilde" => "\u{0303}",
            "dot" => "\u{0307}",
            "ddot" => "\u{0308}",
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
            "matrix" => MatrixKind::Plain,
            "pmatrix" => MatrixKind::Parentheses,
            "bmatrix" => MatrixKind::Brackets,
            "Bmatrix" => MatrixKind::Braces,
            "vmatrix" => MatrixKind::VerticalBars,
            "Vmatrix" => MatrixKind::DoubleVerticalBars,
            "cases" => MatrixKind::Cases,
            other => return Err(DomainError::UnsupportedConstruct(format!("\\begin{{{other}}}"))),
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
            } else if self.rest().starts_with("\\end{") {
                rows.push(current_row);
                self.pos += "\\end".len();
                let closing_tag = self.read_raw_brace_text()?;
                if closing_tag != env_name {
                    return Err(DomainError::SyntaxError {
                        position: start_pos,
                        message: format!("Môi trường '\\begin{{{env_name}}}' đóng bằng '\\end{{{closing_tag}}}'"),
                    });
                }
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
        "to" | "rightarrow" => op("→"),
        "leftarrow" => op("←"),
        "leftrightarrow" => op("↔"),
        "Rightarrow" => op("⇒"),
        "Leftarrow" => op("⇐"),
        "Leftrightarrow" => op("⇔"),
        "mapsto" => op("↦"),
        "in" => op("∈"),
        "notin" => op("∉"),
        "subset" => op("⊂"),
        "subseteq" => op("⊆"),
        "cup" => op("∪"),
        "cap" => op("∩"),
        "emptyset" | "varnothing" => id("∅"),
        "forall" => op("∀"),
        "exists" => op("∃"),
        "partial" => op("∂"),
        "nabla" => op("∇"),
        "infty" => id("∞"),
        "angle" => op("∠"),
        "perp" => op("⊥"),
        "parallel" => op("∥"),
        "ldots" | "dots" => op("…"),
        "cdots" => op("⋯"),
        // Standard functions
        "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "ln" | "log" | "exp" | "lim"
        | "max" | "min" | "sup" | "inf" | "det" | "gcd" => MathNode::Text {
            content: name.to_string(),
            style: TextStyle::Normal,
        },
        _ => MathNode::Identifier(format!("\\{name}")),
    }
}
