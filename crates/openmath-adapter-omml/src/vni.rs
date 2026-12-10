//! Legacy VNI-Windows Vietnamese encoding converter to standard Unicode NFC.
//!
//! Converts legacy VNI strings pasted from older Vietnamese documents inside
//! `\text{...}`, `\textrm{...}`, `\textbf{...}`, and `\textit{...}` without
//! altering surrounding LaTeX math commands.

/// Converts a legacy VNI-encoded Vietnamese string to standard Unicode NFC.
#[must_use]
pub fn vni_to_unicode(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut idx = 0usize;

    while idx < chars.len() {
        let ch = chars[idx];
        let next = chars.get(idx + 1).copied();
        let next2 = chars.get(idx + 2).copied();

        if ch == 'ñ' {
            out.push('đ');
            idx += 1;
            continue;
        }
        if ch == 'Ñ' {
            out.push('Đ');
            idx += 1;
            continue;
        }
        if matches!(ch, 'ö' | 'Ö' | 'ô' | 'Ô') {
            let base_v = match ch {
                'ö' => 'ư',
                'Ö' => 'Ư',
                'ô' => 'ơ',
                _ => 'Ơ',
            };
            if let Some(tone_mapped) = next.and_then(|t| apply_vni_tone(base_v, t)) {
                out.push(tone_mapped);
                idx += 2;
            } else {
                out.push(base_v);
                idx += 1;
            }
            continue;
        }

        if let Some((converted, consumed)) = convert_vni_vowel_cluster(ch, next, next2) {
            out.push(converted);
            idx += consumed;
            continue;
        }

        if let Some(tone_mapped) = next.and_then(|t| apply_vni_tone(ch, t)) {
            out.push(tone_mapped);
            idx += 2;
            continue;
        }

        out.push(ch);
        idx += 1;
    }

    out
}

/// Normalizes legacy VNI Vietnamese text inside `\text{...}`, `\textrm{...}`,
/// `\textbf{...}`, and `\textit{...}` spans of a LaTeX formula.
#[must_use]
pub fn normalize_vni_in_latex(latex: &str) -> String {
    let mut out = String::with_capacity(latex.len());
    let mut rest = latex;
    let prefixes = ["\\text{", "\\textrm{", "\\textbf{", "\\textit{"];

    while !rest.is_empty() {
        let next_match = prefixes
            .iter()
            .filter_map(|p| rest.find(p).map(|pos| (pos, *p)))
            .min_by_key(|(pos, _)| *pos);

        let Some((pos, prefix)) = next_match else {
            out.push_str(rest);
            break;
        };

        out.push_str(&rest[..pos]);
        out.push_str(prefix);
        let after_open = &rest[pos + prefix.len()..];

        if let Some(close_rel) = find_matching_brace(after_open) {
            let inner = &after_open[..close_rel];
            out.push_str(&vni_to_unicode(inner));
            out.push('}');
            rest = &after_open[close_rel + 1..];
        } else {
            out.push_str(after_open);
            break;
        }
    }

    out
}

fn find_matching_brace(slice: &str) -> Option<usize> {
    let mut depth = 1usize;
    for (byte_idx, ch) in slice.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(byte_idx);
                }
            }
            _ => {}
        }
    }
    None
}

fn convert_vni_vowel_cluster(
    base: char,
    m1: Option<char>,
    m2: Option<char>,
) -> Option<(char, usize)> {
    let mod1 = m1?;
    if let Some((single, consumed)) = double_char_vni(base, mod1) {
        return Some((single, consumed));
    }

    let mod_vowel = match (base, mod1) {
        ('a', 'â') => Some('â'),
        ('A', 'Â') => Some('Â'),
        ('a', 'ê') => Some('ă'),
        ('A', 'Ê') => Some('Ă'),
        ('e', 'â') => Some('ê'),
        ('E', 'Â') => Some('Ê'),
        ('o', 'â') => Some('ô'),
        ('O', 'Â') => Some('Ô'),
        ('o', 'ô') => Some('ơ'),
        ('O', 'Ô') => Some('Ơ'),
        ('u' | 'ö', 'ô') => Some('ư'),
        ('U' | 'Ö', 'Ô') => Some('Ư'),
        _ => None,
    }?;

    if let Some(tone) = m2
        && let Some(toned) = apply_vni_tone(mod_vowel, tone)
    {
        return Some((toned, 3));
    }
    Some((mod_vowel, 2))
}

