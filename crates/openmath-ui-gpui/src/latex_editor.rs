//! Syntax highlighter and inline `\...` command autocomplete for LaTeX editing.

use std::collections::HashSet;
use std::ops::Range;

use gpui_kit::component::input::{
    EditorState, FoldRange, HighlightStyleResolver, InputEdit, InputHighlighter, Rope,
};
use gpui_kit::{Context, HighlightStyle, SharedString, Window};
use openmath_app::all_symbols;

use crate::design::Design;
use crate::latex_assist::{find_next_placeholder, is_latex_escaped};

/// Single inline `\...` completion candidate displayed under the LaTeX editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CommandSuggestion {
    pub(crate) command: &'static str,
    pub(crate) preview: &'static str,
    pub(crate) insert_latex: &'static str,
}

const STRUCTURAL_COMMANDS: &[CommandSuggestion] = &[
    CommandSuggestion {
        command: "\\frac",
        preview: "a/b",
        insert_latex: "\\frac{}{}",
    },
    CommandSuggestion {
        command: "\\sqrt",
        preview: "√x",
        insert_latex: "\\sqrt{}",
    },
    CommandSuggestion {
        command: "\\int",
        preview: "∫",
        insert_latex: "\\int_{}^{}",
    },
    CommandSuggestion {
        command: "\\sum",
        preview: "∑",
        insert_latex: "\\sum_{}^{}",
    },
    CommandSuggestion {
        command: "\\prod",
        preview: "∏",
        insert_latex: "\\prod_{}^{}",
    },
    CommandSuggestion {
        command: "\\lim",
        preview: "lim",
        insert_latex: "\\lim_{}",
    },
    CommandSuggestion {
        command: "\\boxed",
        preview: "[x]",
        insert_latex: "\\boxed{}",
    },
    CommandSuggestion {
        command: "\\cancel",
        preview: "x/",
        insert_latex: "\\cancel{}",
    },
    CommandSuggestion {
        command: "\\overbrace",
        preview: "⏞",
        insert_latex: "\\overbrace{}^{}",
    },
    CommandSuggestion {
        command: "\\underbrace",
        preview: "⏝",
        insert_latex: "\\underbrace{}_{}",
    },
    CommandSuggestion {
        command: "\\overset",
        preview: "ᵃb",
        insert_latex: "\\overset{}{}",
    },
    CommandSuggestion {
        command: "\\underset",
        preview: "ₐb",
        insert_latex: "\\underset{}{}",
    },
    CommandSuggestion {
        command: "\\substack",
        preview: "≡",
        insert_latex: "\\substack{{} \\\\ {}}",
    },
    CommandSuggestion {
        command: "\\pmod",
        preview: "mod",
        insert_latex: "\\pmod{}",
    },
    CommandSuggestion {
        command: "\\begin{bmatrix}",
        preview: "[ ]",
        insert_latex: "\\begin{bmatrix} {} & {} \\\\ {} & {} \\end{bmatrix}",
    },
    CommandSuggestion {
        command: "\\begin{pmatrix}",
        preview: "( )",
        insert_latex: "\\begin{pmatrix} {} & {} \\\\ {} & {} \\end{pmatrix}",
    },
    CommandSuggestion {
        command: "\\begin{cases}",
        preview: "{",
        insert_latex: "\\begin{cases} {} & {} \\\\ {} & {} \\end{cases}",
    },
    CommandSuggestion {
        command: "\\begin{array}",
        preview: "⋮",
        insert_latex: "\\begin{array}{lcr} {} & {} & {} \\\\ {} & {} & {} \\end{array}",
    },
    CommandSuggestion {
        command: "\\ce",
        preview: "H₂O",
        insert_latex: "\\ce{}",
    },
];

/// Lexer-backed LaTeX syntax highlighter compatible with [`gpui_kit::component::input::Editor`].
pub(crate) struct LatexHighlighter {
    design: Design,
    tokens: Vec<(Range<usize>, &'static str)>,
}

impl LatexHighlighter {
    pub(crate) fn new(design: Design) -> Self {
        Self {
            design,
            tokens: Vec::new(),
        }
    }
}

impl InputHighlighter for LatexHighlighter {
    fn language(&self) -> SharedString {
        "latex".into()
    }

