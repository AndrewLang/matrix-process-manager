//! The System theme's window, laid out like GAF Gallery: a title bar with
//! search, a `NavigationView`, the page and a status bar.

use super::{
    hint::{hint, hint_items},
    layout::{Panel, Surface, Track},
    theme::ThemeSync,
    widgets::{bi, draw, Action, Label},
};
use crate::ui::{
    fmt, kit, platform,
    view_models::{ConfirmViewModel, MonitorViewModel, ShellViewModel, SystemLook, TOOLS},
};
use gaf::{
    AutoSuggestBox, BindError, Button, ButtonAppearance, Control, FluentPalette, GafError,
    NavigationView, NavigationViewItem, PaneDisplayMode, PanelChild, PanelLayout, Point, Rect,
    RenderContext, SemanticRole, Signal, Size, Splitter, SplitterOrientation, StableId, TextRole,
    TextStyle, ThemeService, Toaster, ToolTip, View, ViewBuilder, WorkspaceTitleBar,
};
use std::{collections::BTreeMap, rc::Rc};

const TITLE_HEIGHT: f32 = 48.;
const TITLE_BUTTON: f32 = 40.;
/// Moves a tooltip from above a title bar button to just below it.
const TOOLTIP_DROP: f32 = 80.;
/// The height of the page title, as in `NavigationView`.
const HEADER_HEIGHT: f32 = 80.;
const STATUS_HEIGHT: f32 = 28.;
const CAPTION_BUTTONS: f32 = 138.;
const TOOL_KEYS: u64 = 100;

/// The navigation pane, the page beside it and the splitter over their edge.
struct PaneSplit {
    look: Rc<SystemLook>,
}

impl PaneSplit {
    /// The width of the collapsed pane's icon rail.
    const COMPACT: f32 = 48.;
}

impl Control for PaneSplit {
    fn panel_layout(&self) -> Option<Box<dyn PanelLayout>> {
        let open = self.look.pane_open.get();
        Some(Box::new(PaneLayout {
            pane: if open {
                self.look.pane_width.get()
            } else {
                Self::COMPACT
            },
            grip: if open { Splitter::THICKNESS } else { 0. },
        }))
    }

    fn measure(&self, available: Size) -> Result<Size, GafError> {
        Ok(available)
    }

    fn arrange(&mut self, _: Rect) {}

    fn paint(&self, _: &mut RenderContext) -> Result<(), GafError> {
        Ok(())
    }
}

struct PaneLayout {
    pane: f32,
    grip: f32,
}

impl PanelLayout for PaneLayout {
    fn content_available(&self, available: Size) -> Size {
        available
    }

    fn measure(&self, _: &[PanelChild], available: Size) -> Result<Size, GafError> {
        Ok(available)
    }

    fn arrange(
        &self,
        children: &[PanelChild],
        bounds: Rect,
    ) -> Result<BTreeMap<StableId, Rect>, GafError> {
        let (x, y) = (bounds.origin().x(), bounds.origin().y());
        let (width, height) = (bounds.size().width(), bounds.size().height());
        let pane = self.pane.min(width);
        let grip = self.grip.min(2. * (width - pane)).min(2. * pane);
        let spans = [
            (x, pane),
            (x + pane, width - pane),
            (x + pane - grip / 2., grip),
        ];
        children
            .iter()
            .zip(spans)
            .map(|(child, (left, span))| {
                let area = Rect::new(Point::new(left, y)?, Size::new(span, height)?)?;
                Ok((child.id(), area))
            })
            .collect()
    }
}

/// The app's icon, the same as the taskbar's, and name.
struct Brand {
    theme: ThemeService,
    bounds: Rect,
}

