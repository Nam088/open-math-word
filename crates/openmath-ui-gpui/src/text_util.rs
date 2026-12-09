//! UTF-8 safe text formatting helpers for UI labels and snippet titles.

const DEFAULT_SNIPPET_TITLE: &str = "Mẫu công thức";

/// Truncates `text` to at most `max_chars` Unicode scalar values, appending `"..."` if truncated.
///
/// Always splits on Unicode scalar boundaries so multi-byte Vietnamese and math characters never panic.
pub(crate) fn truncate_chars(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    let mut chars = trimmed.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{prefix}...")
    } else {
        prefix
    }
}

/// Derives a concise snippet title when the user saves without entering a custom name.
pub(crate) fn auto_snippet_title(raw_latex: &str) -> String {
    let single_line: String = raw_latex.split_whitespace().collect::<Vec<_>>().join(" ");
    if single_line.is_empty() {
        DEFAULT_SNIPPET_TITLE.to_string()
    } else {
        truncate_chars(&single_line, 28)
    }
}

#[cfg(test)]
mod tests {
    use super::{auto_snippet_title, truncate_chars};

    #[test]
    fn truncates_vietnamese_multibyte_text_without_panicking() {
        let vietnamese = "\\text{Phương trình bậc hai có nghiệm kép tiếng Việt}";
        let short = truncate_chars(vietnamese, 20);
        assert!(short.ends_with("..."));
        assert_eq!(short.chars().count(), 23);
    }

    #[test]
    fn keeps_short_text_unchanged() {
        assert_eq!(truncate_chars("  x^2 + y^2  ", 32), "x^2 + y^2");
        assert_eq!(truncate_chars("α + β", 5), "α + β");
    }

    #[test]
    fn builds_auto_snippet_title_from_latex_or_fallback() {
        assert_eq!(auto_snippet_title("   "), "Mẫu công thức");
        assert_eq!(
            auto_snippet_title("  a^2 +\n  b^2 = c^2 "),
            "a^2 + b^2 = c^2"
        );
    }
}
