//! Pure-Rust binary decoder for MathType and Microsoft Equation 3.0 MTEF streams (v2, v3, v5).
//!
//! Supports extracting the `"Equation Native"` stream from OLE2 Compound Binary Files (`.bin`)
//! via `cfb`, stripping the 28-byte `EQNOLEFILEHDR` prefix when present, and decoding MTEF
//! binary records into the domain [`MathNode`] AST.

use std::collections::HashMap;
use std::io::{Cursor, Read};

use openmath_domain::{
    DelimiterKind, EnclosureKind, MathNode, MatrixKind, NaryOperator, StackPosition, TextStyle,
};

use crate::vni::vni_to_unicode;

/// Maximum recursive nesting depth for MTEF container records (prevents stack overflow on malformed input).
const MAX_RECURSION_DEPTH: usize = 64;

/// Size in bytes of the Microsoft `EQNOLEFILEHDR` prefix in `"Equation Native"` streams.
const EQN_OLE_HEADER_SIZE: usize = 28;

// MTEF record tags.
const REC_END: u8 = 0;
const REC_LINE: u8 = 1;
const REC_CHAR: u8 = 2;
const REC_TMPL: u8 = 3;
const REC_PILE: u8 = 4;
const REC_MATRIX: u8 = 5;
const REC_EMBELL: u8 = 6;
const REC_RULER: u8 = 7;
const REC_FONT_STYLE_DEF: u8 = 8;
const REC_SIZE: u8 = 9;
const REC_FULL: u8 = 10;
const REC_SUB: u8 = 11;
const REC_SUB2: u8 = 12;
const REC_SYM: u8 = 13;
const REC_SUBSYM: u8 = 14;
const REC_COLOR: u8 = 15;
const REC_COLOR_DEF: u8 = 16;
const REC_FONT_DEF: u8 = 17;
const REC_EQN_PREFS: u8 = 18;
const REC_ENCODING_DEF: u8 = 19;
const REC_FUTURE_LEGACY: u8 = 20;
const REC_FUTURE: u8 = 100;

// Common record option flags.
const OPT_NUDGE: u8 = 0x08;

// LINE option flags.
const OPT_LINE_NULL: u8 = 0x01;
const OPT_LP_RULER: u8 = 0x02;
const OPT_LINE_LSPACE: u8 = 0x04;

// CHAR option flags.
const OPT_CHAR_EMBELL: u8 = 0x01;
const OPT_CHAR_ENC_CHAR_8: u8 = 0x04;
const OPT_CHAR_ENC_CHAR_16: u8 = 0x10;
const OPT_CHAR_ENC_NO_MTCODE: u8 = 0x20;

// MTEF template selectors (0..=40).
const TM_ANGLE: u8 = 0;
const TM_PAREN: u8 = 1;
const TM_BRACE: u8 = 2;
const TM_BRACK: u8 = 3;
const TM_BAR: u8 = 4;
const TM_DBAR: u8 = 5;
const TM_FLOOR: u8 = 6;
const TM_CEIL: u8 = 7;
const TM_LBLB: u8 = 8;
const TM_RBRB: u8 = 9;
const TM_RBLB: u8 = 10;
const TM_LBRP: u8 = 11;
const TM_LPRB: u8 = 12;
const TM_ROOT: u8 = 13;
const TM_FRACT: u8 = 14;
const TM_UBAR: u8 = 15;
const TM_OBAR: u8 = 16;
const TM_ARROW: u8 = 17;
const TM_INTEG: u8 = 18;
const TM_SUM: u8 = 19;
const TM_PROD: u8 = 20;
const TM_COPROD: u8 = 21;
const TM_UNION: u8 = 22;
const TM_INTER: u8 = 23;
const TM_INTOP: u8 = 24;
const TM_SUMOP: u8 = 25;
const TM_LIM: u8 = 26;
const TM_HBRACE: u8 = 27;
const TM_HBRACK: u8 = 28;
const TM_LDIV: u8 = 29;
const TM_SUB: u8 = 30;
const TM_SUP: u8 = 31;
const TM_SUBSUP: u8 = 32;
const TM_DIRAC: u8 = 33;
const TM_VEC: u8 = 34;
const TM_TILDE: u8 = 35;
const TM_HAT: u8 = 36;
const TM_ARC: u8 = 37;
const TM_STRIKE: u8 = 39;
const TM_BOX: u8 = 40;
const TM_SLFRACT_COMPAT: u8 = 41;

// Logical typeface indices (positive after subtracting 128 bias).
const FN_TEXT: i32 = 1;
const FN_FUNCTION: i32 = 2;
const FN_VARIABLE: i32 = 3;
const FN_LCGREEK: i32 = 4;
const FN_UCGREEK: i32 = 5;
const FN_SYMBOL: i32 = 6;
const FN_VECTOR: i32 = 7;
const FN_NUMBER: i32 = 8;
const FN_MTEXTRA: i32 = 11;
const FN_TEXT_FE: i32 = 12;
const FN_SPACE: i32 = 24;

/// Extracts the `"Equation Native"` binary stream from an OLE2 Compound Binary File (`.bin`).
pub fn extract_mtef_from_ole(ole_bytes: &[u8]) -> Result<Vec<u8>, String> {
    let cursor = Cursor::new(ole_bytes);
    let mut comp = cfb::CompoundFile::open(cursor)
        .map_err(|e| format!("failed to open OLE2 compound file: {e}"))?;

    let stream_path = find_equation_native_stream_path(&comp)
        .ok_or_else(|| "OLE2 container does not contain an 'Equation Native' stream".to_string())?;

    let mut stream = comp
        .open_stream(&stream_path)
        .map_err(|e| format!("failed to open '{stream_path}' stream: {e}"))?;

    let mut data = Vec::new();
    stream
        .read_to_end(&mut data)
        .map_err(|e| format!("failed to read '{stream_path}' stream: {e}"))?;

    if data.is_empty() {
        return Err("'Equation Native' stream is empty".to_string());
    }
    Ok(data)
}

fn find_equation_native_stream_path(comp: &cfb::CompoundFile<Cursor<&[u8]>>) -> Option<String> {
    for candidate in ["/Equation Native", "Equation Native"] {
        if comp.exists(candidate) {
            return Some(candidate.to_string());
        }
    }
    for entry in comp.walk() {
        if entry.is_stream() && entry.name().eq_ignore_ascii_case("Equation Native") {
            return Some(entry.path().to_string_lossy().into_owned());
        }
    }
    None
}

/// Decodes an `"Equation Native"` stream (with optional 28-byte `EQNOLEFILEHDR`) or raw MTEF v2/v3/v5
/// stream into a domain [`MathNode`] AST.
pub fn decode_equation_native(bytes: &[u8], convert_vni: bool) -> Result<MathNode, String> {
    if bytes.is_empty() {
        return Err("empty MTEF input".to_string());
    }

    let payload = strip_eqn_ole_header(bytes);
    if payload.len() < 5 {
        return Err(format!(
            "MTEF stream too short ({} bytes, expected at least 5-byte header)",
            payload.len()
        ));
    }

    let mut parser = MtefParser::new(payload, convert_vni)?;
    parser.parse_root()
}

/// Strips the 28-byte Microsoft `EQNOLEFILEHDR` if present, otherwise returns the slice unchanged.
fn strip_eqn_ole_header(bytes: &[u8]) -> &[u8] {
    let first = bytes.first().copied().unwrap_or(0);
    if matches!(first, 2 | 3 | 5) {
        return bytes;
    }

    if bytes.len() >= EQN_OLE_HEADER_SIZE {
        let cb_hdr_u16 = read_u16_at(bytes, 0).unwrap_or(0);
        let cb_hdr_u32 = read_u32_at(bytes, 0).unwrap_or(0);
        if usize::from(cb_hdr_u16) == EQN_OLE_HEADER_SIZE
            || cb_hdr_u32 as usize == EQN_OLE_HEADER_SIZE
        {
            let cb_object = read_u32_at(bytes, 8).unwrap_or(0) as usize;
            let rest = &bytes[EQN_OLE_HEADER_SIZE..];
            if cb_object > 0 && cb_object <= rest.len() {
                return &rest[..cb_object];
            }
            return rest;
        }
    }

    bytes
}

