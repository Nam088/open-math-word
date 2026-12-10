//! Real `.docx` scanner and batch OLE2 (`MathType` / Equation 3.0) + `$...$` / `$$...$$`
//! LaTeX to native Word OMML converter (with optional OMML -> LaTeX reverse pass).
//!
//! Opens standard OOXML `.docx` ZIP archives, inspects `word/_rels/document.xml.rels` and
//! `word/document.xml` for embedded `Equation.DSMT4` (`MathType`) and `Equation.3` (Equation 3.0)
//! OLE objects, formula images, and `$...$` / `$$...$$` LaTeX runs, converts them into native
//! Word `<m:oMath>` / `<m:oMathPara>` XML (or back to `$...$` / `$$...$$`), and writes a valid
//! output `.docx` archive with all other entries preserved.

#[path = "docx_latex.rs"]
pub mod docx_latex;

use std::collections::HashMap;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use openmath_domain::InsertMode;
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::latex_writer::ast_to_latex;
use crate::mtef::{decode_equation_native, extract_mtef_from_ole};
use crate::omml_writer::serialize_omath_fragment;

const OMML_NS_DECL: &str = "xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"";
const DEFAULT_OMML_FONT_SIZE_PT: f64 = 12.0;

/// Classification of a legacy or text-delimited equation item discovered in a `.docx` document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyEquationKind {
    /// Embedded `MathType` OLE object (`ProgID` such as `Equation.DSMT4`).
    MathType,
    /// Embedded Microsoft Equation Editor 3.0 OLE object (`ProgID` `Equation.3`).
    Equation3,
    /// Raster or vector formula image (e.g. `.wmf` / `.emf` or equation-labeled drawing).
    FormulaImage,
    /// Text-delimited LaTeX expression (`$...$` / `$$...$$`) or reverse-converted OMML equation.
    DollarLatex,
}

/// A single legacy equation item found during [`scan_docx`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedLegacyEquation {
    pub index: usize,
    pub rel_id: String,
    pub target: String,
    pub kind: LegacyEquationKind,
    pub location_hint: String,
}

/// Summary report produced by [`scan_docx`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocxScanReport {
    pub source_path: PathBuf,
    pub mathtype_count: usize,
    pub equation3_count: usize,
    pub image_count: usize,
    pub dollar_latex_count: usize,
    pub omml_count: usize,
    pub items: Vec<ScannedLegacyEquation>,
}

/// Batch conversion options passed to [`convert_docx`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct DocxConvertOptions {
    /// Convert legacy Vietnamese VNI-Windows text runs inside MTEF/LaTeX equations to Unicode NFC.
    pub convert_vni: bool,
    /// Keep original legacy `<w:object>` / text / OMML elements alongside the converted output.
    pub keep_originals: bool,
    /// Convert `$...$` (inline) and `$$...$$` (display) LaTeX runs into native Word OMML.
    pub convert_dollar_latex: bool,
    /// Convert existing native Word OMML (`<m:oMath>` / `<m:oMathPara>`) into `$...$` / `$$...$$`.
    pub reverse_omml_to_latex: bool,
}

impl Default for DocxConvertOptions {
    fn default() -> Self {
        Self {
            convert_vni: true,
            keep_originals: false,
            convert_dollar_latex: true,
            reverse_omml_to_latex: false,
        }
    }
}

/// Conversion outcome for an individual legacy equation item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConvertedItemStatus {
    /// Successfully decoded MTEF and emitted native Word OMML (`<m:oMath>`).
    Converted { latex: String },
    /// Could not be converted automatically; original item left untouched in output `.docx`.
    NeedsReview { reason: String },
}

/// Per-item conversion result included in [`DocxConvertReport`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocxConvertItemResult {
    pub index: usize,
    pub location_hint: String,
    pub kind: LegacyEquationKind,
    pub status: ConvertedItemStatus,
}

/// Summary report produced by [`convert_docx`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocxConvertReport {
    pub source_path: PathBuf,
    pub output_path: PathBuf,
    pub converted_count: usize,
    pub review_count: usize,
    pub results: Vec<DocxConvertItemResult>,
}

/// Internal representation of a scanned item including its XML byte span for surgical replacement.
#[derive(Debug, Clone)]
struct LocatedLegacyItem {
    item: ScannedLegacyEquation,
    /// Byte span `(start, end)` of the `<w:object>...</w:object>` element (only for OLE items).
    object_span: Option<(usize, usize)>,
    /// Byte span of the enclosing `<w:r>...</w:r>` when the run contains only this `<w:object>`.
    exclusive_run_span: Option<(usize, usize)>,
    /// True when `<w:object>` sits inside a `<w:r>` that also has sibling content (e.g. `<w:t>`).
    shared_parent_run: bool,
}

/// Scans a `.docx` file for embedded `MathType` (`Equation.DSMT4`), Equation 3.0 (`Equation.3`),
/// formula images, and `$...$` / `$$...$$` LaTeX expressions without modifying the file.
pub fn scan_docx(path: &Path) -> Result<DocxScanReport, String> {
    let raw_bytes =
        fs::read(path).map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
    let mut archive = ZipArchive::new(Cursor::new(raw_bytes))
        .map_err(|e| format!("failed to open '{}' as ZIP/DOCX: {e}", path.display()))?;

    let rels = read_relationships(&mut archive)?;
    let doc_xml = read_zip_entry_string(&mut archive, "word/document.xml")?;
    let located = scan_document_xml(&doc_xml, &rels)?;
    let dollar_items = docx_latex::scan_latex_paragraphs(&doc_xml)?;
    let omml_count = docx_latex::count_omml_equations(&doc_xml)?;

    Ok(build_scan_report(
        path.to_path_buf(),
        located,
        dollar_items,
        omml_count,
    ))
}

