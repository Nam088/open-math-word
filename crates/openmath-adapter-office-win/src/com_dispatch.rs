use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

use openmath_app::AppError;
use openmath_domain::{GraphicPayload, InsertMode, OfficeContext, OfficeTarget, OmmlPayload};
use windows::Win32::Foundation::{
    DISP_E_EXCEPTION, DISP_E_UNKNOWNNAME, E_ACCESSDENIED, RPC_E_CALL_REJECTED,
    RPC_E_SERVERCALL_RETRYLATER,
};
use windows::Win32::System::Com::{
    CLSIDFromProgID, COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize, DISPATCH_FLAGS,
    DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPPARAMS, IDispatch,
};
use windows::Win32::System::Ole::{DISPID_PROPERTYPUT, GetActiveObject};
use windows::Win32::System::Variant::{VARIANT, VT_BSTR, VT_R4, VariantClear};
use windows::core::{BSTR, GUID, HRESULT, HSTRING, Interface, PCWSTR};

use crate::win_clipboard::ClipboardRestoreGuard;

const DEFAULT_WORD_FONT_PT: f64 = 12.0;
const DEFAULT_PPT_FONT_PT: f64 = 18.0;
const MIN_FONT_SIZE_PT: f64 = 4.0;
const MAX_FONT_SIZE_PT: f64 = 200.0;
const COM_RETRY_ATTEMPTS: usize = 3;
const COM_RETRY_DELAY: Duration = Duration::from_millis(50);

/// `PowerPoint` `PpSelectionType` constants (`ppSelectionShapes = 2`, `ppSelectionText = 3`).
const PP_SELECTION_SHAPES: i32 = 2;
const PP_SELECTION_TEXT: i32 = 3;
/// Office `MsoTriState::msoTrue` constant (`-1`).
const MSO_TRUE: i32 = -1;

/// RAII guard for Single-Threaded Apartment COM initialization on the current thread.
pub(crate) struct ComStaGuard;

impl ComStaGuard {
    pub(crate) fn init() -> Result<Self, AppError> {
        // SAFETY: Called once on the dedicated STA worker thread; matched by `CoUninitialize` in `Drop`.
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if hr.is_err() {
            return Err(AppError::OfficeComError(format!(
                "Không thể khởi tạo COM STA (0x{:08x})",
                hr.0
            )));
        }
        Ok(Self)
    }
}

impl Drop for ComStaGuard {
    fn drop(&mut self) {
        // SAFETY: Matches successful `CoInitializeEx` on the same STA thread.
        unsafe { CoUninitialize() };
    }
}

/// RAII wrapper for `VARIANT` ensuring `VariantClear` runs on every exit path.
struct OwnedVariant(VARIANT);

impl OwnedVariant {
    fn empty() -> Self {
        Self(VARIANT::default())
    }

    fn from_bool(val: bool) -> Self {
        Self(VARIANT::from(val))
    }

    fn from_bstr(val: &str) -> Self {
        Self(VARIANT::from(BSTR::from(val)))
    }

    fn from_i32(val: i32) -> Self {
        Self(VARIANT::from(val))
    }

    fn from_f32(val: f32) -> Self {
        Self(VARIANT::from(val))
    }

    fn as_f64(&self) -> Option<f64> {
        if let Ok(v) = f64::try_from(&self.0) {
            return v.is_finite().then_some(v);
        }
        // SAFETY: Inspecting `VARIANT` discriminant before reading the `fltVal` union member (`VT_R4`).
        unsafe {
            if self.0.Anonymous.Anonymous.vt == VT_R4 {
                let v = f64::from(self.0.Anonymous.Anonymous.Anonymous.fltVal);
                return v.is_finite().then_some(v);
            }
        }
        if let Ok(v) = i32::try_from(&self.0) {
            return Some(f64::from(v));
        }
        if let Ok(v) = i16::try_from(&self.0) {
            return Some(f64::from(v));
        }
        None
    }

    fn as_i32(&self) -> Option<i32> {
        i32::try_from(&self.0)
            .ok()
            .or_else(|| i16::try_from(&self.0).ok().map(i32::from))
    }

    fn as_string(&self) -> Option<String> {
        // SAFETY: Inspecting `VARIANT` discriminant before reading the `bstrVal` union member (`VT_BSTR`).
        unsafe {
            if self.0.Anonymous.Anonymous.vt == VT_BSTR {
                return Some(self.0.Anonymous.Anonymous.Anonymous.bstrVal.to_string());
            }
        }
        None
    }

    fn as_dispatch(&self, target: OfficeTarget) -> Result<SafeDispatch, AppError> {
        let disp = IDispatch::try_from(&self.0).map_err(|_| {
            AppError::OfficeComError(format!(
                "Đối tượng trả về từ {} không hỗ trợ IDispatch",
                app_display_name(target)
            ))
        })?;
        Ok(SafeDispatch { disp, target })
    }
}

