//! Pure Rust LaTeX -> AST -> OMML / `MathML` / `SVG` / `PNG` / Live Preview adapter.

mod chemistry;
pub mod docx_converter;
mod latex_writer;
mod mathml_writer;
pub mod mtef;
mod omml_writer;
mod parser;
mod preview_adapter;
mod reverse_codec;
mod svg_exporter;
mod svg_fonts;
mod vni;

pub use latex_writer::ast_to_latex;
pub use omml_writer::QuickXmlOmmlCodec;
pub use parser::parse_latex_ast;
pub use preview_adapter::StructuredPreviewRenderer;
pub use reverse_codec::omml_or_mathml_to_latex;
pub use svg_exporter::{ast_to_svg, svg_to_pdf_bytes, svg_to_png_bytes};
pub use vni::{normalize_vni_in_latex, vni_to_unicode};
