use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, Theme, ThemeMode as KitThemeMode, h_flex,
};
use gpui_kit::{
    App, BoxShadow, Div, ElementId, FontWeight, Global, ParentElement as _, Rgba, SharedString,
    Styled as _, Window, div, point, px, rgb, rgba,
};

#[allow(dead_code)]
pub(crate) const MATH_FONT_STIX_MATH: &str = "STIX Two Math";
pub(crate) const MATH_FONT_STIX_TEXT: &str = "STIX Two Text";
pub(crate) const MATH_FONT: &str = MATH_FONT_STIX_TEXT;

pub(crate) const MONO_FONT: &str = "JetBrains Mono";

/// Bundled UI face: same metrics on macOS and Windows, full Vietnamese coverage, and tabular
/// figures for the status bar, unlike whichever system sans each platform happens to ship.
pub(crate) const UI_FONT: &str = "Inter";

/// Application 3-theme mode: Light, Dark, and WCAG AAA High Contrast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ThemeMode {
    #[default]
    Light,
    Dark,
    HighContrast,
}

impl ThemeMode {
    pub(crate) const fn next(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::HighContrast,
            Self::HighContrast => Self::Light,
        }
    }

    #[allow(dead_code)]
    pub(crate) const fn label_vi(self) -> &'static str {
        match self {
            Self::Light => "Sáng",
            Self::Dark => "Tối",
            Self::HighContrast => "Tương phản cao",
        }
    }

    #[allow(dead_code)]
    pub(crate) fn label_for(self, m: &'static crate::i18n::Messages) -> &'static str {
        match self {
            Self::Light => m.chrome.theme_light.as_str(),
            Self::Dark => m.chrome.theme_dark.as_str(),
            Self::HighContrast => m.chrome.theme_hc.as_str(),
        }
    }

    pub(crate) const fn is_dark(self) -> bool {
        matches!(self, Self::Dark | Self::HighContrast)
    }

    #[allow(dead_code)]
    pub(crate) const fn is_hc(self) -> bool {
        matches!(self, Self::HighContrast)
    }
}

/// GPUI global storing the active [`ThemeMode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct AppThemeMode(pub(crate) ThemeMode);

impl Global for AppThemeMode {}

/// Colors shared by the native controls, canvas, editor, graphing, and component theme.
#[derive(Clone, Copy)]
#[allow(dead_code)]
pub(crate) struct Design {
    pub(crate) mode: ThemeMode,
    pub(crate) is_dark: bool,
    pub(crate) is_hc: bool,
    pub(crate) bg: Rgba,
    pub(crate) surface: Rgba,
    pub(crate) subtle: Rgba,
    pub(crate) hover: Rgba,
    pub(crate) stroke: Rgba,
    pub(crate) stroke2: Rgba,
    pub(crate) text: Rgba,
    pub(crate) text2: Rgba,
    pub(crate) text3: Rgba,
    pub(crate) accent: Rgba,
    pub(crate) accent_text: Rgba,
    pub(crate) accent_soft: Rgba,
    pub(crate) accent_line: Rgba,
    pub(crate) accent_pressed: Rgba,
    pub(crate) on_accent: Rgba,
    pub(crate) paper: Rgba,
    pub(crate) canvas: Rgba,
    pub(crate) seg: Rgba,
    pub(crate) success: Rgba,
    pub(crate) success_soft: Rgba,
    pub(crate) success_line: Rgba,
    pub(crate) warning: Rgba,
    pub(crate) warn: Rgba,
    pub(crate) warn_bg: Rgba,
    pub(crate) warn_line: Rgba,
    pub(crate) danger: Rgba,
    pub(crate) destructive: Rgba,
    pub(crate) danger_soft: Rgba,
    pub(crate) danger_line: Rgba,
    pub(crate) command: Rgba,
    pub(crate) brace: Rgba,
    pub(crate) number: Rgba,
    pub(crate) ghost: Rgba,
    pub(crate) active_line: Rgba,
    pub(crate) slot: Rgba,
    pub(crate) slot_line: Rgba,
    pub(crate) c1: Rgba,
    pub(crate) c2: Rgba,
    pub(crate) c3: Rgba,
    pub(crate) grid: Rgba,
    pub(crate) axis: Rgba,
    pub(crate) ink: Rgba,
    pub(crate) shadow: Rgba,
    accent_hover: Rgba,
}