impl Drop for OwnedVariant {
    fn drop(&mut self) {
        // SAFETY: Owned `VARIANT` initialized by default or COM `Invoke`; `VariantClear` releases inner resources.
        unsafe {
            let _ = VariantClear(&raw mut self.0);
        }
    }
}

/// RAII wrapper for a `DISPPARAMS` argument list ensuring `VariantClear` on every element.
struct OwnedVariantList(Vec<VARIANT>);

impl Drop for OwnedVariantList {
    fn drop(&mut self) {
        for var in &mut self.0 {
            // SAFETY: Each element was initialized via `VARIANT::from(...)` and is cleared once on drop.
            unsafe {
                let _ = VariantClear(&raw mut *var);
            }
        }
    }
}

/// RAII temporary `.png` file written for Office `AddPicture` and removed on drop.
struct TempPngFile {
    path: std::path::PathBuf,
}

impl TempPngFile {
    fn write_unique(png_bytes: &[u8]) -> Result<Self, AppError> {
        static SEQ: AtomicU64 = AtomicU64::new(1);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("openmath_office_graphic_{pid}_{seq}.png"));
        std::fs::write(&path, png_bytes).map_err(|e| {
            AppError::StorageError(format!("Không thể tạo tệp PNG tạm để chèn vào Office: {e}"))
        })?;
        Ok(Self { path })
    }

    fn path_str(&self) -> Result<&str, AppError> {
        self.path.to_str().ok_or_else(|| {
            AppError::StorageError("Đường dẫn tệp PNG tạm chứa ký tự không hợp lệ".into())
        })
    }
}

impl Drop for TempPngFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

#[derive(Clone)]
struct SafeDispatch {
    disp: IDispatch,
    target: OfficeTarget,
}

impl SafeDispatch {
    fn get_active_object(target: OfficeTarget) -> Result<Self, AppError> {
        let wide = HSTRING::from(prog_id_for(target));
        // SAFETY: `wide` is a valid null-terminated UTF-16 string; `CLSIDFromProgID` returns a stack `GUID`.
        let clsid = unsafe { CLSIDFromProgID(PCWSTR(wide.as_ptr())) }
            .map_err(|_| AppError::OfficeNotRunning)?;

        let mut unk = None;
        // SAFETY: `clsid` is a valid `GUID` reference and `unk` receives the optional active `IUnknown`.
        unsafe { GetActiveObject(&raw const clsid, None, &raw mut unk) }
            .map_err(|_| AppError::OfficeNotRunning)?;
        let Some(unknown) = unk else {
            return Err(AppError::OfficeNotRunning);
        };
        let disp: IDispatch = unknown.cast().map_err(|_| {
            AppError::OfficeComError(format!(
                "Không lấy được giao diện IDispatch của {}",
                app_display_name(target)
            ))
        })?;
        Ok(Self { disp, target })
    }

    fn disp_id(&self, name: &str) -> Result<i32, AppError> {
        let wide = HSTRING::from(name);
        let mut names = [PCWSTR(wide.as_ptr())];
        let mut dispid = 0i32;
        // SAFETY: `names` contains 1 valid `PCWSTR` and `dispid` receives 1 `DISPID`.
        unsafe {
            self.disp.GetIDsOfNames(
                &GUID::zeroed(),
                names.as_mut_ptr(),
                1,
                0x0400,
                &raw mut dispid,
            )
        }
        .map_err(|e| translate_com_error(self.target, &e))?;
        Ok(dispid)
    }

    fn get_prop(&self, name: &str) -> Result<OwnedVariant, AppError> {
        let id = self.disp_id(name)?;
        let mut params = DISPPARAMS::default();
        self.invoke_with_retry(id, DISPATCH_PROPERTYGET, &mut params)
    }

    fn get_prop_dispatch(&self, name: &str) -> Result<Self, AppError> {
        self.get_prop(name)?.as_dispatch(self.target)
    }

    fn put_prop(&self, name: &str, mut arg: OwnedVariant) -> Result<(), AppError> {
        let id = self.disp_id(name)?;
        let mut named_arg = DISPID_PROPERTYPUT;
        let mut params = DISPPARAMS {
            rgvarg: &raw mut arg.0,
            rgdispidNamedArgs: &raw mut named_arg,
            cArgs: 1,
            cNamedArgs: 1,
        };
        let _ = self.invoke_with_retry(id, DISPATCH_PROPERTYPUT, &mut params)?;
        Ok(())
    }

    fn put_bool(&self, name: &str, value: bool) -> Result<(), AppError> {
        self.put_prop(name, OwnedVariant::from_bool(value))
    }