fn read_u16_at(bytes: &[u8], offset: usize) -> Option<u16> {
    let end = offset.checked_add(2)?;
    let slice = bytes.get(offset..end)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_at(bytes: &[u8], offset: usize) -> Option<u32> {
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// Font classification derived from `FONT_DEF` / `FONT` records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FontFamilyKind {
    Standard,
    Symbol,
    MtExtra,
    Vni,
}

impl FontFamilyKind {
    fn from_name(name: &str) -> Self {
        let lower = name.to_ascii_lowercase();
        if lower == "symbol" || lower.contains("symbol") {
            Self::Symbol
        } else if lower.contains("mt extra") || lower.contains("mtextra") {
            Self::MtExtra
        } else if lower.starts_with("vni-") || lower.starts_with("vni ") || lower == "vni" {
            Self::Vni
        } else {
            Self::Standard
        }
    }
}

/// Parsed item from a `LINE` or `TMPL` subobject list.
enum ParsedRecord {
    /// A `LINE` slot: `None` indicates `OPT_LINE_NULL` (explicitly absent slot).
    Slot(Option<MathNode>),
    /// A regular decoded math node (`CHAR`, `TMPL`, `PILE`, `MATRIX`).
    Node(MathNode),
    /// A subscript / superscript template that attaches to the preceding node in the enclosing `LINE`.
    PostfixScript {
        subscript: Option<MathNode>,
        superscript: Option<MathNode>,
    },
    /// A standalone embellishment attaching to the preceding node.
    Embell(u8),
    /// Metadata / style record that produces no AST node.
    Meta,
}

struct MtefParser<'a> {
    data: &'a [u8],
    pos: usize,
    version: u8,
    convert_vni: bool,
    /// Font definitions indexed by 1-based index (in v5) or typeface index (in v2/v3).
    fonts: HashMap<i32, FontFamilyKind>,
    next_font_def_id: i32,
}

impl<'a> MtefParser<'a> {
    fn new(data: &'a [u8], convert_vni: bool) -> Result<Self, String> {
        let mut parser = Self {
            data,
            pos: 0,
            version: 0,
            convert_vni,
            fonts: HashMap::new(),
            next_font_def_id: 1,
        };
        parser.parse_header()?;
        Ok(parser)
    }

    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    fn read_u8(&mut self) -> Result<u8, String> {
        let byte = self
            .data
            .get(self.pos)
            .copied()
            .ok_or_else(|| format!("unexpected EOF at offset {}", self.pos))?;
        self.pos += 1;
        Ok(byte)
    }

    fn peek_u8(&self) -> Option<u8> {
        self.data.get(self.pos).copied()
    }

    fn read_u16_le(&mut self) -> Result<u16, String> {
        let b0 = self.read_u8()?;
        let b1 = self.read_u8()?;
        Ok(u16::from_le_bytes([b0, b1]))
    }

    fn read_i16_le(&mut self) -> Result<i16, String> {
        let b0 = self.read_u8()?;
        let b1 = self.read_u8()?;
        Ok(i16::from_le_bytes([b0, b1]))
    }

    fn skip_bytes(&mut self, count: usize) -> Result<(), String> {
        let end = self
            .pos
            .checked_add(count)
            .ok_or_else(|| "integer overflow skipping MTEF bytes".to_string())?;
        if end > self.data.len() {
            return Err(format!(
                "unexpected EOF skipping {count} bytes at offset {}",
                self.pos
            ));
        }
        self.pos = end;
        Ok(())
    }

    fn read_cstring(&mut self) -> Result<String, String> {
        let start = self.pos;
        while let Some(&b) = self.data.get(self.pos) {
            self.pos += 1;
            if b == 0 {
                let raw = self.data.get(start..self.pos - 1).unwrap_or(&[]);
                return Ok(String::from_utf8_lossy(raw).into_owned());
            }
        }
        Err(format!("unterminated C-string starting at offset {start}"))
    }

    /// Reads an MTEF v5 unsigned integer (1 byte if `< 255`, else `0xFF` followed by `u16` LE).
    fn read_unsigned_int(&mut self) -> Result<u16, String> {
        let b = self.read_u8()?;
        if b == 0xFF {
            self.read_u16_le()
        } else {
            Ok(u16::from(b))
        }
    }

    /// Reads an MTEF signed integer (1 byte biased by +128 if `< 255`, else `0xFF` + `i16` LE).
    fn read_signed_int(&mut self) -> Result<i32, String> {
        let b = self.read_u8()?;
        if self.version >= 5 && b == 0xFF {
            Ok(i32::from(self.read_i16_le()?))
        } else {
            Ok(i32::from(b) - 128)
        }
    }

    fn skip_nudge(&mut self) -> Result<(), String> {
        let dx = self.read_u8()?;
        let dy = self.read_u8()?;
        if dx == 128 && dy == 128 {
            self.skip_bytes(4)?;
        }
        Ok(())
    }

    fn parse_header(&mut self) -> Result<(), String> {
        let version = self.read_u8()?;
        if !matches!(version, 2 | 3 | 5) {
            return Err(format!(
                "unsupported MTEF version {version} (expected 2, 3, or 5)"
            ));
        }
        self.version = version;
        // platform, product, prod_ver, prod_subver
        self.skip_bytes(4)?;

        if self.version >= 5 {
            let _app_key = self.read_cstring()?;
            let _inline_options = self.read_u8()?;
        }
        Ok(())
    }

    /// Reads the next record tag and its options byte (v5) or high-nibble options (v2/v3).
    fn read_tag_and_options(&mut self) -> Result<(u8, u8), String> {
        let raw_tag = self.read_u8()?;
        if self.version >= 5 {
            let options = match raw_tag {
                REC_LINE | REC_CHAR | REC_TMPL | REC_PILE | REC_MATRIX | REC_EMBELL => {
                    self.read_u8()?
                }
                _ => 0,
            };
            Ok((raw_tag, options))
        } else {
            let rec_type = raw_tag & 0x0F;
            let options = (raw_tag & 0xF0) >> 4;
            Ok((rec_type, options))
        }
    }

    fn parse_root(&mut self) -> Result<MathNode, String> {
        let mut nodes = Vec::new();
        while self.remaining() > 0 {
            let (rec_type, options) = self.read_tag_and_options()?;
            if rec_type == REC_END {
                break;
            }
            let parsed = self.parse_record(rec_type, options, 0)?;
            apply_parsed_record(&mut nodes, parsed);
        }

        let merged = merge_adjacent_nodes(nodes, self.convert_vni);
        Ok(simplify_nodes(merged))
    }

    fn parse_record(
        &mut self,
        rec_type: u8,
        options: u8,
        depth: usize,
    ) -> Result<ParsedRecord, String> {
        if depth >= MAX_RECURSION_DEPTH {
            return Err(format!(
                "MTEF nesting exceeded maximum depth ({MAX_RECURSION_DEPTH})"
            ));
        }

        match rec_type {
            REC_LINE => self.parse_line(options, depth + 1),
            REC_CHAR => self.parse_char(options, depth + 1),
            REC_TMPL => self.parse_template(options, depth + 1),
            REC_PILE => self.parse_pile(options, depth + 1),
            REC_MATRIX => self.parse_matrix(options, depth + 1),
            REC_EMBELL => self.parse_embell(options),
            REC_RULER => {
                self.skip_ruler()?;
                Ok(ParsedRecord::Meta)
            }
            REC_FONT_STYLE_DEF => {
                self.parse_font_style_def()?;
                Ok(ParsedRecord::Meta)
            }
            REC_SIZE => {
                self.skip_size()?;
                Ok(ParsedRecord::Meta)
            }
            REC_FULL | REC_SUB | REC_SUB2 | REC_SYM | REC_SUBSYM => Ok(ParsedRecord::Meta),
            REC_COLOR => {
                let _color_idx = self.read_unsigned_int()?;
                Ok(ParsedRecord::Meta)
            }
            REC_COLOR_DEF => {
                self.skip_color_def()?;
                Ok(ParsedRecord::Meta)
            }
            REC_FONT_DEF => {
                self.parse_font_def()?;
                Ok(ParsedRecord::Meta)
            }
            REC_EQN_PREFS => {
                self.skip_eqn_prefs()?;
                Ok(ParsedRecord::Meta)
            }
            REC_ENCODING_DEF => {
                let _enc_name = self.read_cstring()?;
                Ok(ParsedRecord::Meta)
            }
            REC_FUTURE | REC_FUTURE_LEGACY => {
                // Unknown future record: consume remaining bytes in current scope safely.
                self.pos = self.data.len();
                Ok(ParsedRecord::Meta)
            }
            other => Err(format!(
                "unknown MTEF record type {other} at offset {}",
                self.pos.saturating_sub(1)
            )),
        }
    }

    fn parse_line(&mut self, options: u8, depth: usize) -> Result<ParsedRecord, String> {
        if options & OPT_NUDGE != 0 {
            self.skip_nudge()?;
        }
        if options & OPT_LINE_LSPACE != 0 {
            let _line_spacing = self.read_u16_le()?;
        }
        if options & OPT_LP_RULER != 0
            && let Some(next_tag) = self.peek_u8()
        {
            let next_rec = if self.version >= 5 {
                next_tag
            } else {
                next_tag & 0x0F
            };
            if next_rec == REC_RULER {
                let _ = self.read_u8()?;
                self.skip_ruler()?;
            }
        }

        if options & OPT_LINE_NULL != 0 {
            return Ok(ParsedRecord::Slot(None));
        }

        let mut nodes = Vec::new();
        while self.remaining() > 0 {
            let (rec_type, child_opts) = self.read_tag_and_options()?;
            if rec_type == REC_END {
                break;
            }
            let parsed = self.parse_record(rec_type, child_opts, depth)?;
            apply_parsed_record(&mut nodes, parsed);
        }

        let merged = merge_adjacent_nodes(nodes, self.convert_vni);
        Ok(ParsedRecord::Slot(Some(simplify_nodes(merged))))
    }

