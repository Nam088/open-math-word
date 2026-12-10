//! Paragraph-level `$...$` / `$$...$$` LaTeX <-> native Word OMML scanner and converter
//! for OOXML `word/document.xml`.

use openmath_domain::InsertMode;
use quick_xml::Reader;
use quick_xml::events::Event;

use crate::docx_converter::{ConvertedItemStatus, DocxConvertOptions};
use crate::omml_writer::serialize_omath_fragment;
use crate::parser::parse_latex_ast;
use crate::reverse_codec::omml_or_mathml_to_latex;
use crate::vni::normalize_vni_in_latex;

const DEFAULT_OMML_FONT_SIZE_PT: f64 = 12.0;

/// A `$...$` or `$$...$$` LaTeX candidate found during XML paragraph scanning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedLatexItem {
    pub paragraph_num: usize,
    pub xml_offset: usize,
    pub mode: InsertMode,
    pub raw_delimited: String,
    pub inner_latex: String,
    pub location_hint: String,
}

/// Outcome item from converting either `$...$`/`$$...$$` or OMML in `word/document.xml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParagraphConvertItem {
    pub sort_offset: usize,
    pub location_hint: String,
    pub status: ConvertedItemStatus,
}

/// Result of batch paragraph conversion (replacements + per-item reports).
#[derive(Debug, Clone, Default)]
pub struct ParagraphConvertOutput {
    pub replacements: Vec<(usize, usize, String)>,
    pub items: Vec<ParagraphConvertItem>,
    pub converted_count: usize,
    pub review_count: usize,
}

/// A contiguous `<w:r><w:t>` piece inside a paragraph text segment.
#[derive(Debug, Clone)]
struct TextRunPiece {
    /// Byte span in `document.xml` to replace if this piece is touched.
    xml_span: (usize, usize),
    /// `<w:rPr>...</w:rPr>` XML inside the enclosing `<w:r>`, if present.
    rpr_xml: Option<String>,
    /// Decoded UTF-8 text of the `<w:t>` element(s) in this piece.
    text: String,
    /// Byte range `[seg_start, seg_end)` inside the enclosing [`TextSegment::full_text`].
    seg_span: (usize, usize),
    /// True if `<w:r>` contains only `<w:rPr>` and `<w:t>`(s) (no `<w:br/>`, `<w:tab/>`, etc.).
    is_simple_run: bool,
    /// True if `<w:r>` has non-text siblings before `<w:t>` (so `xml_span.0` starts inside `<w:r>`).
    has_before_t_sibling: bool,
    /// True if `<w:r>` has non-text siblings after `<w:t>` (so `xml_span.1` ends inside `<w:r>`).
    has_after_t_sibling: bool,
}

/// A contiguous sequence of text runs inside a single `<w:p>` (not interrupted by breaks, tabs,
/// drawings, objects, bookmarks, hyperlinks, or existing OMML).
#[derive(Debug, Clone)]
struct TextSegment {
    paragraph_num: usize,
    pieces: Vec<TextRunPiece>,
    full_text: String,
}

/// A matched `$...$` or `$$...$$` span inside a [`TextSegment`].
#[derive(Debug, Clone)]
struct DetectedDollarSpan {
    seg_start: usize,
    seg_end: usize,
    mode: InsertMode,
    inner_latex: String,
}

/// A successfully converted formula ready to be spliced into XML.
#[derive(Debug, Clone)]
struct ConvertedFormula {
    seg_start: usize,
    seg_end: usize,
    omath_xml: String,
}

/// An existing native `<m:oMath>` or `<m:oMathPara>` element located in `word/document.xml`.
#[derive(Debug, Clone)]
struct LocatedOmmlElement {
    paragraph_num: usize,
    xml_span: (usize, usize),
    is_display: bool,
    in_run: bool,
    child_omath_spans: Vec<(usize, usize)>,
}

/// Scans `word/document.xml` for `$...$` and `$$...$$` LaTeX expressions across `<w:p>` runs.
pub fn scan_latex_paragraphs(xml: &str) -> Result<Vec<ScannedLatexItem>, String> {
    let segments = extract_text_segments(xml)?;
    let mut items = Vec::new();
    let mut seq = 0usize;

    for seg in segments {
        let spans = detect_dollar_spans(&seg.full_text);
        for span in spans {
            seq += 1;
            let xml_offset = xml_offset_for_seg_pos(&seg.pieces, span.seg_start);
            let raw_delimited = seg.full_text[span.seg_start..span.seg_end].to_string();
            let kind_label = match span.mode {
                InsertMode::Inline => "LaTeX",
                InsertMode::Display => "Display LaTeX",
            };
            items.push(ScannedLatexItem {
                paragraph_num: seg.paragraph_num,
                xml_offset,
                mode: span.mode,
                raw_delimited,
                inner_latex: span.inner_latex,
                location_hint: format!("Paragraph {}, {kind_label} {seq}", seg.paragraph_num),
            });
        }
    }

    Ok(items)
}