    fn call_method_str(&self, name: &str, arg_str: &str) -> Result<OwnedVariant, AppError> {
        let id = self.disp_id(name)?;
        let mut arg = OwnedVariant::from_bstr(arg_str);
        let mut params = DISPPARAMS {
            rgvarg: &raw mut arg.0,
            rgdispidNamedArgs: std::ptr::null_mut(),
            cArgs: 1,
            cNamedArgs: 0,
        };
        self.invoke_with_retry(id, DISPATCH_METHOD, &mut params)
    }

    fn call_method_i32(&self, name: &str, arg_i32: i32) -> Result<OwnedVariant, AppError> {
        let id = self.disp_id(name)?;
        let mut arg = OwnedVariant(VARIANT::from(arg_i32));
        let mut params = DISPPARAMS {
            rgvarg: &raw mut arg.0,
            rgdispidNamedArgs: std::ptr::null_mut(),
            cArgs: 1,
            cNamedArgs: 0,
        };
        self.invoke_with_retry(id, DISPATCH_METHOD, &mut params)
    }

    fn call_method_no_args(&self, name: &str) -> Result<OwnedVariant, AppError> {
        let id = self.disp_id(name)?;
        let mut params = DISPPARAMS::default();
        self.invoke_with_retry(id, DISPATCH_METHOD, &mut params)
    }

    fn call_method_variants(
        &self,
        name: &str,
        args: &mut OwnedVariantList,
    ) -> Result<OwnedVariant, AppError> {
        let id = self.disp_id(name)?;
        let count = u32::try_from(args.0.len())
            .map_err(|_| AppError::OfficeComError("Quá nhiều tham số COM".into()))?;
        let mut params = DISPPARAMS {
            rgvarg: if args.0.is_empty() {
                std::ptr::null_mut()
            } else {
                args.0.as_mut_ptr()
            },
            rgdispidNamedArgs: std::ptr::null_mut(),
            cArgs: count,
            cNamedArgs: 0,
        };
        self.invoke_with_retry(id, DISPATCH_METHOD, &mut params)
    }

    fn invoke_with_retry(
        &self,
        dispid: i32,
        flags: DISPATCH_FLAGS,
        params: &mut DISPPARAMS,
    ) -> Result<OwnedVariant, AppError> {
        for attempt in 0..COM_RETRY_ATTEMPTS {
            let mut result = OwnedVariant::empty();
            // SAFETY: `params` points to live `VARIANT`s for the entire duration of this `Invoke` call.
            let res = unsafe {
                self.disp.Invoke(
                    dispid,
                    &GUID::zeroed(),
                    0x0400,
                    flags,
                    params,
                    Some(&raw mut result.0),
                    None,
                    None,
                )
            };
            match res {
                Ok(()) => return Ok(result),
                Err(err) if is_retryable_busy(err.code()) && attempt + 1 < COM_RETRY_ATTEMPTS => {
                    thread::sleep(COM_RETRY_DELAY);
                }
                Err(err) => return Err(translate_com_error(self.target, &err)),
            }
        }
        Err(AppError::OfficeBusy)
    }
}

/// Ensures `Word.Application.ScreenUpdating` is always restored to `true` and repainted.
struct ScreenUpdatingGuard {
    app: SafeDispatch,
}

impl ScreenUpdatingGuard {
    fn suspend(app: SafeDispatch) -> Self {
        let _ = app.put_bool("ScreenUpdating", false);
        Self { app }
    }
}

impl Drop for ScreenUpdatingGuard {
    fn drop(&mut self) {
        let _ = self.app.put_bool("ScreenUpdating", true);
        let _ = self.app.call_method_no_args("ScreenRefresh");
    }
}

pub(crate) fn get_office_context(target: OfficeTarget) -> Result<OfficeContext, AppError> {
    match target {
        OfficeTarget::Word => get_word_context(),
        OfficeTarget::PowerPoint => get_powerpoint_context(),
    }
}

pub(crate) fn insert_omml(
    target: OfficeTarget,
    payload: &OmmlPayload,
    mode: InsertMode,
) -> Result<(), AppError> {
    match target {
        OfficeTarget::Word => insert_into_word(payload, mode),
        OfficeTarget::PowerPoint => insert_into_powerpoint(payload, mode),
    }
}

pub(crate) fn insert_graphic(
    target: OfficeTarget,
    graphic: &GraphicPayload,
) -> Result<(), AppError> {
    if graphic.png_bytes.is_empty() {
        return Err(AppError::ConversionFailed(
            "Dữ liệu ảnh PNG trống, không thể chèn vào Microsoft Office".into(),
        ));
    }
    let temp_png = TempPngFile::write_unique(&graphic.png_bytes)?;
    let path_str = temp_png.path_str()?;
    match target {
        OfficeTarget::Word => insert_graphic_into_word(path_str, graphic),
        OfficeTarget::PowerPoint => insert_graphic_into_powerpoint(path_str, graphic),
    }
}