impl Design {
    pub(crate) fn current_mode(cx: &App) -> ThemeMode {
        if let Some(global) = cx.try_global::<AppThemeMode>() {
            global.0
        } else if cx.theme().is_dark() {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        }
    }

    pub(crate) fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self {
                mode,
                is_dark: false,
                is_hc: false,
                bg: rgb(0x00f6_f6f7),
                surface: rgb(0x00ff_ffff),
                subtle: rgb(0x00f0_f1f3),
                hover: rgb(0x00ea_ecee),
                stroke: rgba(0x1717_1714),
                stroke2: rgba(0x1717_1724),
                text: rgb(0x0017_1717),
                text2: rgb(0x0052_5252),
                text3: rgb(0x0066_6666),
                accent: rgb(0x000f_6cbd),
                accent_text: rgb(0x000f_6cbd),
                accent_soft: rgb(0x00eb_f3fc),
                accent_line: rgb(0x00b4_d6fa),
                accent_pressed: rgb(0x000c_3b5e),
                on_accent: rgb(0x00ff_ffff),
                paper: rgb(0x00ff_ffff),
                canvas: rgb(0x00ee_eff1),
                seg: rgb(0x00ea_ecef),
                success: rgb(0x0010_7c10),
                success_soft: rgb(0x00f1_faf1),
                success_line: rgb(0x009f_d89f),
                warning: rgb(0x00a8_420a),
                warn: rgb(0x00a8_420a),
                warn_bg: rgb(0x00ff_f9f5),
                warn_line: rgb(0x00fd_cfb4),
                danger: rgb(0x00b1_0e1c),
                destructive: rgb(0x00b1_0e1c),
                danger_soft: rgb(0x00fd_f3f4),
                danger_line: rgb(0x00ee_acb2),
                command: rgb(0x000f_548c),
                brace: rgb(0x00a0_4b00),
                number: rgb(0x000e_700e),
                ghost: rgb(0x006b_6b6b),
                active_line: rgb(0x00f5_f9fe),
                slot: rgba(0x0f6c_bd14),
                slot_line: rgb(0x0047_9ef5),
                c1: rgb(0x000f_6cbd),
                c2: rgb(0x00b5_470c),
                c3: rgb(0x0076_53a8),
                grid: rgb(0x00ed_ebe9),
                axis: rgb(0x008a_8a8a),
                ink: rgb(0x000f_3c7a),
                shadow: rgba(0x0000_000d),
                accent_hover: rgb(0x0011_5ea3),
            },
            ThemeMode::Dark => Self {
                mode,
                is_dark: true,
                is_hc: false,
                bg: rgb(0x0014_1415),
                surface: rgb(0x0019_191b),
                subtle: rgb(0x0023_2325),
                hover: rgb(0x002b_2b2e),
                stroke: rgba(0xeded_ed14),
                stroke2: rgba(0xeded_ed24),
                text: rgb(0x00ed_eded),
                text2: rgb(0x00a1_a1a6),
                text3: rgb(0x0085_858b),
                accent: rgb(0x0011_5ea3),
                accent_text: rgb(0x0056_a8f7),
                accent_soft: rgb(0x000e_2a45),
                accent_line: rgb(0x002b_5c8a),
                accent_pressed: rgb(0x000a_3a63),
                on_accent: rgb(0x00ff_ffff),
                paper: rgb(0x0019_191b),
                canvas: rgb(0x000f_0f10),
                seg: rgb(0x000f_0f10),
                success: rgb(0x0054_b054),
                success_soft: rgb(0x001f_2e1f),
                success_line: rgb(0x002f_5f2f),
                warning: rgb(0x00fa_a06b),
                warn: rgb(0x00fa_a06b),
                warn_bg: rgb(0x003a_2a1e),
                warn_line: rgb(0x006b_4a2f),
                danger: rgb(0x00f1_707b),
                destructive: rgb(0x00f1_707b),
                danger_soft: rgb(0x003b_1d20),
                danger_line: rgb(0x006e_3338),
                command: rgb(0x0062_abf5),
                brace: rgb(0x00f2_a65a),
                number: rgb(0x007f_d18b),
                ghost: rgb(0x00a0_a0a0),
                active_line: rgb(0x002f_3338),
                slot: rgba(0x479e_f524),
                slot_line: rgb(0x0047_9ef5),
                c1: rgb(0x0056_a8f7),
                c2: rgb(0x00f7_894a),
                c3: rgb(0x00b6_96e6),
                grid: rgb(0x002b_2b2e),
                axis: rgb(0x00a0_a0a0),
                ink: rgb(0x009c_c9ff),
                shadow: rgba(0x0000_0040),
                accent_hover: rgb(0x000f_6cbd),
            },
            ThemeMode::HighContrast => Self {
                mode,
                is_dark: true,
                is_hc: true,
                bg: rgb(0x0000_0000),
                surface: rgb(0x0000_0000),
                subtle: rgb(0x0000_0000),
                hover: rgb(0x0000_0000),
                stroke: rgb(0x00ff_ffff),
                stroke2: rgb(0x00ff_ffff),
                text: rgb(0x00ff_ffff),
                text2: rgb(0x00ff_ffff),
                text3: rgb(0x00ff_ffff),
                accent: rgb(0x001a_ebff),
                accent_text: rgb(0x00ff_ff00),
                accent_soft: rgb(0x0000_0000),
                accent_line: rgb(0x00ff_ff00),
                accent_pressed: rgb(0x001a_ebff),
                on_accent: rgb(0x0000_0000),
                paper: rgb(0x0000_0000),
                canvas: rgb(0x0000_0000),
                seg: rgb(0x0000_0000),
                success: rgb(0x003f_f23f),
                success_soft: rgb(0x0000_0000),
                success_line: rgb(0x003f_f23f),
                warning: rgb(0x00ff_ff00),
                warn: rgb(0x00ff_ff00),
                warn_bg: rgb(0x0000_0000),
                warn_line: rgb(0x00ff_ff00),
                danger: rgb(0x00ff_ff00),
                destructive: rgb(0x00ff_ff00),
                danger_soft: rgb(0x0000_0000),
                danger_line: rgb(0x00ff_ff00),
                command: rgb(0x001a_ebff),
                brace: rgb(0x00ff_ff00),
                number: rgb(0x003f_f23f),
                ghost: rgb(0x00ff_ffff),
                active_line: rgb(0x0000_0000),
                slot: rgba(0x0000_0000),
                slot_line: rgb(0x00ff_ff00),
                c1: rgb(0x001a_ebff),
                c2: rgb(0x00ff_ff00),
                c3: rgb(0x003f_f23f),
                grid: rgb(0x0080_8080),
                axis: rgb(0x00ff_ffff),
                ink: rgb(0x00ff_ffff),
                shadow: rgba(0x0000_0000),
                accent_hover: rgb(0x001a_ebff),
            },
        }
    }

    pub(crate) fn get(cx: &App) -> Self {
        Self::for_mode(Self::current_mode(cx))
    }

    pub(crate) fn apply_mode(mode: ThemeMode, window: Option<&mut Window>, cx: &mut App) {
        let kit_mode = if mode.is_dark() {
            KitThemeMode::Dark
        } else {
            KitThemeMode::Light
        };
        Theme::change(kit_mode, window, cx);
        cx.set_global(AppThemeMode(mode));
        Self::apply(cx);
    }

    pub(crate) fn apply(cx: &mut App) {
        let design = Self::get(cx);
        Theme::update(cx, |theme| {
            theme.font_size = px(13.);
            theme.font_family = UI_FONT.into();
            theme.mono_font_family = MONO_FONT.into();
            theme.mono_font_size = px(13.);
            theme.radius = px(6.);
            theme.radius_lg = px(12.);
            theme.background = design.bg.into();
            theme.foreground = design.text.into();
            theme.border = design.stroke.into();
            theme.input = design.stroke2.into();
            theme.ring = design.focus_ring().into();
            theme.muted = design.subtle.into();
            theme.muted_foreground = design.text2.into();
            theme.secondary = design.surface.into();
            theme.secondary_foreground = design.text.into();
            theme.secondary_hover = design.hover.into();
            theme.secondary_active = design.accent_soft.into();
            theme.primary = design.accent.into();
            theme.primary_foreground = design.on_accent.into();
            theme.primary_hover = design.accent_hover.into();
            theme.primary_active = design.accent_pressed.into();
            theme.button_primary = design.accent.into();
            theme.button_primary_foreground = design.on_accent.into();
            theme.button_primary_hover = design.accent_hover.into();
            theme.button_primary_active = design.accent_pressed.into();
            theme.accent = design.accent_soft.into();
            theme.accent_foreground = design.accent_text.into();
            theme.popover = design.surface.into();
            theme.popover_foreground = design.text.into();
            theme.selection = design.accent_line.into();
            let editor = &mut Arc::make_mut(&mut theme.highlight_theme).style;
            editor.editor_active_line = Some(design.active_line.into());
            editor.editor_gutter_background = Some(design.surface.into());
            theme.success = design.success.into();
            theme.warning = design.warn.into();
            theme.danger = design.danger.into();
        });
    }

    pub(crate) const fn hover_border(self) -> Rgba {
        if self.is_hc { self.accent } else { self.stroke }
    }

    pub(crate) const fn focus_ring(self) -> Rgba {
        if self.is_hc {
            self.accent_text
        } else {
            self.accent
        }
    }

    pub(crate) fn card(self) -> Div {
        let base = div()
            .bg(self.surface)
            .border_1()
            .border_color(self.stroke)
            .rounded(px(12.));
        if self.is_dark {
            base
        } else {
            base.shadow(vec![self.drop_shadow(1., 2.)])
        }
    }

    pub(crate) fn drop_shadow(self, y: f32, blur: f32) -> BoxShadow {
        if self.is_hc {
            return BoxShadow {
                color: rgba(0x0000_0000).into(),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(0.),
                inset: false,
            };
        }
        BoxShadow {
            color: self.shadow.into(),
            offset: point(px(0.), px(y)),
            blur_radius: px(blur),
            spread_radius: px(0.),
            inset: false,
        }
    }

    #[allow(dead_code)]
    pub(crate) fn shadow8(self) -> Vec<BoxShadow> {
        if self.is_hc {
            return Vec::new();
        }
        let (primary, ambient, y, blur) = if self.is_dark {
            (rgba(0x0000_0073), rgba(0x0000_0080), 6., 12.)
        } else {
            (rgba(0x0000_001f), rgba(0x0000_001f), 4., 8.)
        };
        vec![
            BoxShadow {
                color: primary.into(),
                offset: point(px(0.), px(y)),
                blur_radius: px(blur),
                spread_radius: px(0.),
                inset: false,
            },
            BoxShadow {
                color: ambient.into(),
                offset: point(px(0.), px(0.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
                inset: false,
            },
        ]
    }

    #[allow(dead_code)]
    pub(crate) fn shadow16(self) -> Vec<BoxShadow> {
        if self.is_hc {
            return Vec::new();
        }
        let (primary, ambient) = if self.is_dark {
            (rgba(0x0000_0080), rgba(0x0000_0080))
        } else {
            (rgba(0x0000_0024), rgba(0x0000_001f))
        };
        vec![
            BoxShadow {
                color: primary.into(),
                offset: point(px(0.), px(8.)),
                blur_radius: px(16.),
                spread_radius: px(0.),
                inset: false,
            },
            BoxShadow {
                color: ambient.into(),
                offset: point(px(0.), px(0.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
                inset: false,
            },
        ]
    }

    pub(crate) fn separator(self, height: f32) -> Div {
        div()
            .w(px(1.))
            .h(px(height))
            .flex_shrink_0()
            .bg(self.stroke2)
    }

    pub(crate) fn segmented(self) -> Div {
        let track = h_flex().p(px(2.)).rounded(px(8.)).bg(self.seg);
        if self.is_hc {
            track.border_1().border_color(self.stroke)
        } else {
            track
        }
    }

    pub(crate) fn segment(self, id: impl Into<ElementId>, selected: bool) -> Button {
        let mut button = Button::new(id)
            .ghost()
            .toggled(selected)
            .with_size(px(28.))
            .h(px(28.))
            .px(px(12.))
            .rounded(px(6.))
            .text_size(px(13.))
            .text_color(self.text2);
        if selected {
            button = button
                .bg(self.surface)
                .text_color(if self.is_hc {
                    self.accent_text
                } else {
                    self.text
                })
                .font_weight(FontWeight::MEDIUM);
            if self.is_hc {
                button = button.border_1().border_color(self.accent_line);
            } else if !self.is_dark {
                button = button.shadow(vec![self.drop_shadow(1., 2.)]);
            }
        }
        button
    }

    pub(crate) fn keycap(self, label: impl Into<SharedString>) -> Div {
        div()
            .rounded(px(4.))
            .border_1()
            .border_b_2()
            .border_color(self.stroke2)
            .bg(self.surface)
            .px(px(5.))
            .font_family(MONO_FONT)
            .text_size(px(11.))
            .line_height(px(15.))
            .text_color(self.text2)
            .child(label.into())
    }

    pub(crate) fn icon_button(
        self,
        id: impl Into<ElementId>,
        icon: impl Into<Icon>,
        label: &'static str,
        size: f32,
    ) -> Button {
        Button::new(id)
            .ghost()
            .with_size(px(size))
            .h(px(size))
            .w(px(size))
            .p(px(0.))
            .rounded(px(6.))
            .child(Icon::new(icon).with_size(px(16.)))
            .accessibility_label(label)
            .tooltip(label)
            .text_color(self.text2)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{rgb, rgba};

    use super::{Design, ThemeMode};

    #[test]
    fn theme_mode_cycles_in_v21_order() {
        assert_eq!(ThemeMode::Light.next(), ThemeMode::Dark);
        assert_eq!(ThemeMode::Dark.next(), ThemeMode::HighContrast);
        assert_eq!(ThemeMode::HighContrast.next(), ThemeMode::Light);
        assert_eq!(ThemeMode::Light.label_vi(), "Sáng");
        assert_eq!(ThemeMode::Dark.label_vi(), "Tối");
        assert_eq!(ThemeMode::HighContrast.label_vi(), "Tương phản cao");

        let vi = crate::i18n::tr_for(crate::i18n::Locale::Vi);
        let en = crate::i18n::tr_for(crate::i18n::Locale::En);
        assert_eq!(ThemeMode::Light.label_for(vi), "Sáng");
        assert_eq!(ThemeMode::Dark.label_for(vi), "Tối");
        assert_eq!(ThemeMode::HighContrast.label_for(vi), "Tương phản cao");
        assert_eq!(ThemeMode::Light.label_for(en), "Light");
        assert_eq!(ThemeMode::Dark.label_for(en), "Dark");
        assert_eq!(ThemeMode::HighContrast.label_for(en), "High Contrast");
    }

    #[test]
    fn v21_tokens_match_spec_for_all_three_themes() {
        let light = Design::for_mode(ThemeMode::Light);
        assert!(!light.is_dark && !light.is_hc);
        assert_eq!(light.text3, rgb(0x0066_6666));
        assert_eq!(light.ghost, rgb(0x006b_6b6b));
        assert_eq!(light.warn, rgb(0x00a8_420a));
        assert_eq!(light.c1, rgb(0x000f_6cbd));
        assert_eq!(light.c2, rgb(0x00b5_470c));
        assert_eq!(light.c3, rgb(0x0076_53a8));
        assert_eq!(light.ink, rgb(0x000f_3c7a));

        let dark = Design::for_mode(ThemeMode::Dark);
        assert!(dark.is_dark && !dark.is_hc);
        assert_eq!(dark.accent_text, rgb(0x0056_a8f7));
        assert_eq!(dark.accent_pressed, rgb(0x000a_3a63));
        assert_eq!(dark.ghost, rgb(0x00a0_a0a0));
        assert_eq!(dark.destructive, rgb(0x00f1_707b));
        assert_eq!(dark.danger_soft, rgb(0x003b_1d20));
        assert_eq!(dark.danger_line, rgb(0x006e_3338));
        assert_eq!(dark.success_soft, rgb(0x001f_2e1f));
        assert_eq!(dark.success_line, rgb(0x002f_5f2f));
        assert_eq!(dark.warn, rgb(0x00fa_a06b));

        let hc = Design::for_mode(ThemeMode::HighContrast);
        assert!(hc.is_dark && hc.is_hc);
        assert_eq!(hc.bg, rgb(0x0000_0000));
        assert_eq!(hc.stroke, rgb(0x00ff_ffff));
        assert_eq!(hc.accent, rgb(0x001a_ebff));
        assert_eq!(hc.on_accent, rgb(0x0000_0000));
        assert_eq!(hc.accent_text, rgb(0x00ff_ff00));
        assert_eq!(hc.success, rgb(0x003f_f23f));
        assert_eq!(hc.grid, rgb(0x0080_8080));
        assert_eq!(hc.slot, rgba(0x0000_0000));
        assert!(hc.shadow8().is_empty());
        assert!(hc.shadow16().is_empty());
        assert_eq!(hc.hover_border(), rgb(0x001a_ebff));
        assert_eq!(hc.focus_ring(), rgb(0x00ff_ff00));
    }
}