/// Converts embedded `MathType` / Equation 3.0 OLE objects and `$...$` / `$$...$$` LaTeX runs in
/// `input_path` into native Word OMML (and optionally converts existing OMML back to `$...$` /
/// `$$...$$`), writing the resulting `.docx` file to `output_path`.
#[allow(clippy::too_many_lines)]
pub fn convert_docx(
    input_path: &Path,
    output_path: &Path,
    options: &DocxConvertOptions,
) -> Result<DocxConvertReport, String> {
    let raw_bytes = fs::read(input_path)
        .map_err(|e| format!("failed to read '{}': {e}", input_path.display()))?;
    let mut archive = ZipArchive::new(Cursor::new(raw_bytes))
        .map_err(|e| format!("failed to open '{}' as ZIP/DOCX: {e}", input_path.display()))?;

    let rels = read_relationships(&mut archive)?;
    let doc_xml = read_zip_entry_string(&mut archive, "word/document.xml")?;
    let located = scan_document_xml(&doc_xml, &rels)?;

    let mut replacements: Vec<(usize, usize, String)> = Vec::new();
    let mut sortable_results: Vec<(usize, DocxConvertItemResult)> = Vec::with_capacity(located.len());
    let mut converted_count = 0usize;
    let mut review_count = 0usize;
    let mut forward_omml_emitted = false;

    for loc in located {
        let sort_offset = loc
            .exclusive_run_span
            .or(loc.object_span)
            .map_or(usize::MAX, |(s, _)| s);

        let entry_res = match loc.item.kind {
            LegacyEquationKind::FormulaImage => {
                review_count += 1;
                DocxConvertItemResult {
                    index: loc.item.index,
                    location_hint: loc.item.location_hint,
                    kind: loc.item.kind,
                    status: ConvertedItemStatus::NeedsReview {
                        reason: "Formula image requires OCR or manual conversion".to_string(),
                    },
                }
            }
            LegacyEquationKind::MathType | LegacyEquationKind::Equation3 => {
                match convert_ole_entry(&mut archive, &loc.item.target, options.convert_vni) {
                    Ok((omath_xml, latex)) => {
                        if let Some(replacement) =
                            build_xml_replacement(&doc_xml, &loc, &omath_xml, *options)
                        {
                            replacements.push(replacement);
                            converted_count += 1;
                            forward_omml_emitted = true;
                            DocxConvertItemResult {
                                index: loc.item.index,
                                location_hint: loc.item.location_hint,
                                kind: loc.item.kind,
                                status: ConvertedItemStatus::Converted { latex },
                            }
                        } else {
                            review_count += 1;
                            DocxConvertItemResult {
                                index: loc.item.index,
                                location_hint: loc.item.location_hint,
                                kind: loc.item.kind,
                                status: ConvertedItemStatus::NeedsReview {
                                    reason: "Unable to locate XML span for OLE object".to_string(),
                                },
                            }
                        }
                    }
                    Err(reason) => {
                        review_count += 1;
                        DocxConvertItemResult {
                            index: loc.item.index,
                            location_hint: loc.item.location_hint,
                            kind: loc.item.kind,
                            status: ConvertedItemStatus::NeedsReview { reason },
                        }
                    }
                }
            }
            LegacyEquationKind::DollarLatex => unreachable!("OLE scan never emits DollarLatex"),
        };
        sortable_results.push((sort_offset, entry_res));
    }

    if options.convert_dollar_latex {
        let latex_out = docx_latex::convert_latex_paragraphs(&doc_xml, options)?;
        if latex_out.converted_count > 0 {
            forward_omml_emitted = true;
        }
        converted_count += latex_out.converted_count;
        review_count += latex_out.review_count;
        replacements.extend(latex_out.replacements);
        for item in latex_out.items {
            sortable_results.push((
                item.sort_offset,
                DocxConvertItemResult {
                    index: 0,
                    location_hint: item.location_hint,
                    kind: LegacyEquationKind::DollarLatex,
                    status: item.status,
                },
            ));
        }
    }

    if options.reverse_omml_to_latex {
        let omml_out = docx_latex::convert_omml_paragraphs(&doc_xml, options)?;
        converted_count += omml_out.converted_count;
        review_count += omml_out.review_count;
        replacements.extend(omml_out.replacements);
        for item in omml_out.items {
            sortable_results.push((
                item.sort_offset,
                DocxConvertItemResult {
                    index: 0,
                    location_hint: item.location_hint,
                    kind: LegacyEquationKind::DollarLatex,
                    status: item.status,
                },
            ));
        }
    }

    sortable_results.sort_by_key(|(offset, _)| *offset);
    let results: Vec<DocxConvertItemResult> = sortable_results
        .into_iter()
        .enumerate()
        .map(|(index, (_, mut res))| {
            res.index = index;
            res
        })
        .collect();

    let mut updated_xml = apply_replacements(&doc_xml, replacements)?;
    if forward_omml_emitted {
        updated_xml = ensure_omml_namespace(&updated_xml);
    }

    write_converted_docx(&mut archive, output_path, updated_xml.as_bytes())?;

    Ok(DocxConvertReport {
        source_path: input_path.to_path_buf(),
        output_path: output_path.to_path_buf(),
        converted_count,
        review_count,
        results,
    })
}

fn convert_ole_entry(
    archive: &mut ZipArchive<Cursor<Vec<u8>>>,
    target: &str,
    convert_vni: bool,
) -> Result<(String, String), String> {
    let zip_path = resolve_word_target(target);
    let ole_bytes = read_zip_entry_bytes(archive, &zip_path)?;
    let eqn_native = extract_mtef_from_ole(&ole_bytes)?;
    let ast = decode_equation_native(&eqn_native, convert_vni)?;
    let latex = ast_to_latex(&ast);
    let omath = serialize_omath_fragment(&ast, InsertMode::Inline, DEFAULT_OMML_FONT_SIZE_PT)
        .map_err(|e| format!("OMML serialization failed: {e}"))?;
    Ok((omath, latex))
}

