use openmath_app::AppError;
use openmath_domain::{InsertMode, OfficeContext, OfficeTarget, OmmlPayload};

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) const fn office_app_name(target: OfficeTarget) -> &'static str {
    match target {
        OfficeTarget::Word => "Microsoft Word",
        OfficeTarget::PowerPoint => "Microsoft PowerPoint",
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
             \tset fontSize to 12\n\
             \ttry\n\
             \t\ttell application \"{app}\"\n\
             \t\t\tif (count of documents) > 0 then\n\
             \t\t\t\tset fs to font size of font object of selection\n\
             \t\t\t\tif fs is not missing value then set fontSize to fs\n\
             \t\t\tend if\n\
             \t\tend tell\n\
             \tend try\n\
             \treturn \"running|\" & (fontSize as text)\n\
             else\n\
             \treturn \"not_running|12\"\n\
             end if"
        ),
        OfficeTarget::PowerPoint => format!(
            "if application \"{app}\" is running then\n\
             \treturn \"running|18\"\n\
             else\n\
             \treturn \"not_running|18\"\n\
             end if"
        ),
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn build_paste_script(target: OfficeTarget) -> String {
    let app = office_app_name(target);
    format!(
        "if application \"{app}\" is not running then\n\
         \terror \"NOT_RUNNING\"\n\
         end if\n\
         tell application \"{app}\" to activate\n\
         delay 0.08\n\
         tell application \"System Events\" to keystroke \"v\" using command down"
    )
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn parse_context_output(stdout: &str) -> OfficeContext {
    let trimmed = stdout.trim();
    let mut parts = trimmed.splitn(2, '|');
    let running = parts.next().is_some_and(|status| status == "running");
    let parsed_size = parts
        .next()
        .and_then(|raw| raw.trim().replace(',', ".").parse::<f64>().ok())
        .filter(|size| size.is_finite() && (4.0..=144.0).contains(size))
        .unwrap_or(12.0);

    OfficeContext {
        running,
        font_size_pt: parsed_size,
        selection_has_omath: false,
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn classify_osascript_error(stderr: &str) -> AppError {
    let trimmed = stderr.trim();
    let lower = trimmed.to_ascii_lowercase();
    if trimmed.contains("NOT_RUNNING") {
        return AppError::OfficeNotRunning;
    }
    if lower.contains("-1743")
        || lower.contains("not authorized")
        || lower.contains("not allowed assistive access")
    {
        return AppError::OfficeComError(
            "Thiếu quyền Automation hoặc Accessibility trên macOS. Hãy bật quyền cho OpenMathWord trong System Settings -> Privacy & Security rồi thử lại.".to_string(),
        );
    }
    AppError::OfficeComError(if trimmed.is_empty() {
        "osascript exited with an unknown error".to_string()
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

        let fallback_payload = OmmlPayload {
            mathml: "   ".to_string(),
            ..payload
        };
        let fallback = prepare_mathml_for_macos(&fallback_payload, InsertMode::Display);
        assert!(fallback.starts_with("<m:oMath>"));
    }

    #[test]
    fn parses_context_output_safely() {
        let running = parse_context_output("running|14.5\n");
        assert!(running.running);
        assert!((running.font_size_pt - 14.5).abs() < f64::EPSILON);

        let stopped = parse_context_output("not_running|12");
        assert!(!stopped.running);
        assert!((stopped.font_size_pt - 12.0).abs() < f64::EPSILON);

        let malformed = parse_context_output("running|NaN");
        assert!(malformed.running);
        assert!((malformed.font_size_pt - 12.0).abs() < f64::EPSILON);
    }

    #[test]
    fn classifies_osascript_errors_clearly() {
        assert_eq!(
            classify_osascript_error("execution error: NOT_RUNNING (-2700)"),
            AppError::OfficeNotRunning
        );

        let perm_err =
            classify_osascript_error("execution error: Not authorized to send Apple events (-1743)");
        assert!(matches!(perm_err, AppError::OfficeComError(msg) if msg.contains("Privacy & Security")));

        let generic = classify_osascript_error("syntax error");
        assert_eq!(
            generic,
            AppError::OfficeComError("syntax error".to_string())
        );
    }

    #[test]
    fn builds_scripts_with_expected_target_app() {
        assert!(build_context_script(OfficeTarget::Word).contains("Microsoft Word"));
        assert!(build_paste_script(OfficeTarget::PowerPoint).contains("Microsoft PowerPoint"));
    }
}