    fn parse_char(&mut self, options: u8, depth: usize) -> Result<ParsedRecord, String> {
        if options & OPT_NUDGE != 0 {
            self.skip_nudge()?;
        }

        let typeface = self.read_signed_int()?;
        let (mtcode, font_pos) = if self.version >= 5 {
            let mtcode = if options & OPT_CHAR_ENC_NO_MTCODE == 0 {
                Some(self.read_u16_le()?)
            } else {
                None
            };
            let pos8 = if options & OPT_CHAR_ENC_CHAR_8 != 0 {
                Some(u16::from(self.read_u8()?))
            } else {
                None
            };
            let pos16 = if options & OPT_CHAR_ENC_CHAR_16 != 0 {
                Some(self.read_u16_le()?)
            } else {
                None
            };
            (mtcode, pos16.or(pos8))
        } else {
            let code = self.read_u16_le()?;
            (None, Some(code))
        };

        let mut embells = Vec::new();
        if options & OPT_CHAR_EMBELL != 0 {
            while self.remaining() > 0 {
                let (rec_type, emb_opts) = self.read_tag_and_options()?;
                if rec_type == REC_END {
                    break;
                }
                if rec_type == REC_EMBELL {
                    if let ParsedRecord::Embell(kind) = self.parse_embell(emb_opts)? {
                        embells.push(kind);
                    }
                } else {
                    let _ = self.parse_record(rec_type, emb_opts, depth)?;
                }
            }
        }

        let font_kind = self.resolve_font_kind(typeface);
        let decoded_char = decode_mtef_char(typeface, font_kind, mtcode, font_pos);
        let Some(ch) = decoded_char else {
            return Ok(ParsedRecord::Meta);
        };

        let mut node = classify_char_node(ch, typeface, font_kind);
        for emb in embells {
            node = apply_embellishment(node, emb);
        }

        Ok(ParsedRecord::Node(node))
    }

    fn resolve_font_kind(&self, typeface: i32) -> FontFamilyKind {
        match typeface {
            FN_LCGREEK | FN_UCGREEK | FN_SYMBOL => FontFamilyKind::Symbol,
            FN_MTEXTRA => FontFamilyKind::MtExtra,
            t if t < 0 => self
                .fonts
                .get(&(-t))
                .copied()
                .unwrap_or(FontFamilyKind::Standard),
            t => self
                .fonts
                .get(&t)
                .copied()
                .unwrap_or(FontFamilyKind::Standard),
        }
    }

    fn parse_template(&mut self, options: u8, depth: usize) -> Result<ParsedRecord, String> {
        if options & OPT_NUDGE != 0 {
            self.skip_nudge()?;
        }

        let selector = self.read_u8()?;
        let v1 = self.read_u8()?;
        let variation = if v1 & 0x80 != 0 {
            let v2 = self.read_u8()?;
            u16::from(v1 & 0x7F) | (u16::from(v2) << 8)
        } else {
            u16::from(v1)
        };
        let _template_options = self.read_u8()?;

        let mut slots: Vec<Option<MathNode>> = Vec::new();
        let mut extra_nodes: Vec<MathNode> = Vec::new();

        while self.remaining() > 0 {
            let (rec_type, child_opts) = self.read_tag_and_options()?;
            if rec_type == REC_END {
                break;
            }
            match self.parse_record(rec_type, child_opts, depth)? {
                ParsedRecord::Slot(slot) => slots.push(slot),
                ParsedRecord::Node(node) => extra_nodes.push(node),
                ParsedRecord::PostfixScript {
                    subscript,
                    superscript,
                } => {
                    let base = extra_nodes
                        .pop()
                        .unwrap_or_else(|| MathNode::Row(Vec::new()));
                    extra_nodes.push(MathNode::Script {
                        base: Box::new(base),
                        subscript: subscript.map(Box::new),
                        superscript: superscript.map(Box::new),
                    });
                }
                ParsedRecord::Embell(kind) => {
                    if let Some(prev) = extra_nodes.pop() {
                        extra_nodes.push(apply_embellishment(prev, kind));
                    }
                }
                ParsedRecord::Meta => {}
            }
        }

        Ok(build_template_node(selector, variation, slots, extra_nodes))
    }

    fn parse_pile(&mut self, options: u8, depth: usize) -> Result<ParsedRecord, String> {
        if options & OPT_NUDGE != 0 {
            self.skip_nudge()?;
        }
        let _halign = self.read_u8()?;
        let _valign = self.read_u8()?;

        if options & OPT_LP_RULER != 0
            && let Some(next_tag) = self.peek_u8()
        {
            let next_rec = if self.version >= 5 {
                next_tag
            } else {
                next_tag & 0x0F
            };
            if next_rec == REC_RULER {
                let _ = self.read_u8()?;
                self.skip_ruler()?;
            }
        }

        let mut rows: Vec<Vec<MathNode>> = Vec::new();
        while self.remaining() > 0 {
            let (rec_type, child_opts) = self.read_tag_and_options()?;
            if rec_type == REC_END {
                break;
            }
            match self.parse_record(rec_type, child_opts, depth)? {
                ParsedRecord::Slot(Some(node)) => rows.push(vec![node]),
                ParsedRecord::Slot(None) => rows.push(vec![MathNode::Row(Vec::new())]),
                ParsedRecord::Node(node) => rows.push(vec![node]),
                ParsedRecord::PostfixScript { .. }
                | ParsedRecord::Embell(_)
                | ParsedRecord::Meta => {}
            }
        }

        if rows.len() == 1
            && let Some(mut first_row) = rows.pop()
            && let Some(only) = first_row.pop()
        {
            return Ok(ParsedRecord::Node(only));
        }

        Ok(ParsedRecord::Node(MathNode::Matrix {
            kind: MatrixKind::Plain,
            rows,
        }))
    }

    fn parse_matrix(&mut self, options: u8, depth: usize) -> Result<ParsedRecord, String> {
        if options & OPT_NUDGE != 0 {
            self.skip_nudge()?;
        }
        let _valign = self.read_u8()?;
        let _h_just = self.read_u8()?;
        let _v_just = self.read_u8()?;
        let row_count = usize::from(self.read_u8()?);
        let col_count = usize::from(self.read_u8()?);

        // Partition line arrays: 2 bits per line, packed 4 per byte.
        let row_part_bytes = (row_count + 1).div_ceil(4);
        let col_part_bytes = (col_count + 1).div_ceil(4);
        self.skip_bytes(row_part_bytes)?;
        self.skip_bytes(col_part_bytes)?;

        let mut cells: Vec<MathNode> = Vec::new();
        while self.remaining() > 0 {
            let (rec_type, child_opts) = self.read_tag_and_options()?;
            if rec_type == REC_END {
                break;
            }
            match self.parse_record(rec_type, child_opts, depth)? {
                ParsedRecord::Slot(Some(node)) => cells.push(node),
                ParsedRecord::Slot(None) => cells.push(MathNode::Row(Vec::new())),
                ParsedRecord::Node(node) => cells.push(node),
                ParsedRecord::PostfixScript { .. }
                | ParsedRecord::Embell(_)
                | ParsedRecord::Meta => {}
            }
        }

        let effective_cols = col_count.max(1);
        let mut grid: Vec<Vec<MathNode>> = Vec::with_capacity(row_count);
        let mut iter = cells.into_iter();
        for _ in 0..row_count {
            let mut row = Vec::with_capacity(effective_cols);
            for _ in 0..effective_cols {
                row.push(iter.next().unwrap_or_else(|| MathNode::Row(Vec::new())));
            }
            grid.push(row);
        }

        Ok(ParsedRecord::Node(MathNode::Matrix {
            kind: MatrixKind::Plain,
            rows: grid,
        }))
    }

    fn parse_embell(&mut self, options: u8) -> Result<ParsedRecord, String> {
        if options & OPT_NUDGE != 0 {
            self.skip_nudge()?;
        }
        let embell_type = self.read_u8()?;
        Ok(ParsedRecord::Embell(embell_type))
    }

    fn skip_ruler(&mut self) -> Result<(), String> {
        let n_stops = usize::from(self.read_u8()?);
        self.skip_bytes(n_stops.saturating_mul(3))
    }

    fn parse_font_style_def(&mut self) -> Result<(), String> {
        if self.version >= 5 {
            let _font_def_index = self.read_unsigned_int()?;
            let _char_style = self.read_u8()?;
        } else {
            let tface = i32::from(self.read_u8()?);
            let _style = self.read_u8()?;
            let name = self.read_cstring()?;
            self.fonts.insert(tface, FontFamilyKind::from_name(&name));
        }
        Ok(())
    }

    fn parse_font_def(&mut self) -> Result<(), String> {
        let _enc_def_index = self.read_unsigned_int()?;
        let name = self.read_cstring()?;
        let id = self.next_font_def_id;
        self.next_font_def_id += 1;
        self.fonts.insert(id, FontFamilyKind::from_name(&name));
        Ok(())
    }