fn build_xml_replacement(
    doc_xml: &str,
    loc: &LocatedLegacyItem,
    omath_xml: &str,
    options: DocxConvertOptions,
) -> Option<(usize, usize, String)> {
    if let Some((r_start, r_end)) = loc.exclusive_run_span {
        let replacement = if options.keep_originals {
            let orig = doc_xml.get(r_start..r_end)?;
            format!("{orig}{omath_xml}")
        } else {
            omath_xml.to_string()
        };
        return Some((r_start, r_end, replacement));
    }

    let (obj_start, obj_end) = loc.object_span?;
    let replacement = if loc.shared_parent_run {
        if options.keep_originals {
            let orig = doc_xml.get(obj_start..obj_end)?;
            format!("{orig}</w:r>{omath_xml}<w:r>")
        } else {
            format!("</w:r>{omath_xml}<w:r>")
        }
    } else if options.keep_originals {
        let orig = doc_xml.get(obj_start..obj_end)?;
        format!("{orig}{omath_xml}")
    } else {
        omath_xml.to_string()
    };

    Some((obj_start, obj_end, replacement))
}

fn apply_replacements(
    original: &str,
    mut replacements: Vec<(usize, usize, String)>,
) -> Result<String, String> {
    if replacements.is_empty() {
        return Ok(original.to_string());
    }
    replacements.sort_by_key(|(start, _, _)| *start);

    // Guard against overlapping spans.
    for pair in replacements.windows(2) {
        if pair[0].1 > pair[1].0 {
            return Err("overlapping XML replacement spans detected".to_string());
        }
    }

    let mut out = String::with_capacity(original.len());
    let mut cursor = 0usize;
    for (start, end, replacement) in replacements {
        let prefix = original
            .get(cursor..start)
            .ok_or_else(|| "invalid UTF-8 boundary in document.xml replacement".to_string())?;
        out.push_str(prefix);
        out.push_str(&replacement);
        cursor = end;
    }
    let suffix = original
        .get(cursor..)
        .ok_or_else(|| "invalid trailing slice in document.xml replacement".to_string())?;
    out.push_str(suffix);
    Ok(out)
}

/// Ensures the root `<w:document ...>` tag declares `xmlns:m="..."` for native Word OMML.
fn ensure_omml_namespace(xml: &str) -> String {
    let Some(doc_pos) = xml.find("<w:document") else {
        return xml.to_string();
    };
    let rest = &xml[doc_pos..];
    let Some(close_rel) = rest.find('>') else {
        return xml.to_string();
    };
    let open_tag = &rest[..close_rel];
    if open_tag.contains("xmlns:m=") {
        return xml.to_string();
    }

    let insert_at = doc_pos + close_rel;
    let mut out = String::with_capacity(xml.len() + OMML_NS_DECL.len() + 1);
    out.push_str(&xml[..insert_at]);
    out.push(' ');
    out.push_str(OMML_NS_DECL);
    out.push_str(&xml[insert_at..]);
    out
}

fn write_converted_docx(
    input_archive: &mut ZipArchive<Cursor<Vec<u8>>>,
    output_path: &Path,
    updated_document_xml: &[u8],
) -> Result<(), String> {
    if let Some(parent) = output_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| {
            format!(
                "failed to create output directory '{}': {e}",
                parent.display()
            )
        })?;
    }

    let out_file = fs::File::create(output_path)
        .map_err(|e| format!("failed to create '{}': {e}", output_path.display()))?;
    let mut writer = ZipWriter::new(out_file);

    for idx in 0..input_archive.len() {
        let mut entry = input_archive
            .by_index(idx)
            .map_err(|e| format!("failed to read ZIP entry #{idx}: {e}"))?;
        let name = entry
            .name()
            .map_err(|e| format!("invalid ZIP entry name #{idx}: {e}"))?
            .into_owned();
        let method = match entry.compression() {
            CompressionMethod::Stored => CompressionMethod::Stored,
            _ => CompressionMethod::Deflated,
        };
        let opts = SimpleFileOptions::default().compression_method(method);

        if entry.is_dir() {
            writer
                .add_directory(&name, opts)
                .map_err(|e| format!("failed to write ZIP directory '{name}': {e}"))?;
            continue;
        }

        writer
            .start_file(&name, opts)
            .map_err(|e| format!("failed to start ZIP entry '{name}': {e}"))?;

        if name == "word/document.xml" {
            writer
                .write_all(updated_document_xml)
                .map_err(|e| format!("failed to write updated word/document.xml: {e}"))?;
        } else {
            let mut buf = Vec::new();
            entry
                .read_to_end(&mut buf)
                .map_err(|e| format!("failed to read ZIP entry '{name}': {e}"))?;
            writer
                .write_all(&buf)
                .map_err(|e| format!("failed to copy ZIP entry '{name}': {e}"))?;
        }
    }

    writer
        .finish()
        .map_err(|e| format!("failed to finalize output DOCX '{}': {e}", output_path.display()))?;
    Ok(())
}

fn build_scan_report(
    source_path: PathBuf,
    located: Vec<LocatedLegacyItem>,
    dollar_items: Vec<docx_latex::ScannedLatexItem>,
    omml_count: usize,
) -> DocxScanReport {
    let mut mathtype_count = 0usize;
    let mut equation3_count = 0usize;
    let mut image_count = 0usize;
    let dollar_latex_count = dollar_items.len();
    let mut sortable_items: Vec<(usize, ScannedLegacyEquation)> =
        Vec::with_capacity(located.len() + dollar_latex_count);

    for loc in located {
        match loc.item.kind {
            LegacyEquationKind::MathType => mathtype_count += 1,
            LegacyEquationKind::Equation3 => equation3_count += 1,
            LegacyEquationKind::FormulaImage => image_count += 1,
            LegacyEquationKind::DollarLatex => {}
        }
        let sort_offset = loc
            .exclusive_run_span
            .or(loc.object_span)
            .map_or(usize::MAX, |(s, _)| s);
        sortable_items.push((sort_offset, loc.item));
    }

    for item in dollar_items {
        sortable_items.push((
            item.xml_offset,
            ScannedLegacyEquation {
                index: 0,
                rel_id: String::new(),
                target: item.raw_delimited,
                kind: LegacyEquationKind::DollarLatex,
                location_hint: item.location_hint,
            },
        ));
    }

    sortable_items.sort_by_key(|(offset, _)| *offset);
    let items: Vec<ScannedLegacyEquation> = sortable_items
        .into_iter()
        .enumerate()
        .map(|(index, (_, mut item))| {
            item.index = index;
            item
        })
        .collect();

    DocxScanReport {
        source_path,
        mathtype_count,
        equation3_count,
        image_count,
        dollar_latex_count,
        omml_count,
        items,
    }
}

