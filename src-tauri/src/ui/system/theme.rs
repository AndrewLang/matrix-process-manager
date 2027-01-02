//! The System theme's GAF theme: WinUI or macOS brushes with the operating
//! system's mode and accent.

use crate::ui::{appearance::Appearance, view_models::AppViewModel};
use gaf::{
    BindError, Color, Control, GafError, Rect, RenderContext, Size, StyleSheet, Theme,
    ThemePalette, ThemePreset, ThemeRegistry, ThemeService,
};
use std::{cell::Cell, rc::Rc};

pub fn service(appearance: Appearance) -> Result<ThemeService, BindError> {
    let rgb = |r, g, b| Color::rgba(r, g, b, 255);
    let mut registry = ThemeRegistry::default();
    registry.set_palette(
        Theme::Dark,
        ThemePalette::new(
            rgb(45, 45, 45),
            rgb(255, 255, 255),
            rgb(96, 205, 255),
            rgb(255, 153, 164),
        ),
    );
    registry.set_palette(
        Theme::Light,
        ThemePalette::new(
            rgb(251, 251, 251),
            rgb(26, 26, 26),
            rgb(0, 95, 184),
            rgb(196, 43, 28),
        ),
    );
    let theme = ThemeService::new(registry, Theme::Dark, StyleSheet::parse("")?);
    if cfg!(target_os = "macos") {
        theme.apply_preset(ThemePreset::MACOS[0])?;
    }
    apply(&theme, appearance);
    Ok(theme)
}

pub fn apply(theme: &ThemeService, appearance: Appearance) {
    let color = |[r, g, b]: [u8; 3]| Color::rgba(r, g, b, 255);
    theme.set_theme(if appearance.dark {
        Theme::Dark
    } else {
        Theme::Light
    });
    theme.set_accent(
        color(appearance.accent_light),
        color(appearance.accent_dark),
    );
}

/// Follows the operating system's appearance while the System look is shown.
pub struct ThemeSync {
    theme: ThemeService,
    app: Rc<AppViewModel>,
    shown: Cell<Option<Appearance>>,
}

impl ThemeSync {
    pub fn new(theme: ThemeService, app: Rc<AppViewModel>) -> Self {
        Self {
            theme,
            app,
            shown: Cell::new(None),
        }
    }
}

impl Control for ThemeSync {
    fn measure(&self, _: Size) -> Result<Size, GafError> {
        Ok(Size::default())
    }

    fn arrange(&mut self, _: Rect) {}

    fn paint(&self, context: &mut RenderContext) -> Result<(), GafError> {
        let appearance = self.app.appearance.get();
        if self.shown.replace(Some(appearance)) != Some(appearance) {
            apply(&self.theme, appearance);
            context.request_animation_frame();
        }
        Ok(())
    }
}