pub(crate) fn read_selected_omml(target: OfficeTarget) -> Result<Option<String>, AppError> {
    if target != OfficeTarget::Word {
        return Ok(None);
    }
    let word = SafeDispatch::get_active_object(OfficeTarget::Word)?;
    let docs_count = read_collection_count_checked(&word, "Documents")?;
    if docs_count <= 0 {
        return Ok(None);
    }
    let selection = word.get_prop_dispatch("Selection")?;
    let omaths = match selection.get_prop_dispatch("OMaths") {
        Ok(col) if col.get_prop("Count").ok().and_then(|v| v.as_i32()).unwrap_or(0) > 0 => col,
        _ => {
            let range = selection.get_prop_dispatch("Range")?;
            let col = range.get_prop_dispatch("OMaths")?;
            if col.get_prop("Count").ok().and_then(|v| v.as_i32()).unwrap_or(0) <= 0 {
                return Ok(None);
            }
            col
        }
    };
    let first = omaths.call_method_i32("Item", 1)?.as_dispatch(OfficeTarget::Word)?;
    let math_range = first.get_prop_dispatch("Range")?;
    Ok(math_range.get_prop("WordOpenXML")?.as_string())
}

pub(crate) fn update_selected_omml(
    target: OfficeTarget,
    payload: &OmmlPayload,
    mode: InsertMode,
) -> Result<(), AppError> {
    if target != OfficeTarget::Word {
        return insert_into_powerpoint(payload, mode);
    }
    let word = SafeDispatch::get_active_object(OfficeTarget::Word)?;
    let docs_count = read_collection_count_checked(&word, "Documents")?;
    if docs_count <= 0 {
        return Err(AppError::OfficeComError(
            "Microsoft Word đang mở nhưng chưa có tài liệu nào.".into(),
        ));
    }
    let _screen_guard = ScreenUpdatingGuard::suspend(word.clone());
    let selection = word.get_prop_dispatch("Selection")?;
    let omaths = selection.get_prop_dispatch("OMaths")?;
    if omaths.get_prop("Count").ok().and_then(|v| v.as_i32()).unwrap_or(0) > 0 {
        let first = omaths.call_method_i32("Item", 1)?.as_dispatch(OfficeTarget::Word)?;
        let math_range = first.get_prop_dispatch("Range")?;
        let _ = math_range.call_method_str("InsertXML", &payload.word_open_xml)?;
        return Ok(());
    }
    insert_into_word(payload, mode)
}

fn get_word_context() -> Result<OfficeContext, AppError> {
    let app = match SafeDispatch::get_active_object(OfficeTarget::Word) {
        Ok(app) => app,
        Err(AppError::OfficeNotRunning) => return Ok(OfficeContext::default()),
        Err(err) => return Err(err),
    };

    let docs_count = read_collection_count_checked(&app, "Documents")?;
    if docs_count <= 0 {
        return Ok(OfficeContext {
            running: false,
            font_size_pt: DEFAULT_WORD_FONT_PT,
            selection_has_omath: false,
        });
    }

    let Ok(selection) = app.get_prop_dispatch("Selection") else {
        return Ok(OfficeContext {
            running: true,
            font_size_pt: DEFAULT_WORD_FONT_PT,
            selection_has_omath: false,
        });
    };

    let range = selection.get_prop_dispatch("Range").ok();

    let raw_font_size = read_font_size(&selection).or_else(|| range.as_ref().and_then(read_font_size));
    let font_size_pt = sanitize_font_size(raw_font_size, DEFAULT_WORD_FONT_PT);

    let selection_omath_count = read_collection_count(&selection, "OMaths");
    let selection_has_omath = if selection_omath_count > 0 {
        true
    } else {
        range
            .as_ref()
            .is_some_and(|r| read_collection_count(r, "OMaths") > 0)
    };

    Ok(OfficeContext {
        running: true,
        font_size_pt,
        selection_has_omath,
    })
}

fn get_powerpoint_context() -> Result<OfficeContext, AppError> {
    let app = match SafeDispatch::get_active_object(OfficeTarget::PowerPoint) {
        Ok(app) => app,
        Err(AppError::OfficeNotRunning) => return Ok(OfficeContext::default()),
        Err(err) => return Err(err),
    };

    let presentations_count = read_collection_count_checked(&app, "Presentations")?;
    if presentations_count <= 0 {
        return Ok(OfficeContext {
            running: false,
            font_size_pt: DEFAULT_PPT_FONT_PT,
            selection_has_omath: false,
        });
    }

    let font_size_pt = sanitize_font_size(read_powerpoint_font_size(&app), DEFAULT_PPT_FONT_PT);
    Ok(OfficeContext {
        running: true,
        font_size_pt,
        selection_has_omath: false,
    })
}