fn read_relationships(
    archive: &mut ZipArchive<Cursor<Vec<u8>>>,
) -> Result<HashMap<String, String>, String> {
    let mut rels = HashMap::new();
    let Ok(rels_xml) = read_zip_entry_string(archive, "word/_rels/document.xml.rels") else {
        return Ok(rels);
    };

    let mut reader = Reader::from_str(&rels_xml);
    loop {
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) => {
                if local_name_eq(e.name().as_ref(), b"Relationship") {
                    let id = get_attr(&e, b"Id");
                    let target = get_attr(&e, b"Target");
                    if let (Some(id), Some(target)) = (id, target) {
                        rels.insert(id, target);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                return Err(format!(
                    "failed to parse word/_rels/document.xml.rels: {e}"
                ));
            }
            _ => {}
        }
    }
    Ok(rels)
}

fn read_zip_entry_bytes(
    archive: &mut ZipArchive<Cursor<Vec<u8>>>,
    entry_name: &str,
) -> Result<Vec<u8>, String> {
    let mut file = archive
        .by_name(entry_name)
        .map_err(|e| format!("missing ZIP entry '{entry_name}': {e}"))?;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf)
        .map_err(|e| format!("failed to read ZIP entry '{entry_name}': {e}"))?;
    Ok(buf)
}

fn read_zip_entry_string(
    archive: &mut ZipArchive<Cursor<Vec<u8>>>,
    entry_name: &str,
) -> Result<String, String> {
    let bytes = read_zip_entry_bytes(archive, entry_name)?;
    String::from_utf8(bytes)
        .map_err(|e| format!("ZIP entry '{entry_name}' is not valid UTF-8: {e}"))
}

fn resolve_word_target(target: &str) -> String {
    let cleaned = target.trim_start_matches('/');
    if cleaned.starts_with("word/") {
        cleaned.to_string()
    } else if let Some(stripped) = cleaned.strip_prefix("../") {
        stripped.to_string()
    } else {
        format!("word/{cleaned}")
    }
}

/// Active `<w:r>` run tracking state while scanning `word/document.xml`.
struct RunState {
    start_pos: usize,
    has_other_content: bool,
    ole_item_indices: Vec<usize>,
}

/// Active `<w:object>` tracking state while scanning `word/document.xml`.
struct ObjectState {
    start_pos: usize,
    ole_info: Option<(LegacyEquationKind, String)>,
}

/// Active `<w:drawing>` or `<w:pict>` tracking state for standalone formula images.
struct ImageContainerState {
    hint_text: String,
    rel_id: Option<String>,
}

struct XmlScanCtx<'a> {
    rels: &'a HashMap<String, String>,
    paragraph_num: usize,
    run_stack: Vec<RunState>,
    object_stack: Vec<ObjectState>,
    image_stack: Vec<ImageContainerState>,
    items: Vec<LocatedLegacyItem>,
}

fn scan_document_xml(
    xml: &str,
    rels: &HashMap<String, String>,
) -> Result<Vec<LocatedLegacyItem>, String> {
    let mut reader = Reader::from_str(xml);
    let mut ctx = XmlScanCtx {
        rels,
        paragraph_num: 0,
        run_stack: Vec::new(),
        object_stack: Vec::new(),
        image_stack: Vec::new(),
        items: Vec::new(),
    };

    loop {
        let event_start = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
        let event = reader
            .read_event()
            .map_err(|e| format!("failed to parse word/document.xml: {e}"))?;
        let event_end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);

        match event {
            Event::Start(e) => {
                let name = e.name();
                let raw_name = name.as_ref();

                if local_name_eq(raw_name, b"p") && is_word_tag(raw_name) {
                    ctx.paragraph_num += 1;
                } else if local_name_eq(raw_name, b"r") && is_word_tag(raw_name) {
                    ctx.run_stack.push(RunState {
                        start_pos: event_start,
                        has_other_content: false,
                        ole_item_indices: Vec::new(),
                    });
                } else if local_name_eq(raw_name, b"object") && is_word_tag(raw_name) {
                    ctx.object_stack.push(ObjectState {
                        start_pos: event_start,
                        ole_info: None,
                    });
                } else if ctx.object_stack.is_empty()
                    && (local_name_eq(raw_name, b"drawing") || local_name_eq(raw_name, b"pict"))
                {
                    ctx.image_stack.push(ImageContainerState {
                        hint_text: String::new(),
                        rel_id: None,
                    });
                } else {
                    mark_run_other_content(&mut ctx.run_stack, &ctx.object_stack, raw_name);
                    inspect_element(&e, &mut ctx.object_stack, &mut ctx.image_stack);
                }
            }
            Event::Empty(e) => {
                let name = e.name();
                let raw_name = name.as_ref();

                if local_name_eq(raw_name, b"p") && is_word_tag(raw_name) {
                    ctx.paragraph_num += 1;
                } else {
                    mark_run_other_content(&mut ctx.run_stack, &ctx.object_stack, raw_name);
                    inspect_element(&e, &mut ctx.object_stack, &mut ctx.image_stack);
                }
            }
            Event::End(e) => handle_scan_end_tag(e.name().as_ref(), event_end, &mut ctx),
            Event::Eof => break,
            _ => {}
        }
    }

    Ok(ctx.items)
}

