use std::borrow::Cow;

use gpui_kit::{App, AssetSource, Result, SharedString};

const EQUATION_MARK: &str = "openmath/equation-mark.svg";

pub(crate) struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == EQUATION_MARK {
            Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/equation-mark.svg"
            ))))
        } else {
            gpui_kit::assets::AllAssets.load(path)
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        if path == "openmath/" {
            Ok(vec![EQUATION_MARK.into()])
        } else {
            gpui_kit::assets::AllAssets.list(path)
        }
    }
}

pub(crate) fn register_fonts(cx: &App) {
    let _ = cx
        .text_system()
        .add_fonts(vec![Cow::Borrowed(include_bytes!(
            "../assets/JetBrainsMono.ttf"
        ))]);
}

pub(crate) fn equation_mark() -> gpui_kit::Svg {
    gpui_kit::svg().path(EQUATION_MARK)
}