fn insert_into_word(payload: &OmmlPayload, mode: InsertMode) -> Result<(), AppError> {
    if payload.word_open_xml.trim().is_empty() {
        return Err(AppError::ConversionFailed(
            "Dữ liệu WordOpenXML trống, không thể chèn vào Microsoft Word".into(),
        ));
    }

    let word = SafeDispatch::get_active_object(OfficeTarget::Word)?;
    let docs_count = read_collection_count_checked(&word, "Documents")?;
    if docs_count <= 0 {
        return Err(AppError::OfficeComError(
            "Microsoft Word đang mở nhưng chưa có tài liệu nào. Hãy mở một tài liệu rồi thử lại."
                .into(),
        ));
    }

    let _screen_guard = ScreenUpdatingGuard::suspend(word.clone());
    let selection = word.get_prop_dispatch("Selection")?;

    if mode == InsertMode::Display && selection_paragraph_has_content(&selection) {
        let _ = selection.call_method_no_args("TypeParagraph")?;
    }

    let _ = selection.call_method_str("InsertXML", &payload.word_open_xml)?;
    Ok(())
}

fn insert_into_powerpoint(payload: &OmmlPayload, mode: InsertMode) -> Result<(), AppError> {
    let mathml = prepare_mathml_for_powerpoint(payload, mode)?;

    let ppt = SafeDispatch::get_active_object(OfficeTarget::PowerPoint)?;
    let presentations_count = read_collection_count_checked(&ppt, "Presentations")?;
    if presentations_count <= 0 {
        return Err(AppError::OfficeComError(
            "Microsoft PowerPoint đang mở nhưng chưa có bài trình chiếu nào. Hãy mở một slide rồi thử lại."
                .into(),
        ));
    }

    let active_window = ppt.get_prop_dispatch("ActiveWindow").map_err(|_| {
        AppError::OfficeComError(
            "Không tìm thấy cửa sổ trình chiếu đang hoạt động trong Microsoft PowerPoint.".into(),
        )
    })?;

    ensure_powerpoint_text_selection(&active_window, mode)?;

    let mut clipboard_guard = ClipboardRestoreGuard::capture_and_write(&mathml)?;
    let view = active_window.get_prop_dispatch("View")?;
    let _ = view.call_method_no_args("Paste")?;
    clipboard_guard.mark_paste_succeeded();
    Ok(())
}

fn insert_graphic_into_word(path_str: &str, graphic: &GraphicPayload) -> Result<(), AppError> {
    let word = SafeDispatch::get_active_object(OfficeTarget::Word)?;
    let docs_count = read_collection_count_checked(&word, "Documents")?;
    if docs_count <= 0 {
        return Err(AppError::OfficeComError(
            "Microsoft Word đang mở nhưng chưa có tài liệu nào. Hãy mở một tài liệu rồi thử lại."
                .into(),
        ));
    }

    let _screen_guard = ScreenUpdatingGuard::suspend(word.clone());
    let selection = word.get_prop_dispatch("Selection")?;
    let inline_shapes = selection.get_prop_dispatch("InlineShapes")?;

    // Word `InlineShapes.AddPicture(FileName, LinkToFile, SaveWithDocument)` in reverse order.
    let mut args = OwnedVariantList(vec![
        VARIANT::from(true),
        VARIANT::from(false),
        VARIANT::from(BSTR::from(path_str)),
    ]);
    let shape = inline_shapes
        .call_method_variants("AddPicture", &mut args)?
        .as_dispatch(OfficeTarget::Word)?;

    let (width_pt, height_pt) = sanitize_graphic_dimensions(graphic);
    if width_pt > 0.0 && height_pt > 0.0 {
        let _ = shape.put_prop("LockAspectRatio", OwnedVariant::from_i32(0));
        let _ = shape.put_prop("Width", OwnedVariant::from_f32(width_pt));
        let _ = shape.put_prop("Height", OwnedVariant::from_f32(height_pt));
    }
    if !graphic.alt_text.trim().is_empty() {
        let _ = shape.put_prop(
            "AlternativeText",
            OwnedVariant::from_bstr(graphic.alt_text.trim()),
        );
    }
    Ok(())
}

