//! Smart LaTeX editing helpers: placeholder cursor placement, selection wrapping,
//! next-slot jumping, matrix generators, and curated STEM formula presets.

use std::ops::Range;

/// Curated ready-to-use STEM formula preset for quick insertion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct QuickPreset {
    pub(crate) id: &'static str,
    pub(crate) subject: &'static str,
    pub(crate) title: &'static str,
    pub(crate) latex: &'static str,
}

/// Curated Vietnamese Math, Physics, and Chemistry presets.
pub(crate) const QUICK_PRESETS: &[QuickPreset] = &[
    QuickPreset {
        id: "preset_quadratic",
        subject: "Toán",
        title: "Nghiệm bậc hai",
        latex: "x_{1,2} = \\frac{-b \\pm \\sqrt{b^{2} - 4ac}}{2a}",
    },
    QuickPreset {
        id: "preset_viete",
        subject: "Toán",
        title: "Hệ thức Vi-ét",
        latex: "\\begin{cases} x_{1} + x_{2} = -\\frac{b}{a} \\\\ x_{1}x_{2} = \\frac{c}{a} \\end{cases}",
    },
    QuickPreset {
        id: "preset_newton_leibniz",
        subject: "Toán",
        title: "Tích phân xác định",
        latex: "\\int_{a}^{b} f(x)\\,dx = \\left. F(x) \\right|_{a}^{b} = F(b) - F(a)",
    },
    QuickPreset {
        id: "preset_cauchy",
        subject: "Toán",
        title: "BĐT Cauchy-Schwarz",
        latex: "\\left(\\sum_{i=1}^{n} a_{i} b_{i}\\right)^{2} \\le \\left(\\sum_{i=1}^{n} a_{i}^{2}\\right)\\left(\\sum_{i=1}^{n} b_{i}^{2}\\right)",
    },
    QuickPreset {
        id: "preset_cosines",
        subject: "Toán",
        title: "Định lý Cosin",
        latex: "a^{2} = b^{2} + c^{2} - 2bc\\cos\\widehat{A}",
    },
    QuickPreset {
        id: "preset_harmonic",
        subject: "Vật lý",
        title: "Dao động điều hòa",
        latex: "x = A\\cos(\\omega t + \\varphi)",
    },
    QuickPreset {
        id: "preset_ohm",
        subject: "Vật lý",
        title: "Định luật Ôm toàn mạch",
        latex: "I = \\frac{\\varepsilon}{R + r}",
    },
    QuickPreset {
        id: "preset_kinetic",
        subject: "Vật lý",
        title: "Động năng & Thế năng",
        latex: "W = \\frac{1}{2}mv^{2} + mgh",
    },
    QuickPreset {
        id: "preset_ideal_gas",
        subject: "Lý/Hóa",
        title: "Phương trình khí lý tưởng",
        latex: "pV = nRT",
    },
    QuickPreset {
        id: "preset_ester",
        subject: "Hóa học",
        title: "Phản ứng este hóa",
        latex: "\\ce{RCOOH + R'OH <=> RCOOR' + H2O}",
    },
    QuickPreset {
        id: "preset_combustion",
        subject: "Hóa học",
        title: "Đốt cháy Ankan",
        latex: "\\ce{C_{n}H_{2n+2} + \\frac{3n+1}{2}O2 ->[t^\\circ] nCO2 + (n+1)H2O}",
    },
];

