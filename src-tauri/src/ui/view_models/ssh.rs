use super::{
    ports::{GridRow, GridState},
    AppViewModel,
};
use crate::{
    commands,
    models::{SshKeyGenerationRequest, SshKeyInfo},
    ui::{
        kit::TextInput,
        mvvm::{background, spawn, Shared},
        platform,
    },
};
use gaf::{view_model, Signal};
use std::rc::Rc;

fn filled(value: &str) -> Rc<TextInput> {
    let input = TextInput::new("");
    input.set_value(value);
    input
}

#[view_model]
pub struct SshViewModel {
    #[inject]
    pub app: Rc<AppViewModel>,
    pub keys: Signal<Shared<Vec<SshKeyInfo>>>,
    pub loading: Signal<bool>,
    pub generating: Signal<bool>,
    pub error: Signal<String>,
    #[init(filled("id_ed25519_workstation"))]
    pub file_name: Rc<TextInput>,
    #[init(filled("prism@local"))]
    pub comment: Rc<TextInput>,
    /// ed25519 or RSA.
    pub key_type: Signal<usize>,
    pub grid: Rc<GridState>,
}

impl SshViewModel {
    pub fn refresh(self: &Rc<Self>) {
        self.app.message.set(String::new());
        self.load();
    }

    pub fn load(self: &Rc<Self>) {
        self.loading.set(true);
        self.error.set(String::new());
        let vm = self.clone();
        spawn(async move {
            let result = background(commands::list_ssh_keys).await;
            vm.loading.set(false);
            match result {
                Ok(keys) => {
                    vm.grid.set_rows(keys.iter().map(row).collect());
                    vm.keys.set(Shared::new(keys));
                }
                Err(error) => {
                    vm.error.set(error.message);
                }
            }
        });
    }

    pub fn generate(self: &Rc<Self>) {
        if self.generating.get() {
            return;
        }
        let request = SshKeyGenerationRequest {
            file_name: self.file_name.value().trim().into(),
            key_type: if self.key_type.get() == 0 {
                "ed25519"
            } else {
                "rsa"
            }
            .into(),
            comment: self.comment.value().trim().into(),
        };
        if request.file_name.is_empty() || request.comment.is_empty() {
            self.error.set("File name and comment are required.".into());
            return;
        }
        self.generating.set(true);
        self.error.set(String::new());
        self.app.message.set(String::new());
        let vm = self.clone();
        spawn(async move {
            let result = background(move || commands::generate_ssh_key(request)).await;
            vm.generating.set(false);
            match result {
                Ok(key) => {
                    vm.app.message.set(format!("{} generated.", key.name));
                    vm.grid.selected.set(key.name);
                    vm.load();
                }
                Err(error) => {
                    vm.error.set(error.message);
                }
            }
        });
    }

    pub fn select(&self, key: String) {
        self.grid.selected.set(key);
        self.app.message.set(String::new());
    }

    pub fn selected_key(&self) -> Option<SshKeyInfo> {
        let name = self.grid.selected.get();
        self.keys.get().iter().find(|key| key.name == name).cloned()
    }

    pub fn copy_public_key(&self, public_key: &str) {
        platform::write_clipboard(public_key);
        self.app.message.set("Public key copied.".into());
    }
}

fn row(key: &SshKeyInfo) -> GridRow {
    GridRow {
        key: key.name.clone(),
        cells: vec![
            key.name.clone(),
            key.key_type.clone(),
            key.comment.clone().unwrap_or_default(),
            key.fingerprint.clone().unwrap_or_default(),
            if key.has_private_key {
                "Pair"
            } else {
                "Public only"
            }
            .into(),
        ],
        online: false,
    }
}