    fn skip_size(&mut self) -> Result<(), String> {
        let b0 = self.read_u8()?;
        match b0 {
            100 => {
                // lsize (1 byte) + large dsize (2 bytes)
                self.skip_bytes(3)
            }
            101 => {
                // explicit point size (2 bytes signed LE)
                self.skip_bytes(2)
            }
            _ => {
                // small dsize (1 byte)
                self.skip_bytes(1)
            }
        }
    }

    fn skip_color_def(&mut self) -> Result<(), String> {
        let options = self.read_u8()?;
        let values_len = if options & 0x01 != 0 { 8 } else { 6 };
        self.skip_bytes(values_len)?;
        if options & 0x04 != 0 {
            let _name = self.read_cstring()?;
        }
        Ok(())
    }

    fn skip_eqn_prefs(&mut self) -> Result<(), String> {
        let _options = self.read_u8()?;
        // Sizes dimension array
        let size_count = usize::from(self.read_u8()?);
        self.skip_dimension_array(size_count)?;
        // Spaces dimension array
        let space_count = usize::from(self.read_u8()?);
        self.skip_dimension_array(space_count)?;
        // Styles array
        let style_count = usize::from(self.read_u8()?);
        for _ in 0..style_count {
            let font_def_index = self.read_unsigned_int()?;
            if font_def_index != 0 {
                let _char_style = self.read_u8()?;
            }
        }
        Ok(())
    }

    /// Skips an MTEF v5 nibble-packed dimension array containing `count` dimensions.
    /// Each dimension begins with a 4-bit units nibble and ends at nibble `0xF`.
    fn skip_dimension_array(&mut self, count: usize) -> Result<(), String> {
        if count == 0 {
            return Ok(());
        }
        let mut completed = 0usize;
        let mut in_dimension = false;

        while completed < count {
            let byte = self.read_u8()?;
            let hi = (byte >> 4) & 0x0F;
            let lo = byte & 0x0F;

            for nibble in [hi, lo] {
                if completed >= count {
                    break;
                }
                if !in_dimension {
                    // First nibble of a dimension is its unit code (unless empty 0xF).
                    if nibble == 0x0F {
                        completed += 1;
                    } else {
                        in_dimension = true;
                    }
                } else if nibble == 0x0F {
                    in_dimension = false;
                    completed += 1;
                }
            }
        }
        Ok(())
    }
}

fn apply_parsed_record(nodes: &mut Vec<MathNode>, parsed: ParsedRecord) {
    match parsed {
        ParsedRecord::Slot(Some(node)) | ParsedRecord::Node(node) => {
            if !is_empty_row(&node) {
                nodes.push(node);
            }
        }
        ParsedRecord::Slot(None) | ParsedRecord::Meta => {}
        ParsedRecord::PostfixScript {
            subscript,
            superscript,
        } => {
            // Merge into an immediately preceding Script if complementary, otherwise wrap previous node.
            if let Some(MathNode::Script {
                base,
                subscript: prev_sub,
                superscript: prev_sup,
            }) = nodes.last_mut()
            {
                let can_merge = (subscript.is_some() && prev_sub.is_none() && superscript.is_none())
                    || (superscript.is_some() && prev_sup.is_none() && subscript.is_none());
                if can_merge {
                    if let Some(sub) = subscript {
                        *prev_sub = Some(Box::new(sub));
                    }
                    if let Some(sup) = superscript {
                        *prev_sup = Some(Box::new(sup));
                    }
                    let _ = base;
                    return;
                }
            }
            let base = nodes.pop().unwrap_or_else(|| MathNode::Row(Vec::new()));
            nodes.push(MathNode::Script {
                base: Box::new(base),
                subscript: subscript.map(Box::new),
                superscript: superscript.map(Box::new),
            });
        }
        ParsedRecord::Embell(kind) => {
            if let Some(prev) = nodes.pop() {
                nodes.push(apply_embellishment(prev, kind));
            }
        }
    }
}