fn insert_graphic_into_powerpoint(
    path_str: &str,
    graphic: &GraphicPayload,
) -> Result<(), AppError> {
    let ppt = SafeDispatch::get_active_object(OfficeTarget::PowerPoint)?;
    let presentations_count = read_collection_count_checked(&ppt, "Presentations")?;
    if presentations_count <= 0 {
        return Err(AppError::OfficeComError(
            "Microsoft PowerPoint đang mở nhưng chưa có bài trình chiếu nào. Hãy mở một slide rồi thử lại."
                .into(),
        ));
    }

    let active_window = ppt.get_prop_dispatch("ActiveWindow").map_err(|_| {
        AppError::OfficeComError(
            "Không tìm thấy cửa sổ trình chiếu đang hoạt động trong Microsoft PowerPoint.".into(),
        )
    })?;
    let view = active_window.get_prop_dispatch("View")?;
    let slide = view.get_prop_dispatch("Slide").map_err(|_| {
        AppError::OfficeComError(
            "Không tìm thấy slide đang hoạt động trong Microsoft PowerPoint. Hãy chuyển sang chế độ sửa slide rồi thử lại."
                .into(),
        )
    })?;
    let shapes = slide.get_prop_dispatch("Shapes")?;

    let (width_pt, height_pt) = sanitize_graphic_dimensions(graphic);
    let (left_pt, top_pt) = compute_powerpoint_insert_origin(&ppt, width_pt, height_pt);

    // PowerPoint `Shapes.AddPicture(FileName, LinkToFile, SaveWithDocument, Left, Top, Width, Height)` in reverse order.
    let mut args = OwnedVariantList(vec![
        VARIANT::from(height_pt),
        VARIANT::from(width_pt),
        VARIANT::from(top_pt),
        VARIANT::from(left_pt),
        VARIANT::from(MSO_TRUE),
        VARIANT::from(0i32),
        VARIANT::from(BSTR::from(path_str)),
    ]);
    let shape = shapes
        .call_method_variants("AddPicture", &mut args)?
        .as_dispatch(OfficeTarget::PowerPoint)?;

    if !graphic.alt_text.trim().is_empty() {
        let _ = shape.put_prop(
            "AlternativeText",
            OwnedVariant::from_bstr(graphic.alt_text.trim()),
        );
    }
    let _ = shape.call_method_no_args("Select");
    Ok(())
}

#[allow(clippy::cast_possible_truncation)]
fn sanitize_graphic_dimensions(graphic: &GraphicPayload) -> (f32, f32) {
    let valid_w = graphic.width_pt.is_finite() && graphic.width_pt > 0.0;
    let valid_h = graphic.height_pt.is_finite() && graphic.height_pt > 0.0;
    if valid_w && valid_h {
        (
            (graphic.width_pt as f32).clamp(1.0, 2000.0),
            (graphic.height_pt as f32).clamp(1.0, 2000.0),
        )
    } else {
        (-1.0, -1.0)
    }
}

#[allow(clippy::cast_possible_truncation)]
fn compute_powerpoint_insert_origin(
    ppt: &SafeDispatch,
    width_pt: f32,
    height_pt: f32,
) -> (f32, f32) {
    let page_setup = ppt
        .get_prop_dispatch("ActivePresentation")
        .and_then(|pres| pres.get_prop_dispatch("PageSetup"))
        .ok();
    let Some(setup) = page_setup else {
        return (72.0, 72.0);
    };
    let slide_w = setup
        .get_prop("SlideWidth")
        .ok()
        .and_then(|v| v.as_f64())
        .map_or(720.0, |w| w as f32);
    let slide_h = setup
        .get_prop("SlideHeight")
        .ok()
        .and_then(|v| v.as_f64())
        .map_or(540.0, |h| h as f32);

    let est_w = if width_pt > 0.0 { width_pt } else { 240.0 };
    let est_h = if height_pt > 0.0 { height_pt } else { 160.0 };
    (
        ((slide_w - est_w) * 0.5).max(24.0),
        ((slide_h - est_h) * 0.5).max(24.0),
    )
}

fn ensure_powerpoint_text_selection(
    active_window: &SafeDispatch,
    mode: InsertMode,
) -> Result<(), AppError> {
    let selection = active_window.get_prop_dispatch("Selection").map_err(|_| {
        AppError::OfficeComError(
            "Chưa chọn khung văn bản trong PowerPoint. Hãy nhấp con trỏ vào một khung chữ (Text Box) trên slide rồi thử lại."
                .into(),
        )
    })?;

    let sel_type = selection
        .get_prop("Type")
        .ok()
        .and_then(|v| v.as_i32())
        .unwrap_or(0);

    if sel_type == PP_SELECTION_TEXT {
        return Ok(());
    }

    if sel_type == PP_SELECTION_SHAPES {
        let shape_range = selection.get_prop_dispatch("ShapeRange").map_err(|_| {
            AppError::OfficeComError(
                "Không đọc được đối tượng đang chọn trong PowerPoint. Hãy nhấp vào một khung chữ (Text Box) rồi thử lại."
                    .into(),
            )
        })?;
        let has_text_frame = shape_range
            .get_prop("HasTextFrame")
            .ok()
            .and_then(|v| v.as_i32())
            .unwrap_or(0);

        if has_text_frame != MSO_TRUE {
            return Err(AppError::OfficeComError(
                "Đối tượng đang chọn trong PowerPoint không chứa khung văn bản. Hãy chọn một khung chữ (Text Box) hoặc đặt con trỏ vào vùng nhập chữ rồi thử lại."
                    .into(),
            ));
        }

        let text_frame = shape_range.get_prop_dispatch("TextFrame")?;
        let text_range = text_frame.get_prop_dispatch("TextRange")?;
        let existing_text = text_range
            .get_prop("Text")
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_default();

        if mode == InsertMode::Display && paragraph_has_visible_content(&existing_text) {
            let _ = text_range.call_method_str("InsertAfter", "\r")?;
        }
        let caret = text_range
            .call_method_str("InsertAfter", "")?
            .as_dispatch(OfficeTarget::PowerPoint)?;
        let _ = caret.call_method_no_args("Select")?;
        return Ok(());
    }

    Err(AppError::OfficeComError(
        "Chưa chọn khung văn bản trong PowerPoint. Hãy nhấp con trỏ vào một khung chữ (Text Box) trên slide rồi thử lại."
            .into(),
    ))
}

