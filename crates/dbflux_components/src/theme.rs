//! DBFlux's product adapter over `bolt`.
//!
//! Bolt owns the theme engine and the shared palettes; this module supplies
//! DBFlux's brand (the byzantine accent), maps the persisted `ThemeSetting`
//! and `AppStyle` settings onto bolt's `PaletteMode` and `Density`, and keeps
//! the public API the rest of the workspace compiles against.

use crate::accent;
pub use crate::accent::AccentOverrides;
use crate::fonts::FontSettings;
use crate::semantic::ThemeSettingGlobal;
pub use crate::typography::AppFonts;
use crate::typography::load_bundled_fonts;
use bolt::brand::Brand;
use bolt::palette::PaletteMode;
use bolt::theme::rgb_to_hsla;
use bolt::theme::{self as bolt_theme};
use dbflux_core::{AppStyle, ThemeSetting};
use gpui::{App, Hsla, Window};
use gpui_component::theme::Theme;

/// Byzantine `#702963`, the solid fill of a primary control in both variants.
const ACCENT: u32 = 0x702963;
/// Byzantine hover `#7F3171`.
const ACCENT_HOVER: u32 = 0x7F3171;
/// Byzantine deep `#4A1B41`, the pressed state.
const ACCENT_PRESSED: u32 = 0x4A1B41;
/// Text-accent tint `#D48CC8` on dark surfaces; on light surfaces the accent
/// itself takes this role.
const ACCENT_TINT: u32 = 0xD48CC8;
const ON_ACCENT: u32 = 0xFFFFFF;

/// The DBFlux brand: the byzantine accent of the Bolt Byzantium palette.
///
/// Syntax keywords keep their own colors (the tint on Dark, the accent on
/// Light) whatever accent the user picks.
pub fn brand() -> Brand {
    Brand {
        name: "PSQL Mini UI".into(),
        accent: rgb_to_hsla(ACCENT),
        accent_hover: rgb_to_hsla(ACCENT_HOVER),
        accent_pressed: rgb_to_hsla(ACCENT_PRESSED),
        accent_tint: rgb_to_hsla(ACCENT_TINT),
        on_accent: rgb_to_hsla(ON_ACCENT),
        accent_text_light: rgb_to_hsla(ACCENT),
        keyword_dark: rgb_to_hsla(ACCENT_TINT),
        keyword_light: rgb_to_hsla(ACCENT),
    }
}

/// The accent of the palette itself, the color every palette shows until the
/// user picks one.
pub fn palette_accent() -> dbflux_core::AccentColor {
    dbflux_core::AccentColor::from_rgb(ACCENT)
}

/// The brand applied on the resolved palette `setting`: the palette's own
/// brand, with the accent roles of that palette replaced by the ones derived
/// from the user's accent when `overrides` holds one for it.
pub fn brand_for(setting: ThemeSetting, overrides: &AccentOverrides) -> Brand {
    let mut brand = brand();

    // The palette's own accent is the absence of an override, however it got
    // here (a stored value written outside the settings form, say): it is
    // installed as it is, never derived.
    let Some(user) = overrides
        .for_setting(setting)
        .filter(|user| *user != palette_accent())
    else {
        return brand;
    };

    let derived = accent::derive(user, setting);
    brand.accent = derived.fill;
    brand.accent_hover = derived.hover;
    brand.accent_pressed = derived.pressed;
    brand.on_accent = derived.on_fill;

    match setting {
        ThemeSetting::Light => brand.accent_text_light = derived.text,
    }

    brand
}

/// Publishes the accents the user picked, applied by the next
/// [`apply_theme`]. Returns whether they differ from the published ones.
pub fn set_accent_overrides(cx: &mut App, overrides: AccentOverrides) -> bool {
    accent::set_overrides(cx, overrides)
}

/// Structural separator between major UI regions; resolves to the palette line.
pub fn ghost_border_color(theme: &Theme) -> Hsla {
    bolt_theme::ghost_border_color(theme)
}

pub fn init(cx: &mut App) {
    gpui_component::init(cx);
    crate::highlighting::register_languages();
    load_bundled_fonts(cx);
    install_translator(cx);
    crate::controls::install_keymap_seams(cx);
    crate::vim::install_vim_seams(cx);
    crate::modals::modal::install_modal_seams(cx);
    crate::composites::install_shell_icons(cx);
    apply_theme(ThemeSetting::Light, AppStyle::Default, None, cx);
}

/// The product's translator for `bolt::strings`, answered from the
/// `dbflux_i18n` catalogue: the same lookups the `t!` macro performs, as
/// plain functions so the components carry no catalogue dependency. The
/// `%{name}` interpolation matches the macro's `replace` semantics exactly.
fn install_translator(cx: &mut App) {
    bolt::strings::install(
        cx,
        bolt::strings::Strings {
            text: |key| dbflux_i18n::translate(key).into(),
            text_with: |key, args| {
                let mut text = dbflux_i18n::translate(key);
                for (name, value) in args {
                    text = text.replace(&format!("%{{{name}}}"), value);
                }
                text.into()
            },
        },
    );
}

/// Initialize the theme, density and font globals from persisted settings.
///
/// Call this after `init` and after the config has been loaded, before
/// the first window opens. This sets up the correct radius tokens, density
/// global and fonts for the first frame.
pub fn init_with_settings(
    setting: ThemeSetting,
    style: AppStyle,
    fonts: FontSettings,
    cx: &mut App,
) {
    crate::density::init(cx, style);
    crate::fonts::init(cx, fonts);
    apply_theme(setting, style, None, cx);
}

/// Write the active font settings into the global theme without changing
/// its palette, so open windows pick them up on their next render.
///
/// Does nothing before the theme has been initialized.
pub fn apply_fonts(cx: &mut App) {
    bolt_theme::apply_fonts(cx);
}

/// Apply the Bolt Byzantium palette for `setting`.
///
/// The variant is published to `bolt` so semantic color accessors follow the
/// palette on screen, and recorded in `ThemeSettingGlobal` as the
/// product-side setting.
pub fn apply_theme(
    setting: ThemeSetting,
    style: AppStyle,
    window: Option<&mut Window>,
    cx: &mut App,
) {
    bolt::brand::install(brand_for(setting, &accent::overrides(cx)), cx);
    bolt_theme::apply_theme(
        palette_mode(setting),
        crate::density::bolt_density(style),
        window,
        cx,
    );

    ThemeSettingGlobal::set(cx, setting);
}

fn palette_mode(setting: ThemeSetting) -> PaletteMode {
    match setting {
        ThemeSetting::Light => PaletteMode::Light,
    }
}

#[cfg(test)]
mod tests {}
