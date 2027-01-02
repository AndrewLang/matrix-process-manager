//! The GAF application: services, ViewModels, views and the window.

mod appearance;
mod fmt;
mod icons;
mod kit;
mod mvvm;
mod platform;
mod settings;
mod system;
mod terminal_output;
mod theme;
mod view_models;
mod views;

use crate::AppState;
use gaf::{
    Application, ApplicationError, BindError, Bootstrapper, ConfigError, Configuration,
    ControlTree, Icon, JsonSource, MemorySettingsStore, ServiceCollection, SettingsService,
    StableId, Theme, ThemeService, ViewRegistry,
};
use settings::Settings;
use std::sync::Arc;
use view_models::{SettingsStore, ShellViewModel};

const TITLE_BAR_HEIGHT: f32 = 48.;
const CAPTION_BUTTONS: f32 = 138.;

/// The height Windows adds for the caption when GAF first creates the window;
/// a remembered placement restores the outer bounds and needs no adjustment.
const CAPTION_HEIGHT: f32 = if cfg!(windows) { 31. } else { 0. };

struct PrismApp {
    backend: Arc<AppState>,
    settings: Settings,
}

impl Bootstrapper for PrismApp {
    type MainViewModel = ShellViewModel;

    fn application_name(&self) -> String {
        "Prism".into()
    }

    fn load_configuration(&self) -> Result<Configuration, ConfigError> {
        let window = serde_json::json!({
            "window": {
                "title": "Prism",
                "size": [
                    self.settings.window_width,
                    self.settings.window_height - CAPTION_HEIGHT,
                ],
                "minimum": [980., 640. - CAPTION_HEIGHT],
                "theme": "dark",
            }
        });
        let window = window.to_string();
        Configuration::new(&[&JsonSource::new(&window)])
    }

    fn register_services(&self, services: &mut ServiceCollection, _: &Configuration) {
        let backend = self.backend.clone();
        let settings = self.settings.clone();
        services
            .add_singleton(move |_| backend.clone())
            .add_singleton(move |_| {
                Arc::new(SettingsStore {
                    loaded: settings.clone(),
                })
            })
            // Prism keeps its own settings.json in the same folder GAF would use.
            .add_singleton(|_| Arc::new(SettingsService::new(MemorySettingsStore::new())));
    }

    fn configure_views(&self, views: &mut ViewRegistry) -> Result<(), BindError> {
        system::register(views)?;
        views.add_view(views::ShellView)?;
        Ok(())
    }

    fn theme(&self, _: Theme) -> Result<ThemeService, BindError> {
        system::service(appearance::read())
    }

    fn configure_application(&self, application: Application) -> Application {
        // The System theme draws Bootstrap icons.
        with_title_bar(application.with_fonts(Icon::FONTS))
    }
}

/// Draws Prism's own title bar, keeping the system's caption buttons. Other
/// desktop hosts cannot, so they keep their native title bar.
fn with_title_bar(application: Application) -> Application {
    if !cfg!(windows) {
        return application;
    }
    let title_bar = gaf::TitleBar::new(TITLE_BAR_HEIGHT)
        .and_then(|bar| bar.with_system_caption(f32::from(u16::MAX), CAPTION_BUTTONS));
    match title_bar {
        Ok(title_bar) => application.with_title_bar(title_bar),
        Err(error) => {
            eprintln!("Could not draw the title bar: {error}");
            application
        }
    }
}

pub fn run() {
    let started = (|| -> anyhow::Result<PrismApp> {
        let settings = Settings::load()?;
        let database_path = (settings.sqlite_location != "default")
            .then(|| std::path::Path::new(&settings.sqlite_location));
        let backend = Arc::new(
            AppState::new(database_path)
                .map_err(|error| anyhow::anyhow!("{}: {}", error.code, error.message))?,
        );
        Ok(PrismApp { backend, settings })
    })();
    let result = match started {
        Ok(app) => app.start(),
        Err(error) => show_startup_error(format!(
            "Prism could not start:\n\n{error:#}\n\nCheck the configuration file and application data directory, then restart."
        )),
    };
    if let Err(error) = result {
        eprintln!("Prism could not start: {error}");
    }
}

fn show_startup_error(message: String) -> Result<(), ApplicationError> {
    eprintln!("{message}");
    let screen = kit::Surface::new("Prism", std::rc::Rc::new(StartupError { message }));
    let tree = ControlTree::new(StableId::new(1), screen);
    Application::from_tree("Prism", tree).run()
}

struct StartupError {
    message: String,
}

impl kit::Screen for StartupError {
    fn render(&self, _: &mut kit::Cx) -> kit::El {
        use kit::*;
        div()
            .size_full()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .bg(rgb(0x071018))
            .text_color(rgb(0xd8e3ef))
            .text_size(px(16.))
            .child(self.message.clone())
            .child(
                div()
                    .flex()
                    .child(theme::button("quit", None, "Quit").on_click(|_, _| {
                        std::process::exit(1);
                    })),
            )
    }
}