fn build_template_node(
    selector: u8,
    variation: u16,
    mut slots: Vec<Option<MathNode>>,
    extra_nodes: Vec<MathNode>,
) -> ParsedRecord {
    let take_slot = |slots: &mut Vec<Option<MathNode>>, idx: usize| -> Option<MathNode> {
        slots.get_mut(idx).and_then(Option::take)
    };
    let slot_or_empty = |slots: &mut Vec<Option<MathNode>>, idx: usize| -> MathNode {
        take_slot(slots, idx).unwrap_or_else(|| MathNode::Row(Vec::new()))
    };

    match selector {
        // Fences: 0..=12
        TM_ANGLE | TM_PAREN | TM_BRACE | TM_BRACK | TM_BAR | TM_DBAR | TM_FLOOR | TM_CEIL
        | TM_LBLB | TM_RBRB | TM_RBLB | TM_LBRP | TM_LPRB => {
            let (default_l, default_r) = match selector {
                TM_ANGLE => (DelimiterKind::AngleOpen, DelimiterKind::AngleClose),
                TM_PAREN => (DelimiterKind::ParenOpen, DelimiterKind::ParenClose),
                TM_BRACE => (DelimiterKind::BraceOpen, DelimiterKind::BraceClose),
                TM_BRACK => (DelimiterKind::BracketOpen, DelimiterKind::BracketClose),
                TM_BAR => (DelimiterKind::Pipe, DelimiterKind::Pipe),
                TM_DBAR => (DelimiterKind::DoublePipe, DelimiterKind::DoublePipe),
                TM_FLOOR => (DelimiterKind::FloorOpen, DelimiterKind::FloorClose),
                TM_CEIL => (DelimiterKind::CeilOpen, DelimiterKind::CeilClose),
                TM_LBLB => (DelimiterKind::BracketOpen, DelimiterKind::BracketOpen),
                TM_RBRB => (DelimiterKind::BracketClose, DelimiterKind::BracketClose),
                TM_RBLB => (DelimiterKind::BracketClose, DelimiterKind::BracketOpen),
                TM_LBRP => (DelimiterKind::BracketOpen, DelimiterKind::ParenClose),
                _ => (DelimiterKind::ParenOpen, DelimiterKind::BracketClose),
            };

            let fence_bits = variation & 0x0003;
            let (left, right) = match fence_bits {
                0x0001 => (default_l, DelimiterKind::Empty),
                0x0002 => (DelimiterKind::Empty, default_r),
                _ => (default_l, default_r),
            };

            let body = slot_or_empty(&mut slots, 0);

            // Fold fenced plain matrices into idiomatic MatrixKind variants.
            if let MathNode::Matrix {
                kind: MatrixKind::Plain,
                rows,
            } = body
            {
                let matrix_kind = match (left, right) {
                    (DelimiterKind::ParenOpen, DelimiterKind::ParenClose) => {
                        Some(MatrixKind::Parentheses)
                    }
                    (DelimiterKind::BracketOpen, DelimiterKind::BracketClose) => {
                        Some(MatrixKind::Brackets)
                    }
                    (DelimiterKind::BraceOpen, DelimiterKind::BraceClose) => {
                        Some(MatrixKind::Braces)
                    }
                    (DelimiterKind::BraceOpen, DelimiterKind::Empty) => Some(MatrixKind::Cases),
                    (DelimiterKind::Pipe, DelimiterKind::Pipe) => Some(MatrixKind::VerticalBars),
                    (DelimiterKind::DoublePipe, DelimiterKind::DoublePipe) => {
                        Some(MatrixKind::DoubleVerticalBars)
                    }
                    _ => None,
                };
                if let Some(kind) = matrix_kind {
                    return ParsedRecord::Node(MathNode::Matrix { kind, rows });
                }
                return ParsedRecord::Node(MathNode::Delimiter {
                    left,
                    right,
                    body: Box::new(MathNode::Matrix {
                        kind: MatrixKind::Plain,
                        rows,
                    }),
                });
            }

            ParsedRecord::Node(MathNode::Delimiter {
                left,
                right,
                body: Box::new(body),
            })
        }

        // Radicals: slot 0 = radicand, slot 1 = index (optional)
        TM_ROOT => {
            let radicand = slot_or_empty(&mut slots, 0);
            let index = take_slot(&mut slots, 1).filter(|n| !is_empty_row(n));
            ParsedRecord::Node(MathNode::Radical {
                index: index.map(Box::new),
                radicand: Box::new(radicand),
            })
        }

        // Fractions: slot 0 = numerator, slot 1 = denominator
        TM_FRACT | TM_SLFRACT_COMPAT => {
            let numerator = slot_or_empty(&mut slots, 0);
            let denominator = slot_or_empty(&mut slots, 1);
            ParsedRecord::Node(MathNode::Fraction {
                numerator: Box::new(numerator),
                denominator: Box::new(denominator),
                show_bar: true,
            })
        }

        // Underbar / Overbar
        TM_UBAR => ParsedRecord::Node(MathNode::Accent {
            symbol: "\u{0332}".to_string(),
            base: Box::new(slot_or_empty(&mut slots, 0)),
        }),
        TM_OBAR => ParsedRecord::Node(MathNode::Accent {
            symbol: "\u{0305}".to_string(),
            base: Box::new(slot_or_empty(&mut slots, 0)),
        }),

        // Labeled or vector arrow
        TM_ARROW => {
            let top = take_slot(&mut slots, 0).filter(|n| !is_empty_row(n));
            let bottom = take_slot(&mut slots, 1).filter(|n| !is_empty_row(n));
            let arrow_glyph = if variation & 0x0002 != 0 && variation & 0x0004 != 0 {
                "↔"
            } else if variation & 0x0002 != 0 {
                "←"
            } else {
                "→"
            };
            let arrow_node = MathNode::Operator(arrow_glyph.to_string());
            match (top, bottom) {
                (Some(t), Some(b)) => ParsedRecord::Node(MathNode::Stacked {
                    base: Box::new(MathNode::Stacked {
                        base: Box::new(arrow_node),
                        annotation: Box::new(b),
                        position: StackPosition::Under,
                    }),
                    annotation: Box::new(t),
                    position: StackPosition::Over,
                }),
                (Some(t), None) => ParsedRecord::Node(MathNode::Stacked {
                    base: Box::new(arrow_node),
                    annotation: Box::new(t),
                    position: StackPosition::Over,
                }),
                (None, Some(b)) => ParsedRecord::Node(MathNode::Stacked {
                    base: Box::new(arrow_node),
                    annotation: Box::new(b),
                    position: StackPosition::Under,
                }),
                (None, None) => ParsedRecord::Node(arrow_node),
            }
        }

        // Integrals & big n-ary operators
        TM_INTEG | TM_SUM | TM_PROD | TM_COPROD | TM_UNION | TM_INTER | TM_INTOP | TM_SUMOP => {
            let operator = match selector {
                TM_INTEG | TM_INTOP => {
                    let is_loop = variation & 0x0004 != 0;
                    match (variation & 0x0003, is_loop) {
                        (2, true) => NaryOperator::SurfaceIntegral,
                        (2, false) => NaryOperator::DoubleIntegral,
                        (3, _) => NaryOperator::TripleIntegral,
                        (_, true) => NaryOperator::ContourIntegral,
                        _ => NaryOperator::Integral,
                    }
                }
                TM_SUM | TM_SUMOP => NaryOperator::Sum,
                TM_PROD => NaryOperator::Product,
                TM_COPROD => NaryOperator::Coproduct,
                TM_UNION => NaryOperator::Union,
                _ => NaryOperator::Intersection,
            };

            let (body, lower, upper) = if slots.len() >= 3 {
                let body = slot_or_empty(&mut slots, 0);
                let lower = take_slot(&mut slots, 1).filter(|n| !is_empty_row(n));
                let upper = take_slot(&mut slots, 2).filter(|n| !is_empty_row(n));
                (body, lower, upper)
            } else if slots.len() == 2 {
                let s0 = take_slot(&mut slots, 0).filter(|n| !is_empty_row(n));
                let s1 = take_slot(&mut slots, 1).filter(|n| !is_empty_row(n));
                if (variation & 0x0030) == 0x0030 && s0.is_some() && s1.is_some() {
                    (MathNode::Row(Vec::new()), s0, s1)
                } else {
                    (s0.unwrap_or_else(|| MathNode::Row(Vec::new())), s1, None)
                }
            } else {
                let body = slot_or_empty(&mut slots, 0);
                (body, None, None)
            };

            ParsedRecord::Node(MathNode::Nary {
                operator,
                lower: lower.map(Box::new),
                upper: upper.map(Box::new),
                body: Box::new(body),
            })
        }

        // Limits (tmLIM): slot 0 = main expression (e.g. "lim"), slot 1 = lower, slot 2 = upper
        TM_LIM => {
            let base = slot_or_empty(&mut slots, 0);
            let lower = take_slot(&mut slots, 1).filter(|n| !is_empty_row(n));
            let upper = take_slot(&mut slots, 2).filter(|n| !is_empty_row(n));
            let node = match (lower, upper) {
                (Some(lo), Some(hi)) => MathNode::Stacked {
                    base: Box::new(MathNode::Stacked {
                        base: Box::new(base),
                        annotation: Box::new(lo),
                        position: StackPosition::Under,
                    }),
                    annotation: Box::new(hi),
                    position: StackPosition::Over,
                },
                (Some(lo), None) => MathNode::Stacked {
                    base: Box::new(base),
                    annotation: Box::new(lo),
                    position: StackPosition::Under,
                },
                (None, Some(hi)) => MathNode::Stacked {
                    base: Box::new(base),
                    annotation: Box::new(hi),
                    position: StackPosition::Over,
                },
                (None, None) => base,
            };
            ParsedRecord::Node(node)
        }

        // Overbrace / Underbrace (tmHBRACE, tmHBRACK)
        TM_HBRACE | TM_HBRACK => {
            let body = slot_or_empty(&mut slots, 0);
            let label = take_slot(&mut slots, 1).filter(|n| !is_empty_row(n));
            let kind = if variation & 0x0001 != 0 {
                EnclosureKind::Overbrace
            } else {
                EnclosureKind::Underbrace
            };
            ParsedRecord::Node(MathNode::Enclosure {
                kind,
                body: Box::new(body),
                label: label.map(Box::new),
            })
        }

        // Long division fallback as fraction
        TM_LDIV => {
            let dividend = slot_or_empty(&mut slots, 0);
            let quotient = take_slot(&mut slots, 1).filter(|n| !is_empty_row(n));
            match quotient {
                Some(q) => ParsedRecord::Node(MathNode::Stacked {
                    base: Box::new(dividend),
                    annotation: Box::new(q),
                    position: StackPosition::Over,
                }),
                None => ParsedRecord::Node(dividend),
            }
        }

        // Scripts: attach to preceding node in enclosing LINE!
        TM_SUB => {
            let sub = take_slot(&mut slots, 0).filter(|n| !is_empty_row(n));
            ParsedRecord::PostfixScript {
                subscript: sub,
                superscript: None,
            }
        }
        TM_SUP => {
            // Standard MTEF v5 writes [NULL, sup], while compact encoders may write [sup].
            let s0 = take_slot(&mut slots, 0).filter(|n| !is_empty_row(n));
            let s1 = take_slot(&mut slots, 1).filter(|n| !is_empty_row(n));
            let sup = s1.or(s0);
            ParsedRecord::PostfixScript {
                subscript: None,
                superscript: sup,
            }
        }
        TM_SUBSUP => {
            let sub = take_slot(&mut slots, 0).filter(|n| !is_empty_row(n));
            let sup = take_slot(&mut slots, 1).filter(|n| !is_empty_row(n));
            ParsedRecord::PostfixScript {
                subscript: sub,
                superscript: sup,
            }
        }

        // Dirac bra-ket <a|b>
        TM_DIRAC => {
            let left_slot = take_slot(&mut slots, 0).filter(|n| !is_empty_row(n));
            let right_slot = take_slot(&mut slots, 1).filter(|n| !is_empty_row(n));
            let mut inner = Vec::new();
            if let Some(l) = left_slot {
                inner.push(l);
            }
            inner.push(MathNode::Operator("|".to_string()));
            if let Some(r) = right_slot {
                inner.push(r);
            }
            ParsedRecord::Node(MathNode::Delimiter {
                left: DelimiterKind::AngleOpen,
                right: DelimiterKind::AngleClose,
                body: Box::new(MathNode::Row(inner)),
            })
        }

        // Wide accents (vector, tilde, hat, arc)
        TM_VEC => {
            let sym = if variation & 0x0001 != 0 && variation & 0x0002 == 0 {
                "\u{20D6}"
            } else {
                "\u{20D7}"
            };
            ParsedRecord::Node(MathNode::Accent {
                symbol: sym.to_string(),
                base: Box::new(slot_or_empty(&mut slots, 0)),
            })
        }
        TM_TILDE => ParsedRecord::Node(MathNode::Accent {
            symbol: "\u{0303}".to_string(),
            base: Box::new(slot_or_empty(&mut slots, 0)),
        }),
        TM_HAT | TM_ARC => ParsedRecord::Node(MathNode::Accent {
            symbol: "\u{0302}".to_string(),
            base: Box::new(slot_or_empty(&mut slots, 0)),
        }),

        // Strike-through / Cancel & Box enclosure
        TM_STRIKE => ParsedRecord::Node(MathNode::Enclosure {
            kind: EnclosureKind::Cancel,
            body: Box::new(slot_or_empty(&mut slots, 0)),
            label: None,
        }),
        TM_BOX => ParsedRecord::Node(MathNode::Enclosure {
            kind: EnclosureKind::Boxed,
            body: Box::new(slot_or_empty(&mut slots, 0)),
            label: None,
        }),

        // Graceful fallback for unknown/rare templates: concatenate non-empty slots.
        _ => {
            let mut all: Vec<MathNode> = slots.into_iter().flatten().collect();
            all.extend(extra_nodes);
            ParsedRecord::Node(simplify_nodes(all))
        }
    }
}

