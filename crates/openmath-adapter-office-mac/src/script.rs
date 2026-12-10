use openmath_app::AppError;
use openmath_domain::{InsertMode, OfficeContext, OfficeTarget, OmmlPayload};

const DEFAULT_WORD_FONT_PT: f64 = 12.0;
const DEFAULT_PPT_FONT_PT: f64 = 18.0;
const MIN_FONT_SIZE_PT: f64 = 4.0;
const MAX_FONT_SIZE_PT: f64 = 200.0;

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ContextStatus {
    Running,
    NoOpenDocument,
    NotRunning,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) const fn office_app_name(target: OfficeTarget) -> &'static str {
    match target {
        OfficeTarget::Word => "Microsoft Word",
        OfficeTarget::PowerPoint => "Microsoft PowerPoint",
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const fn default_font_size_pt(target: OfficeTarget) -> f64 {
    match target {
        OfficeTarget::Word => DEFAULT_WORD_FONT_PT,
        OfficeTarget::PowerPoint => DEFAULT_PPT_FONT_PT,
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn prepare_mathml_for_macos(payload: &OmmlPayload, mode: InsertMode) -> String {
    let raw = if payload.mathml.trim().is_empty() {
        payload.omath_fragment.trim()
    } else {
        payload.mathml.trim()
    };

    if mode != InsertMode::Display {
        return raw.to_string();
    }

    if let Some(tag_start) = raw.find("<math") {
        let rest = &raw[tag_start..];
        if let Some(tag_end_rel) = rest.find('>') {
            let open_tag = &rest[..tag_end_rel];
            if !open_tag.contains("display=") {
                let insert_at = tag_start + "<math".len();
                let mut out = String::with_capacity(raw.len() + 16);
                out.push_str(&raw[..insert_at]);
                out.push_str(" display=\"block\"");
                out.push_str(&raw[insert_at..]);
                return out;
            }
        }
    }

    raw.to_string()
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn build_context_script(target: OfficeTarget) -> String {
    let app = office_app_name(target);
    match target {
        OfficeTarget::Word => format!(
            "if application \"{app}\" is running then\n\
             \ttell application \"{app}\"\n\
             \t\tif (count of documents) is 0 then\n\
             \t\t\treturn \"no_document|12\"\n\
             \t\tend if\n\
             \t\tset fontSize to 12\n\
             \t\ttry\n\
             \t\t\tset fs to font size of font object of selection\n\
             \t\t\tif fs is not missing value then set fontSize to fs\n\
             \t\tend try\n\
             \t\treturn \"running|\" & (fontSize as text)\n\
             \tend tell\n\
             else\n\
             \treturn \"not_running|12\"\n\
             end if"
        ),
        OfficeTarget::PowerPoint => format!(
            "if application \"{app}\" is running then\n\
             \ttell application \"{app}\"\n\
             \t\tif (count of presentations) is 0 then\n\
             \t\t\treturn \"no_document|18\"\n\
             \t\tend if\n\
             \t\tset fontSize to 18\n\
             \t\ttry\n\
             \t\t\tset fs to font size of font of text range of selection of active window\n\
             \t\t\tif fs is not missing value then set fontSize to fs\n\
             \t\tend try\n\
             \t\treturn \"running|\" & (fontSize as text)\n\
             \tend tell\n\
             else\n\
             \treturn \"not_running|18\"\n\
             end if"
        ),
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn escape_applescript_string(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\r' | '\n' => out.push(' '),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn build_set_png_clipboard_script(png_path: &std::path::Path) -> String {
    let escaped = escape_applescript_string(&png_path.to_string_lossy());
    format!("set the clipboard to (read (POSIX file \"{escaped}\") as «class PNGf»)")
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn build_paste_script(target: OfficeTarget) -> String {
    let app = office_app_name(target);
    let doc_collection = match target {
        OfficeTarget::Word => "documents",
        OfficeTarget::PowerPoint => "presentations",
    };
    format!(
        "if application \"{app}\" is not running then\n\
         \terror \"NOT_RUNNING\"\n\
         end if\n\
         tell application \"{app}\"\n\
         \tif (count of {doc_collection}) is 0 then\n\
         \t\terror \"NO_DOCUMENT\"\n\
         \tend if\n\
         \tactivate\n\
         end tell\n\
         delay 0.12\n\
         tell application \"System Events\"\n\
         \ttell process \"{app}\"\n\
         \t\tset frontmost to true\n\
         \t\tkeystroke \"v\" using command down\n\
         \tend tell\n\
         end tell"
    )
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn parse_context_probe(
    stdout: &str,
    target: OfficeTarget,
) -> (ContextStatus, OfficeContext) {
    let trimmed = stdout.trim();
    let mut parts = trimmed.splitn(2, '|');
    let status = match parts.next().map(str::trim) {
        Some("running") => ContextStatus::Running,
        Some("no_document") => ContextStatus::NoOpenDocument,
        _ => ContextStatus::NotRunning,
    };

    let fallback_pt = default_font_size_pt(target);
    let parsed_size = parts
        .next()
        .and_then(|raw| raw.trim().replace(',', ".").parse::<f64>().ok())
        .filter(|size| size.is_finite() && (MIN_FONT_SIZE_PT..=MAX_FONT_SIZE_PT).contains(size))
        .unwrap_or(fallback_pt);

    let context = OfficeContext {
        running: status == ContextStatus::Running,
        font_size_pt: parsed_size,
        selection_has_omath: false,
    };
    (status, context)
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn parse_context_output(stdout: &str, target: OfficeTarget) -> OfficeContext {
    parse_context_probe(stdout, target).1
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn classify_osascript_error(stderr: &str) -> AppError {
    let trimmed = stderr.trim();
    let lower = trimmed.to_ascii_lowercase();
    if trimmed.contains("NOT_RUNNING")
        || lower.contains("(-600)")
        || lower.contains("application isn't running")
        || lower.contains("application isn’t running")
    {
        return AppError::OfficeNotRunning;
    }
    if trimmed.contains("NO_DOCUMENT") {
        return AppError::OfficeComError(
            "Microsoft Word/PowerPoint đang mở nhưng chưa có tài liệu nào. Hãy mở một tài liệu hoặc bài trình chiếu rồi thử lại."
                .to_string(),
        );
    }
    if lower.contains("-1712") || lower.contains("timed out") {
        return AppError::OfficeBusy;
    }
    if lower.contains("-1743")
        || lower.contains("-1719")
        || lower.contains("-25211")
        || lower.contains("not authorized")
        || lower.contains("not allowed assistive access")
        || lower.contains("assistive access")
    {
        return AppError::OfficeComError(
            "Thiếu quyền Automation hoặc Accessibility trên macOS. Hãy bật quyền cho OpenMathWord trong System Settings -> Privacy & Security rồi thử lại."
                .to_string(),
        );
    }
    AppError::OfficeComError(if trimmed.is_empty() {
        "osascript kết thúc với lỗi không xác định".to_string()
    } else {
        trimmed.to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_payload() -> OmmlPayload {
        OmmlPayload {
            omath_fragment: "<m:oMath><m:r><m:t>x</m:t></m:r></m:oMath>".to_string(),
            word_open_xml: "<pkg:package/>".to_string(),
            mathml: "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><mi>x</mi></math>"
                .to_string(),
        }
    }

    #[test]
    fn prepares_inline_and_display_mathml_for_macos() {
        let payload = sample_payload();
        let inline = prepare_mathml_for_macos(&payload, InsertMode::Inline);
        assert!(!inline.contains("display=\"block\""));
        assert!(inline.starts_with("<math "));

        let display = prepare_mathml_for_macos(&payload, InsertMode::Display);
        assert!(display.starts_with("<math display=\"block\" xmlns="));

        let already_block = OmmlPayload {
            mathml: "<math display=\"block\" xmlns=\"http://www.w3.org/1998/Math/MathML\"><mi>x</mi></math>"
                .to_string(),
            ..payload.clone()
        };
        let preserved = prepare_mathml_for_macos(&already_block, InsertMode::Display);
        assert_eq!(preserved.matches("display=").count(), 1);

        let fallback_payload = OmmlPayload {
            mathml: "   ".to_string(),
            ..payload
        };
        let fallback = prepare_mathml_for_macos(&fallback_payload, InsertMode::Display);
        assert!(fallback.starts_with("<m:oMath>"));
    }

    #[test]
    fn parses_word_and_powerpoint_context_safely() {
        let running = parse_context_output("running|14.5\n", OfficeTarget::Word);
        assert!(running.running);
        assert!((running.font_size_pt - 14.5).abs() < f64::EPSILON);

        let stopped = parse_context_output("not_running|12", OfficeTarget::Word);
        assert!(!stopped.running);
        assert!((stopped.font_size_pt - 12.0).abs() < f64::EPSILON);

        let malformed = parse_context_output("running|NaN", OfficeTarget::Word);
        assert!(malformed.running);
        assert!((malformed.font_size_pt - 12.0).abs() < f64::EPSILON);

        let ppt_running = parse_context_output("running|24.0\n", OfficeTarget::PowerPoint);
        assert!(ppt_running.running);
        assert!((ppt_running.font_size_pt - 24.0).abs() < f64::EPSILON);

        let ppt_fallback = parse_context_output("running|missing value", OfficeTarget::PowerPoint);
        assert!(ppt_fallback.running);
        assert!((ppt_fallback.font_size_pt - 18.0).abs() < f64::EPSILON);
    }

    #[test]
    fn reports_zero_open_documents_as_not_ready() {
        let (word_status, word_ctx) =
            parse_context_probe("no_document|12\n", OfficeTarget::Word);
        assert_eq!(word_status, ContextStatus::NoOpenDocument);
        assert!(!word_ctx.running);
        assert!((word_ctx.font_size_pt - 12.0).abs() < f64::EPSILON);

        let (ppt_status, ppt_ctx) =
            parse_context_probe("no_document|18\n", OfficeTarget::PowerPoint);
        assert_eq!(ppt_status, ContextStatus::NoOpenDocument);
        assert!(!ppt_ctx.running);
        assert!((ppt_ctx.font_size_pt - 18.0).abs() < f64::EPSILON);
    }

    #[test]
    fn parses_locale_decimal_comma_font_sizes() {
        let comma_word = parse_context_output("running|13,5\n", OfficeTarget::Word);
        assert!(comma_word.running);
        assert!((comma_word.font_size_pt - 13.5).abs() < f64::EPSILON);

        let comma_ppt = parse_context_output("running| 22,75 ", OfficeTarget::PowerPoint);
        assert!(comma_ppt.running);
        assert!((comma_ppt.font_size_pt - 22.75).abs() < f64::EPSILON);

        let out_of_range = parse_context_output("running|9999999,0", OfficeTarget::Word);
        assert!(out_of_range.running);
        assert!((out_of_range.font_size_pt - 12.0).abs() < f64::EPSILON);
    }

    #[test]
    fn classifies_osascript_errors_clearly() {
        assert_eq!(
            classify_osascript_error("execution error: NOT_RUNNING (-2700)"),
            AppError::OfficeNotRunning
        );
        assert_eq!(
            classify_osascript_error("execution error: Application isn't running. (-600)"),
            AppError::OfficeNotRunning
        );

        let no_doc = classify_osascript_error("execution error: NO_DOCUMENT (-2700)");
        assert!(matches!(no_doc, AppError::OfficeComError(msg) if msg.contains("chưa có tài liệu")));

        assert_eq!(
            classify_osascript_error("execution error: AppleEvent timed out. (-1712)"),
            AppError::OfficeBusy
        );

        let automation_err =
            classify_osascript_error("execution error: Not authorized to send Apple events (-1743)");
        assert!(
            matches!(automation_err, AppError::OfficeComError(msg) if msg.contains("Privacy & Security"))
        );

        let accessibility_err = classify_osascript_error(
            "execution error: System Events got an error: osascript is not allowed assistive access. (-1719)",
        );
        assert!(
            matches!(accessibility_err, AppError::OfficeComError(msg) if msg.contains("Accessibility"))
        );

        let send_keystroke_err = classify_osascript_error(
            "execution error: System Events got an error: osascript is not allowed to send keystrokes. (-25211)",
        );
        assert!(
            matches!(send_keystroke_err, AppError::OfficeComError(msg) if msg.contains("Privacy & Security"))
        );

        let empty_err = classify_osascript_error("   ");
        assert!(matches!(empty_err, AppError::OfficeComError(msg) if !msg.is_empty()));

        let generic = classify_osascript_error("syntax error");
        assert_eq!(
            generic,
            AppError::OfficeComError("syntax error".to_string())
        );
    }

    #[test]
    fn builds_context_and_paste_scripts_for_word_and_powerpoint() {
        let word_ctx = build_context_script(OfficeTarget::Word);
        assert!(word_ctx.contains("Microsoft Word"));
        assert!(word_ctx.contains("count of documents"));
        assert!(word_ctx.contains("no_document|12"));
        assert!(word_ctx.contains("font size of font object of selection"));

        let ppt_ctx = build_context_script(OfficeTarget::PowerPoint);
        assert!(ppt_ctx.contains("Microsoft PowerPoint"));
        assert!(ppt_ctx.contains("count of presentations"));
        assert!(ppt_ctx.contains("no_document|18"));
        assert!(ppt_ctx.contains("font size of font of text range of selection of active window"));

        let word_paste = build_paste_script(OfficeTarget::Word);
        assert!(word_paste.contains("count of documents"));
        assert!(word_paste.contains("NO_DOCUMENT"));
        assert!(word_paste.contains("tell process \"Microsoft Word\""));

        let ppt_paste = build_paste_script(OfficeTarget::PowerPoint);
        assert!(ppt_paste.contains("Microsoft PowerPoint"));
        assert!(ppt_paste.contains("count of presentations"));
        assert!(ppt_paste.contains("NO_DOCUMENT"));
        assert!(ppt_paste.contains("tell process \"Microsoft PowerPoint\""));
    }

    #[test]
    fn builds_escaped_png_clipboard_script() {
        let path = std::path::Path::new("/tmp/openmath \"test\"\\img.png");
        let script = build_set_png_clipboard_script(path);
        assert_eq!(
            script,
            "set the clipboard to (read (POSIX file \"/tmp/openmath \\\"test\\\"\\\\img.png\") as «class PNGf»)"
        );
    }
}
