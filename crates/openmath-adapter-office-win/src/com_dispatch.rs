use std::thread;
use std::time::Duration;

use openmath_app::AppError;
use openmath_domain::{InsertMode, OfficeContext, OfficeTarget, OmmlPayload};
use windows::Win32::Foundation::{DISP_E_EXCEPTION, RPC_E_CALL_REJECTED};
use windows::Win32::System::Com::{
    CLSIDFromProgID, COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize, DISPATCH_METHOD,
    DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPPARAMS, IDispatch,
};
use windows::Win32::System::Ole::{DISPID_PROPERTYPUT, GetActiveObject};
use windows::Win32::System::Variant::{VARIANT, VT_R4, VariantClear};
use windows::core::{BSTR, HRESULT, HSTRING, Interface, PCWSTR};

/// RAII guard for Single-Threaded Apartment COM initialization on the current thread.
pub(crate) struct ComStaGuard;

impl ComStaGuard {
    pub(crate) fn init() -> Result<Self, AppError> {
        // SAFETY: Called once on the dedicated STA worker thread; matched by CoUninitialize in Drop.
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
        // SAFETY: Matches successful CoInitializeEx on the same STA thread.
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

    fn as_f64(&self) -> Option<f64> {
        if let Ok(v) = f64::try_from(&self.0) {
            return Some(v);
        }
        // SAFETY: Inspecting VARIANT discriminant before reading the `fltVal` union member (`VT_R4`).
        unsafe {
            if self.0.Anonymous.Anonymous.vt == VT_R4 {
                return Some(f64::from(self.0.Anonymous.Anonymous.Anonymous.fltVal));
            }
        }
        if let Ok(v) = i32::try_from(&self.0) {
            return Some(f64::from(v));
        }
        None
    }

    fn as_i32(&self) -> Option<i32> {
        i32::try_from(&self.0).ok()
    }

    fn as_dispatch(&self) -> Result<SafeDispatch, AppError> {
        let disp = IDispatch::try_from(&self.0)
            .map_err(|_| AppError::OfficeComError("Đối tượng trả về không hỗ trợ IDispatch".into()))?;
        Ok(SafeDispatch(disp))
    }
}

impl Drop for OwnedVariant {
    fn drop(&mut self) {
        // SAFETY: Owned VARIANT initialized by default or COM Invoke; VariantClear releases inner resources.
        unsafe {
            let _ = VariantClear(&raw mut self.0);
        }
    }
}

#[derive(Clone)]
struct SafeDispatch(IDispatch);

impl SafeDispatch {
    fn get_active_object(prog_id: &str) -> Result<Self, AppError> {
        let wide = HSTRING::from(prog_id);
        // SAFETY: `wide` is a valid null-terminated UTF-16 string; `clsid` is stack-allocated output.
        let clsid = unsafe { CLSIDFromProgID(PCWSTR(wide.as_ptr())) }
            .map_err(|_| AppError::OfficeNotRunning)?;

        let mut unk = None;
        // SAFETY: Valid CLSID pointer and output Option<IUnknown>.
        unsafe { GetActiveObject(&raw const clsid, None, &raw mut unk) }
            .map_err(|_| AppError::OfficeNotRunning)?;
        let Some(unknown) = unk else {
            return Err(AppError::OfficeNotRunning);
        };
        let disp: IDispatch = unknown
            .cast()
            .map_err(|_| AppError::OfficeComError("Không lấy được IDispatch của Office".into()))?;
        Ok(Self(disp))
    }

    fn disp_id(&self, name: &str) -> Result<i32, AppError> {
        let wide = HSTRING::from(name);
        let mut names = [PCWSTR(wide.as_ptr())];
        let mut dispid = 0i32;
        // SAFETY: `names` contains 1 valid PCWSTR and `dispid` receives 1 DISPID.
        unsafe {
            self.0.GetIDsOfNames(
                &windows::core::GUID::zeroed(),
                names.as_mut_ptr(),
                1,
                0x0400,
                &raw mut dispid,
            )
        }
        .map_err(|e| translate_com_error(&e))?;
        Ok(dispid)
    }

    fn get_prop(&self, name: &str) -> Result<OwnedVariant, AppError> {
        let id = self.disp_id(name)?;
        let mut params = DISPPARAMS::default();
        self.invoke_with_retry(id, DISPATCH_PROPERTYGET, &mut params)
    }