fn handle_scan_end_tag(raw_name: &[u8], event_end: usize, ctx: &mut XmlScanCtx<'_>) {
    if local_name_eq(raw_name, b"object") && is_word_tag(raw_name) {
        if let Some(obj) = ctx.object_stack.pop() {
            if let Some((kind, rel_id)) = obj.ole_info {
                let target = ctx.rels.get(&rel_id).cloned().unwrap_or_default();
                let idx = ctx.items.len();
                let p_num = ctx.paragraph_num.max(1);
                let location_hint = format!("Paragraph {p_num}, Eq {}", idx + 1);
                let in_run = !ctx.run_stack.is_empty();
                ctx.items.push(LocatedLegacyItem {
                    item: ScannedLegacyEquation {
                        index: idx,
                        rel_id,
                        target,
                        kind,
                        location_hint,
                    },
                    object_span: Some((obj.start_pos, event_end)),
                    exclusive_run_span: None,
                    shared_parent_run: in_run,
                });
                if let Some(run) = ctx.run_stack.last_mut() {
                    run.ole_item_indices.push(idx);
                }
            } else if let Some(run) = ctx.run_stack.last_mut() {
                run.has_other_content = true;
            }
        }
    } else if local_name_eq(raw_name, b"r") && is_word_tag(raw_name) {
        if let Some(run) = ctx.run_stack.pop()
            && !run.has_other_content
            && run.ole_item_indices.len() == 1
            && let Some(&item_idx) = run.ole_item_indices.first()
            && let Some(loc) = ctx.items.get_mut(item_idx)
        {
            loc.exclusive_run_span = Some((run.start_pos, event_end));
            loc.shared_parent_run = false;
        }
    } else if ctx.object_stack.is_empty()
        && (local_name_eq(raw_name, b"drawing") || local_name_eq(raw_name, b"pict"))
        && let Some(img) = ctx.image_stack.pop()
        && let Some(rel_id) = img.rel_id
    {
        let target = ctx.rels.get(&rel_id).cloned().unwrap_or_default();
        if is_likely_formula_image(&target, &img.hint_text) {
            let idx = ctx.items.len();
            let p_num = ctx.paragraph_num.max(1);
            ctx.items.push(LocatedLegacyItem {
                item: ScannedLegacyEquation {
                    index: idx,
                    rel_id,
                    target,
                    kind: LegacyEquationKind::FormulaImage,
                    location_hint: format!("Paragraph {p_num}, Img {}", idx + 1),
                },
                object_span: None,
                exclusive_run_span: None,
                shared_parent_run: false,
            });
        }
    }
}

fn mark_run_other_content(
    run_stack: &mut [RunState],
    object_stack: &[ObjectState],
    raw_tag: &[u8],
) {
    if !object_stack.is_empty() {
        return;
    }
    let Some(run) = run_stack.last_mut() else {
        return;
    };
    // Direct children of <w:r> other than <w:rPr> and its descendants count as sibling content.
    if local_name_eq(raw_tag, b"t")
        || local_name_eq(raw_tag, b"br")
        || local_name_eq(raw_tag, b"tab")
        || local_name_eq(raw_tag, b"drawing")
        || local_name_eq(raw_tag, b"pict")
        || local_name_eq(raw_tag, b"sym")
    {
        run.has_other_content = true;
    }
}

fn inspect_element(
    e: &BytesStart<'_>,
    object_stack: &mut [ObjectState],
    image_stack: &mut [ImageContainerState],
) {
    let name = e.name();
    let raw_name = name.as_ref();

    if let Some(obj) = object_stack.last_mut() {
        if local_name_eq(raw_name, b"OLEObject") {
            let prog_id = get_attr(e, b"ProgID").unwrap_or_default();
            if let Some(kind) = classify_ole_prog_id(&prog_id)
                && let Some(rel_id) = get_attr(e, b"r:id").or_else(|| get_attr(e, b"id"))
            {
                obj.ole_info = Some((kind, rel_id));
            }
        }
        return;
    }

    if let Some(img) = image_stack.last_mut() {
        if local_name_eq(raw_name, b"docPr") || local_name_eq(raw_name, b"cNvPr") {
            for attr_key in [b"name".as_slice(), b"descr".as_slice(), b"title".as_slice()] {
                if let Some(val) = get_attr(e, attr_key) {
                    img.hint_text.push(' ');
                    img.hint_text.push_str(&val);
                }
            }
        } else if local_name_eq(raw_name, b"blip") {
            if let Some(rel_id) = get_attr(e, b"r:embed").or_else(|| get_attr(e, b"embed")) {
                img.rel_id = Some(rel_id);
            }
        } else if local_name_eq(raw_name, b"imagedata") {
            if let Some(title) = get_attr(e, b"o:title").or_else(|| get_attr(e, b"title")) {
                img.hint_text.push(' ');
                img.hint_text.push_str(&title);
            }
            if let Some(rel_id) = get_attr(e, b"r:id").or_else(|| get_attr(e, b"id")) {
                img.rel_id = Some(rel_id);
            }
        } else if local_name_eq(raw_name, b"shape")
            && let Some(alt) = get_attr(e, b"alt").or_else(|| get_attr(e, b"o:title"))
        {
            img.hint_text.push(' ');
            img.hint_text.push_str(&alt);
        }
    }
}

fn classify_ole_prog_id(prog_id: &str) -> Option<LegacyEquationKind> {
    let lower = prog_id.trim().to_ascii_lowercase();
    if lower.starts_with("equation.dsmt") || lower.contains("mathtype") {
        Some(LegacyEquationKind::MathType)
    } else if lower == "equation.3" || lower == "equation.2" || lower == "equation" {
        Some(LegacyEquationKind::Equation3)
    } else {
        None
    }
}

fn is_likely_formula_image(target: &str, hint_text: &str) -> bool {
    if Path::new(target).extension().is_some_and(|ext| {
        ext.eq_ignore_ascii_case("wmf") || ext.eq_ignore_ascii_case("emf")
    }) {
        return true;
    }
    let lower_hint = hint_text.to_ascii_lowercase();
    lower_hint.contains("equation")
        || lower_hint.contains("formula")
        || lower_hint.contains("mathtype")
        || lower_hint.contains("math")
}

fn is_word_tag(raw_name: &[u8]) -> bool {
    raw_name.starts_with(b"w:") || !raw_name.contains(&b':')
}