fn apply_embellishment(base: MathNode, embell: u8) -> MathNode {
    match embell {
        2 => MathNode::Accent {
            symbol: "\u{0307}".to_string(),
            base: Box::new(base),
        },
        3 | 4 | 24 => MathNode::Accent {
            symbol: "\u{0308}".to_string(),
            base: Box::new(base),
        },
        5 => MathNode::Script {
            base: Box::new(base),
            subscript: None,
            superscript: Some(Box::new(MathNode::Operator("′".to_string()))),
        },
        6 => MathNode::Script {
            base: Box::new(base),
            subscript: None,
            superscript: Some(Box::new(MathNode::Operator("″".to_string()))),
        },
        18 => MathNode::Script {
            base: Box::new(base),
            subscript: None,
            superscript: Some(Box::new(MathNode::Operator("‴".to_string()))),
        },
        8 => MathNode::Accent {
            symbol: "\u{0303}".to_string(),
            base: Box::new(base),
        },
        9 | 19 => MathNode::Accent {
            symbol: "\u{0302}".to_string(),
            base: Box::new(base),
        },
        10 | 16 | 21..=23 => MathNode::Enclosure {
            kind: EnclosureKind::Cancel,
            body: Box::new(base),
            label: None,
        },
        11 | 14 => MathNode::Accent {
            symbol: "\u{20D7}".to_string(),
            base: Box::new(base),
        },
        12 | 15 => MathNode::Accent {
            symbol: "\u{20D6}".to_string(),
            base: Box::new(base),
        },
        17 => MathNode::Accent {
            symbol: "\u{0304}".to_string(),
            base: Box::new(base),
        },
        29 => MathNode::Accent {
            symbol: "\u{0332}".to_string(),
            base: Box::new(base),
        },
        _ => base,
    }
}

fn decode_mtef_char(
    typeface: i32,
    font_kind: FontFamilyKind,
    mtcode: Option<u16>,
    font_pos: Option<u16>,
) -> Option<char> {
    if typeface == FN_SPACE {
        return None;
    }

    if let Some(code) = mtcode {
        // MathType PUA space range (0xEF00..=0xEF08)
        if (0xEF00..=0xEF08).contains(&code) {
            return None;
        }
        // Windows Symbol font PUA mapping (0xF000..=0xF0FF)
        if (0xF000..=0xF0FF).contains(&code) {
            return map_symbol_byte((code & 0x00FF) as u8);
        }
        // Standard BMP Unicode character (outside PUA)
        if !(0xE000..=0xF8FF).contains(&code)
            && let Some(ch) = char::from_u32(u32::from(code))
        {
            return Some(ch);
        }
        // MathType PUA fallback: try font_pos if present
        if let Some(fp) = font_pos {
            return decode_font_pos(font_kind, fp);
        }
        return map_mtcode_pua(code);
    }

    let raw = font_pos?;
    decode_font_pos(font_kind, raw)
}

fn decode_font_pos(font_kind: FontFamilyKind, raw: u16) -> Option<char> {
    match font_kind {
        FontFamilyKind::Symbol => {
            if raw <= 0x00FF {
                map_symbol_byte(raw as u8)
            } else if (0xF000..=0xF0FF).contains(&raw) {
                map_symbol_byte((raw & 0x00FF) as u8)
            } else {
                char::from_u32(u32::from(raw))
            }
        }
        FontFamilyKind::MtExtra => {
            if raw <= 0x00FF {
                map_mtextra_byte(raw as u8)
            } else {
                char::from_u32(u32::from(raw))
            }
        }
        FontFamilyKind::Standard | FontFamilyKind::Vni => {
            if raw <= 0x00FF {
                Some(win1252_to_char(raw as u8))
            } else {
                char::from_u32(u32::from(raw))
            }
        }
    }
}

const fn map_mtcode_pua(code: u16) -> Option<char> {
    match code {
        0xEB01..=0xEB08 => None, // MathType alignment/thin/thick spaces
        0xEE04 => Some('′'),
        0xEE05 => Some('″'),
        0xEE06 => Some('‴'),
        _ => None,
    }
}

/// Maps Adobe/Windows Symbol font byte codes to standard Unicode math & Greek characters.
const fn map_symbol_byte(b: u8) -> Option<char> {
    let ch = match b {
        0x20 => return None,
        0x22 => '∀',
        0x24 => '∃',
        0x27 => '∋',
        0x2A => '∗',
        0x2B => '+',
        0x2C => ',',
        0x2D => '−',
        0x2E => '.',
        0x2F => '/',
        0x30..=0x39 => b as char,
        0x3A => ':',
        0x3B => ';',
        0x3C => '<',
        0x3D => '=',
        0x3E => '>',
        0x40 => '≅',
        0x41 => 'Α',
        0x42 => 'Β',
        0x43 => 'Χ',
        0x44 => 'Δ',
        0x45 => 'Ε',
        0x46 => 'Φ',
        0x47 => 'Γ',
        0x48 => 'Η',
        0x49 => 'Ι',
        0x4A => 'ϑ',
        0x4B => 'Κ',
        0x4C => 'Λ',
        0x4D => 'Μ',
        0x4E => 'Ν',
        0x4F => 'Ο',
        0x50 => 'Π',
        0x51 => 'Θ',
        0x52 => 'Ρ',
        0x53 => 'Σ',
        0x54 => 'Τ',
        0x55 => 'Υ',
        0x56 => 'ς',
        0x57 => 'Ω',
        0x58 => 'Ξ',
        0x59 => 'Ψ',
        0x5A => 'Ζ',
        0x5B => '[',
        0x5C => '∴',
        0x5D => ']',
        0x5E => '⊥',
        0x5F => '_',
        0x61 => 'α',
        0x62 => 'β',
        0x63 => 'χ',
        0x64 => 'δ',
        0x65 => 'ε',
        0x66 => 'φ',
        0x67 => 'γ',
        0x68 => 'η',
        0x69 => 'ι',
        0x6A => 'φ',
        0x6B => 'κ',
        0x6C => 'λ',
        0x6D => 'μ',
        0x6E => 'ν',
        0x6F => 'ο',
        0x70 => 'π',
        0x71 => 'θ',
        0x72 => 'ρ',
        0x73 => 'σ',
        0x74 => 'τ',
        0x75 => 'υ',
        0x76 => 'ϖ',
        0x77 => 'ω',
        0x78 => 'ξ',
        0x79 => 'ψ',
        0x7A => 'ζ',
        0x7B => '{',
        0x7C => '|',
        0x7D => '}',
        0x7E => '∼',
        0xA2 => '′',
        0xA3 => '≤',
        0xA4 => '/',
        0xA5 => '∞',
        0xAB => '↔',
        0xAC => '←',
        0xAD => '↑',
        0xAE => '→',
        0xAF => '↓',
        0xB0 => '°',
        0xB1 => '±',
        0xB2 => '″',
        0xB3 => '≥',
        0xB4 => '×',
        0xB5 => '∝',
        0xB6 => '∂',
        0xB7 => '•',
        0xB8 => '÷',
        0xB9 => '≠',
        0xBA => '≡',
        0xBB => '≈',
        0xBC => '…',
        0xC0 => 'ℵ',
        0xC1 => 'ℑ',
        0xC2 => 'ℜ',
        0xC4 => '⊗',
        0xC5 => '⊕',
        0xC6 => '∅',
        0xC7 => '∩',
        0xC8 => '∪',
        0xC9 => '⊃',
        0xCA => '⊇',
        0xCB => '⊄',
        0xCC => '⊂',
        0xCD => '⊆',
        0xCE => '∈',
        0xCF => '∉',
        0xD0 => '∠',
        0xD1 => '∇',
        0xD5 => '∏',
        0xD6 => '√',
        0xD7 => '·',
        0xD8 => '¬',
        0xD9 => '∧',
        0xDA => '∨',
        0xDB => '⇔',
        0xDC => '⇐',
        0xDD => '⇑',
        0xDE => '⇒',
        0xDF => '⇓',
        0xE1 => '⟨',
        0xE5 => '∑',
        0xF1 => '⟩',
        0xF2 => '∫',
        _ => return None,
    };
    Some(ch)
}

/// Maps MT Extra font byte codes to standard Unicode math symbols.
const fn map_mtextra_byte(b: u8) -> Option<char> {
    let ch = match b {
        0x23 | 0x24 => '⋯',
        0x25 => '⋮',
        0x26 => '⋱',
        0x27 => '⋰',
        0x31 => '′',
        0x32 => '″',
        0x33 => '‴',
        0x68 => 'ℏ',
        0x6C => 'ℓ',
        0x6D => '∓',
        0x70 => '∠',
        _ => return None,
    };
    Some(ch)
}