/// Converts `$...$` and `$$...$$` LaTeX spans in `word/document.xml` into native Word OMML.
pub fn convert_latex_paragraphs(
    xml: &str,
    options: &DocxConvertOptions,
) -> Result<ParagraphConvertOutput, String> {
    let segments = extract_text_segments(xml)?;
    let mut out = ParagraphConvertOutput::default();
    let mut seq = 0usize;

    for seg in segments {
        let spans = detect_dollar_spans(&seg.full_text);
        if spans.is_empty() {
            continue;
        }

        let mut converted_in_seg: Vec<ConvertedFormula> = Vec::new();
        for span in spans {
            seq += 1;
            let sort_offset = xml_offset_for_seg_pos(&seg.pieces, span.seg_start);
            let kind_label = match span.mode {
                InsertMode::Inline => "LaTeX",
                InsertMode::Display => "Display LaTeX",
            };
            let location_hint = format!("Paragraph {}, {kind_label} {seq}", seg.paragraph_num);

            let latex_input = if options.convert_vni {
                normalize_vni_in_latex(&span.inner_latex)
            } else {
                span.inner_latex.clone()
            };

            match parse_and_serialize_latex(&latex_input, span.mode) {
                Ok(omath_xml) => {
                    converted_in_seg.push(ConvertedFormula {
                        seg_start: span.seg_start,
                        seg_end: span.seg_end,
                        omath_xml,
                    });
                    out.converted_count += 1;
                    out.items.push(ParagraphConvertItem {
                        sort_offset,
                        location_hint,
                        status: ConvertedItemStatus::Converted { latex: latex_input },
                    });
                }
                Err(reason) => {
                    out.review_count += 1;
                    out.items.push(ParagraphConvertItem {
                        sort_offset,
                        location_hint,
                        status: ConvertedItemStatus::NeedsReview { reason },
                    });
                }
            }
        }

        if !converted_in_seg.is_empty() {
            let seg_replacements =
                build_segment_replacements(xml, &seg.pieces, &converted_in_seg, options.keep_originals)?;
            out.replacements.extend(seg_replacements);
        }
    }

    Ok(out)
}

/// Counts existing native OMML equations (`<m:oMathPara>` and standalone `<m:oMath>`) in `word/document.xml`.
pub fn count_omml_equations(xml: &str) -> Result<usize, String> {
    Ok(locate_omml_elements(xml)?.len())
}

/// Converts existing native Word OMML (`<m:oMath>` / `<m:oMathPara>`) into `$...$` / `$$...$$` text runs.
pub fn convert_omml_paragraphs(
    xml: &str,
    options: &DocxConvertOptions,
) -> Result<ParagraphConvertOutput, String> {
    let elements = locate_omml_elements(xml)?;
    let mut out = ParagraphConvertOutput::default();

    for (idx, elem) in elements.iter().enumerate() {
        let location_hint = format!("Paragraph {}, OMML {}", elem.paragraph_num, idx + 1);
        let sort_offset = elem.xml_span.0;

        match convert_omml_element_to_runs(xml, elem) {
            Ok((latex_summary, runs_xml)) => {
                let replacement = if options.keep_originals {
                    let orig = xml
                        .get(elem.xml_span.0..elem.xml_span.1)
                        .ok_or_else(|| "invalid UTF-8 boundary in OMML slice".to_string())?;
                    if elem.in_run {
                        format!("{orig}</w:r>{runs_xml}<w:r>")
                    } else {
                        format!("{orig}{runs_xml}")
                    }
                } else if elem.in_run {
                    format!("</w:r>{runs_xml}<w:r>")
                } else {
                    runs_xml
                };

                out.replacements
                    .push((elem.xml_span.0, elem.xml_span.1, replacement));
                out.converted_count += 1;
                out.items.push(ParagraphConvertItem {
                    sort_offset,
                    location_hint,
                    status: ConvertedItemStatus::Converted {
                        latex: latex_summary,
                    },
                });
            }
            Err(reason) => {
                out.review_count += 1;
                out.items.push(ParagraphConvertItem {
                    sort_offset,
                    location_hint,
                    status: ConvertedItemStatus::NeedsReview { reason },
                });
            }
        }
    }

    Ok(out)
}

fn convert_omml_element_to_runs(
    xml: &str,
    elem: &LocatedOmmlElement,
) -> Result<(String, String), String> {
    if elem.is_display {
        let sub_spans: Vec<(usize, usize)> = if elem.child_omath_spans.is_empty() {
            vec![elem.xml_span]
        } else {
            elem.child_omath_spans.clone()
        };

        let mut latex_parts = Vec::with_capacity(sub_spans.len());
        let mut runs_xml = String::new();
        for (idx, (start, end)) in sub_spans.iter().enumerate() {
            let slice = xml
                .get(*start..*end)
                .ok_or_else(|| "invalid UTF-8 boundary in <m:oMath> slice".to_string())?;
            let raw_latex = omml_or_mathml_to_latex(slice).map_err(|e| e.to_string())?;
            let clean = raw_latex.trim();
            if clean.is_empty() {
                return Err("Empty LaTeX produced from OMML".to_string());
            }
            if idx > 0 {
                runs_xml.push_str("<w:r><w:t xml:space=\"preserve\"> </w:t></w:r>");
            }
            let delimited = format!("$${clean}$$");
            runs_xml.push_str(&build_word_run(None, &delimited));
            latex_parts.push(clean.to_string());
        }
        Ok((latex_parts.join(" \\\\ "), runs_xml))
    } else {
        let slice = xml
            .get(elem.xml_span.0..elem.xml_span.1)
            .ok_or_else(|| "invalid UTF-8 boundary in <m:oMath> slice".to_string())?;
        let raw_latex = omml_or_mathml_to_latex(slice).map_err(|e| e.to_string())?;
        let clean = raw_latex.trim();
        if clean.is_empty() {
            return Err("Empty LaTeX produced from OMML".to_string());
        }
        let delimited = format!("${clean}$");
        let runs_xml = build_word_run(None, &delimited);
        Ok((clean.to_string(), runs_xml))
    }
}