    fn update(
        &mut self,
        _edit: Option<InputEdit>,
        text: &Rope,
        _folding: bool,
        _window: &mut Window,
        _cx: &mut Context<EditorState>,
    ) {
        let source = text.to_string();
        self.tokens = tokenize_latex(&source);
    }

    fn styles(
        &self,
        range: &Range<usize>,
        resolver: &dyn HighlightStyleResolver,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        clip_token_styles(&self.tokens, range, resolver, self.design)
    }

    fn fold_ranges(&self, _text: &Rope) -> Vec<FoldRange> {
        Vec::new()
    }
}

fn is_structural_keyword(cmd: &str) -> bool {
    matches!(
        cmd,
        "\\frac"
            | "\\dfrac"
            | "\\tfrac"
            | "\\binom"
            | "\\sqrt"
            | "\\begin"
            | "\\end"
            | "\\left"
            | "\\right"
            | "\\sum"
            | "\\prod"
            | "\\coprod"
            | "\\int"
            | "\\iint"
            | "\\oint"
            | "\\lim"
            | "\\text"
            | "\\mathrm"
            | "\\mathbf"
            | "\\ce"
            | "\\boxed"
            | "\\cancel"
            | "\\overbrace"
            | "\\underbrace"
            | "\\overset"
            | "\\underset"
            | "\\substack"
            | "\\pmod"
    )
}

pub(crate) fn tokenize_latex(source: &str) -> Vec<(Range<usize>, &'static str)> {
    let mut tokens = Vec::new();
    let bytes = source.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;

    while i < len {
        let start = i;
        let b = bytes[i];
        if b == b'%' {
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            tokens.push((start..i, "comment"));
            continue;
        }
        if b == b'\\' {
            i += 1;
            if i < len && bytes[i].is_ascii_alphabetic() {
                while i < len && bytes[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let kind = if is_structural_keyword(&source[start..i]) {
                    "keyword"
                } else {
                    "function"
                };
                tokens.push((start..i, kind));
            } else if i < len {
                let ch_len = source[i..].chars().next().map_or(1, char::len_utf8);
                i += ch_len;
                tokens.push((start..i, "operator"));
            } else {
                tokens.push((start..i, "operator"));
            }
            continue;
        }
        if matches!(b, b'{' | b'}' | b'[' | b']' | b'(' | b')') {
            i += 1;
            tokens.push((start..i, "punctuation.bracket"));
            continue;
        }
        if matches!(
            b,
            b'+' | b'-' | b'=' | b'*' | b'/' | b'^' | b'_' | b'&' | b'<' | b'>'
        ) {
            i += 1;
            tokens.push((start..i, "operator"));
            continue;
        }
        if b.is_ascii_digit() {
            while i < len && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            tokens.push((start..i, "number"));
            continue;
        }

        let ch_len = source[i..].chars().next().map_or(1, char::len_utf8);
        i += ch_len;
        while i < len
            && !matches!(
                bytes[i],
                b'%' | b'\\'
                    | b'{'
                    | b'}'
                    | b'['
                    | b']'
                    | b'('
                    | b')'
                    | b'+'
                    | b'-'
                    | b'='
                    | b'*'
                    | b'/'
                    | b'^'
                    | b'_'
                    | b'&'
                    | b'<'
                    | b'>'
            )
            && !bytes[i].is_ascii_digit()
        {
            let next_len = source[i..].chars().next().map_or(1, char::len_utf8);
            i += next_len;
        }
        tokens.push((start..i, ""));
    }

    tokens
}

fn clip_token_styles(
    tokens: &[(Range<usize>, &'static str)],
    range: &Range<usize>,
    resolver: &dyn HighlightStyleResolver,
    design: Design,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut out = Vec::new();
    let mut cursor = range.start;

    for (tok_range, scope) in tokens {
        if tok_range.end <= range.start {
            continue;
        }
        if tok_range.start >= range.end {
            break;
        }
        let clipped_start = tok_range.start.max(range.start);
        let clipped_end = tok_range.end.min(range.end);
        if clipped_start > cursor {
            out.push((cursor..clipped_start, HighlightStyle::default()));
        }
        let style = match *scope {
            "keyword" | "function" => HighlightStyle {
                color: Some(design.command.into()),
                ..Default::default()
            },
            "punctuation.bracket" => HighlightStyle {
                color: Some(design.brace.into()),
                ..Default::default()
            },
            "number" => HighlightStyle {
                color: Some(design.number.into()),
                ..Default::default()
            },
            "" | "operator" => HighlightStyle::default(),
            scope => resolver.style(scope).unwrap_or_default(),
        };
        out.push((clipped_start..clipped_end, style));
        cursor = clipped_end;
    }

    if cursor < range.end {
        out.push((cursor..range.end, HighlightStyle::default()));
    }
    out
}

/// Returns the entire replaceable command span and the portion before the caret.
pub(crate) fn extract_command_prefix(
    source: &str,
    cursor_offset: usize,
) -> Option<(Range<usize>, &str)> {
    let caret = source.floor_char_boundary(cursor_offset.min(source.len()));
    let before = &source[..caret];
    let name_start = caret
        - before
            .bytes()
            .rev()
            .take_while(u8::is_ascii_alphabetic)
            .count();
    let tail = &source[caret..];

    let (start, end) = if let Some(environment_start) =
        before[..name_start].strip_suffix(r"\begin{").map(str::len)
    {
        let length = tail
            .bytes()
            .take_while(|byte| byte.is_ascii_alphabetic() || *byte == b'*')
            .count();
        let closing = usize::from(tail.as_bytes().get(length) == Some(&b'}'));
        (environment_start, caret + length + closing)
    } else {
        let start = before[..name_start].strip_suffix('\\')?.len();
        if name_start == caret {
            return None;
        }
        let length = tail.bytes().take_while(u8::is_ascii_alphabetic).count();
        (start, caret + length)
    };

    let line = source[..start].rsplit('\n').next().unwrap_or_default();
    let commented_out = line
        .match_indices('%')
        .any(|(index, _)| !is_latex_escaped(line, index));
    if is_latex_escaped(source, start) || commented_out {
        return None;
    }

    Some((start..end, &source[start..caret]))
}

/// Applies a candidate to the live caret location, leaving any existing arguments in place.
pub(crate) fn apply_command_completion(
    source: &str,
    cursor_offset: usize,
    candidate: &CommandSuggestion,
) -> Option<(String, usize)> {
    let (range, prefix) = extract_command_prefix(source, cursor_offset)?;
    if !has_command_prefix(candidate.command, prefix) {
        return None;
    }

    let suffix = &source[range.end..];
    let existing_arguments = suffix.trim_start().starts_with(['{', '[', '_', '^']);
    let opener = &source[range.clone()];
    let existing_environment = opener
        .strip_prefix(r"\begin{")
        .and_then(|name| name.strip_suffix('}'))
        .is_some_and(|name| suffix.contains(&format!(r"\end{{{name}}}")));
    let replacement = if existing_environment {
        // An opening already paired with an ending keeps its original environment.
        if opener != candidate.command {
            return None;
        }
        opener
    } else if existing_arguments {
        if prefix.starts_with(r"\begin{") {
            candidate.command
        } else {
            control_word(candidate.command)?
        }
    } else {
        candidate.insert_latex
    };

    let relative_cursor = find_next_placeholder(replacement, 0).unwrap_or(replacement.len());
    let cursor = range.start + relative_cursor;
    let mut next = source.to_owned();
    next.replace_range(range, replacement);
    Some((next, cursor))
}

fn has_command_prefix(command: &str, prefix: &str) -> bool {
    command
        .get(..prefix.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
}

fn control_word(text: &str) -> Option<&str> {
    let name = text.strip_prefix('\\')?;
    let length = name.bytes().take_while(u8::is_ascii_alphabetic).count();
    (length > 0).then(|| &text[..length + 1])
}

fn catalog_command(template: &'static str) -> Option<&'static str> {
    let command = control_word(template)?;
    if command == r"\begin"
        && template[command.len()..].starts_with('{')
        && let Some(end) = template.find('}')
    {
        return Some(&template[..=end]);
    }
    Some(command)
}

/// Returns up to eight distinct command completions, with editable structural templates first.
pub(crate) fn suggest_latex_commands(prefix: &str) -> Vec<CommandSuggestion> {
    if !prefix.starts_with('\\') || prefix.len() < 2 {
        return Vec::new();
    }

    let catalog = all_symbols().iter().filter_map(|symbol| {
        let template = symbol.template.trim();
        Some(CommandSuggestion {
            command: catalog_command(template)?,
            preview: symbol.display,
            insert_latex: template,
        })
    });
    let mut seen = HashSet::new();
    STRUCTURAL_COMMANDS
        .iter()
        .cloned()
        .chain(catalog)
        .filter(|item| has_command_prefix(item.command, prefix) && seen.insert(item.command))
        .take(8)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_active_backslash_prefix_before_cursor() {
        let src = "\\frac{1}{\\sq";
        assert_eq!(
            extract_command_prefix(src, src.len()),
            Some((9..12, "\\sq"))
        );
        assert_eq!(extract_command_prefix("x + 1", 5), None);
    }

    #[test]
    fn suggests_structural_and_symbol_commands() {
        let fracs = suggest_latex_commands("\\fr");
        assert_eq!(fracs.iter().filter(|s| s.command == "\\frac").count(), 1);

        let alphas = suggest_latex_commands("\\al");
        assert!(alphas.iter().any(|s| s.command == "\\alpha"));
    }

    #[test]
    fn replaces_a_full_partial_command_without_duplicating_existing_arguments()
    -> Result<(), &'static str> {
        let expression = r"α + \sqrtt{x}";
        let caret = r"α + \sq".len();
        let candidate = &suggest_latex_commands(r"\sq")[0];
        let (updated, cursor) = apply_command_completion(expression, caret, candidate)
            .ok_or("missing square root completion")?;
        assert_eq!(updated, r"α + \sqrt{x}");
        assert_eq!(cursor, r"α + \sqrt".len());
        Ok(())
    }

    #[test]
    fn inserts_an_editable_template_and_rejects_a_stale_candidate() -> Result<(), &'static str> {
        let candidate = &suggest_latex_commands(r"\fr")[0];
        let (updated, cursor) =
            apply_command_completion(r"\fr+", 3, candidate).ok_or("missing fraction completion")?;
        assert_eq!(updated, r"\frac{}{}+");
        assert_eq!(cursor, r"\frac{".len());
        assert!(apply_command_completion(r"\th", 3, candidate).is_none());
        Ok(())
    }

    #[test]
    fn recognizes_a_partial_environment_with_an_auto_closed_brace() -> Result<(), &'static str> {
        let incomplete = r"\begin{bm}";
        let caret = r"\begin{bm".len();
        let (range, prefix) =
            extract_command_prefix(incomplete, caret).ok_or("missing environment prefix")?;
        assert_eq!(range, 0..incomplete.len());
        let candidate = &suggest_latex_commands(prefix)[0];
        let (updated, cursor) = apply_command_completion(incomplete, caret, candidate)
            .ok_or("missing matrix completion")?;
        assert_eq!(updated, r"\begin{bmatrix} {} & {} \\ {} & {} \end{bmatrix}");
        assert_eq!(cursor, r"\begin{bmatrix} {".len());
        Ok(())
    }

    #[test]
    fn ignores_comments_escaped_commands_and_open_argument_groups() {
        assert!(extract_command_prefix(r"x % \fr", 7).is_none());
        assert!(extract_command_prefix(r"\\fr", 4).is_none());
        assert!(extract_command_prefix(r"\frac{}", 6).is_none());
        assert!(extract_command_prefix(r"\% \fr", 6).is_some());
    }

    #[test]
    fn tokenizer_covers_entire_input_contiguous() {
        let src = "\\frac{12}{x+y} % note";
        let tokens = tokenize_latex(src);
        assert_eq!(tokens.first().map(|t| t.0.start), Some(0));
        assert_eq!(tokens.last().map(|t| t.0.end), Some(src.len()));
        for pair in tokens.windows(2) {
            assert_eq!(pair[0].0.end, pair[1].0.start);
        }
    }
}