/// Inserts a template at the selection and places the caret in the next available slot.
#[must_use]
pub(crate) fn apply_template_to_text(
    current: &str,
    selected_range: Range<usize>,
    template: &str,
) -> (String, usize) {
    let start = clamp_char_boundary(current, selected_range.start);
    let end = clamp_char_boundary(current, selected_range.end).max(start);
    let selected = &current[start..end];
    let (inserted, relative_cursor) = if selected.is_empty() {
        let cursor = empty_slots(template)
            .next()
            .map_or(template.len(), |slot| slot.content.start);
        (template.to_owned(), cursor)
    } else {
        let slots: Vec<_> = empty_slots(template).collect();
        // An optional root index stays empty while the selection fills the radicand.
        let target = slots.iter().position(|slot| slot.required).unwrap_or(0);
        if let Some(slot) = slots.get(target) {
            let mut filled = template.to_owned();
            filled.replace_range(slot.content.clone(), selected);
            let cursor = if let Some(next) = slots.get(target + 1) {
                next.content.start - slot.content.len() + selected.len()
            } else if target > 0 {
                slots[0].content.start
            } else {
                filled.len()
            };
            (filled, cursor)
        } else {
            (template.to_owned(), template.len())
        }
    };

    let (before, after) = (&current[..start], &current[end..]);
    let separator_before = starts_with_letter(&inserted) && ends_with_control_word(before);
    let separator_after = starts_with_letter(after) && ends_with_control_word(&inserted);
    let mut result = String::with_capacity(before.len() + inserted.len() + after.len() + 2);
    result.push_str(before);
    if separator_before {
        result.push(' ');
    }
    result.push_str(&inserted);
    if separator_after {
        result.push(' ');
    }
    result.push_str(after);
    let cursor = start
        + usize::from(separator_before)
        + relative_cursor
        + usize::from(separator_after && relative_cursor == inserted.len());
    (result, cursor)
}

fn starts_with_letter(text: &str) -> bool {
    text.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
}

fn ends_with_control_word(text: &str) -> bool {
    let letters = text
        .bytes()
        .rev()
        .take_while(u8::is_ascii_alphabetic)
        .count();
    let start = text.len() - letters;
    letters > 0
        && text[..start]
            .strip_suffix('\\')
            .is_some_and(|prefix| !is_latex_escaped(text, prefix.len()))
}

/// Wraps `selected_range` with `left` and `right`, placing the cursor inside if empty
/// or right after `right` if text was wrapped.
#[must_use]
pub(crate) fn wrap_selection(
    current: &str,
    selected_range: Range<usize>,
    left: &str,
    right: &str,
) -> (String, usize) {
    let len = current.len();
    let start = clamp_char_boundary(current, selected_range.start.min(len));
    let end = clamp_char_boundary(current, selected_range.end.min(len)).max(start);
    let selected = &current[start..end];

    let mut result = String::with_capacity(current.len() + left.len() + right.len());
    result.push_str(&current[..start]);
    result.push_str(left);
    result.push_str(selected);
    result.push_str(right);
    result.push_str(&current[end..]);

    let cursor = if selected.is_empty() {
        start + left.len()
    } else {
        start + left.len() + selected.len() + right.len()
    };
    (result, cursor)
}

/// Finds the next empty slot, wrapping around while skipping the current slot.
#[must_use]
pub(crate) fn find_next_placeholder(text: &str, cursor_byte: usize) -> Option<usize> {
    let cursor = clamp_char_boundary(text, cursor_byte);
    let mut positions = other_slot_positions(text, cursor).peekable();
    let first = positions.peek().copied();
    positions.find(|&position| position > cursor).or(first)
}

/// Finds the previous empty slot, wrapping around while skipping the current slot.
#[must_use]
pub(crate) fn find_previous_placeholder(text: &str, cursor_byte: usize) -> Option<usize> {
    let cursor = clamp_char_boundary(text, cursor_byte);
    let mut previous = None;
    let mut last = None;
    for position in other_slot_positions(text, cursor) {
        if position < cursor {
            previous = Some(position);
        }
        last = Some(position);
    }
    previous.or(last)
}

fn other_slot_positions(text: &str, cursor: usize) -> impl Iterator<Item = usize> + '_ {
    empty_slots(text)
        .filter(move |slot| cursor < slot.content.start || cursor > slot.content.end)
        .map(|slot| slot.content.start)
}

/// Builds a clean LaTeX matrix or piecewise system template for `env`, `rows`, and `cols`.
#[must_use]
pub(crate) fn build_matrix_template(env: &str, rows: usize, cols: usize) -> String {
    let r_count = rows.clamp(1, 6);
    let c_count = cols.clamp(1, 6);
    let mut body = Vec::with_capacity(r_count);

    for r in 0..r_count {
        if env == "cases" {
            body.push(format!("x_{{{}}} = 0", r + 1));
        } else {
            let mut row_cells = Vec::with_capacity(c_count);
            for c in 0..c_count {
                if r_count == 1 || c_count == 1 {
                    row_cells.push(format!("a_{{{}}}", r + c + 1));
                } else {
                    row_cells.push(format!("a_{{{}{}}}", r + 1, c + 1));
                }
            }
            body.push(row_cells.join(" & "));
        }
    }

    format!("\\begin{{{env}}} {} \\end{{{env}}}", body.join(" \\\\ "))
}

