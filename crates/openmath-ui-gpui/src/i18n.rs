//! GPUI global locale state and translation helpers backed by `openmath-i18n`.

use gpui_kit::{App, Global};
#[allow(unused_imports)]
pub(crate) use openmath_i18n::{Locale, Messages, fmt, messages, t, tf};

/// GPUI global storing the active UI [`Locale`]. Defaults to Vietnamese ([`Locale::Vi`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct AppLocale(pub(crate) Locale);

impl Global for AppLocale {}

/// Returns the active UI [`Locale`] from the GPUI global state (defaults to [`Locale::Vi`]).
#[allow(dead_code)]
#[must_use]
pub(crate) fn current_locale(cx: &App) -> Locale {
    cx.try_global::<AppLocale>()
        .map_or_else(Locale::default, |global| global.0)
}

/// Updates the active UI [`Locale`] in GPUI global state.
#[allow(dead_code)]
pub(crate) fn set_locale(locale: Locale, cx: &mut App) {
    cx.set_global(AppLocale(locale));
}

/// Toggles the active UI [`Locale`] (`Vi <-> En`), persists it in GPUI global state,
/// and returns the new locale.
#[allow(dead_code)]
pub(crate) fn toggle_locale(cx: &mut App) -> Locale {
    let next = current_locale(cx).toggle();
    set_locale(next, cx);
    next
}

/// Returns the strongly typed [`Messages`] catalog for the active GPUI [`AppLocale`].
#[allow(dead_code)]
#[must_use]
pub(crate) fn tr(cx: &App) -> &'static Messages {
    messages(current_locale(cx))
}

/// Returns the strongly typed [`Messages`] catalog for an explicit [`Locale`].
#[allow(dead_code)]
#[must_use]
pub(crate) fn tr_for(locale: Locale) -> &'static Messages {
    messages(locale)
}