fn read_collection_count_checked(owner: &SafeDispatch, prop_name: &str) -> Result<i32, AppError> {
    let collection = owner.get_prop_dispatch(prop_name)?;
    let count_var = collection.get_prop("Count")?;
    Ok(count_var.as_i32().unwrap_or(0))
}

fn read_collection_count(owner: &SafeDispatch, prop_name: &str) -> i32 {
    read_collection_count_checked(owner, prop_name).unwrap_or(0)
}

fn read_font_size(owner: &SafeDispatch) -> Option<f64> {
    owner
        .get_prop_dispatch("Font")
        .and_then(|font| font.get_prop("Size"))
        .ok()
        .and_then(|v| v.as_f64())
}

fn read_powerpoint_font_size(app: &SafeDispatch) -> Option<f64> {
    let active_window = app.get_prop_dispatch("ActiveWindow").ok()?;
    let selection = active_window.get_prop_dispatch("Selection").ok()?;
    let sel_type = selection.get_prop("Type").ok()?.as_i32()?;

    match sel_type {
        PP_SELECTION_TEXT => selection
            .get_prop_dispatch("TextRange")
            .ok()
            .and_then(|tr| read_font_size(&tr))
            .or_else(|| {
                selection
                    .get_prop_dispatch("TextRange2")
                    .ok()
                    .and_then(|tr2| read_font_size(&tr2))
            }),
        PP_SELECTION_SHAPES => {
            let shape_range = selection.get_prop_dispatch("ShapeRange").ok()?;
            let has_text_frame = shape_range.get_prop("HasTextFrame").ok()?.as_i32()?;
            if has_text_frame != MSO_TRUE {
                return None;
            }
            let text_frame = shape_range.get_prop_dispatch("TextFrame").ok()?;
            let text_range = text_frame.get_prop_dispatch("TextRange").ok()?;
            read_font_size(&text_range)
        }
        _ => None,
    }
}

fn selection_paragraph_has_content(selection: &SafeDispatch) -> bool {
    let text = selection
        .get_prop_dispatch("Paragraphs")
        .and_then(|paras| paras.get_prop_dispatch("First"))
        .and_then(|first| first.get_prop_dispatch("Range"))
        .and_then(|range| range.get_prop("Text"))
        .ok()
        .and_then(|v| v.as_string());

    // Default to `true` when paragraph text cannot be queried so Display mode stays on a dedicated line.
    text.is_none_or(|raw| paragraph_has_visible_content(&raw))
}

fn paragraph_has_visible_content(raw_text: &str) -> bool {
    !raw_text
        .trim_matches(|ch: char| ch.is_whitespace() || ch == '\u{0007}')
        .is_empty()
}

fn prepare_mathml_for_powerpoint(
    payload: &OmmlPayload,
    mode: InsertMode,
) -> Result<String, AppError> {
    let raw = if payload.mathml.trim().is_empty() {
        payload.omath_fragment.trim()
    } else {
        payload.mathml.trim()
    };

    if raw.is_empty() {
        return Err(AppError::ConversionFailed(
            "Dữ liệu công thức MathML/OMML trống, không thể chèn vào PowerPoint".into(),
        ));
    }

    if mode != InsertMode::Display {
        return Ok(raw.to_string());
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
                return Ok(out);
            }
        }
    }

    Ok(raw.to_string())
}

fn sanitize_font_size(raw: Option<f64>, default_pt: f64) -> f64 {
    raw.filter(|size| size.is_finite() && (MIN_FONT_SIZE_PT..=MAX_FONT_SIZE_PT).contains(size))
        .unwrap_or(default_pt)
}

const fn prog_id_for(target: OfficeTarget) -> &'static str {
    match target {
        OfficeTarget::Word => "Word.Application",
        OfficeTarget::PowerPoint => "PowerPoint.Application",
    }
}