struct EmptySlot {
    content: Range<usize>,
    required: bool,
}

fn empty_slots(text: &str) -> impl Iterator<Item = EmptySlot> + '_ {
    text.char_indices()
        .scan(false, |in_comment, (start, character)| {
            if character == '\n' {
                *in_comment = false;
            } else if character == '%' && !is_latex_escaped(text, start) {
                *in_comment = true;
            }
            if *in_comment {
                return Some(None);
            }

            let slot = match character {
                '{' | '[' if !is_latex_escaped(text, start) => {
                    let content_start = start + 1;
                    let content = &text[content_start..];
                    let remaining = content.trim_start_matches([' ', '\t']);
                    let closing = if character == '{' { '}' } else { ']' };
                    remaining.starts_with(closing).then_some(EmptySlot {
                        content: content_start..text.len() - remaining.len(),
                        required: character == '{',
                    })
                }
                ' ' if start == 0 || text.as_bytes()[start - 1] != b' ' => empty_infix(text, start),
                _ => None,
            };
            Some(slot)
        })
        .flatten()
}

fn empty_infix(text: &str, start: usize) -> Option<EmptySlot> {
    let after = text[start..].trim_start_matches(' ');
    let end = text.len() - after.len();
    if end - start < 2 {
        return None;
    }

    let before = text[..start].trim_end();
    let empty_delimiters = after.starts_with(r"\right")
        && before
            .rsplit_once(r"\left")
            .is_some_and(|(prefix, delimiter)| {
                !is_latex_escaped(before, prefix.len())
                    && matches!(
                        delimiter,
                        "(" | "[" | "|" | r"\{" | r"\langle" | r"\lvert" | r"\lVert"
                    )
            });
    let empty_row = (after.starts_with(r"\\") || after.starts_with(r"\end{"))
        && (before.ends_with(r"\\")
            || before
                .rsplit_once(r"\begin{")
                .is_some_and(|(_, environment)| {
                    environment.strip_suffix('}').is_some_and(|name| {
                        !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphabetic())
                    })
                }));

    (empty_delimiters || empty_row).then_some(EmptySlot {
        content: start + 1..end - 1,
        required: true,
    })
}

pub(crate) fn is_latex_escaped(text: &str, offset: usize) -> bool {
    !text.as_bytes()[..offset]
        .iter()
        .rev()
        .take_while(|&&byte| byte == b'\\')
        .count()
        .is_multiple_of(2)
}

fn clamp_char_boundary(text: &str, mut byte_idx: usize) -> usize {
    byte_idx = byte_idx.min(text.len());
    while byte_idx > 0 && !text.is_char_boundary(byte_idx) {
        byte_idx -= 1;
    }
    byte_idx
}

#[cfg(test)]
mod tests {
    use openmath_domain::LatexSource;

    use super::*;

    #[test]
    fn inserts_template_and_places_cursor_inside_first_slot() {
        let (text, cursor) = apply_template_to_text("y = ", 4..4, "\\frac{}{}");
        assert_eq!(text, "y = \\frac{}{}");
        assert_eq!(cursor, "y = \\frac{".len());
    }

    #[test]
    fn wraps_selected_text_into_first_slot_and_jumps_to_second() {
        let (text, cursor) = apply_template_to_text("x + 1", 0..5, "\\frac{}{}");
        assert_eq!(text, "\\frac{x + 1}{}");
        assert_eq!(cursor, "\\frac{x + 1}{".len());
    }