/// Converts a Windows-1252 / Latin-1 byte to Unicode `char` (preserving VNI marker bytes `0x80..=0xFF`).
const fn win1252_to_char(b: u8) -> char {
    match b {
        0x80 => '€',
        0x82 => '‚',
        0x83 => 'ƒ',
        0x84 => '„',
        0x85 => '…',
        0x86 => '†',
        0x87 => '‡',
        0x88 => 'ˆ',
        0x89 => '‰',
        0x8A => 'Š',
        0x8B => '‹',
        0x8C => 'Œ',
        0x8E => 'Ž',
        0x91 => '‘',
        0x92 => '’',
        0x93 => '“',
        0x94 => '”',
        0x95 => '•',
        0x96 => '–',
        0x97 => '—',
        0x98 => '˜',
        0x99 => '™',
        0x9A => 'š',
        0x9B => '›',
        0x9C => 'œ',
        0x9E => 'ž',
        0x9F => 'Ÿ',
        _ => b as char,
    }
}

fn classify_char_node(ch: char, typeface: i32, font_kind: FontFamilyKind) -> MathNode {
    if font_kind == FontFamilyKind::Vni || matches!(typeface, FN_TEXT | FN_TEXT_FE) {
        return MathNode::Text {
            content: ch.to_string(),
            style: TextStyle::Normal,
        };
    }

    if typeface == FN_FUNCTION {
        return MathNode::Text {
            content: ch.to_string(),
            style: TextStyle::Normal,
        };
    }

    if typeface == FN_VECTOR {
        return MathNode::Text {
            content: ch.to_string(),
            style: TextStyle::Bold,
        };
    }

    if typeface == FN_NUMBER || ch.is_ascii_digit() {
        return MathNode::Number(ch.to_string());
    }

    if is_math_operator(ch) {
        let s = if ch == '−' {
            "-".to_string()
        } else {
            ch.to_string()
        };
        return MathNode::Operator(s);
    }

    if typeface == FN_VARIABLE || is_math_identifier(ch) {
        return MathNode::Identifier(ch.to_string());
    }

    MathNode::Operator(ch.to_string())
}

fn is_math_identifier(ch: char) -> bool {
    ch.is_alphabetic()
        || matches!(
            ch,
            '∞' | '∅' | 'ℏ' | 'ℓ' | 'ℵ' | 'ℜ' | 'ℑ' | 'ℝ' | 'ℕ' | 'ℤ' | 'ℚ' | 'ℂ'
        )
}

const fn is_math_operator(ch: char) -> bool {
    matches!(
        ch,
        '+' | '-'
            | '−'
            | '='
            | '<'
            | '>'
            | '*'
            | '/'
            | '!'
            | ','
            | ';'
            | ':'
            | '('
            | ')'
            | '['
            | ']'
            | '{'
            | '}'
            | '|'
            | '±'
            | '∓'
            | '×'
            | '÷'
            | '·'
            | '⋅'
            | '∗'
            | '⋆'
            | '∘'
            | '°'
            | '•'
            | '⊕'
            | '⊗'
            | '≤'
            | '≥'
            | '≠'
            | '≈'
            | '≡'
            | '∼'
            | '≃'
            | '≅'
            | '∝'
            | '→'
            | '←'
            | '↔'
            | '⇒'
            | '⇐'
            | '⇔'
            | '∈'
            | '∉'
            | '⊂'
            | '⊆'
            | '⊃'
            | '⊇'
            | '⊄'
            | '∪'
            | '∩'
            | '∀'
            | '∃'
            | '¬'
            | '∧'
            | '∨'
            | '∴'
            | '∂'
            | '∇'
            | '⊥'
            | '∥'
            | '∠'
            | '′'
            | '″'
            | '‴'
            | '…'
            | '⋯'
            | '⋮'
            | '⋱'
            | '⋰'
    )
}

/// Coalesces adjacent numeric digits (and decimal points) into single [`MathNode::Number`] nodes,
/// and adjacent [`MathNode::Text`] runs of matching style into single text nodes (with optional
/// VNI-to-Unicode conversion).
fn merge_adjacent_nodes(nodes: Vec<MathNode>, convert_vni: bool) -> Vec<MathNode> {
    let mut out: Vec<MathNode> = Vec::with_capacity(nodes.len());

    for node in nodes {
        match (out.last_mut(), node) {
            (Some(MathNode::Number(prev)), MathNode::Number(cur)) => {
                prev.push_str(&cur);
            }
            (Some(MathNode::Number(prev)), MathNode::Operator(ref op))
                if op == "." && !prev.contains('.') =>
            {
                prev.push('.');
            }
            (
                Some(MathNode::Text {
                    content: prev_content,
                    style: prev_style,
                }),
                MathNode::Text {
                    content: cur_content,
                    style: cur_style,
                },
            ) if *prev_style == cur_style => {
                prev_content.push_str(&cur_content);
            }
            (_, other) => out.push(other),
        }
    }

    if convert_vni {
        for node in &mut out {
            if let MathNode::Text { content, .. } = node {
                *content = vni_to_unicode(content);
            }
        }
    }

    out
}

fn simplify_nodes(mut nodes: Vec<MathNode>) -> MathNode {
    if nodes.len() == 1
        && let Some(single) = nodes.pop()
    {
        return single;
    }
    MathNode::Row(nodes)
}