fn local_name_eq(raw_name: &[u8], expected: &[u8]) -> bool {
    let local = match raw_name.iter().rposition(|&b| b == b':') {
        Some(colon) => raw_name.get(colon + 1..).unwrap_or(raw_name),
        None => raw_name,
    };
    local == expected
}

fn get_attr(e: &BytesStart<'_>, target_key: &[u8]) -> Option<String> {
    let target_has_ns = target_key.contains(&b':');
    for attr in e.attributes().flatten() {
        let key = attr.key.as_ref();
        let matched = if target_has_ns {
            key == target_key
        } else {
            local_name_eq(key, target_key)
        };
        if matched {
            return attr.unescape_value().ok().map(std::borrow::Cow::into_owned);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_path(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        std::env::temp_dir().join(format!(
            "openmath_{label}_{}_{nanos}.docx",
            std::process::id()
        ))
    }

    /// Builds a genuine OLE2 Compound Binary File containing an `"Equation Native"` stream
    /// encoding `\frac{a}{b}` in MTEF v5 with a 28-byte `EQNOLEFILEHDR`.
    fn build_fraction_ole_bytes() -> Result<Vec<u8>, String> {
        // MTEF v5 header: version=5, platform=1 (Win), product=0 (MathType), ver=6.9
        let mut mtef = vec![5, 1, 0, 6, 9];
        mtef.extend_from_slice(b"DSMT4\0");
        mtef.push(1); // inline

        // Root LINE -> TMPL(tmFRACT) -> LINE('a') + LINE('b') -> END
        mtef.extend_from_slice(&[1, 0]); // REC_LINE, non-null
        mtef.extend_from_slice(&[3, 0, 14, 0, 0]); // REC_TMPL, opts=0, TM_FRACT=14, var=0, tmpl_opts=0
        // Numerator LINE: 'a'
        mtef.extend_from_slice(&[1, 0, 2, 0, 131, b'a', 0, 0]);
        // Denominator LINE: 'b'
        mtef.extend_from_slice(&[1, 0, 2, 0, 131, b'b', 0, 0]);
        mtef.push(0); // END TMPL
        mtef.push(0); // END LINE
        mtef.push(0); // END root

        let mut eqn_native = Vec::with_capacity(28 + mtef.len());
        eqn_native.extend_from_slice(&28u16.to_le_bytes());
        eqn_native.extend_from_slice(&0x0002_0000u32.to_le_bytes());
        eqn_native.extend_from_slice(&0xC100u16.to_le_bytes());
        eqn_native.extend_from_slice(&u32::try_from(mtef.len()).unwrap_or(0).to_le_bytes());
        eqn_native.extend_from_slice(&[0u8; 16]);
        eqn_native.extend_from_slice(&mtef);

        let mut ole_cursor = Cursor::new(Vec::new());
        {
            let mut comp = cfb::CompoundFile::create(&mut ole_cursor)
                .map_err(|e| format!("cfb create failed: {e}"))?;
            let mut stream = comp
                .create_stream("/Equation Native")
                .map_err(|e| format!("cfb create_stream failed: {e}"))?;
            stream
                .write_all(&eqn_native)
                .map_err(|e| format!("cfb write failed: {e}"))?;
        }
        Ok(ole_cursor.into_inner())
    }

    fn build_synthetic_docx(path: &Path) -> Result<(), String> {
        let ole_bytes = build_fraction_ole_bytes()?;

        let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Default Extension="bin" ContentType="application/vnd.openxmlformats-officedocument.oleObject"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#;

        let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

        let doc_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId5" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject" Target="embeddings/oleObject1.bin"/>
</Relationships>"#;

        let document_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:v="urn:schemas-microsoft-com:vml">
  <w:body>
    <w:p>
      <w:r><w:t>Formula: </w:t></w:r>
      <w:r>
        <w:object w:dxaOrig="600" w:dyaOrig="400">
          <v:shape id="_x0000_i1025" style="width:30pt;height:20pt"/>
          <o:OLEObject Type="Embed" ProgID="Equation.DSMT4" ShapeID="_x0000_i1025" DrawAspect="Content" r:id="rId5"/>
        </w:object>
      </w:r>
    </w:p>
  </w:body>
</w:document>"#;

        let file = fs::File::create(path).map_err(|e| format!("create docx failed: {e}"))?;
        let mut zip = ZipWriter::new(file);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        for (name, data) in [
            ("[Content_Types].xml", content_types.as_bytes()),
            ("_rels/.rels", root_rels.as_bytes()),
            ("word/_rels/document.xml.rels", doc_rels.as_bytes()),
            ("word/document.xml", document_xml.as_bytes()),
            ("word/embeddings/oleObject1.bin", ole_bytes.as_slice()),
        ] {
            zip.start_file(name, opts)
                .map_err(|e| format!("zip start_file '{name}' failed: {e}"))?;
            zip.write_all(data)
                .map_err(|e| format!("zip write '{name}' failed: {e}"))?;
        }

        zip.finish().map_err(|e| format!("zip finish failed: {e}"))?;
        Ok(())
    }

    #[test]
    fn scans_and_converts_synthetic_docx_end_to_end() -> Result<(), String> {
        let input_path = unique_temp_path("in");
        let output_path = unique_temp_path("out");

        build_synthetic_docx(&input_path)?;

        // 1. Scan
        let scan = scan_docx(&input_path)?;
        assert_eq!(scan.mathtype_count, 1);
        assert_eq!(scan.equation3_count, 0);
        assert_eq!(scan.image_count, 0);
        assert_eq!(scan.dollar_latex_count, 0);
        assert_eq!(scan.items.len(), 1);
        assert_eq!(scan.items[0].rel_id, "rId5");
        assert_eq!(scan.items[0].target, "embeddings/oleObject1.bin");
        assert_eq!(scan.items[0].kind, LegacyEquationKind::MathType);

        // 2. Convert
        let report = convert_docx(
            &input_path,
            &output_path,
            &DocxConvertOptions {
                convert_vni: true,
                keep_originals: false,
                ..DocxConvertOptions::default()
            },
        )?;
        assert_eq!(report.converted_count, 1);
        assert_eq!(report.review_count, 0);
        assert_eq!(report.results.len(), 1);
        assert_eq!(
            report.results[0].status,
            ConvertedItemStatus::Converted {
                latex: "\\frac{a}{b}".to_string()
            }
        );

        // 3. Verify output DOCX is a valid ZIP and word/document.xml has native <m:oMath> & <m:f>
        let out_bytes = fs::read(&output_path).map_err(|e| format!("read output failed: {e}"))?;
        let mut out_zip = ZipArchive::new(Cursor::new(out_bytes))
            .map_err(|e| format!("open output zip failed: {e}"))?;
        let out_doc_xml = read_zip_entry_string(&mut out_zip, "word/document.xml")?;

        assert!(out_doc_xml.contains(OMML_NS_DECL));
        assert!(out_doc_xml.contains("<m:oMath"));
        assert!(out_doc_xml.contains("<m:f>"));
        assert!(out_doc_xml.contains("<m:num>"));
        assert!(out_doc_xml.contains("<m:den>"));
        assert!(!out_doc_xml.contains("<w:object"));
        assert!(out_doc_xml.contains("<w:t>Formula: </w:t>"));

        // Verify other ZIP parts were preserved verbatim.
        let _ = read_zip_entry_string(&mut out_zip, "[Content_Types].xml")?;
        let _ = read_zip_entry_string(&mut out_zip, "_rels/.rels")?;

        let _ = fs::remove_file(&input_path);
        let _ = fs::remove_file(&output_path);
        Ok(())
    }

    #[test]
    fn keep_originals_preserves_ole_object_alongside_omml() -> Result<(), String> {
        let input_path = unique_temp_path("keep_in");
        let output_path = unique_temp_path("keep_out");

        build_synthetic_docx(&input_path)?;
        let report = convert_docx(
            &input_path,
            &output_path,
            &DocxConvertOptions {
                convert_vni: true,
                keep_originals: true,
                ..DocxConvertOptions::default()
            },
        )?;
        assert_eq!(report.converted_count, 1);

        let out_bytes = fs::read(&output_path).map_err(|e| format!("read output failed: {e}"))?;
        let mut out_zip = ZipArchive::new(Cursor::new(out_bytes))
            .map_err(|e| format!("open output zip failed: {e}"))?;
        let out_doc_xml = read_zip_entry_string(&mut out_zip, "word/document.xml")?;

        assert!(out_doc_xml.contains("<w:object"));
        assert!(out_doc_xml.contains("<m:oMath"));
        assert!(out_doc_xml.contains("<m:f>"));

        let _ = fs::remove_file(&input_path);
        let _ = fs::remove_file(&output_path);
        Ok(())
    }

    #[test]
    fn scans_equation3_and_formula_image_and_marks_unconvertible_for_review() -> Result<(), String>
    {
        let input_path = unique_temp_path("mixed_in");
        let output_path = unique_temp_path("mixed_out");

        let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Default Extension="bin" ContentType="application/vnd.openxmlformats-officedocument.oleObject"/>
  <Default Extension="wmf" ContentType="image/x-wmf"/>
</Types>"#;

        let doc_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId10" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject" Target="embeddings/corrupt.bin"/>
  <Relationship Id="rId11" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/formula1.wmf"/>
</Relationships>"#;

        let document_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:v="urn:schemas-microsoft-com:vml">
  <w:body>
    <w:p>
      <w:r>
        <w:object>
          <o:OLEObject Type="Embed" ProgID="Equation.3" r:id="rId10"/>
        </w:object>
      </w:r>
    </w:p>
    <w:p>
      <w:r>
        <w:pict>
          <v:shape alt="Equation 2">
            <v:imagedata r:id="rId11"/>
          </v:shape>
        </w:pict>
      </w:r>
    </w:p>
  </w:body>
</w:document>"#;

        let file =
            fs::File::create(&input_path).map_err(|e| format!("create mixed docx failed: {e}"))?;
        let mut zip = ZipWriter::new(file);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, data) in [
            ("[Content_Types].xml", content_types.as_bytes()),
            ("word/_rels/document.xml.rels", doc_rels.as_bytes()),
            ("word/document.xml", document_xml.as_bytes()),
            ("word/embeddings/corrupt.bin", b"not-a-valid-ole2".as_slice()),
            ("word/media/formula1.wmf", b"fake-wmf".as_slice()),
        ] {
            zip.start_file(name, opts)
                .map_err(|e| format!("zip start '{name}' failed: {e}"))?;
            zip.write_all(data)
                .map_err(|e| format!("zip write '{name}' failed: {e}"))?;
        }
        zip.finish().map_err(|e| format!("zip finish failed: {e}"))?;

        let scan = scan_docx(&input_path)?;
        assert_eq!(scan.mathtype_count, 0);
        assert_eq!(scan.equation3_count, 1);
        assert_eq!(scan.image_count, 1);
        assert_eq!(scan.items.len(), 2);

        let report = convert_docx(&input_path, &output_path, &DocxConvertOptions::default())?;
        assert_eq!(report.converted_count, 0);
        assert_eq!(report.review_count, 2);
        assert!(matches!(
            report.results[0].status,
            ConvertedItemStatus::NeedsReview { .. }
        ));
        assert!(matches!(
            report.results[1].status,
            ConvertedItemStatus::NeedsReview { .. }
        ));

        let _ = fs::remove_file(&input_path);
        let _ = fs::remove_file(&output_path);
        Ok(())
    }

    fn build_custom_docx(path: &Path, document_xml: &str) -> Result<(), String> {
        let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-officedocument.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#;

        let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

        let file = fs::File::create(path).map_err(|e| format!("create custom docx failed: {e}"))?;
        let mut zip = ZipWriter::new(file);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, data) in [
            ("[Content_Types].xml", content_types.as_bytes()),
            ("_rels/.rels", root_rels.as_bytes()),
            ("word/document.xml", document_xml.as_bytes()),
        ] {
            zip.start_file(name, opts)
                .map_err(|e| format!("zip start '{name}' failed: {e}"))?;
            zip.write_all(data)
                .map_err(|e| format!("zip write '{name}' failed: {e}"))?;
        }
        zip.finish().map_err(|e| format!("zip finish failed: {e}"))?;
        Ok(())
    }

    #[test]
    fn docx_end_to_end_dollar_latex_currency_malformed_and_omml_round_trip() -> Result<(), String> {
        let input_path = unique_temp_path("latex_in");
        let omml_path = unique_temp_path("latex_omml");
        let reversed_path = unique_temp_path("latex_rev");
        let roundtrip_path = unique_temp_path("latex_rt");

        let document_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <w:p>
      <w:pPr><w:pStyle w:val="Normal"/></w:pPr>
      <w:r><w:t xml:space="preserve">Split: </w:t></w:r>
      <w:r><w:t>$</w:t></w:r>
      <w:r><w:t>a</w:t></w:r>
      <w:r><w:t>/b$</w:t></w:r>
      <w:r><w:t xml:space="preserve"> costs $50 or \$100.</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t>$$\frac{x}{y}$$</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t>Broken: $\frac{a}{$</w:t></w:r>
    </w:p>
  </w:body>
</w:document>"#;

        build_custom_docx(&input_path, document_xml)?;

        // 1. Scan detects 3 DollarLatex items ($a/b$, $$\frac{x}{y}$$, $\frac{a}{$) and ignores $50 / \$100.
        let scan = scan_docx(&input_path)?;
        assert_eq!(scan.dollar_latex_count, 3);
        assert_eq!(scan.omml_count, 0);
        assert_eq!(scan.items.len(), 3);
        assert!(
            scan.items
                .iter()
                .all(|item| item.kind == LegacyEquationKind::DollarLatex)
        );

        // 2. Forward convert: 2 converted, 1 malformed flagged NeedsReview.
        let fwd = convert_docx(&input_path, &omml_path, &DocxConvertOptions::default())?;
        assert_eq!(fwd.converted_count, 2);
        assert_eq!(fwd.review_count, 1);
        assert!(matches!(
            fwd.results[2].status,
            ConvertedItemStatus::NeedsReview { .. }
        ));

        let omml_scan = scan_docx(&omml_path)?;
        assert_eq!(omml_scan.omml_count, 2);
        // Only the unconvertible malformed `$\frac{a}{$` remains as DollarLatex.
        assert_eq!(omml_scan.dollar_latex_count, 1);

        let out_bytes = fs::read(&omml_path).map_err(|e| format!("read omml docx failed: {e}"))?;
        let mut out_zip = ZipArchive::new(Cursor::new(out_bytes))
            .map_err(|e| format!("open omml zip failed: {e}"))?;
        let omml_doc_xml = read_zip_entry_string(&mut out_zip, "word/document.xml")?;
        assert!(omml_doc_xml.contains(OMML_NS_DECL));
        assert!(omml_doc_xml.contains("<m:oMath"));
        assert!(omml_doc_xml.contains("<m:oMathPara"));
        assert!(omml_doc_xml.contains(r"costs $50 or \$100."));
        assert!(omml_doc_xml.contains(r"Broken: $\frac{a}{$"));

        // 3. Reverse convert OMML -> $...$ / $$...$$ (with convert_dollar_latex disabled).
        let rev_opts = DocxConvertOptions {
            convert_dollar_latex: false,
            reverse_omml_to_latex: true,
            ..DocxConvertOptions::default()
        };
        let rev = convert_docx(&omml_path, &reversed_path, &rev_opts)?;
        assert_eq!(rev.converted_count, 2);
        assert_eq!(rev.review_count, 0);

        let rev_bytes =
            fs::read(&reversed_path).map_err(|e| format!("read reversed docx failed: {e}"))?;
        let mut rev_zip = ZipArchive::new(Cursor::new(rev_bytes))
            .map_err(|e| format!("open reversed zip failed: {e}"))?;
        let rev_doc_xml = read_zip_entry_string(&mut rev_zip, "word/document.xml")?;
        assert!(!rev_doc_xml.contains("<m:oMath"));
        assert!(rev_doc_xml.contains("$$\\frac{x}{y}$$"));

        // 4. Round-trip back from reversed $...$ / $$...$$ -> OMML.
        let rt = convert_docx(
            &reversed_path,
            &roundtrip_path,
            &DocxConvertOptions::default(),
        )?;
        assert_eq!(rt.converted_count, 2);
        assert_eq!(rt.review_count, 1); // broken `$\frac{a}{$` still flagged
        let rt_scan = scan_docx(&roundtrip_path)?;
        assert_eq!(rt_scan.omml_count, 2);

        let _ = fs::remove_file(&input_path);
        let _ = fs::remove_file(&omml_path);
        let _ = fs::remove_file(&reversed_path);
        let _ = fs::remove_file(&roundtrip_path);
        Ok(())
    }

    #[test]
    fn docx_flags_empty_omml_as_needs_review_when_reversing() -> Result<(), String> {
        let input_path = unique_temp_path("bad_omml_in");
        let output_path = unique_temp_path("bad_omml_out");

        let document_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">
  <w:body>
    <w:p>
      <m:oMath/>
    </w:p>
  </w:body>
</w:document>"#;

        build_custom_docx(&input_path, document_xml)?;
        let report = convert_docx(
            &input_path,
            &output_path,
            &DocxConvertOptions {
                convert_dollar_latex: false,
                reverse_omml_to_latex: true,
                ..DocxConvertOptions::default()
            },
        )?;
        assert_eq!(report.converted_count, 0);
        assert_eq!(report.review_count, 1);
        assert!(matches!(
            report.results[0].status,
            ConvertedItemStatus::NeedsReview { .. }
        ));

        let _ = fs::remove_file(&input_path);
        let _ = fs::remove_file(&output_path);
        Ok(())
    }
}