    #[test]
    fn wraps_selection_with_delimiters() {
        let (wrapped, cursor) = wrap_selection("a + b", 0..5, "\\left( ", " \\right)");
        assert_eq!(wrapped, "\\left( a + b \\right)");
        assert_eq!(cursor, wrapped.len());

        let (empty, empty_cursor) = wrap_selection("", 0..0, "\\left( ", " \\right)");
        assert_eq!(empty, "\\left(  \\right)");
        assert_eq!(empty_cursor, "\\left( ".len());
    }

    #[test]
    fn finds_next_placeholder_with_wrap_around() {
        let expr = "\\frac{}{}";
        let first = find_next_placeholder(expr, 0);
        assert_eq!(first, Some("\\frac{".len()));

        let second = find_next_placeholder(expr, "\\frac{".len());
        assert_eq!(second, Some("\\frac{}{".len()));

        let wrapped = find_next_placeholder(expr, expr.len());
        assert_eq!(wrapped, Some("\\frac{".len()));
    }

    #[test]
    fn navigates_nested_slots_without_visiting_comments_or_escaped_delimiters()
    -> Result<(), &'static str> {
        let source = r"\{ } \frac{\sqrt[ ]{}}{} % \cancel{}";
        let index = source.find("[ ").ok_or("missing optional index")? + 1;
        let radicand = source.find("]{").ok_or("missing radicand")? + 2;
        let denominator = source.find("}{").ok_or("missing denominator")? + 2;
        assert_eq!(find_next_placeholder(source, 0), Some(index));
        assert_eq!(find_next_placeholder(source, index + 1), Some(radicand));
        assert_eq!(find_next_placeholder(source, denominator), Some(index));
        assert_eq!(find_previous_placeholder(source, index), Some(denominator));
        assert_eq!(
            find_previous_placeholder(source, denominator),
            Some(radicand)
        );
        Ok(())
    }

    #[test]
    fn navigates_empty_wrapped_expressions_and_table_rows() {
        let wrapped = r"\left(  \right)";
        let inside = r"\left( ".len();
        assert_eq!(find_next_placeholder(wrapped, 0), Some(inside));
        assert_eq!(find_next_placeholder(wrapped, inside), None);

        let cases = r"\begin{cases}  \\  \end{cases}";
        let row_one = r"\begin{cases} ".len();
        let row_two = r"\begin{cases}  \\ ".len();
        assert_eq!(find_next_placeholder(cases, row_one), Some(row_two));
        assert_eq!(find_previous_placeholder(cases, row_two), Some(row_one));
        assert_eq!(find_next_placeholder("a  +  b", 0), None);
    }

    #[test]
    fn fills_radical_radicand_with_selection_and_moves_to_optional_index() {
        let (text, cursor) = apply_template_to_text("α + x", 0..2, r"\sqrt[]{}");
        assert_eq!(text, r"\sqrt[]{α} + x");
        assert_eq!(cursor, r"\sqrt[".len());
    }

    #[test]
    fn separates_control_words_from_adjacent_inserted_or_existing_letters() {
        let (text, cursor) = apply_template_to_text("x", 0..0, r"\alpha");
        assert_eq!(text, r"\alpha x");
        assert_eq!(cursor, r"\alpha ".len());

        let old = r"\alpha";
        let (text, cursor) = apply_template_to_text(old, old.len()..old.len(), "A^{T}");
        assert_eq!(text, r"\alpha A^{T}");
        assert_eq!(cursor, text.len());

        assert_eq!(apply_template_to_text(r"\\word", 6..6, "x").0, r"\\wordx");
    }

    #[test]
    fn builds_valid_matrix_and_cases_templates() {
        let m23 = build_matrix_template("pmatrix", 2, 3);
        assert!(m23.contains("\\begin{pmatrix}"));
        assert!(m23.contains("a_{11} & a_{12} & a_{13}"));
        assert!(LatexSource::parse(&m23).is_ok());

        let cases = build_matrix_template("cases", 3, 1);
        assert!(cases.contains("\\begin{cases}"));
        assert!(LatexSource::parse(&cases).is_ok());
    }

    #[test]
    fn all_quick_presets_are_valid_latex() {
        for preset in QUICK_PRESETS {
            assert!(
                LatexSource::parse(preset.latex).is_ok(),
                "invalid preset {}",
                preset.id
            );
        }
    }
}
