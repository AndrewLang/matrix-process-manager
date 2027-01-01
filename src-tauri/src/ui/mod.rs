mod fmt;
mod icons;
mod platform;
mod prism;
mod settings;
mod terminal_output;
mod theme;

use gpui::{prelude::*, *};
use gpui_component::{Root, Theme, ThemeMode};
use std::sync::Arc;

pub fn run() {
    Application::new().with_assets(icons::Assets).run(|cx| {
        gpui_component::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);
        let theme = Theme::global_mut(cx);
        theme.background = rgb(0x071018).into();
        theme.foreground = rgb(0xd8e3ef).into();
        theme.primary = rgb(0x1790ff).into();
        theme.border = rgb(0x203343).into();
        theme.input = rgb(0x203343).into();
        theme.font_family = if cfg!(windows) { "Segoe UI" } else { ".AppleSystemUIFont" }.into();
        theme.font_size = px(16.);
        theme.secondary = rgb(0x101f2d).into();
        theme.secondary_foreground = rgb(0xd8e3ef).into();
        theme.secondary_hover = rgb(0x1a3246).into();
        theme.secondary_active = rgb(0x123958).into();
        theme.muted_foreground = rgb(0x8fa2b3).into();
        theme.popover = rgb(0x0a1621).into();
        theme.accent = rgb(0x123652).into();
        theme.accent_foreground = rgb(0xd8e3ef).into();
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() { cx.quit(); }
        }).detach();
        let result = (|| -> anyhow::Result<()> {
            let settings = settings::Settings::load()?;
            let database_path = (settings.sqlite_location != "default")
                .then(|| std::path::Path::new(&settings.sqlite_location));
            let backend = Arc::new(crate::AppState::new(database_path)
                .map_err(|error| anyhow::anyhow!("{}: {}", error.code, error.message))?);
            let mut bounds = Bounds::centered(None, size(px(settings.window_width), px(settings.window_height)), cx);
            if let (Some(x), Some(y)) = (settings.window_x, settings.window_y) {
                let position = point(px(x), px(y));
                if cx.displays().iter().any(|display| display.bounds().contains(&position)) {
                    bounds.origin = position;
                }
            }
            cx.open_window(WindowOptions {
                window_bounds: Some(if settings.window_maximized { WindowBounds::Maximized(bounds) } else { WindowBounds::Windowed(bounds) }),
                window_min_size: Some(size(px(980.), px(640.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Prism".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            }, move |window, cx| {
                let view = cx.new(|cx| prism::Prism::new(backend, settings, window, cx));
                cx.new(|cx| Root::new(view, window, cx))
            })?;
            cx.activate(true);
            Ok(())
        })();
        if let Err(error) = result {
            eprintln!("Prism could not start: {error:#}");
            let message = format!("Prism could not start:\n\n{error:#}\n\nCheck the configuration file and application data directory, then restart.");
            if let Err(window_error) = cx.open_window(WindowOptions::default(), move |window, cx| {
                let view = cx.new(|_| StartupError { message });
                cx.new(|cx| Root::new(view, window, cx))
            }) {
                eprintln!("Could not display startup error: {window_error}");
                cx.quit();
            }
            cx.activate(true);
        }
    });
}

struct StartupError {
    message: String,
}

impl Render for StartupError {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
            .bg(rgb(0x071018))
            .text_color(rgb(0xd8e3ef))
            .child(self.message.clone())
            .child(
                gpui_component::button::Button::new("quit")
                    .label("Quit")
                    .on_click(|_, _, cx| cx.quit()),
            )
    }
}