const fn is_empty_row(node: &MathNode) -> bool {
    matches!(node, MathNode::Row(items) if items.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::latex_writer::ast_to_latex;
    use std::io::Write;

    /// Helper to build a valid MTEF v5 header.
    fn mtef5_header(buf: &mut Vec<u8>) {
        buf.push(5); // version 5
        buf.push(1); // Windows
        buf.push(0); // MathType
        buf.push(6); // prod_ver
        buf.push(9); // prod_subver
        buf.extend_from_slice(b"DSMT6\0");
        buf.push(1); // inline
    }

    /// Helper to wrap raw MTEF bytes in a 28-byte Microsoft `EQNOLEFILEHDR`.
    fn wrap_eqn_ole_hdr(mtef: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(28 + mtef.len());
        out.extend_from_slice(&28u16.to_le_bytes()); // cbHdr = 28
        out.extend_from_slice(&0x0002_0000u32.to_le_bytes()); // version 2.0
        out.extend_from_slice(&0xC100u16.to_le_bytes()); // cf
        out.extend_from_slice(&(mtef.len() as u32).to_le_bytes()); // cbObject
        out.extend_from_slice(&[0u8; 16]); // reserved1..4
        out.extend_from_slice(mtef);
        out
    }

    /// Helper to emit an MTEF v5 `CHAR` record with MTCode Unicode value.
    fn push_char_v5(buf: &mut Vec<u8>, typeface: i32, code: u16) {
        buf.push(REC_CHAR);
        buf.push(0); // options: MTCode present, no nudge, no embell
        buf.push((typeface + 128) as u8);
        buf.extend_from_slice(&code.to_le_bytes());
    }

    /// Helper to emit an MTEF v5 `LINE` record wrapping child records.
    fn push_line_v5(buf: &mut Vec<u8>, f: impl FnOnce(&mut Vec<u8>)) {
        buf.push(REC_LINE);
        buf.push(0); // non-null line
        f(buf);
        buf.push(REC_END);
    }

    /// Helper to emit an MTEF v5 null `LINE` slot (`OPT_LINE_NULL`).
    fn push_null_line_v5(buf: &mut Vec<u8>) {
        buf.push(REC_LINE);
        buf.push(OPT_LINE_NULL);
    }

    #[test]
    fn decodes_simple_mtef5_x_plus_1() -> Result<(), String> {
        let mut mtef = Vec::new();
        mtef5_header(&mut mtef);
        push_line_v5(&mut mtef, |b| {
            push_char_v5(b, FN_VARIABLE, u16::from(b'x'));
            push_char_v5(b, FN_SYMBOL, u16::from(b'+'));
            push_char_v5(b, FN_NUMBER, u16::from(b'1'));
        });
        mtef.push(REC_END);

        let wrapped = wrap_eqn_ole_hdr(&mtef);
        let ast = decode_equation_native(&wrapped, false)?;
        assert_eq!(
            ast,
            MathNode::Row(vec![
                MathNode::Identifier("x".to_string()),
                MathNode::Operator("+".to_string()),
                MathNode::Number("1".to_string()),
            ])
        );
        Ok(())
    }

    #[test]
    fn decodes_fraction_sqrt_and_superscript() -> Result<(), String> {
        let mut mtef = Vec::new();
        mtef5_header(&mut mtef);
        push_line_v5(&mut mtef, |b| {
            // \frac{a}{b}
            b.push(REC_TMPL);
            b.push(0); // options
            b.push(TM_FRACT);
            b.push(0); // variation
            b.push(0); // template options
            push_line_v5(b, |num| push_char_v5(num, FN_VARIABLE, u16::from(b'a')));
            push_line_v5(b, |den| push_char_v5(den, FN_VARIABLE, u16::from(b'b')));
            b.push(REC_END);

            // +
            push_char_v5(b, FN_SYMBOL, u16::from(b'+'));

            // \sqrt{x}
            b.push(REC_TMPL);
            b.push(0);
            b.push(TM_ROOT);
            b.push(0); // square root
            b.push(0);
            push_line_v5(b, |rad| push_char_v5(rad, FN_VARIABLE, u16::from(b'x')));
            push_null_line_v5(b);
            b.push(REC_END);

            // +
            push_char_v5(b, FN_SYMBOL, u16::from(b'+'));

            // x^2
            push_char_v5(b, FN_VARIABLE, u16::from(b'x'));
            b.push(REC_TMPL);
            b.push(0);
            b.push(TM_SUP);
            b.push(0);
            b.push(0);
            push_null_line_v5(b);
            push_line_v5(b, |sup| push_char_v5(sup, FN_NUMBER, u16::from(b'2')));
            b.push(REC_END);
        });
        mtef.push(REC_END);

        let ast = decode_equation_native(&mtef, false)?;
        assert_eq!(
            ast,
            MathNode::Row(vec![
                MathNode::Fraction {
                    numerator: Box::new(MathNode::Identifier("a".to_string())),
                    denominator: Box::new(MathNode::Identifier("b".to_string())),
                    show_bar: true,
                },
                MathNode::Operator("+".to_string()),
                MathNode::Radical {
                    index: None,
                    radicand: Box::new(MathNode::Identifier("x".to_string())),
                },
                MathNode::Operator("+".to_string()),
                MathNode::Script {
                    base: Box::new(MathNode::Identifier("x".to_string())),
                    subscript: None,
                    superscript: Some(Box::new(MathNode::Number("2".to_string()))),
                },
            ])
        );
        let latex = ast_to_latex(&ast);
        assert!(latex.contains("\\frac{a}{b}"));
        assert!(latex.contains("\\sqrt{x}"));
        assert!(latex.contains("x^{2}"));
        Ok(())
    }

    #[test]
    fn decodes_integral_with_limits_and_greek() -> Result<(), String> {
        let mut mtef = Vec::new();
        mtef5_header(&mut mtef);
        push_line_v5(&mut mtef, |b| {
            // \int_{0}^{\pi} \alpha
            b.push(REC_TMPL);
            b.push(0);
            b.push(TM_INTEG);
            b.push(0x31); // single integral + lower + upper
            b.push(0);
            // slot 0: integrand (\alpha)
            push_line_v5(b, |body| push_char_v5(body, FN_LCGREEK, 0x03B1));
            // slot 1: lower (0)
            push_line_v5(b, |lo| push_char_v5(lo, FN_NUMBER, u16::from(b'0')));
            // slot 2: upper (\pi)
            push_line_v5(b, |hi| push_char_v5(hi, FN_LCGREEK, 0x03C0));
            b.push(REC_END);
        });
        mtef.push(REC_END);

        let ast = decode_equation_native(&mtef, false)?;
        let latex = ast_to_latex(&ast);
        assert_eq!(latex, "\\int_{0}^{\\pi} \\alpha");
        Ok(())
    }

    #[test]
    fn decodes_mtef3_symbol_font_and_vni_text() -> Result<(), String> {
        // MTEF v3 header
        let mut mtef = vec![3, 1, 1, 3, 0];
        // LINE tag (no options): (0 << 4) | REC_LINE = 1
        mtef.push(REC_LINE);
        // CHAR in Symbol font (FN_LCGREEK = 4 -> 132), byte 'a' (0x61) -> α
        mtef.push(REC_CHAR);
        mtef.push((FN_LCGREEK + 128) as u8);
        mtef.extend_from_slice(&u16::from(b'a').to_le_bytes());
        // CHAR '+' in FN_SYMBOL
        mtef.push(REC_CHAR);
        mtef.push((FN_SYMBOL + 128) as u8);
        mtef.extend_from_slice(&u16::from(b'+').to_le_bytes());
        // VNI text "Toaùn" in FN_TEXT (Win-1252 bytes: T o a 0xF9 n)
        for &byte in &[b'T', b'o', b'a', 0xF9, b'n'] {
            mtef.push(REC_CHAR);
            mtef.push((FN_TEXT + 128) as u8);
            mtef.extend_from_slice(&u16::from(byte).to_le_bytes());
        }
        mtef.push(REC_END); // close LINE
        mtef.push(REC_END); // close root

        let ast = decode_equation_native(&mtef, true)?;
        assert_eq!(
            ast,
            MathNode::Row(vec![
                MathNode::Identifier("α".to_string()),
                MathNode::Operator("+".to_string()),
                MathNode::Text {
                    content: "Toán".to_string(),
                    style: TextStyle::Normal,
                },
            ])
        );
        Ok(())
    }

    #[test]
    fn decodes_fenced_matrix_and_embellished_char() -> Result<(), String> {
        let mut mtef = Vec::new();
        mtef5_header(&mut mtef);
        push_line_v5(&mut mtef, |b| {
            // \hat{x}
            b.push(REC_CHAR);
            b.push(OPT_CHAR_EMBELL);
            b.push((FN_VARIABLE + 128) as u8);
            b.extend_from_slice(&u16::from(b'x').to_le_bytes());
            b.push(REC_EMBELL);
            b.push(0); // options
            b.push(9); // embHAT
            b.push(REC_END); // end embell list

            // Parenthesized 2x2 matrix
            b.push(REC_TMPL);
            b.push(0);
            b.push(TM_PAREN);
            b.push(0x03); // both left and right parens
            b.push(0);
            push_line_v5(b, |inner| {
                inner.push(REC_MATRIX);
                inner.push(0); // options
                inner.push(1); // valign
                inner.push(2); // h_just
                inner.push(1); // v_just
                inner.push(2); // 2 rows
                inner.push(2); // 2 cols
                inner.push(0); // row partition byte (3 lines -> 1 byte)
                inner.push(0); // col partition byte (3 lines -> 1 byte)
                for digit in *b"1234" {
                    push_line_v5(inner, |cell| {
                        push_char_v5(cell, FN_NUMBER, u16::from(digit));
                    });
                }
                inner.push(REC_END);
            });
            b.push(REC_END);
        });
        mtef.push(REC_END);

        let ast = decode_equation_native(&mtef, false)?;
        assert_eq!(
            ast,
            MathNode::Row(vec![
                MathNode::Accent {
                    symbol: "\u{0302}".to_string(),
                    base: Box::new(MathNode::Identifier("x".to_string())),
                },
                MathNode::Matrix {
                    kind: MatrixKind::Parentheses,
                    rows: vec![
                        vec![
                            MathNode::Number("1".to_string()),
                            MathNode::Number("2".to_string()),
                        ],
                        vec![
                            MathNode::Number("3".to_string()),
                            MathNode::Number("4".to_string()),
                        ],
                    ],
                },
            ])
        );
        Ok(())
    }

    #[test]
    fn skips_eqn_prefs_and_extracts_from_cfb_ole() -> Result<(), String> {
        let mut mtef = Vec::new();
        mtef5_header(&mut mtef);
        // EQN_PREFS record with 1 size ("2 1 2 F" = 12pt), 1 space ("4 5 0 F" = 50%), 1 style
        mtef.push(REC_EQN_PREFS);
        mtef.push(0); // options
        mtef.push(1); // 1 size
        mtef.extend_from_slice(&[0x21, 0x2F]); // 2 (pt), 1, 2, F
        mtef.push(1); // 1 space
        mtef.extend_from_slice(&[0x45, 0x0F]); // 4 (%), 5, 0, F
        mtef.push(1); // 1 style
        mtef.push(1); // font_def_index = 1
        mtef.push(0); // char_style = regular
        // ENCODING_DEF & FONT_DEF
        mtef.push(REC_ENCODING_DEF);
        mtef.extend_from_slice(b"MTCode\0");
        mtef.push(REC_FONT_DEF);
        mtef.push(1);
        mtef.extend_from_slice(b"Times New Roman\0");
        // Equation body: y = 3
        push_line_v5(&mut mtef, |b| {
            push_char_v5(b, FN_VARIABLE, u16::from(b'y'));
            push_char_v5(b, FN_SYMBOL, u16::from(b'='));
            push_char_v5(b, FN_NUMBER, u16::from(b'3'));
        });
        mtef.push(REC_END);

        let wrapped = wrap_eqn_ole_hdr(&mtef);

        // Build a real OLE2 Compound Binary File in memory using cfb
        let mut ole_buf = Cursor::new(Vec::new());
        {
            let mut comp = cfb::CompoundFile::create(&mut ole_buf)
                .map_err(|e| format!("cfb create failed: {e}"))?;
            let mut stream = comp
                .create_stream("/Equation Native")
                .map_err(|e| format!("cfb create_stream failed: {e}"))?;
            stream
                .write_all(&wrapped)
                .map_err(|e| format!("cfb write failed: {e}"))?;
        }

        let extracted = extract_mtef_from_ole(ole_buf.get_ref())?;
        let ast = decode_equation_native(&extracted, false)?;
        assert_eq!(
            ast,
            MathNode::Row(vec![
                MathNode::Identifier("y".to_string()),
                MathNode::Operator("=".to_string()),
                MathNode::Number("3".to_string()),
            ])
        );
        Ok(())
    }

    #[test]
    fn rejects_excessive_recursion_safely() {
        let mut mtef = Vec::new();
        mtef5_header(&mut mtef);
        for _ in 0..80 {
            mtef.push(REC_LINE);
            mtef.push(0);
        }
        let err = decode_equation_native(&mtef, false);
        assert!(err.is_err());
    }
}