fn parse_and_serialize_latex(latex: &str, mode: InsertMode) -> Result<String, String> {
    let trimmed = latex.trim();
    if trimmed.is_empty() {
        return Err("Empty LaTeX expression".to_string());
    }
    let ast = parse_latex_ast(trimmed).map_err(|e| e.to_string())?;
    serialize_omath_fragment(&ast, mode, DEFAULT_OMML_FONT_SIZE_PT).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// Dollar-LaTeX Lexical Scanner (with Currency & Escaped `\$` Guards)
// ---------------------------------------------------------------------------

fn detect_dollar_spans(text: &str) -> Vec<DetectedDollarSpan> {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut spans = Vec::new();
    let mut i = 0usize;

    while i < len {
        if bytes[i] != b'$' {
            i += 1;
            continue;
        }
        if is_escaped_at(bytes, i) {
            i += 1;
            continue;
        }

        // Display math: `$$...$$`
        if i + 1 < len && bytes[i + 1] == b'$' {
            if let Some(close_pos) = find_closing_double_dollar(bytes, i + 2) {
                let inner = &text[i + 2..close_pos];
                if !inner.trim().is_empty() {
                    spans.push(DetectedDollarSpan {
                        seg_start: i,
                        seg_end: close_pos + 2,
                        mode: InsertMode::Display,
                        inner_latex: inner.to_string(),
                    });
                }
                i = close_pos + 2;
                continue;
            }
            // Unclosed `$$`: skip past both `$` so we don't misinterpret the second `$` as inline.
            i += 2;
            continue;
        }

        // Inline math: `$...$`
        let Some(after_open) = text[i + 1..].chars().next() else {
            break;
        };
        if after_open.is_whitespace() {
            i += 1;
            continue;
        }
        if looks_like_currency_amount(text, i) {
            i += 1;
            continue;
        }

        if let Some(close_pos) = find_closing_single_dollar(text, i + 1) {
            let inner = &text[i + 1..close_pos];
            if !inner.trim().is_empty() {
                spans.push(DetectedDollarSpan {
                    seg_start: i,
                    seg_end: close_pos + 1,
                    mode: InsertMode::Inline,
                    inner_latex: inner.to_string(),
                });
            }
            i = close_pos + 1;
            continue;
        }

        i += 1;
    }

    spans
}

/// Returns true if byte `pos` is preceded by an odd number of ASCII backslashes `\`.
fn is_escaped_at(bytes: &[u8], pos: usize) -> bool {
    let mut slash_count = 0usize;
    let mut k = pos;
    while k > 0 && bytes[k - 1] == b'\\' {
        slash_count += 1;
        k -= 1;
    }
    slash_count % 2 == 1
}

/// Guards currency literals such as `$50`, `$12.50`, `$100`, `$1,200.00` followed by prose
/// rather than math operators or an immediate closing `$`.
fn looks_like_currency_amount(text: &str, dollar_pos: usize) -> bool {
    let after = &text[dollar_pos + 1..];
    let bytes = after.as_bytes();
    let Some(&first) = bytes.first() else {
        return false;
    };
    if !first.is_ascii_digit() {
        return false;
    }

    let mut pos = 1usize;
    while pos < bytes.len() {
        let b = bytes[pos];
        if b.is_ascii_digit() || b == b',' || b == b'.' {
            pos += 1;
        } else {
            break;
        }
    }

    // Check what immediately follows the numeric token.
    let rest = &after[pos..];
    let Some(next_ch) = rest.chars().next() else {
        // `$50` at end of text.
        return true;
    };

    // If `$50$` or `$2x$` or `$1+2$` or `$10^2$`, do NOT treat as currency.
    if next_ch == '$'
        || next_ch.is_alphabetic()
        || matches!(
            next_ch,
            '+' | '-' | '*' | '/' | '=' | '<' | '>' | '^' | '_' | '\\' | '(' | '[' | '|' | '{'
        )
    {
        return false;
    }

    // If followed by whitespace or prose punctuation (`,`, `.`, `;`, `:`, `)`, `]`, `!`, `?`),
    // inspect the next non-whitespace token: if it's a math operator (like `$1 + 2 = 3$`), allow math;
    // if it's prose words (`$50 and $100`, `$12.50 per item`) or EOF, treat as currency.
    if next_ch.is_whitespace() || matches!(next_ch, ',' | ';' | ':' | ')' | ']' | '!' | '?') {
        let trimmed_rest = rest.trim_start();
        let Some(next_token_ch) = trimmed_rest.chars().next() else {
            return true;
        };
        if matches!(next_token_ch, '+' | '-' | '*' | '/' | '=' | '<' | '>') {
            return false;
        }
        return true;
    }

    false
}

fn find_closing_double_dollar(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    while i + 1 < bytes.len() {
        if bytes[i] == b'$' && bytes[i + 1] == b'$' && !is_escaped_at(bytes, i) {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Scans for the next unescaped `$` after `start`.
/// Stops at the first unescaped `$` so an unclosed `$` (like `$50`) never swallows a later `$x$`.
fn find_closing_single_dollar(text: &str, start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut i = start;
    while i < bytes.len() {
        if bytes[i] == b'$' && !is_escaped_at(bytes, i) {
            // Reject `$$` as an inline closer.
            if i + 1 < bytes.len() && bytes[i + 1] == b'$' {
                return None;
            }
            // Closing `$` must not be preceded by whitespace.
            let prev_ch = text[..i].chars().next_back()?;
            if prev_ch.is_whitespace() {
                return None;
            }
            // Closing `$` must not be immediately followed by an ASCII digit (guards `$50-$100`).
            if let Some(next_ch) = text[i + 1..].chars().next()
                && next_ch.is_ascii_digit()
            {
                return None;
            }
            return Some(i);
        }
        i += 1;
    }
    None
}

// ---------------------------------------------------------------------------
// XML Paragraph / Text-Segment Extraction & Surgical Run Reconstruction
// ---------------------------------------------------------------------------

struct CollectedT {
    t_span: (usize, usize),
    text: String,
    had_before_sibling: bool,
}

struct ActiveRun {
    run_start: usize,
    rpr_span: Option<(usize, usize)>,
    in_rpr_depth: usize,
    rpr_start: usize,
    has_before_t_sibling: bool,
    has_after_t_sibling: bool,
    in_t: bool,
    t_start: usize,
    current_t_text: String,
    collected_ts: Vec<CollectedT>,
}

impl ActiveRun {
    const fn new(run_start: usize) -> Self {
        Self {
            run_start,
            rpr_span: None,
            in_rpr_depth: 0,
            rpr_start: 0,
            has_before_t_sibling: false,
            has_after_t_sibling: false,
            in_t: false,
            t_start: 0,
            current_t_text: String::new(),
            collected_ts: Vec::new(),
        }
    }
}

struct ParagraphState {
    paragraph_num: usize,
    active_run: Option<ActiveRun>,
    current_pieces: Vec<TextRunPiece>,
    current_text: String,
    segments: Vec<TextSegment>,
    skip_depth: usize,
}

impl ParagraphState {
    const fn new(paragraph_num: usize) -> Self {
        Self {
            paragraph_num,
            active_run: None,
            current_pieces: Vec::new(),
            current_text: String::new(),
            segments: Vec::new(),
            skip_depth: 0,
        }
    }

    fn flush_segment(&mut self) {
        if self.current_pieces.is_empty() {
            self.current_text.clear();
            return;
        }
        let pieces = std::mem::take(&mut self.current_pieces);
        let full_text = std::mem::take(&mut self.current_text);
        self.segments.push(TextSegment {
            paragraph_num: self.paragraph_num,
            pieces,
            full_text,
        });
    }

    fn push_piece(
        &mut self,
        xml_span: (usize, usize),
        rpr_xml: Option<String>,
        text: String,
        is_simple_run: bool,
        has_before_t_sibling: bool,
        has_after_t_sibling: bool,
    ) {
        let seg_start = self.current_text.len();
        self.current_text.push_str(&text);
        let seg_end = self.current_text.len();
        self.current_pieces.push(TextRunPiece {
            xml_span,
            rpr_xml,
            text,
            seg_span: (seg_start, seg_end),
            is_simple_run,
            has_before_t_sibling,
            has_after_t_sibling,
        });
    }
}

fn extract_text_segments(xml: &str) -> Result<Vec<TextSegment>, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut paragraph_counter = 0usize;
    let mut p_stack: Vec<ParagraphState> = Vec::new();
    let mut completed_segments: Vec<TextSegment> = Vec::new();

    loop {
        let event_start = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
        let event = reader
            .read_event()
            .map_err(|e| format!("failed to parse word/document.xml: {e}"))?;
        let event_end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);

        match event {
            Event::Start(e) => {
                handle_start_tag(
                    xml,
                    e.name().as_ref(),
                    event_start,
                    &mut paragraph_counter,
                    &mut p_stack,
                );
            }
            Event::Empty(e) => {
                handle_empty_tag(
                    xml,
                    e.name().as_ref(),
                    (event_start, event_end),
                    &mut paragraph_counter,
                    &mut p_stack,
                );
            }
            Event::Text(ev) => {
                if let Some(p) = p_stack.last_mut()
                    && p.skip_depth == 0
                    && let Some(run) = p.active_run.as_mut()
                    && run.in_t
                {
                    let decoded = ev
                        .unescape()
                        .map_err(|err| format!("failed to decode XML text: {err}"))?;
                    run.current_t_text.push_str(&decoded);
                }
            }
            Event::End(e) => {
                handle_end_tag(
                    xml,
                    e.name().as_ref(),
                    event_end,
                    &mut p_stack,
                    &mut completed_segments,
                );
            }
            Event::Eof => break,
            _ => {}
        }
    }

    Ok(completed_segments)
}

fn handle_start_tag(
    xml: &str,
    raw: &[u8],
    event_start: usize,
    paragraph_counter: &mut usize,
    p_stack: &mut Vec<ParagraphState>,
) {
    if local_name_eq(raw, b"p") && is_word_tag(raw) {
        *paragraph_counter += 1;
        p_stack.push(ParagraphState::new(*paragraph_counter));
        return;
    }

    let Some(p) = p_stack.last_mut() else {
        return;
    };
    if p.skip_depth > 0 {
        p.skip_depth += 1;
        return;
    }

    if let Some(run) = p.active_run.as_mut() {
        if run.in_rpr_depth > 0 {
            run.in_rpr_depth += 1;
        } else if local_name_eq(raw, b"rPr") && is_word_tag(raw) {
            run.in_rpr_depth = 1;
            run.rpr_start = event_start;
        } else if local_name_eq(raw, b"t") && is_word_tag(raw) {
            run.in_t = true;
            run.t_start = event_start;
            run.current_t_text.clear();
        } else {
            flush_collected_ts_before_sibling(xml, p, event_start);
            if let Some(run) = p.active_run.as_mut() {
                run.has_before_t_sibling = true;
            }
            if is_skip_container(raw) {
                p.skip_depth = 1;
            }
        }
    } else if local_name_eq(raw, b"r") && is_word_tag(raw) {
        p.active_run = Some(ActiveRun::new(event_start));
    } else if (local_name_eq(raw, b"pPr") && is_word_tag(raw)) || is_skip_container(raw) {
        p.flush_segment();
        p.skip_depth = 1;
    } else if !local_name_eq(raw, b"proofErr") {
        p.flush_segment();
    }
}

fn handle_empty_tag(
    xml: &str,
    raw: &[u8],
    span: (usize, usize),
    paragraph_counter: &mut usize,
    p_stack: &mut [ParagraphState],
) {
    if local_name_eq(raw, b"p") && is_word_tag(raw) {
        *paragraph_counter += 1;
        return;
    }

    let Some(p) = p_stack.last_mut() else {
        return;
    };
    if p.skip_depth > 0 {
        return;
    }

    if let Some(run) = p.active_run.as_mut() {
        if run.in_rpr_depth > 0 {
            return;
        }
        if local_name_eq(raw, b"rPr") && is_word_tag(raw) {
            run.rpr_span = Some(span);
        } else if local_name_eq(raw, b"t") && is_word_tag(raw) {
            let had_before = run.has_before_t_sibling;
            run.collected_ts.push(CollectedT {
                t_span: span,
                text: String::new(),
                had_before_sibling: had_before,
            });
        } else {
            flush_collected_ts_before_sibling(xml, p, span.0);
            if let Some(run) = p.active_run.as_mut() {
                run.has_before_t_sibling = true;
            }
        }
    } else if !local_name_eq(raw, b"proofErr") {
        p.flush_segment();
    }
}

fn handle_end_tag(
    xml: &str,
    raw: &[u8],
    event_end: usize,
    p_stack: &mut Vec<ParagraphState>,
    completed_segments: &mut Vec<TextSegment>,
) {
    if local_name_eq(raw, b"p") && is_word_tag(raw) {
        if let Some(mut p) = p_stack.pop() {
            p.flush_segment();
            completed_segments.extend(p.segments);
        }
        return;
    }

    let Some(p) = p_stack.last_mut() else {
        return;
    };
    if p.skip_depth > 0 {
        p.skip_depth -= 1;
        return;
    }

    if let Some(run) = p.active_run.as_mut() {
        if run.in_rpr_depth > 0 {
            run.in_rpr_depth -= 1;
            if run.in_rpr_depth == 0 {
                run.rpr_span = Some((run.rpr_start, event_end));
            }
        } else if run.in_t && local_name_eq(raw, b"t") && is_word_tag(raw) {
            run.in_t = false;
            let text = std::mem::take(&mut run.current_t_text);
            let had_before = run.has_before_t_sibling;
            run.collected_ts.push(CollectedT {
                t_span: (run.t_start, event_end),
                text,
                had_before_sibling: had_before,
            });
        } else if local_name_eq(raw, b"r") && is_word_tag(raw)
            && let Some(finished) = p.active_run.take()
        {
            finalize_run_into_paragraph(xml, p, finished, event_end);
        }
    } else if !local_name_eq(raw, b"proofErr") {
        p.flush_segment();
    }
}

fn is_skip_container(raw_name: &[u8]) -> bool {
    local_name_eq(raw_name, b"object")
        || local_name_eq(raw_name, b"drawing")
        || local_name_eq(raw_name, b"pict")
        || local_name_eq(raw_name, b"oMath")
        || local_name_eq(raw_name, b"oMathPara")
        || local_name_eq(raw_name, b"del")
        || local_name_eq(raw_name, b"fldSimple")
}

fn flush_collected_ts_before_sibling(xml: &str, p: &mut ParagraphState, _sibling_start: usize) {
    let Some(run) = p.active_run.as_mut() else {
        p.flush_segment();
        return;
    };
    if run.collected_ts.is_empty() {
        p.flush_segment();
        return;
    }

    let ts = std::mem::take(&mut run.collected_ts);
    let rpr_xml = run
        .rpr_span
        .and_then(|(s, e)| xml.get(s..e))
        .map(str::to_string);
    let had_before = ts[0].had_before_sibling;
    let first_start = if had_before {
        ts[0].t_span.0
    } else {
        run.run_start
    };
    let last_end = ts.last().map_or(first_start, |t| t.t_span.1);
    let combined: String = ts.into_iter().map(|t| t.text).collect();

    p.push_piece(
        (first_start, last_end),
        rpr_xml,
        combined,
        false,
        had_before,
        true,
    );
    p.flush_segment();
}

fn finalize_run_into_paragraph(
    xml: &str,
    p: &mut ParagraphState,
    run: ActiveRun,
    run_end: usize,
) {
    if run.collected_ts.is_empty() {
        return;
    }

    let rpr_xml = run
        .rpr_span
        .and_then(|(s, e)| xml.get(s..e))
        .map(str::to_string);
    let had_before = run.collected_ts[0].had_before_sibling;
    let is_simple = !had_before && !run.has_after_t_sibling;

    let xml_span = if is_simple {
        (run.run_start, run_end)
    } else {
        let start = if had_before {
            run.collected_ts[0].t_span.0
        } else {
            run.run_start
        };
        (start, run_end)
    };

    let combined: String = run.collected_ts.into_iter().map(|t| t.text).collect();
    p.push_piece(xml_span, rpr_xml, combined, is_simple, had_before, false);
}

fn xml_offset_for_seg_pos(pieces: &[TextRunPiece], seg_pos: usize) -> usize {
    for piece in pieces {
        if seg_pos >= piece.seg_span.0 && seg_pos < piece.seg_span.1 {
            return piece.xml_span.0;
        }
    }
    pieces.first().map_or(0, |p| p.xml_span.0)
}

#[derive(Debug, Clone)]
enum EmittedPart {
    VerbatimRun(String),
    TextSlice {
        rpr_xml: Option<String>,
        text: String,
    },
    Omml(String),
}

fn build_segment_replacements(
    xml: &str,
    pieces: &[TextRunPiece],
    formulas: &[ConvertedFormula],
    keep_originals: bool,
) -> Result<Vec<(usize, usize, String)>, String> {
    if formulas.is_empty() {
        return Ok(Vec::new());
    }

    // Map each formula to the range of piece indices [first_p..=last_p] it touches.
    let mut formula_ranges: Vec<(usize, usize, &ConvertedFormula)> =
        Vec::with_capacity(formulas.len());
    for formula in formulas {
        let first_p = pieces
            .iter()
            .position(|p| p.seg_span.1 > formula.seg_start)
            .unwrap_or(0);
        let last_p = pieces
            .iter()
            .rposition(|p| p.seg_span.0 < formula.seg_end)
            .unwrap_or(first_p);
        formula_ranges.push((first_p, last_p, formula));
    }

    // Merge formulas whose piece index ranges overlap so each cluster maps to a disjoint XML span.
    let mut clusters: Vec<(usize, usize, Vec<&ConvertedFormula>)> = Vec::new();
    for (p_lo, p_hi, formula) in formula_ranges {
        if let Some((_, prev_hi, list)) = clusters.last_mut()
            && p_lo <= *prev_hi
        {
            *prev_hi = (*prev_hi).max(p_hi);
            list.push(formula);
        } else {
            clusters.push((p_lo, p_hi, vec![formula]));
        }
    }

    let mut replacements = Vec::with_capacity(clusters.len());
    for (p_lo, p_hi, cluster_formulas) in clusters {
        let cluster_pieces = &pieces[p_lo..=p_hi];
        let xml_start = cluster_pieces[0].xml_span.0;
        let xml_end = cluster_pieces[cluster_pieces.len() - 1].xml_span.1;
        let has_before_sibling = cluster_pieces[0].has_before_t_sibling;
        let has_after_sibling = cluster_pieces[cluster_pieces.len() - 1].has_after_t_sibling;
        let tail_rpr = cluster_pieces[cluster_pieces.len() - 1].rpr_xml.clone();

        let mut parts: Vec<EmittedPart> = Vec::new();
        let mut cursor = cluster_pieces[0].seg_span.0;
        let cluster_end = cluster_pieces[cluster_pieces.len() - 1].seg_span.1;

        for formula in cluster_formulas {
            if cursor < formula.seg_start {
                append_text_range_parts(xml, cluster_pieces, cursor, formula.seg_start, &mut parts)?;
            }
            if keep_originals {
                append_text_range_parts(
                    xml,
                    cluster_pieces,
                    formula.seg_start,
                    formula.seg_end,
                    &mut parts,
                )?;
            }
            parts.push(EmittedPart::Omml(formula.omath_xml.clone()));
            cursor = formula.seg_end;
        }
        if cursor < cluster_end {
            append_text_range_parts(xml, cluster_pieces, cursor, cluster_end, &mut parts)?;
        }

        let rendered = render_emitted_parts(
            &parts,
            has_before_sibling,
            has_after_sibling,
            tail_rpr.as_deref(),
        );
        replacements.push((xml_start, xml_end, rendered));
    }

    Ok(replacements)
}

fn append_text_range_parts(
    xml: &str,
    pieces: &[TextRunPiece],
    range_start: usize,
    range_end: usize,
    out: &mut Vec<EmittedPart>,
) -> Result<(), String> {
    for piece in pieces {
        let p_start = piece.seg_span.0;
        let p_end = piece.seg_span.1;
        if p_end <= range_start || p_start >= range_end {
            continue;
        }
        let overlap_start = range_start.max(p_start);
        let overlap_end = range_end.min(p_end);
        if overlap_start == overlap_end {
            continue;
        }

        if piece.is_simple_run && overlap_start == p_start && overlap_end == p_end {
            let verbatim = xml
                .get(piece.xml_span.0..piece.xml_span.1)
                .ok_or_else(|| "invalid UTF-8 boundary in verbatim run slice".to_string())?;
            out.push(EmittedPart::VerbatimRun(verbatim.to_string()));
        } else {
            let rel_start = overlap_start - p_start;
            let rel_end = overlap_end - p_start;
            let slice = piece
                .text
                .get(rel_start..rel_end)
                .ok_or_else(|| "invalid UTF-8 boundary in run text slice".to_string())?;
            out.push(EmittedPart::TextSlice {
                rpr_xml: piece.rpr_xml.clone(),
                text: slice.to_string(),
            });
        }
    }
    Ok(())
}

fn render_emitted_parts(
    parts: &[EmittedPart],
    has_before_sibling: bool,
    has_after_sibling: bool,
    tail_rpr: Option<&str>,
) -> String {
    let mut out = String::new();

    if parts.is_empty() {
        if has_before_sibling {
            out.push_str("</w:r>");
        }
        if has_after_sibling {
            out.push_str("<w:r>");
            if let Some(rpr) = tail_rpr {
                out.push_str(rpr);
            }
        }
        return out;
    }

    for (idx, part) in parts.iter().enumerate() {
        let is_first = idx == 0;
        let is_last = idx + 1 == parts.len();

        match part {
            EmittedPart::VerbatimRun(raw) => out.push_str(raw),
            EmittedPart::TextSlice { rpr_xml, text } => {
                if !(is_first && has_before_sibling) {
                    out.push_str("<w:r>");
                    if let Some(rpr) = rpr_xml {
                        out.push_str(rpr);
                    }
                }
                out.push_str(&build_t_element(text));
                if !(is_last && has_after_sibling) {
                    out.push_str("</w:r>");
                }
            }
            EmittedPart::Omml(omml) => {
                if is_first && has_before_sibling {
                    out.push_str("</w:r>");
                }
                out.push_str(omml);
                if is_last && has_after_sibling {
                    out.push_str("<w:r>");
                    if let Some(rpr) = tail_rpr {
                        out.push_str(rpr);
                    }
                }
            }
        }
    }

    out
}

fn build_word_run(rpr_xml: Option<&str>, text: &str) -> String {
    let mut out = String::from("<w:r>");
    if let Some(rpr) = rpr_xml {
        out.push_str(rpr);
    }
    out.push_str(&build_t_element(text));
    out.push_str("</w:r>");
    out
}

fn build_t_element(text: &str) -> String {
    let escaped = escape_xml_text(text);
    if text.starts_with(char::is_whitespace) || text.ends_with(char::is_whitespace) {
        format!("<w:t xml:space=\"preserve\">{escaped}</w:t>")
    } else {
        format!("<w:t>{escaped}</w:t>")
    }
}

fn escape_xml_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Native Word OMML (`<m:oMath>` / `<m:oMathPara>`) Locator
// ---------------------------------------------------------------------------

struct OmmlParaEntry {
    start: usize,
    paragraph_num: usize,
    in_run: bool,
    child_spans: Vec<(usize, usize)>,
}

fn locate_omml_elements(xml: &str) -> Result<Vec<LocatedOmmlElement>, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut paragraph_num = 0usize;
    let mut run_depth = 0usize;
    let mut para_stack: Vec<OmmlParaEntry> = Vec::new();
    let mut omath_stack: Vec<(usize, usize, bool)> = Vec::new();
    let mut elements = Vec::new();

    loop {
        let event_start = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
        let event = reader
            .read_event()
            .map_err(|e| format!("failed to parse word/document.xml for OMML: {e}"))?;
        let event_end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);

        match event {
            Event::Start(e) => {
                let raw_name = e.name();
                let raw = raw_name.as_ref();

                if local_name_eq(raw, b"p") && is_word_tag(raw) {
                    paragraph_num += 1;
                } else if local_name_eq(raw, b"r") && is_word_tag(raw) {
                    run_depth += 1;
                } else if local_name_eq(raw, b"oMathPara") && is_math_tag(raw) {
                    para_stack.push(OmmlParaEntry {
                        start: event_start,
                        paragraph_num: paragraph_num.max(1),
                        in_run: run_depth > 0,
                        child_spans: Vec::new(),
                    });
                } else if local_name_eq(raw, b"oMath") && is_math_tag(raw) {
                    omath_stack.push((event_start, paragraph_num.max(1), run_depth > 0));
                }
            }
            Event::Empty(e) => {
                let raw_name = e.name();
                let raw = raw_name.as_ref();

                if local_name_eq(raw, b"p") && is_word_tag(raw) {
                    paragraph_num += 1;
                } else if local_name_eq(raw, b"oMathPara") && is_math_tag(raw) {
                    elements.push(LocatedOmmlElement {
                        paragraph_num: paragraph_num.max(1),
                        xml_span: (event_start, event_end),
                        is_display: true,
                        in_run: run_depth > 0,
                        child_omath_spans: Vec::new(),
                    });
                } else if local_name_eq(raw, b"oMath") && is_math_tag(raw) {
                    if let Some(entry) = para_stack.last_mut() {
                        entry.child_spans.push((event_start, event_end));
                    } else if omath_stack.is_empty() {
                        elements.push(LocatedOmmlElement {
                            paragraph_num: paragraph_num.max(1),
                            xml_span: (event_start, event_end),
                            is_display: false,
                            in_run: run_depth > 0,
                            child_omath_spans: Vec::new(),
                        });
                    }
                }
            }
            Event::End(e) => {
                let raw_name = e.name();
                let raw = raw_name.as_ref();

                if local_name_eq(raw, b"r") && is_word_tag(raw) {
                    run_depth = run_depth.saturating_sub(1);
                } else if local_name_eq(raw, b"oMath") && is_math_tag(raw) {
                    if let Some((start, p_num, in_run)) = omath_stack.pop()
                        && omath_stack.is_empty()
                    {
                        if let Some(entry) = para_stack.last_mut() {
                            entry.child_spans.push((start, event_end));
                        } else {
                            elements.push(LocatedOmmlElement {
                                paragraph_num: p_num,
                                xml_span: (start, event_end),
                                is_display: false,
                                in_run,
                                child_omath_spans: Vec::new(),
                            });
                        }
                    }
                } else if local_name_eq(raw, b"oMathPara")
                    && is_math_tag(raw)
                    && let Some(entry) = para_stack.pop()
                    && para_stack.is_empty()
                {
                    elements.push(LocatedOmmlElement {
                        paragraph_num: entry.paragraph_num,
                        xml_span: (entry.start, event_end),
                        is_display: true,
                        in_run: entry.in_run,
                        child_omath_spans: entry.child_spans,
                    });
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }

    Ok(elements)
}

fn is_word_tag(raw_name: &[u8]) -> bool {
    raw_name.starts_with(b"w:") || !raw_name.contains(&b':')
}

fn is_math_tag(raw_name: &[u8]) -> bool {
    raw_name.starts_with(b"m:") || !raw_name.contains(&b':')
}

fn local_name_eq(raw_name: &[u8], expected: &[u8]) -> bool {
    let local = match raw_name.iter().rposition(|&b| b == b':') {
        Some(colon) => raw_name.get(colon + 1..).unwrap_or(raw_name),
        None => raw_name,
    };
    local == expected
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrap_doc(body: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><w:body>{body}</w:body></w:document>"#
        )
    }

    #[test]
    fn converts_split_run_dollar_latex_and_preserves_surrounding_properties() -> Result<(), String> {
        let doc = wrap_doc(
            r#"<w:p><w:pPr><w:pStyle w:val="Normal"/></w:pPr><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Ratio $a</w:t></w:r><w:proofErr w:type="spellStart"/><w:r><w:rPr><w:i/></w:rPr><w:t>/b$</w:t></w:r><w:r><w:rPr><w:u w:val="single"/></w:rPr><w:t xml:space="preserve"> done.</w:t></w:r></w:p>"#,
        );

        let scanned = scan_latex_paragraphs(&doc)?;
        assert_eq!(scanned.len(), 1);
        assert_eq!(scanned[0].mode, InsertMode::Inline);
        assert_eq!(scanned[0].inner_latex, "a/b");

        let out = convert_latex_paragraphs(&doc, &DocxConvertOptions::default())?;
        assert_eq!(out.converted_count, 1);
        assert_eq!(out.review_count, 0);

        let mut updated = doc.clone();
        // Apply single replacement directly
        assert_eq!(out.replacements.len(), 1);
        let (s, e, rep) = &out.replacements[0];
        updated.replace_range(*s..*e, rep);

        assert!(updated.contains("<w:pPr><w:pStyle w:val=\"Normal\"/></w:pPr>"));
        assert!(updated.contains("<w:r><w:rPr><w:b/></w:rPr><w:t xml:space=\"preserve\">Ratio </w:t></w:r>"));
        assert!(updated.contains("<m:oMath"));
        assert!(updated.contains("<m:t>a</m:t>"));
        assert!(updated.contains("<m:t>/</m:t>"));
        assert!(updated.contains("<m:t>b</m:t>"));
        assert!(updated.contains("<w:r><w:rPr><w:u w:val=\"single\"/></w:rPr><w:t xml:space=\"preserve\"> done.</w:t></w:r>"));
        assert!(!updated.contains("$a"));
        assert!(!updated.contains("/b$"));
        // Verify updated XML is still well-formed.
        assert_eq!(count_omml_equations(&updated)?, 1);
        Ok(())
    }

    #[test]
    fn converts_display_double_dollar_into_omath_para() -> Result<(), String> {
        let doc = wrap_doc(
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t>Before </w:t></w:r><w:r><w:t>$$ \frac{x}{y} $$</w:t></w:r><w:r><w:t> after</w:t></w:r></w:p>"#,
        );

        let scanned = scan_latex_paragraphs(&doc)?;
        assert_eq!(scanned.len(), 1);
        assert_eq!(scanned[0].mode, InsertMode::Display);

        let out = convert_latex_paragraphs(&doc, &DocxConvertOptions::default())?;
        assert_eq!(out.converted_count, 1);
        assert_eq!(out.review_count, 0);
        let (s, e, rep) = &out.replacements[0];
        let mut updated = doc;
        updated.replace_range(*s..*e, rep);

        assert!(updated.contains("<m:oMathPara"));
        assert!(updated.contains("<m:oMath>"));
        assert!(updated.contains("<m:f>"));
        assert!(updated.contains("<w:t>Before </w:t>"));
        assert!(updated.contains("<w:t> after</w:t>"));
        assert!(updated.contains("<w:pPr><w:jc w:val=\"center\"/></w:pPr>"));
        assert_eq!(count_omml_equations(&updated)?, 1);
        Ok(())
    }

    #[test]
    fn ignores_currency_and_escaped_dollar_while_converting_real_math() -> Result<(), String> {
        let doc = wrap_doc(
            r"<w:p><w:r><w:t>Prices: $50, $12.50, $100, range $50-$100, spaced $ 50, escaped \$50 and \$a+b\$. From $50 to $x$ and $1 + 2 = 3$.</w:t></w:r></w:p>",
        );

        let scanned = scan_latex_paragraphs(&doc)?;
        assert_eq!(scanned.len(), 2);
        assert_eq!(scanned[0].inner_latex, "x");
        assert_eq!(scanned[1].inner_latex, "1 + 2 = 3");

        let out = convert_latex_paragraphs(&doc, &DocxConvertOptions::default())?;
        assert_eq!(out.converted_count, 2);
        assert_eq!(out.review_count, 0);
        let (s, e, rep) = &out.replacements[0];
        let mut updated = doc;
        updated.replace_range(*s..*e, rep);

        assert!(updated.contains("$50, $12.50, $100"));
        assert!(updated.contains("$50-$100"));
        assert!(updated.contains(r"\$50 and \$a+b\$"));
        assert!(updated.contains("From $50 to "));
        assert_eq!(count_omml_equations(&updated)?, 2);
        Ok(())
    }

    #[test]
    fn flags_malformed_tex_as_needs_review_without_breaking_valid_sibling() -> Result<(), String> {
        let doc = wrap_doc(
            r"<w:p><w:r><w:t>Bad $\frac{a}{$ and good $x^2$ and bad2 $$\left( y$$ end.</w:t></w:r></w:p>",
        );

        let out = convert_latex_paragraphs(&doc, &DocxConvertOptions::default())?;
        assert_eq!(out.converted_count, 1);
        assert_eq!(out.review_count, 2);
        assert!(matches!(
            out.items[0].status,
            ConvertedItemStatus::NeedsReview { .. }
        ));
        assert_eq!(
            out.items[1].status,
            ConvertedItemStatus::Converted {
                latex: "x^2".to_string()
            }
        );
        assert!(matches!(
            out.items[2].status,
            ConvertedItemStatus::NeedsReview { .. }
        ));

        let (s, e, rep) = &out.replacements[0];
        let mut updated = doc;
        updated.replace_range(*s..*e, rep);
        // Malformed expressions are preserved verbatim; valid `$x^2$` became `<m:oMath>`.
        assert!(updated.contains(r"Bad $\frac{a}{$ and good "));
        assert!(updated.contains(r" and bad2 $$\left( y$$ end."));
        assert_eq!(count_omml_equations(&updated)?, 1);
        Ok(())
    }

    #[test]
    fn handles_xml_entities_vni_and_run_breaks_cleanly() -> Result<(), String> {
        let doc = wrap_doc(
            r"<w:p><w:r><w:t>$a &lt; b$</w:t><w:br/><w:t>$\text{Haø Noäi} + x$</w:t></w:r></w:p>",
        );
        let out = convert_latex_paragraphs(&doc, &DocxConvertOptions::default())?;
        assert_eq!(out.converted_count, 2);
        assert_eq!(out.review_count, 0);
        assert_eq!(
            out.items[0].status,
            ConvertedItemStatus::Converted {
                latex: "a < b".to_string()
            }
        );
        assert_eq!(
            out.items[1].status,
            ConvertedItemStatus::Converted {
                latex: "\\text{Hà Nội} + x".to_string()
            }
        );
        Ok(())
    }

    #[test]
    fn reverses_inline_and_display_omml_back_to_dollar_latex() -> Result<(), String> {
        let doc = wrap_doc(
            r"<w:p><w:r><w:t>Inline </w:t></w:r><w:r><w:t>$a/b$</w:t></w:r><w:r><w:t> end.</w:t></w:r></w:p><w:p><w:r><w:t>$$\frac{a}{b}$$</w:t></w:r></w:p>",
        );

        let forward = convert_latex_paragraphs(&doc, &DocxConvertOptions::default())?;
        let mut with_omml = doc;
        for (s, e, rep) in forward.replacements.into_iter().rev() {
            with_omml.replace_range(s..e, &rep);
        }
        assert_eq!(count_omml_equations(&with_omml)?, 2);

        let reversed = convert_omml_paragraphs(&with_omml, &DocxConvertOptions::default())?;
        assert_eq!(reversed.converted_count, 2);
        assert_eq!(reversed.review_count, 0);
        let mut round_tripped = with_omml;
        for (s, e, rep) in reversed.replacements.into_iter().rev() {
            round_tripped.replace_range(s..e, &rep);
        }

        assert_eq!(count_omml_equations(&round_tripped)?, 0);
        assert!(
            round_tripped.contains("$a /b$")
                || round_tripped.contains("$a / b$")
                || round_tripped.contains("$a/b$")
        );
        assert!(round_tripped.contains(r"$$\frac{a}{b}$$"));

        let rescanned = scan_latex_paragraphs(&round_tripped)?;
        assert_eq!(rescanned.len(), 2);
        assert_eq!(rescanned[0].mode, InsertMode::Inline);
        assert_eq!(rescanned[1].mode, InsertMode::Display);
        Ok(())
    }
}