impl Control for Brand {
    fn measure(&self, available: Size) -> Result<Size, GafError> {
        Ok(available)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn paint(&self, context: &mut RenderContext) -> Result<(), GafError> {
        let origin = self.bounds.origin();
        let middle = origin.y() + self.bounds.size().height() / 2.;
        // Sized and spaced like Task Manager's title.
        if let Some(image) = kit::embedded("img/app-icon.png", 16.) {
            let area = Rect::new(
                Point::new(origin.x() + 16., middle - 8.)?,
                Size::new(16., 16.)?,
            )?;
            context.mark_system_menu_area(area);
            context.draw_image(area, image);
        }
        draw(
            context,
            origin.x() + 56.,
            middle,
            "Prism",
            12.,
            TextStyle::BODY,
            FluentPalette::of(&self.theme).text,
        )
    }

    fn semantics(&self) -> Option<(SemanticRole, &str)> {
        Some((SemanticRole::Group, "Prism"))
    }
}

pub struct SystemView;

impl View<SystemLook> for SystemView {
    fn build(&self, view: &mut ViewBuilder<'_, SystemLook>) -> Result<(), BindError> {
        let look = view.view_model()?;
        let shell = view.view_models()?.view_model::<ShellViewModel>();
        let theme = view.theme();
        let scope = view.scope().clone();

        let mut items: Vec<NavigationViewItem> = shell
            .visible_nav()
            .into_iter()
            .map(|(id, label, icon)| {
                NavigationViewItem::new(SystemLook::key(id), label).with_icon(bi(icon))
            })
            .collect();
        let tools = shell.enabled_tools();
        if !tools.is_empty() {
            items.push(NavigationViewItem::separator());
            items.push(NavigationViewItem::header("Tools"));
        }
        items.extend(tools.iter().map(|tool| {
            let index = TOOLS.iter().position(|other| other.id == tool.id);
            let key = StableId::new(TOOL_KEYS + index.unwrap_or(0) as u64);
            NavigationViewItem::new(key, tool.label).with_icon(bi(tool.icon))
        }));

        let mut suggestions: Vec<(StableId, String)> = shell
            .visible_nav()
            .into_iter()
            .map(|(id, label, _)| (SystemLook::key(id), label.to_owned()))
            .collect();
        suggestions.extend(tools.iter().map(|tool| {
            let index = TOOLS.iter().position(|other| other.id == tool.id);
            let key = StableId::new(TOOL_KEYS + index.unwrap_or(0) as u64);
            (key, tool.label.to_owned())
        }));

        // Opens the screen or tool behind a navigation or search key.
        let open: Rc<dyn Fn(StableId)> = {
            let look = look.clone();
            let shell = shell.clone();
            Rc::new(move |key: StableId| {
                if key == NavigationView::SETTINGS {
                    look.show_settings();
                } else if let Some(tool) = key
                    .get()
                    .checked_sub(TOOL_KEYS)
                    .and_then(|index| TOOLS.get(index as usize))
                {
                    shell.open_tool(tool.id);
                } else if let Some((id, _, _)) = shell
                    .visible_nav()
                    .into_iter()
                    .find(|(id, _, _)| SystemLook::key(id) == key)
                {
                    let current = shell.app.view.get() == id;
                    shell.app.navigate(id);
                    look.show(id);
                    if current {
                        shell.refresh();
                    }
                }
            })
        };

        let ui = view.tree_builder();
        let window = ui.container(
            &scope,
            Panel::column(
                "Prism",
                vec![
                    Track::Px(0.),
                    Track::Px(TITLE_HEIGHT),
                    Track::Fill(1.),
                    Track::Px(STATUS_HEIGHT),
                    // Toasts draw as an overlay; zero size keeps them from
                    // taking clicks.
                    Track::Px(0.),
                ],
            )
            .surface(Surface::Base, &theme),
        )?;
        ui.add(&window, ThemeSync::new(theme.clone(), shell.app.clone()))?;

        let app = shell.app.clone();
        let caption = if cfg!(target_os = "macos") {
            0.
        } else {
            CAPTION_BUTTONS
        };
        // Equal sides keep the search box centered in the window.
        let side = 3. * TITLE_BUTTON + caption;
        let title_row = ui.container(
            &window,
            Panel::row(
                "Title bar",
                vec![
                    Track::Px(side),
                    Track::Fill(1.),
                    Track::Px(3. * TITLE_BUTTON),
                    Track::Px(caption),
                ],
            ),
        )?;
        ui.add(
            &title_row,
            Brand {
                theme: theme.clone(),
                bounds: Rect::default(),
            },
        )?;
        let title_bar = ui.container(
            &title_row,
            WorkspaceTitleBar::new("Prism")?
                .with_search_slot()
                .with_search_width(420.)
                .with_theme(theme.clone()),
        )?;
        let search = shell.processes.search.clone();
        let chosen = open.clone();
        ui.add(
            &title_bar,
            AutoSuggestBox::new("Search", suggestions, search.text())?
                .with_placeholder("Search processes, pages and tools")
                .with_query_icon()
                .with_theme(theme.clone())
                .with_suggestion_chosen(move |key, _| {
                    search.set_value("");
                    chosen(key);
                }),
        )?;
        let actions = ui.container(
            &title_row,
            Panel::row("Title actions", vec![Track::Px(TITLE_BUTTON); 3])
                .padding_each([0., 8., 0., 8.])
                .interactive(),
        )?;
        let settings = look.clone();
        let buttons: [(&str, &str, Action); 3] = [
            (
                "Website",
                "globe",
                Action::new(|| platform::open_url("https://matrixrepublic.net/")),
            ),
            (
                "Sponsor on GitHub",
                "github",
                Action::new(|| platform::open_url("https://github.com/sponsors/AndrewLang")),
            ),
            (
                "Settings",
                "gear",
                Action::new(move || settings.show_settings()),
            ),
        ];
        for (name, icon, action) in buttons {
            let button = Button::icon_only(name, bi(icon), action)?
                .with_appearance(ButtonAppearance::Subtle)
                .with_theme(theme.clone(), None);
            ui.add(
                &actions,
                ToolTip::around(button, Signal::new(name.to_owned()).read_only())?
                    // GAF places tooltips above, off the window here.
                    .with_vertical_offset(TOOLTIP_DROP)
                    .with_theme(theme.clone()),
            )?;
        }
        // The system draws its caption buttons over this space.
        ui.add(&title_row, Panel::row("Caption buttons", Vec::new()))?;

        let selected = look.selected.clone();
        let invoked = open.clone();
        let split = ui.container(&window, PaneSplit { look: look.clone() })?;
        let navigation = NavigationView::new("Navigation", items, look.selected.clone())?
            .with_back_button(gaf::Signal::new(false), gaf::Signal::new(false))
            .with_display_mode(|| PaneDisplayMode::Left)
            .with_pane_open(look.pane_open.clone())
            .without_surface()
            .with_theme(theme.clone())
            .on_selection_changed(move |key| {
                invoked(key);
                // Tools launch an app; the selection stays on the page.
                if key.get() >= TOOL_KEYS && key != NavigationView::SETTINGS {
                    let view = app.view.get();
                    selected.set(Some(SystemLook::key(&view)));
                }
                Ok(())
            });
        let pane_open = look.pane_open.clone();
        ui.add(
            &split,
            hint_items(&theme, navigation, move |item| {
                Some(match item.name() {
                    "Toggle navigation pane" if pane_open.get() => "Collapse navigation".into(),
                    "Toggle navigation pane" => "Expand navigation".into(),
                    name if TOOLS.iter().any(|tool| tool.label == name) => format!("Open {name}"),
                    name => name.to_owned(),
                })
            }),
        )?;

        // The page is drawn beside the pane rather than inside `NavigationView`,
        // whose expanded pane has a fixed width.
        let page = ui.container(
            &split,
            Panel::column("Page", vec![Track::Px(HEADER_HEIGHT), Track::Fill(1.)])
                .surface(Surface::Layer, &theme),
        )?;
        let header = ui.container(
            &page,
            Panel::column("Page title", vec![Track::Px(36.)]).padding_each([24., 44., 8., 0.]),
        )?;
        let title_look = look.clone();
        let title_shell = shell.clone();
        ui.add(
            &header,
            Label::new(&theme, move || {
                let key = title_look.selected.get();
                if key == Some(NavigationView::SETTINGS) {
                    return "Settings".into();
                }
                title_shell
                    .visible_nav()
                    .into_iter()
                    .find(|(id, _, _)| Some(SystemLook::key(id)) == key)
                    .map_or_else(String::new, |(_, label, _)| label.to_owned())
            })
            .size(28.)
            .strong(),
        )?;
        ui.content(&page, SystemLook::PAGE, None)?;

        let splitter = Splitter::new(
            &theme,
            "Resize navigation pane",
            look.pane_width.clone(),
            SplitterOrientation::Vertical,
        )
        .with_range(SystemLook::PANE_MIN, SystemLook::PANE_MAX)?
        .without_divider();
        ui.add(
            &split,
            hint(&theme, splitter, "Drag to resize the navigation pane"),
        )?;

        let status = ui.container(
            &window,
            Panel::row(
                "Status",
                vec![
                    Track::Fill(1.),
                    Track::Px(120.),
                    Track::Px(80.),
                    Track::Px(100.),
                    Track::Px(130.),
                    Track::Px(150.),
                    Track::Px(180.),
                ],
            )
            .gap(8.)
            .padding_each([16., 4., 16., 4.]),
        )?;
        let monitor = shell.monitor.clone();
        let drive = monitor.clone();
        let low = monitor.clone();
        ui.add(
            &status,
            Label::new(&theme, move || {
                drive
                    .system_drive()
                    .map_or_else(String::new, |d| d.summary())
            })
            .size(12.)
            .secondary()
            .error_when(move || low.system_drive().is_some_and(|d| d.low())),
        )?;
        let readings: [fn(&MonitorViewModel) -> String; 6] = [
            |m| {
                format!(
                    "Processes: {}",
                    m.snapshot().map_or(0, |s| s.total_processes)
                )
            },
            |m| format!("CPU: {:.0}%", m.metric_percents()[0]),
            |m| format!("Memory: {:.0}%", m.metric_percents()[2]),
            |m| format!("Disk: {}", m.metric_details()[3]),
            |m| format!("Network: {}", m.metric_details()[4]),
            |m| {
                let uptime = m.snapshot().map_or(0, |s| s.cpu_info.uptime_seconds);
                format!("{} · Up {}", m.local_ip(), fmt::duration(uptime))
            },
        ];
        for reading in readings {
            let monitor = monitor.clone();
            ui.add(
                &status,
                Label::new(&theme, move || reading(&monitor))
                    .size(12.)
                    .secondary()
                    .align_right(),
            )?;
        }

        ui.add(&window, Toaster::new(&theme, look.toasts.clone()))?;
        Ok(())
    }
}

/// The body of the confirmation dialog; the title and buttons come from the
/// dialog options.
pub struct ConfirmView;

impl View<ConfirmViewModel> for ConfirmView {
    fn build(&self, view: &mut ViewBuilder<'_, ConfirmViewModel>) -> Result<(), BindError> {
        view.column(|column| {
            column.text(TextRole::BodyStrong, ConfirmViewModel::SUBJECT)?;
            column.text(TextRole::Body, ConfirmViewModel::MESSAGE)?;
            column.text(TextRole::Caption, ConfirmViewModel::DETAIL)?;
            Ok(())
        })?;
        Ok(())
    }
}