    fn put_bool(&self, name: &str, value: bool) -> Result<(), AppError> {
        let id = self.disp_id(name)?;
        let mut arg = OwnedVariant::from_bool(value);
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

    fn call_method_no_args(&self, name: &str) -> Result<OwnedVariant, AppError> {
        let id = self.disp_id(name)?;
        let mut params = DISPPARAMS::default();
        self.invoke_with_retry(id, DISPATCH_METHOD, &mut params)
    }

    fn invoke_with_retry(
        &self,
        dispid: i32,
        flags: windows::Win32::System::Com::DISPATCH_FLAGS,
        params: &mut DISPPARAMS,
    ) -> Result<OwnedVariant, AppError> {
        for attempt in 0..3 {
            let mut result = OwnedVariant::empty();
            // SAFETY: `params` points to live VARIANTs for the duration of this Invoke call.
            let res = unsafe {
                self.0.Invoke(
                    dispid,
                    &windows::core::GUID::zeroed(),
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
                Err(err) if err.code() == RPC_E_CALL_REJECTED && attempt < 2 => {
                    thread::sleep(Duration::from_millis(50));
                }
                Err(err) => return Err(translate_com_error(&err)),
            }
        }
        Err(AppError::OfficeBusy)
    }
}

/// Ensures `Word.Application.ScreenUpdating` is always restored to `true`.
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
    }
}

pub(crate) fn get_office_context(target: OfficeTarget) -> Result<OfficeContext, AppError> {
    let prog_id = prog_id_for(target);
    let Ok(app) = SafeDispatch::get_active_object(prog_id) else {
        return Ok(OfficeContext::default());
    };

    if target == OfficeTarget::PowerPoint {
        return Ok(OfficeContext {
            running: true,
            font_size_pt: 24.0,
            selection_has_omath: false,
        });
    }

    let docs_count = app
        .get_prop("Documents")
        .and_then(|v| v.as_dispatch())
        .and_then(|d| d.get_prop("Count"))
        .ok()
        .and_then(|v| v.as_i32())
        .unwrap_or(0);

    if docs_count == 0 {
        return Ok(OfficeContext {
            running: true,
            font_size_pt: 12.0,
            selection_has_omath: false,
        });
    }

    let selection = app.get_prop("Selection")?.as_dispatch()?;
    let range = selection.get_prop("Range")?.as_dispatch()?;
    let font_size_pt = range
        .get_prop("Font")
        .and_then(|v| v.as_dispatch())
        .and_then(|f| f.get_prop("Size"))
        .ok()
        .and_then(|v| v.as_f64())
        .filter(|&s| (4.0..=200.0).contains(&s))
        .unwrap_or(12.0);

    let omath_count = range
        .get_prop("OMaths")
        .and_then(|v| v.as_dispatch())
        .and_then(|m| m.get_prop("Count"))
        .ok()
        .and_then(|v| v.as_i32())
        .unwrap_or(0);

    Ok(OfficeContext {
        running: true,
        font_size_pt,
        selection_has_omath: omath_count > 0,
    })
}

pub(crate) fn insert_omml(
    target: OfficeTarget,
    payload: &OmmlPayload,
    mode: InsertMode,
) -> Result<(), AppError> {
    if target == OfficeTarget::PowerPoint {
        return Err(AppError::OfficeComError(
            "Chèn OMML PowerPoint sẽ được hỗ trợ ở phiên bản v1.5".into(),
        ));
    }

    let word = SafeDispatch::get_active_object(prog_id_for(target))?;
    let docs = word.get_prop("Documents")?.as_dispatch()?;
    let count = docs.get_prop("Count")?.as_i32().unwrap_or(0);
    if count == 0 {
        let _ = docs.call_method_no_args("Add")?;
    }

    let _screen_guard = ScreenUpdatingGuard::suspend(word.clone());
    let selection = word.get_prop("Selection")?.as_dispatch()?;
    if mode == InsertMode::Display {
        let _ = selection.call_method_no_args("TypeParagraph");
    }

    let range = selection.get_prop("Range")?.as_dispatch()?;
    let _ = range.call_method_str("InsertXML", &payload.word_open_xml)?;
    Ok(())
}

const fn prog_id_for(target: OfficeTarget) -> &'static str {
    match target {
        OfficeTarget::Word => "Word.Application",
        OfficeTarget::PowerPoint => "PowerPoint.Application",
    }
}

fn translate_com_error(err: &windows::core::Error) -> AppError {
    let code: HRESULT = err.code();
    if code == RPC_E_CALL_REJECTED {
        AppError::OfficeBusy
    } else if code == DISP_E_EXCEPTION {
        AppError::OfficeComError("Microsoft Word từ chối thao tác trên vùng chọn hiện tại".into())
    } else {
        AppError::OfficeComError(format!("Mã COM 0x{:08x}", code.0))
    }
}
