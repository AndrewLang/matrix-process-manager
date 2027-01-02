//! The two looks the window can show: Prism's own, and the System theme built
//! from GAF controls. Both share the screens' ViewModels.

use super::*;
use crate::ui::{kit::Cx, mvvm::spawn, mvvm::Shared};
use gaf::{
    view_model, ContentDialogResult, Delay, DialogOptions, DialogService, NavigationView, Signal,
    StableId, Subscription, Toast, ToastQueue, Tone, ViewModelRef,
};
use std::{cell::RefCell, rc::Rc, time::Duration};

/// Prism's own look.
#[view_model]
pub struct PrismLook {
    #[inject]
    pub app: Rc<AppViewModel>,
}

/// The body of the System theme's confirmation dialog.
#[view_model]
pub struct ConfirmViewModel {
    pub subject: Signal<String>,
    pub message: Signal<String>,
    pub detail: Signal<String>,
}

/// The System theme: a navigation pane and one page at a time.
#[view_model]
pub struct SystemLook {
    #[inject]
    pub app: Rc<AppViewModel>,
    #[inject]
    pub dashboard: Rc<DashboardViewModel>,
    #[inject]
    pub processes: Rc<ProcessesViewModel>,
    #[inject]
    pub performance: Rc<PerformanceViewModel>,
    #[inject]
    pub storage: Rc<StorageViewModel>,
    #[inject]
    pub ports: Rc<PortsViewModel>,
    #[inject]
    pub network: Rc<NetworkViewModel>,
    #[inject]
    pub docker: Rc<DockerViewModel>,
    #[inject]
    pub ssh: Rc<SshViewModel>,
    #[inject]
    pub startup: Rc<StartupViewModel>,
    #[inject]
    pub system: Rc<SystemViewModel>,
    #[inject]
    pub console: Rc<ConsoleViewModel>,
    #[inject]
    pub settings: Rc<SettingsViewModel>,
    #[inject]
    confirm: Rc<ConfirmViewModel>,
    #[inject]
    dialogs: Rc<DialogService>,
    pub page: Signal<Option<ViewModelRef>>,
    pub selected: Signal<Option<StableId>>,
    /// The navigation pane's expanded width, shared with Prism's sidebar.
    pub pane_width: Signal<f32>,
    #[init(Signal::new(true))]
    pub pane_open: Signal<bool>,
    #[init(ToastQueue::new())]
    pub toasts: ToastQueue,
    subscriptions: RefCell<Vec<Box<dyn std::any::Any>>>,
}

#[view_model]
impl SystemLook {
    #[initialize]
    fn start(&self) {
        let this = self.__gaf.this().expect("the system look is alive");
        self.pane_width.set(
            self.app
                .settings()
                .sidebar_width
                .clamp(Self::PANE_MIN, Self::PANE_MAX),
        );
        let weak = Rc::downgrade(&this);
        let resize: Subscription<f32> = self.pane_width.subscribe(move |width| {
            if let Some(look) = weak.upgrade() {
                look.resize_pane(width);
            }
        });
        let weak = Rc::downgrade(&this);
        let view: Subscription<String> = self.app.view.subscribe(move |id| {
            if let Some(look) = weak.upgrade() {
                look.show(&id);
            }
        });
        let weak = Rc::downgrade(&this);
        let confirm = self.app.confirm.subscribe(move |confirm| {
            let Some(look) = weak.upgrade() else {
                return;
            };
            if let Some(confirm) = confirm.filter(|_| look.app.system_theme()) {
                look.ask(confirm);
            }
        });
        let toast = |tone: Tone| {
            let weak = Rc::downgrade(&this);
            move |message: Option<String>| {
                let (Some(look), Some(message)) = (weak.upgrade(), message) else {
                    return;
                };
                if look.app.system_theme() {
                    look.toasts.push(Toast::new(message).with_tone(tone));
                }
            }
        };
        let error = self.app.error.subscribe(toast(Tone::Danger));
        let notice = self.app.notice.subscribe(toast(Tone::Success));
        *self.subscriptions.borrow_mut() = vec![
            Box::new(view),
            Box::new(resize),
            Box::new(confirm),
            Box::new(error),
            Box::new(notice),
        ];
        self.show(&self.app.view.get());
    }
}

impl SystemLook {
    pub const PANE_MIN: f32 = 160.;
    /// `NavigationView` draws its pane at most this wide.
    pub const PANE_MAX: f32 = 320.;

    fn resize_pane(&self, width: f32) {
        self.app
            .update_settings(|settings| settings.sidebar_width = width);
        let app = self.app.clone();
        let current = self.pane_width.clone();
        spawn(async move {
            // Save once the drag settles rather than on every move.
            Delay::new(Duration::from_millis(500)).await;
            if current.get() == width {
                app.save_settings();
            }
        });
    }

    /// The navigation key of the screen `id`.
    pub fn key(id: &str) -> StableId {
        let index = NAV.iter().position(|(other, _, _)| *other == id);
        StableId::new(index.unwrap_or(0) as u64 + 1)
    }

    pub fn show(&self, id: &str) {
        let id = if NAV.iter().any(|(other, _, _)| *other == id) {
            id
        } else {
            "dashboard"
        };
        let page = match id {
            "processes" => ViewModelRef::from(self.processes.clone()),
            "performance" => ViewModelRef::from(self.performance.clone()),
            "storage" => ViewModelRef::from(self.storage.clone()),
            "ports" => ViewModelRef::from(self.ports.clone()),
            "network" => ViewModelRef::from(self.network.clone()),
            "docker" => ViewModelRef::from(self.docker.clone()),
            "ssh" => ViewModelRef::from(self.ssh.clone()),
            "startup" => ViewModelRef::from(self.startup.clone()),
            "system" => ViewModelRef::from(self.system.clone()),
            "console" => ViewModelRef::from(self.console.clone()),
            _ => ViewModelRef::from(self.dashboard.clone()),
        };
        self.selected.set(Some(Self::key(id)));
        self.page.set(Some(page));
    }

    /// Settings is a page here, editing a draft until Save.
    pub fn show_settings(&self) {
        self.settings.open();
        self.selected.set(Some(NavigationView::SETTINGS));
        self.page
            .set(Some(ViewModelRef::from(self.settings.clone())));
    }

    fn ask(&self, confirm: Shared<Confirm>) {
        self.confirm.subject.set(confirm.title.clone());
        self.confirm.message.set(confirm.message.clone());
        self.confirm
            .detail
            .set(confirm.detail.clone().unwrap_or_default());
        let content = self.confirm.clone();
        let dialogs = self.dialogs.clone();
        let app = self.app.clone();
        let options = DialogOptions::new(confirm.heading)
            .with_primary(confirm.label.clone())
            .with_close("Cancel");
        spawn(async move {
            let result = dialogs.show(content, options).await;
            app.confirm.set(None);
            if result == ContentDialogResult::Primary {
                (confirm.action)(&mut Cx::default());
            }
        });
    }
}