const fn app_display_name(target: OfficeTarget) -> &'static str {
    match target {
        OfficeTarget::Word => "Microsoft Word",
        OfficeTarget::PowerPoint => "Microsoft PowerPoint",
    }
}

fn is_retryable_busy(code: HRESULT) -> bool {
    code == RPC_E_CALL_REJECTED || code == RPC_E_SERVERCALL_RETRYLATER
}

fn translate_com_error(target: OfficeTarget, err: &windows::core::Error) -> AppError {
    translate_hresult(target, err.code())
}

fn translate_hresult(target: OfficeTarget, code: HRESULT) -> AppError {
    let app = app_display_name(target);
    if is_retryable_busy(code) {
        AppError::OfficeBusy
    } else if code == DISP_E_EXCEPTION {
        AppError::OfficeComError(format!(
            "{app} từ chối thao tác trên vùng chọn hiện tại. Hãy kiểm tra vị trí con trỏ hoặc tắt chế độ chỉ đọc (Protected View)."
        ))
    } else if code == DISP_E_UNKNOWNNAME {
        AppError::OfficeComError(format!(
            "{app} không hỗ trợ thao tác này ở chế độ hiện tại."
        ))
    } else if code == E_ACCESSDENIED {
        AppError::OfficeComError(format!(
            "Không đủ quyền tự động hóa {app}. Hãy chạy ứng dụng cùng mức quyền với {app}."
        ))
    } else {
        AppError::OfficeComError(format!("Lỗi COM từ {app} (0x{:08x})", code.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_prog_ids_and_display_names() {
        assert_eq!(prog_id_for(OfficeTarget::Word), "Word.Application");
        assert_eq!(
            prog_id_for(OfficeTarget::PowerPoint),
            "PowerPoint.Application"
        );
        assert_eq!(app_display_name(OfficeTarget::Word), "Microsoft Word");
        assert_eq!(
            app_display_name(OfficeTarget::PowerPoint),
            "Microsoft PowerPoint"
        );
    }

    #[test]
    fn sanitizes_font_sizes_against_word_undefined_sentinel() {
        assert!((sanitize_font_size(Some(13.5), 12.0) - 13.5).abs() < f64::EPSILON);
        assert!((sanitize_font_size(Some(9_999_999.0), 12.0) - 12.0).abs() < f64::EPSILON);
        assert!((sanitize_font_size(Some(-2.0), 18.0) - 18.0).abs() < f64::EPSILON);
        assert!((sanitize_font_size(Some(f64::NAN), 12.0) - 12.0).abs() < f64::EPSILON);
        assert!((sanitize_font_size(None, 18.0) - 18.0).abs() < f64::EPSILON);
    }

    #[test]
    fn detects_visible_paragraph_content() {
        assert!(!paragraph_has_visible_content(""));
        assert!(!paragraph_has_visible_content("\r"));
        assert!(!paragraph_has_visible_content("\r\u{0007}"));
        assert!(!paragraph_has_visible_content("   \t\r\n"));
        assert!(paragraph_has_visible_content("Phương trình:\r"));
    }

    #[test]
    fn prepares_mathml_for_powerpoint_modes() -> Result<(), AppError> {
        let payload = OmmlPayload {
            omath_fragment: "<m:oMath/>".to_string(),
            word_open_xml: "<pkg:package/>".to_string(),
            mathml: "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><mi>x</mi></math>"
                .to_string(),
        };

        let inline = prepare_mathml_for_powerpoint(&payload, InsertMode::Inline)?;
        assert!(!inline.contains("display=\"block\""));

        let display = prepare_mathml_for_powerpoint(&payload, InsertMode::Display)?;
        assert!(display.starts_with("<math display=\"block\" xmlns="));

        let empty = OmmlPayload {
            omath_fragment: String::new(),
            word_open_xml: String::new(),
            mathml: "   ".to_string(),
        };
        assert!(matches!(
            prepare_mathml_for_powerpoint(&empty, InsertMode::Inline),
            Err(AppError::ConversionFailed(_))
        ));
        Ok(())
    }

    #[test]
    fn translates_com_hresults_with_target_app_name() {
        assert_eq!(
            translate_hresult(OfficeTarget::Word, RPC_E_CALL_REJECTED),
            AppError::OfficeBusy
        );
        assert_eq!(
            translate_hresult(OfficeTarget::PowerPoint, RPC_E_SERVERCALL_RETRYLATER),
            AppError::OfficeBusy
        );

        let ppt_err = translate_hresult(OfficeTarget::PowerPoint, DISP_E_EXCEPTION);
        assert!(
            matches!(ppt_err, AppError::OfficeComError(msg) if msg.contains("Microsoft PowerPoint"))
        );

        let access_err = translate_hresult(OfficeTarget::Word, E_ACCESSDENIED);
        assert!(
            matches!(access_err, AppError::OfficeComError(msg) if msg.contains("Microsoft Word"))
        );
    }
}
