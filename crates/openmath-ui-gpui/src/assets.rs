use std::borrow::Cow;

use gpui_kit::{App, AssetSource, Result, SharedString};

const EQUATION_MARK: &str = "openmath/equation-mark.svg";

const JETBRAINS_MONO_REGULAR: &[u8] = include_bytes!("../assets/JetBrainsMono.ttf");
pub(crate) const STIX_TWO_MATH_REGULAR: &[u8] =
    include_bytes!("../assets/fonts/STIXTwoMath-Regular.otf");
const STIX_TWO_TEXT_REGULAR: &[u8] = include_bytes!("../assets/fonts/STIXTwoText-Regular.otf");
const STIX_TWO_TEXT_ITALIC: &[u8] = include_bytes!("../assets/fonts/STIXTwoText-Italic.otf");
const STIX_TWO_TEXT_BOLD: &[u8] = include_bytes!("../assets/fonts/STIXTwoText-Bold.otf");
const STIX_TWO_TEXT_BOLD_ITALIC: &[u8] =
    include_bytes!("../assets/fonts/STIXTwoText-BoldItalic.otf");

const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const INTER_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Inter-Medium.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
const INTER_BOLD: &[u8] = include_bytes!("../assets/fonts/Inter-Bold.ttf");

const BUNDLED_FONTS: [&[u8]; 10] = [
    INTER_REGULAR,
    INTER_MEDIUM,
    INTER_SEMIBOLD,
    INTER_BOLD,
    JETBRAINS_MONO_REGULAR,
    STIX_TWO_MATH_REGULAR,
    STIX_TWO_TEXT_REGULAR,
    STIX_TWO_TEXT_ITALIC,
    STIX_TWO_TEXT_BOLD,
    STIX_TWO_TEXT_BOLD_ITALIC,
];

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
    let fonts = BUNDLED_FONTS
        .iter()
        .map(|bytes| Cow::Borrowed(*bytes))
        .collect();
    let _ = cx.text_system().add_fonts(fonts);
}

pub(crate) fn equation_mark() -> gpui_kit::Svg {
    gpui_kit::svg().path(EQUATION_MARK)
}

#[cfg(test)]
mod tests {
    use super::{
        BUNDLED_FONTS, JETBRAINS_MONO_REGULAR, STIX_TWO_MATH_REGULAR, STIX_TWO_TEXT_BOLD,
        STIX_TWO_TEXT_BOLD_ITALIC, STIX_TWO_TEXT_ITALIC, STIX_TWO_TEXT_REGULAR,
    };
    use crate::design::{MATH_FONT, MATH_FONT_STIX_MATH, MATH_FONT_STIX_TEXT, MONO_FONT};

    const TTF_HEADER: [u8; 4] = [0x00, 0x01, 0x00, 0x00];
    const OTF_HEADER: [u8; 4] = *b"OTTO";

    fn read_u16_be(bytes: &[u8], offset: usize) -> Option<u16> {
        let slice = bytes.get(offset..offset + 2)?;
        let arr: [u8; 2] = slice.try_into().ok()?;
        Some(u16::from_be_bytes(arr))
    }

    fn read_u32_be(bytes: &[u8], offset: usize) -> Option<u32> {
        let slice = bytes.get(offset..offset + 4)?;
        let arr: [u8; 4] = slice.try_into().ok()?;
        Some(u32::from_be_bytes(arr))
    }

    fn find_sfnt_table(bytes: &[u8], target_tag: &[u8; 4]) -> Option<(usize, usize)> {
        let num_tables = usize::from(read_u16_be(bytes, 4)?);
        for index in 0..num_tables {
            let record_offset = 12 + index * 16;
            let tag = bytes.get(record_offset..record_offset + 4)?;
            if tag == target_tag {
                let offset = usize::try_from(read_u32_be(bytes, record_offset + 8)?).ok()?;
                let length = usize::try_from(read_u32_be(bytes, record_offset + 12)?).ok()?;
                return Some((offset, length));
            }
        }
        None
    }

    fn read_font_family_name(bytes: &[u8]) -> Option<String> {
        let (table_offset, _) = find_sfnt_table(bytes, b"name")?;
        let count = usize::from(read_u16_be(bytes, table_offset + 2)?);
        let string_storage_offset =
            table_offset + usize::from(read_u16_be(bytes, table_offset + 4)?);

        for index in 0..count {
            let rec = table_offset + 6 + index * 12;
            let platform_id = read_u16_be(bytes, rec)?;
            let encoding_id = read_u16_be(bytes, rec + 2)?;
            let language_id = read_u16_be(bytes, rec + 4)?;
            let name_id = read_u16_be(bytes, rec + 6)?;
            let length = usize::from(read_u16_be(bytes, rec + 8)?);
            let offset = usize::from(read_u16_be(bytes, rec + 10)?);

            if name_id == 1
                && platform_id == 3
                && (encoding_id == 1 || encoding_id == 10)
                && language_id == 0x0409
            {
                let start = string_storage_offset + offset;
                let raw = bytes.get(start..start + length)?;
                let mut units = Vec::with_capacity(raw.len() / 2);
                for &[hi, lo] in raw.as_chunks::<2>().0 {
                    units.push(u16::from_be_bytes([hi, lo]));
                }
                return String::from_utf16(&units).ok();
            }
        }
        None
    }

    #[test]
    fn bundled_fonts_are_non_empty_with_valid_sfnt_headers() {
        for font in BUNDLED_FONTS {
            assert!(!font.is_empty(), "bundled font slice must be non-empty");
            let header = font.get(0..4);
            assert!(
                header == Some(TTF_HEADER.as_slice()) || header == Some(OTF_HEADER.as_slice()),
                "bundled font must start with valid TTF (\\x00\\x01\\x00\\x00) or OTF (OTTO) magic bytes"
            );
        }

        let stix_fonts = [
            STIX_TWO_MATH_REGULAR,
            STIX_TWO_TEXT_REGULAR,
            STIX_TWO_TEXT_ITALIC,
            STIX_TWO_TEXT_BOLD,
            STIX_TWO_TEXT_BOLD_ITALIC,
        ];
        for font in stix_fonts {
            assert_eq!(font.get(0..4), Some(OTF_HEADER.as_slice()));
        }
    }

    #[test]
    fn bundled_stix_fonts_match_declared_family_names_and_math_table() {
        assert_eq!(MATH_FONT, MATH_FONT_STIX_TEXT);
        assert_eq!(
            read_font_family_name(STIX_TWO_MATH_REGULAR).as_deref(),
            Some(MATH_FONT_STIX_MATH)
        );
        assert!(
            find_sfnt_table(STIX_TWO_MATH_REGULAR, b"MATH").is_some(),
            "STIXTwoMath-Regular.otf must contain an OpenType MATH table"
        );
        for font in [
            STIX_TWO_TEXT_REGULAR,
            STIX_TWO_TEXT_ITALIC,
            STIX_TWO_TEXT_BOLD,
            STIX_TWO_TEXT_BOLD_ITALIC,
        ] {
            assert_eq!(
                read_font_family_name(font).as_deref(),
                Some(MATH_FONT_STIX_TEXT)
            );
        }
        assert_eq!(
            read_font_family_name(JETBRAINS_MONO_REGULAR).as_deref(),
            Some(MONO_FONT)
        );
    }
}
