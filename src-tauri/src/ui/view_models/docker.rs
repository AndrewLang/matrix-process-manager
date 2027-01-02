use super::{AppViewModel, TableState};
use crate::{
    commands,
    models::{CommandError, DockerDashboard, DockerRegistryImage, DockerRegistryRequest},
    ui::{
        kit::TextInput,
        mvvm::{background, spawn, Shared},
    },
};
use gaf::{view_model, Signal};
use std::{collections::HashSet, rc::Rc};

fn password_input() -> Rc<TextInput> {
    let input = TextInput::new("Password or token");
    input.set_masked(true);
    input
}

#[view_model]
pub struct DockerViewModel {
    #[inject]
    pub app: Rc<AppViewModel>,
    pub dashboard: Signal<Option<Shared<DockerDashboard>>>,
    pub loading: Signal<bool>,
    pub error: Signal<String>,
    pub tab: Signal<usize>,
    pub host: Signal<Option<String>>,
    #[init(TextInput::new("Enter SSH target or IP, e.g. andy@192.168.7.175"))]
    pub host_input: Rc<TextInput>,
    #[init(TextInput::new("Search"))]
    pub filter: Rc<TextInput>,
    pub only_running: Signal<bool>,
    #[init(TextInput::new("Filter by repository, tag, image id, size..."))]
    pub image_filter: Rc<TextInput>,
    #[init(TextInput::new("https://registry.example.com"))]
    pub registry_url: Rc<TextInput>,
    #[init(TextInput::new("Username"))]
    pub registry_user: Rc<TextInput>,
    #[init(password_input())]
    pub registry_password: Rc<TextInput>,
    #[init(TextInput::new("Filter by repository or tag..."))]
    pub registry_filter: Rc<TextInput>,
    pub registry_images: Signal<Shared<Vec<DockerRegistryImage>>>,
    pub registry_loading: Signal<bool>,
    pub selected_container: Signal<Option<String>>,
    pub selected_image: Signal<Option<String>>,
    pub selected_registry: Signal<Option<String>>,
    pub collapsed: Signal<HashSet<String>>,
    pub checked: Signal<HashSet<String>>,
    /// The id and name of the container whose logs are open.
    pub logs: Signal<Option<(String, String)>>,
    pub logs_text: Signal<String>,
    pub logs_loading: Signal<bool>,
    pub acting: Signal<bool>,
    pub containers_table: Rc<TableState>,
    pub images_table: Rc<TableState>,
    pub registry_table: Rc<TableState>,
}

impl DockerViewModel {
    pub fn refresh(self: &Rc<Self>) {
        self.app.message.set(String::new());
        self.load();
    }

    pub fn load(self: &Rc<Self>) {
        self.loading.set(true);
        self.error.set(String::new());
        let host = self.host.get();
        let vm = self.clone();
        spawn(async move {
            let result = background(move || commands::get_docker_dashboard(host)).await;
            vm.loading.set(false);
            match result {
                Ok(dashboard) => {
                    if let Some(error) = &dashboard.error {
                        vm.error.set(error.clone());
                    }
                    vm.dashboard.set(Some(Shared::new(dashboard)));
                }
                Err(error) => {
                    vm.error.set(error.message);
                }
            }
        });
    }

    pub fn container_action(self: &Rc<Self>, ids: Vec<String>, action: &'static str) {
        if self.acting.get() || ids.is_empty() {
            return;
        }
        self.acting.set(true);
        let host = self.host.get();
        let vm = self.clone();
        spawn(async move {
            let result = background(move || {
                for id in ids {
                    commands::run_docker_container_action(id, action.into(), host.clone())?;
                }
                Ok::<_, CommandError>(())
            })
            .await;
            vm.acting.set(false);
            match result {
                Ok(()) => {
                    vm.app.message.set(format!("Container {action} completed."));
                    vm.load();
                }
                Err(error) => {
                    vm.error.set(error.message);
                }
            }
        });
    }

    pub fn remove_container(self: &Rc<Self>, id: String) {
        self.container_action(vec![id], "remove");
    }

    pub fn remove_image(self: &Rc<Self>, id: String) {
        self.acting.set(true);
        let host = self.host.get();
        let vm = self.clone();
        spawn(async move {
            let result = background(move || commands::remove_docker_image(id, host)).await;
            vm.acting.set(false);
            match result {
                Ok(()) => {
                    vm.app.message.set("Image removed.".into());
                    vm.load();
                }
                Err(error) => {
                    vm.error.set(error.message);
                }
            }
        });
    }

    pub fn show_logs(self: &Rc<Self>, id: String, name: String) {
        self.logs.set(Some((id.clone(), name)));
        self.logs_loading.set(true);
        self.logs_text.set(String::new());
        let host = self.host.get();
        let vm = self.clone();
        spawn(async move {
            let result = background(move || commands::get_docker_container_logs(id, host)).await;
            vm.logs_loading.set(false);
            vm.logs_text
                .set(result.unwrap_or_else(|error| error.message));
        });
    }

    pub fn list_registry(self: &Rc<Self>) {
        let request = DockerRegistryRequest {
            registry: self.registry_url.value().trim().to_string(),
            username: self.registry_user.value(),
            password: self.registry_password.value(),
        };
        if request.registry.is_empty() {
            return;
        }
        self.registry_loading.set(true);
        self.error.set(String::new());
        let vm = self.clone();
        spawn(async move {
            let result = background(move || commands::list_docker_registry_images(request)).await;
            vm.registry_loading.set(false);
            match result {
                Ok(images) => {
                    vm.registry_images.set(Shared::new(images));
                }
                Err(error) => {
                    vm.error.set(error.message);
                }
            }
        });
    }

    pub fn connect_host(self: &Rc<Self>) {
        let host = self.host_input.value().trim().to_string();
        self.host.set((!host.is_empty()).then_some(host));
        self.selected_container.set(None);
        self.load();
    }

    pub fn set_checked(&self, ids: &[String], checked: bool) {
        let mut next = self.checked.get();
        if checked {
            next.extend(ids.iter().cloned());
        } else {
            for id in ids {
                next.remove(id);
            }
        }
        self.checked.set(next);
    }

    pub fn toggle_group(&self, key: &str) {
        let mut collapsed = self.collapsed.get();
        if !collapsed.remove(key) {
            collapsed.insert(key.to_string());
        }
        self.collapsed.set(collapsed);
    }

    pub fn expand_all(&self) {
        self.collapsed.set(HashSet::new());
    }

    /// Collapses every compose project's group.
    pub fn collapse_all(&self) {
        let projects = self.dashboard.get().map_or_else(HashSet::new, |dashboard| {
            dashboard
                .containers
                .iter()
                .filter_map(|container| container.parent_name.clone())
                .collect()
        });
        self.collapsed.set(projects);
    }
}
