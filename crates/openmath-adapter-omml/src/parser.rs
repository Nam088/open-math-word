use openmath_domain::{
    ColumnAlign, DelimiterKind, DomainError, EnclosureKind, MathNode, MatrixKind, NaryOperator,
    StackPosition, TextStyle,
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
            if !matches!(&atom, MathNode::Row(inner) if inner.is_empty()) {
                items.push(atom);
            }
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
        self.skip_ws();
        let was_brace_group = self.peek_char() == Some('{');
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

        if !was_brace_group
            && let MathNode::Nary {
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
            if matches!(&atom, MathNode::Row(inner) if inner.is_empty()) {
                continue;
            }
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
        let mut number = String::new();
        while let Some(ch) = self.peek_char() {
            if ch.is_ascii_digit() || ch == '.' {
                number.push(ch);
                self.pos += ch.len_utf8();
                continue;
            }
            // A comma between digits is a decimal comma (Vietnamese and European textbooks
            // print 1,5 with no space), written `1,5` or TeX style `1{,}5`.
            let rest = &self.src[self.pos..];
            let comma_len = if rest.starts_with(',') {
                1
            } else if rest.starts_with("{,}") {
                3
            } else {
                0
            };
            if comma_len > 0
                && rest[comma_len..]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_digit())
            {
                number.push(',');
                self.pos += comma_len;
                continue;
            }
            break;
        }
        MathNode::Number(number)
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
                ' ' => "\u{00A0}",
                ',' => "\u{2009}",
                // `\!` (negative thin space) is kept as a zero-width space marker: renderers
                // pull the neighbours together, writers turn it back into `\!`.
                '!' => "\u{200B}",
                ':' => "\u{205F}",
                ';' => "\u{2004}",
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
            "sfrac" => self.parse_bevelled_fraction(),
            "binom" | "tbinom" | "dbinom" => self.parse_binom(),
            "sqrt" => self.parse_radical(),
            "textcolor" | "color" => self.parse_colored(),
            "xrightarrow" => self.parse_labeled_arrow("→"),
            "xleftarrow" => self.parse_labeled_arrow("←"),
            "xleftrightarrow" => self.parse_labeled_arrow("↔"),
            "xRightarrow" => self.parse_labeled_arrow("⇒"),
            "xLeftarrow" => self.parse_labeled_arrow("⇐"),
            "xLeftrightarrow" => self.parse_labeled_arrow("⇔"),
            "text" | "textrm" | "mbox" | "mathrm" => self.parse_styled_text(TextStyle::Normal),
            "operatorname" => self.parse_operator_name(),
            "textbf" | "mathbf" => self.parse_styled_text(TextStyle::Bold),
            "textit" => self.parse_styled_text(TextStyle::Italic),
            "mathbb" => self.parse_mathbb(),
            "ce" => Ok(MathNode::Chemistry(self.read_raw_brace_text()?)),
            "redoxmark" => Ok(MathNode::RedoxMark(
                self.read_raw_brace_text()?.trim().to_string(),
            )),
            "redoxover" => self.parse_redox_link(StackPosition::Over),
            "redoxunder" => self.parse_redox_link(StackPosition::Under),
            "boxed" => self.parse_simple_enclosure(EnclosureKind::Boxed),
            "cancel" => self.parse_simple_enclosure(EnclosureKind::Cancel),
            "overbrace" => self.parse_braced_enclosure(EnclosureKind::Overbrace, '^'),
            "underbrace" => self.parse_braced_enclosure(EnclosureKind::Underbrace, '_'),
            "overset" | "stackrel" => self.parse_stacked(StackPosition::Over),
            "underset" => self.parse_stacked(StackPosition::Under),
            "substack" => self.parse_substack(cmd_pos),
            "pmod" => self.parse_pmod(),
            "vec" | "overrightarrow" | "overleftarrow" | "hat" | "widehat" | "bar" | "tilde"
            | "widetilde" | "dot" | "ddot" | "overline" | "underline" | "overarc"
            | "wideparen" => self.parse_accent(name),
            "left" => self.parse_delimited_group(cmd_pos),
            "begin" => self.parse_environment(cmd_pos),
            "limits" | "nolimits" => Ok(MathNode::Row(Vec::new())),
            "int" | "iint" | "iiint" | "oint" | "oiint" | "sum" | "prod" | "coprod" | "bigcup"
            | "bigcap" | "bigoplus" => Ok(build_nary_node(name)),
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

    fn parse_bevelled_fraction(&mut self) -> Result<MathNode, DomainError> {
        let num = self.parse_script_arg()?;
        let den = self.parse_script_arg()?;
        Ok(MathNode::BevelledFraction {
            numerator: Box::new(num),
            denominator: Box::new(den),
        })
    }

    fn parse_colored(&mut self) -> Result<MathNode, DomainError> {
        let color = self.read_raw_brace_text()?.trim().to_string();
        let body = self.parse_script_arg()?;
        Ok(MathNode::Colored {
            color,
            body: Box::new(body),
        })
    }

    fn parse_labeled_arrow(&mut self, arrow: &str) -> Result<MathNode, DomainError> {
        self.skip_ws();
        let below = if self.peek_char() == Some('[') {
            Some(Box::new(self.parse_bracket_group()?))
        } else {
            None
        };
        let above = self.parse_script_arg()?;
        Ok(MathNode::LabeledArrow {
            arrow: arrow.to_string(),
            above: Box::new(above),
            below,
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

    fn parse_simple_enclosure(&mut self, kind: EnclosureKind) -> Result<MathNode, DomainError> {
        let body = self.parse_script_arg()?;
        Ok(MathNode::Enclosure {
            kind,
            body: Box::new(body),
            label: None,
        })
    }

    fn parse_braced_enclosure(
        &mut self,
        kind: EnclosureKind,
        script_marker: char,
    ) -> Result<MathNode, DomainError> {
        let body = self.parse_script_arg()?;
        self.skip_ws();
        let label = if self.peek_char() == Some(script_marker) {
            self.advance_char();
            Some(Box::new(self.parse_script_arg()?))
        } else {
            None
        };
        Ok(MathNode::Enclosure {
            kind,
            body: Box::new(body),
            label,
        })
    }

    fn parse_redox_link(&mut self, position: StackPosition) -> Result<MathNode, DomainError> {
        let from = self.read_raw_brace_text()?.trim().to_string();
        let to = self.read_raw_brace_text()?.trim().to_string();
        let label = self.read_raw_brace_text()?.trim().to_string();
        Ok(MathNode::RedoxLink {
            from,
            to,
            label,
            position,
        })
    }

    fn parse_stacked(&mut self, position: StackPosition) -> Result<MathNode, DomainError> {
        let annotation = self.parse_script_arg()?;
        let base = self.parse_script_arg()?;
        // `\overset{\frown}{AB}` is how arcs are usually typed; draw it as the stretchy arc
        // accent so it spans AB, as textbooks print it.
        if position == StackPosition::Over
            && matches!(&annotation, MathNode::Operator(op) if op == "⌢")
        {
            return Ok(MathNode::Accent {
                symbol: "⌒".to_string(),
                base: Box::new(base),
            });
        }
        Ok(MathNode::Stacked {
            base: Box::new(base),
            annotation: Box::new(annotation),
            position,
        })
    }

    fn parse_substack(&mut self, start_pos: usize) -> Result<MathNode, DomainError> {
        let raw = self.read_raw_brace_text()?;
        let mut rows = Vec::new();
        for part in raw.split("\\\\") {
            let mut sub_parser = Parser::new(part);
            let nodes = sub_parser.parse_sequence(StopCondition::Eof).map_err(|e| {
                if let DomainError::SyntaxError { message, .. } = e {
                    DomainError::SyntaxError {
                        position: start_pos,
                        message,
                    }
                } else {
                    e
                }
            })?;
            rows.push(vec![collapse_row(nodes)]);
        }
        Ok(MathNode::Matrix {
            kind: MatrixKind::Plain,
            rows,
        })
    }

    fn parse_pmod(&mut self) -> Result<MathNode, DomainError> {
        let arg = self.parse_script_arg()?;
        Ok(MathNode::Delimiter {
            left: DelimiterKind::ParenOpen,
            right: DelimiterKind::ParenClose,
            body: Box::new(MathNode::Row(vec![
                MathNode::Text {
                    content: "mod ".to_string(),
                    style: TextStyle::Normal,
                },
                arg,
            ])),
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
        if content.trim().is_empty() {
            return Ok(MathNode::Identifier("\\mathbb{}".to_string()));
        }
        let mapped: String = content.chars().map(to_blackboard_bold).collect();
        Ok(MathNode::Identifier(mapped))
    }

    fn parse_accent(&mut self, name: &str) -> Result<MathNode, DomainError> {
        let base = self.parse_script_arg()?;
        let symbol = match name {
            "vec" | "overrightarrow" => "\u{20D7}",
            "overleftarrow" => "\u{20D6}",
            "hat" | "widehat" => "\u{0302}",
            "tilde" | "widetilde" => "\u{0303}",
            "dot" => "\u{0307}",
            "ddot" => "\u{0308}",
            "overline" => "\u{0305}",
            "underline" => "\u{0332}",
            "overarc" | "wideparen" => "⌒",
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
        if self.rest().starts_with("\\lfloor") {
            self.pos += "\\lfloor".len();
            return Ok(DelimiterKind::FloorOpen);
        }
        if self.rest().starts_with("\\rfloor") {
            self.pos += "\\rfloor".len();
            return Ok(DelimiterKind::FloorClose);
        }
        if self.rest().starts_with("\\lceil") {
            self.pos += "\\lceil".len();
            return Ok(DelimiterKind::CeilOpen);
        }
        if self.rest().starts_with("\\rceil") {
            self.pos += "\\rceil".len();
            return Ok(DelimiterKind::CeilClose);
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
        if env_name == "array" {
            return self.parse_array_environment(start_pos);
        }
        match env_name.as_str() {
            // `multline` breaks one long formula (often a long reaction) over several lines:
            // the same shape as the editor's own multi-line document.
            "multline" | "multline*" => {
                let rows = self.parse_table_rows(&env_name, start_pos)?;
                return Ok(MathNode::AlignedArray {
                    alignments: vec![ColumnAlign::Left],
                    rows,
                });
            }
            // A display wrapper: the formula is just its body.
            "equation" | "equation*" | "displaymath" => {
                let mut rows = self.parse_table_rows(&env_name, start_pos)?;
                if rows.len() == 1 && rows[0].len() == 1 {
                    return Ok(rows.remove(0).remove(0));
                }
                return Ok(MathNode::Matrix {
                    kind: MatrixKind::Plain,
                    rows,
                });
            }
            _ => {}
        }
        let kind = match env_name.as_str() {
            "matrix" | "smallmatrix" | "aligned" | "align" | "align*" | "alignat" | "alignat*"
            | "alignedat" | "gathered" | "gather" | "gather*" | "split" | "flalign"
            | "flalign*" | "eqnarray" | "eqnarray*" => MatrixKind::Plain,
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

        let rows = self.parse_table_rows(&env_name, start_pos)?;
        Ok(MathNode::Matrix { kind, rows })
    }

    fn parse_array_environment(&mut self, start_pos: usize) -> Result<MathNode, DomainError> {
        let spec = self.read_raw_brace_text()?;
        let alignments: Vec<ColumnAlign> = spec
            .chars()
            .filter_map(|ch| match ch {
                'l' => Some(ColumnAlign::Left),
                'c' => Some(ColumnAlign::Center),
                'r' => Some(ColumnAlign::Right),
                _ => None,
            })
            .collect();
        let rows = self.parse_table_rows("array", start_pos)?;
        Ok(MathNode::AlignedArray { alignments, rows })
    }

    fn parse_table_rows(
        &mut self,
        env_name: &str,
        start_pos: usize,
    ) -> Result<Vec<Vec<MathNode>>, DomainError> {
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
                let row_was_all_empty = current_row
                    .iter()
                    .all(|cell| matches!(cell, MathNode::Row(items) if items.is_empty()));
                let col_count = current_row.len().max(1);
                rows.push(current_row);
                current_row = Vec::new();
                self.skip_ws();
                if self.rest().starts_with("\\end{") {
                    if row_was_all_empty {
                        rows.push(vec![MathNode::Row(Vec::new()); col_count]);
                    }
                    self.consume_end_environment(env_name, start_pos)?;
                    break;
                }
            } else if self.rest().starts_with("\\end{") {
                rows.push(current_row);
                self.consume_end_environment(env_name, start_pos)?;
                break;
            } else {
                return Err(DomainError::SyntaxError {
                    position: start_pos,
                    message: format!("Thiếu '\\end{{{env_name}}}'"),
                });
            }
        }
        Ok(rows)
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
            | "xrightarrow"
            | "xleftarrow"
            | "xleftrightarrow"
            | "xRightarrow"
            | "xLeftarrow"
            | "xLeftrightarrow"
            | "iff"
            | "implies"
            | "impliedby"
            | "mapsto"
            | "nearrow"
            | "searrow"
            | "nwarrow"
            | "swarrow"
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
        // Lowercase letters and digits live in the Mathematical Alphanumeric block.
        'a'..='z' => match char::from_u32(0x1D552 + (ch as u32 - 'a' as u32)) {
            Some(c) => c,
            None => ch,
        },
        '0'..='9' => match char::from_u32(0x1D7D8 + (ch as u32 - '0' as u32)) {
            Some(c) => c,
            None => ch,
        },
        other => other,
    }
}

fn build_nary_node(name: &str) -> MathNode {
    let operator = match name {
        "int" => NaryOperator::Integral,
        "iint" => NaryOperator::DoubleIntegral,
        "iiint" => NaryOperator::TripleIntegral,
        "oint" => NaryOperator::ContourIntegral,
        "oiint" => NaryOperator::SurfaceIntegral,
        "sum" => NaryOperator::Sum,
        "prod" => NaryOperator::Product,
        "coprod" => NaryOperator::Coproduct,
        "bigcup" => NaryOperator::Union,
        "bigoplus" => NaryOperator::DirectSum,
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
        "varpi" => id("ϖ"),
        "rho" => id("ρ"),
        "varrho" => id("ϱ"),
        "sigma" => id("σ"),
        "varsigma" => id("ς"),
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
        "Upsilon" => id("Υ"),
        "Phi" => id("Φ"),
        "Psi" => id("Ψ"),
        "Omega" => id("Ω"),
        // Operators & relations
        "times" => op("×"),
        "cdot" => op("·"),
        "div" => op("÷"),
        "pm" => op("±"),
        "mp" => op("∓"),
        "ast" => op("∗"),
        "star" => op("⋆"),
        "oplus" => op("⊕"),
        "otimes" => op("⊗"),
        "odot" => op("⊙"),
        "bullet" => op("•"),
        "le" | "leq" => op("≤"),
        "ge" | "geq" => op("≥"),
        "ne" | "neq" => op("≠"),
        "approx" => op("≈"),
        "equiv" => op("≡"),
        "sim" => op("∼"),
        // `\backsim` is how Vietnamese textbooks write similar triangles: △ABC ∽ △DEF.
        "backsim" | "thicksim" => op("∽"),
        "frown" | "smallfrown" => op("⌢"),
        "smile" | "smallsmile" => op("⌣"),
        "simeq" => op("≃"),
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
        "nearrow" => op("↗"),
        "searrow" => op("↘"),
        "nwarrow" => op("↖"),
        "swarrow" => op("↙"),
        "in" => op("∈"),
        "notin" => op("∉"),
        "subset" => op("⊂"),
        "subseteq" => op("⊆"),
        "supset" => op("⊃"),
        "supseteq" => op("⊇"),
        "cup" => op("∪"),
        "cap" => op("∩"),
        "setminus" | "backslash" => op("∖"),
        "mid" => op("∣"),
        "emptyset" | "varnothing" => id("∅"),
        "forall" => op("∀"),
        "exists" => op("∃"),
        "nexists" => op("∄"),
        "neg" | "lnot" => op("¬"),
        "land" | "wedge" => op("∧"),
        "lor" | "vee" => op("∨"),
        "top" => op("⊤"),
        "therefore" => op("∴"),
        "because" => op("∵"),
        "partial" => op("∂"),
        "nabla" => op("∇"),
        "infty" => id("∞"),
        "hbar" => id("ℏ"),
        "ell" => id("ℓ"),
        "aleph" => id("ℵ"),
        "Re" => id("ℜ"),
        "Im" => id("ℑ"),
        "prime" => op("′"),
        "degree" => op("°"),
        "circ" => op("∘"),
        "triangle" => op("△"),
        "square" => op("□"),
        "diamond" => op("◇"),
        "angle" => op("∠"),
        "measuredangle" => op("∡"),
        "sphericalangle" => op("∢"),
        "bot" | "perp" => op("⊥"),
        "parallel" => op("∥"),
        "lfloor" => op("⌊"),
        "rfloor" => op("⌋"),
        "lceil" => op("⌈"),
        "rceil" => op("⌉"),
        "langle" => op("⟨"),
        "rangle" => op("⟩"),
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

        for (latex, expected_op) in [
            ("\\iiint", NaryOperator::TripleIntegral),
            ("\\oiint", NaryOperator::SurfaceIntegral),
            ("\\bigoplus", NaryOperator::DirectSum),
        ] {
            assert_eq!(
                parse_latex_ast(latex)?,
                MathNode::Nary {
                    operator: expected_op,
                    lower: None,
                    upper: None,
                    body: Box::new(MathNode::Row(Vec::new())),
                }
            );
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

    #[test]
    fn parses_enclosures_stacked_and_array_constructs() -> Result<(), DomainError> {
        let boxed = parse_latex_ast("\\boxed{E = mc^2}")?;
        assert!(matches!(
            boxed,
            MathNode::Enclosure {
                kind: EnclosureKind::Boxed,
                ..
            }
        ));

        let cancel = parse_latex_ast("\\cancel{x}")?;
        assert!(matches!(
            cancel,
            MathNode::Enclosure {
                kind: EnclosureKind::Cancel,
                ..
            }
        ));

        let underbrace = parse_latex_ast("\\underbrace{a + b}_{n}")?;
        assert!(matches!(
            underbrace,
            MathNode::Enclosure {
                kind: EnclosureKind::Underbrace,
                label: Some(_),
                ..
            }
        ));

        let overset = parse_latex_ast("\\overset{def}{=}")?;
        assert!(matches!(
            overset,
            MathNode::Stacked {
                position: StackPosition::Over,
                ..
            }
        ));

        let arr = parse_latex_ast("\\begin{array}{lcr} a & b & c \\\\ 1 & 2 & 3 \\end{array}")?;
        match arr {
            MathNode::AlignedArray { alignments, rows } => {
                assert_eq!(
                    alignments,
                    vec![ColumnAlign::Left, ColumnAlign::Center, ColumnAlign::Right]
                );
                assert_eq!(rows.len(), 2);
                assert_eq!(rows[0].len(), 3);
            }
            other => panic!("expected AlignedArray, got {other:?}"),
        }

        let sub = parse_latex_ast("\\sum_{\\substack{i=1 \\\\ i \\neq j}} a_i")?;
        assert!(matches!(sub, MathNode::Nary { .. }));

        let pmod = parse_latex_ast("a \\equiv b \\pmod{n}")?;
        assert!(matches!(pmod, MathNode::Row(_)));
        Ok(())
    }

    #[test]
    fn parses_distinct_spacing_commands_and_empty_slots() -> Result<(), DomainError> {
        let spacing = [
            ("\\,", "\u{2009}"),
            ("\\:", "\u{205F}"),
            ("\\;", "\u{2004}"),
            ("\\ ", "\u{00A0}"),
            ("\\quad", "\u{2001}"),
            ("\\qquad", "\u{2001}\u{2001}"),
        ];
        for (latex, expected) in spacing {
            assert_eq!(
                parse_latex_ast(latex)?,
                MathNode::Operator(expected.to_string()),
                "spacing mismatch for {latex}"
            );
        }

        let empty_frac = parse_latex_ast("\\frac{}{2}")?;
        assert_eq!(
            empty_frac,
            MathNode::Fraction {
                numerator: Box::new(MathNode::Row(Vec::new())),
                denominator: Box::new(MathNode::Number("2".to_string())),
                show_bar: true,
            }
        );

        let empty_cases = parse_latex_ast("\\begin{cases}  \\\\  \\end{cases}")?;
        assert_eq!(
            empty_cases,
            MathNode::Matrix {
                kind: MatrixKind::Cases,
                rows: vec![
                    vec![MathNode::Row(Vec::new())],
                    vec![MathNode::Row(Vec::new())],
                ],
            }
        );

        let trailing_break = parse_latex_ast("\\begin{pmatrix} a & b \\\\ c & d \\\\ \\end{pmatrix}")?;
        match trailing_break {
            MathNode::Matrix { kind, rows } => {
                assert_eq!(kind, MatrixKind::Parentheses);
                assert_eq!(rows.len(), 2);
            }
            other => panic!("expected Matrix, got {other:?}"),
        }

        let grouped_empty_nary = parse_latex_ast("{\\int_{0}^{1}} x")?;
        assert_eq!(
            grouped_empty_nary,
            MathNode::Row(vec![
                MathNode::Nary {
                    operator: NaryOperator::Integral,
                    lower: Some(Box::new(MathNode::Number("0".to_string()))),
                    upper: Some(Box::new(MathNode::Number("1".to_string()))),
                    body: Box::new(MathNode::Row(Vec::new())),
                },
                MathNode::Identifier("x".to_string()),
            ])
        );
        Ok(())
    }

    #[test]
    fn parses_colored_labeled_arrows_and_geometry_constructs() -> Result<(), DomainError> {
        let colored = parse_latex_ast("\\textcolor{red}{x + 1}")?;
        assert_eq!(
            colored,
            MathNode::Colored {
                color: "red".to_string(),
                body: Box::new(MathNode::Row(vec![
                    MathNode::Identifier("x".to_string()),
                    MathNode::Operator("+".to_string()),
                    MathNode::Number("1".to_string()),
                ])),
            }
        );

        let color_empty = parse_latex_ast("\\color{blue}{}")?;
        assert_eq!(
            color_empty,
            MathNode::Colored {
                color: "blue".to_string(),
                body: Box::new(MathNode::Row(Vec::new())),
            }
        );

        let arrow = parse_latex_ast("\\xrightarrow[t^\\circ]{\\text{xt}}")?;
        assert_eq!(
            arrow,
            MathNode::LabeledArrow {
                arrow: "→".to_string(),
                above: Box::new(MathNode::Text {
                    content: "xt".to_string(),
                    style: TextStyle::Normal,
                }),
                below: Some(Box::new(MathNode::Script {
                    base: Box::new(MathNode::Identifier("t".to_string())),
                    subscript: None,
                    superscript: Some(Box::new(MathNode::Operator("∘".to_string()))),
                })),
            }
        );

        let empty_arrow = parse_latex_ast("\\xRightarrow[]{}")?;
        assert_eq!(
            empty_arrow,
            MathNode::LabeledArrow {
                arrow: "⇒".to_string(),
                above: Box::new(MathNode::Row(Vec::new())),
                below: Some(Box::new(MathNode::Row(Vec::new()))),
            }
        );

        let arc = parse_latex_ast("\\overarc{AB}")?;
        assert_eq!(
            arc,
            MathNode::Accent {
                symbol: "⌒".to_string(),
                base: Box::new(MathNode::Row(vec![
                    MathNode::Identifier("A".to_string()),
                    MathNode::Identifier("B".to_string()),
                ])),
            }
        );
        assert_eq!(parse_latex_ast("\\wideparen{AB}")?, arc);

        let sfrac = parse_latex_ast("\\sfrac{a}{b}")?;
        assert_eq!(
            sfrac,
            MathNode::BevelledFraction {
                numerator: Box::new(MathNode::Identifier("a".to_string())),
                denominator: Box::new(MathNode::Identifier("b".to_string())),
            }
        );

        let binom = parse_latex_ast("\\binom{n}{k}")?;
        assert_eq!(
            binom,
            MathNode::Delimiter {
                left: DelimiterKind::ParenOpen,
                right: DelimiterKind::ParenClose,
                body: Box::new(MathNode::Fraction {
                    numerator: Box::new(MathNode::Identifier("n".to_string())),
                    denominator: Box::new(MathNode::Identifier("k".to_string())),
                    show_bar: false,
                }),
            }
        );

        for (latex, glyph) in [
            ("\\triangle", "△"),
            ("\\angle", "∠"),
            ("\\perp", "⊥"),
            ("\\parallel", "∥"),
            ("\\measuredangle", "∡"),
            ("\\sphericalangle", "∢"),
        ] {
            assert_eq!(parse_latex_ast(latex)?, MathNode::Operator(glyph.to_string()));
        }
        Ok(())
    }

    #[test]
    fn reads_decimal_comma_and_textbook_symbols() -> Result<(), DomainError> {
        // A comma between digits is a decimal comma, with or without TeX's `{,}` guard.
        assert_eq!(parse_latex_ast("1,5")?, MathNode::Number("1,5".to_string()));
        assert_eq!(parse_latex_ast("2{,}25")?, MathNode::Number("2,25".to_string()));
        // With a space it stays a list separator.
        match parse_latex_ast("1, 5")? {
            MathNode::Row(items) => assert_eq!(items[1], MathNode::Operator(",".to_string())),
            other => panic!("expected a row, got {other:?}"),
        }
        // A trailing comma before a letter is punctuation, not part of the number.
        match parse_latex_ast("6x, y")? {
            MathNode::Row(items) => {
                assert_eq!(items[0], MathNode::Number("6".to_string()));
                assert_eq!(items[2], MathNode::Operator(",".to_string()));
            }
            other => panic!("expected a row, got {other:?}"),
        }
        for (latex, glyph) in [
            ("\\backslash", "∖"),
            ("\\setminus", "∖"),
            ("\\backsim", "∽"),
            ("\\frown", "⌢"),
        ] {
            assert_eq!(parse_latex_ast(latex)?, MathNode::Operator(glyph.to_string()));
        }
        // `\overset{\frown}{AB}` is the stretchy arc, same as `\overarc{AB}`.
        assert_eq!(
            parse_latex_ast("\\overset{\\frown}{AB}")?,
            parse_latex_ast("\\overarc{AB}")?
        );
        Ok(())
    }
}