const fn double_char_vni(base: char, marker: char) -> Option<(char, usize)> {
    let mapped = match (base, marker) {
        ('a', 'á') => 'ấ',
        ('a', 'à') => 'ầ',
        ('a', 'å') => 'ẩ',
        ('a', 'ã') => 'ẫ',
        ('a', 'ä') => 'ậ',
        ('A', 'Á') => 'Ấ',
        ('A', 'À') => 'Ầ',
        ('A', 'Å') => 'Ẩ',
        ('A', 'Ã') => 'Ẫ',
        ('A', 'Ä') => 'Ậ',
        ('a', 'é') => 'ắ',
        ('a', 'è') => 'ằ',
        ('a', 'ë') => 'ẳ',
        ('a', 'ê') => 'ă',
        ('e', 'á') => 'ế',
        ('e', 'à') => 'ề',
        ('e', 'å') => 'ể',
        ('e', 'ã') => 'ễ',
        ('e', 'ä') => 'ệ',
        ('o', 'á') => 'ố',
        ('o', 'à') => 'ồ',
        ('o', 'å') => 'ổ',
        ('o', 'ã') => 'ỗ',
        ('o', 'ä') => 'ộ',
        _ => return None,
    };
    Some((mapped, 2))
}

const fn apply_vni_tone(vowel: char, tone: char) -> Option<char> {
    let idx = match tone {
        'ù' | 'Ù' => 0,
        'ø' | 'Ø' => 1,
        'û' | 'Û' => 2,
        'õ' | 'Õ' => 3,
        'ï' | 'Ï' => 4,
        _ => return None,
    };
    let table: Option<[char; 5]> = match vowel {
        'a' => Some(['á', 'à', 'ả', 'ã', 'ạ']),
        'A' => Some(['Á', 'À', 'Ả', 'Ã', 'Ạ']),
        'ă' => Some(['ắ', 'ằ', 'ẳ', 'ẵ', 'ặ']),
        'Ă' => Some(['Ắ', 'Ằ', 'Ẳ', 'Ẵ', 'Ặ']),
        'â' => Some(['ấ', 'ầ', 'ẩ', 'ẫ', 'ậ']),
        'Â' => Some(['Ấ', 'Ầ', 'Ẩ', 'Ẫ', 'Ậ']),
        'e' => Some(['é', 'è', 'ẻ', 'ẽ', 'ẹ']),
        'E' => Some(['É', 'È', 'Ẻ', 'Ẽ', 'Ẹ']),
        'ê' => Some(['ế', 'ề', 'ể', 'ễ', 'ệ']),
        'Ê' => Some(['Ế', 'Ề', 'Ể', 'Ễ', 'Ệ']),
        'i' => Some(['í', 'ì', 'ỉ', 'ĩ', 'ị']),
        'I' => Some(['Í', 'Ì', 'Ỉ', 'Ĩ', 'Ị']),
        'o' => Some(['ó', 'ò', 'ỏ', 'õ', 'ọ']),
        'O' => Some(['Ó', 'Ò', 'Ỏ', 'Õ', 'Ọ']),
        'ô' => Some(['ố', 'ồ', 'ổ', 'ỗ', 'ộ']),
        'Ô' => Some(['Ố', 'Ồ', 'Ổ', 'Ỗ', 'Ộ']),
        'ơ' => Some(['ớ', 'ờ', 'ở', 'ỡ', 'ợ']),
        'Ơ' => Some(['Ớ', 'Ờ', 'Ở', 'Ỡ', 'Ợ']),
        'u' => Some(['ú', 'ù', 'ủ', 'ũ', 'ụ']),
        'U' => Some(['Ú', 'Ù', 'Ủ', 'Ũ', 'Ụ']),
        'ư' => Some(['ứ', 'ừ', 'ử', 'ữ', 'ự']),
        'Ư' => Some(['Ứ', 'Ừ', 'Ử', 'Ữ', 'Ự']),
        'y' => Some(['ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ']),
        'Y' => Some(['Ý', 'Ỳ', 'Ỷ', 'Ỹ', 'Ỵ']),
        _ => None,
    };
    match table {
        Some(variants) => Some(variants[idx]),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_legacy_vni_words_to_unicode() {
        assert_eq!(vni_to_unicode("Toaùn hoïc"), "Toán học");
        assert_eq!(vni_to_unicode("Phöông trình"), "Phương trình");
        assert_eq!(vni_to_unicode("Ñaïi soá"), "Đại số");
        assert_eq!(vni_to_unicode("Tieáng Vieät"), "Tiếng Việt");
    }

    #[test]
    fn normalizes_only_text_spans_inside_latex() {
        let input = "\\frac{a}{b} \\text{Toaùn hoïc} + \\textbf{Ñaïi soá}";
        let converted = normalize_vni_in_latex(input);
        assert_eq!(converted, "\\frac{a}{b} \\text{Toán học} + \\textbf{Đại số}");
    }
}
