use super::{
    ports::{GridRow, GridState},
    AppViewModel,
};
use crate::{
    commands,
    models::{NetworkDevice, NetworkDeviceScan},
    ui::{
        kit::TextInput,
        mvvm::{background, spawn, Shared},
        platform,
    },
};
use gaf::{view_model, Signal, Subscription};
use std::{cell::RefCell, rc::Rc};

#[view_model]
pub struct NetworkViewModel {
    #[inject]
    pub app: Rc<AppViewModel>,
    pub scan: Signal<Option<Shared<NetworkDeviceScan>>>,
    pub loading: Signal<bool>,
    pub error: Signal<String>,
    #[init(TextInput::new("Search IP, host, MAC, interface..."))]
    pub query: Rc<TextInput>,
    /// All, reachable or local adapters.
    pub filter: Signal<usize>,
    pub grid: Rc<GridState>,
    subscription: RefCell<Option<Subscription<String>>>,
}

#[view_model]
impl NetworkViewModel {
    #[initialize]
    fn start(&self) {
        let this = self.__gaf.this().expect("the view model is alive");
        let weak = Rc::downgrade(&this);
        let subscription = self.query.text().subscribe(move |_| {
            if let Some(vm) = weak.upgrade() {
                vm.rebuild();
            }
        });
        *self.subscription.borrow_mut() = Some(subscription);
    }
}

impl NetworkViewModel {
    pub fn refresh(self: &Rc<Self>) {
        self.app.message.set(String::new());
        self.load();
    }

    pub fn load(self: &Rc<Self>) {
        if self.loading.get() {
            return;
        }
        self.loading.set(true);
        self.error.set(String::new());
        self.app.message.set(String::new());
        let vm = self.clone();
        spawn(async move {
            let result = background(commands::get_network_device_scan).await;
            vm.loading.set(false);
            match result {
                Ok(scan) => {
                    vm.app
                        .message
                        .set(format!("{} network devices found.", scan.devices.len()));
                    vm.scan.set(Some(Shared::new(scan)));
                    vm.rebuild();
                }
                Err(error) => {
                    vm.error.set(error.message);
                }
            }
        });
    }

    pub fn set_filter(&self, index: usize) {
        self.filter.set(index);
        self.rebuild();
    }

    pub fn select(&self, key: String) {
        self.grid.selected.set(key);
        self.app.message.set(String::new());
    }

    pub fn selected_device(&self) -> Option<NetworkDevice> {
        let key = self.grid.selected.get();
        self.scan
            .get()?
            .devices
            .iter()
            .find(|device| device.ip_address == key)
            .cloned()
    }

    pub fn copy_address(&self, address: &str) {
        platform::write_clipboard(address);
        self.app.message.set("IP address copied.".into());
    }

    fn rebuild(&self) {
        let query = self.query.value().to_lowercase();
        let filter = self.filter.get();
        let rows = self
            .scan
            .get()
            .iter()
            .flat_map(|scan| scan.devices.iter())
            .filter(|device| match filter {
                1 => device.reachable,
                2 => device.source == "Local adapter",
                _ => true,
            })
            .filter(|device| {
                query.is_empty()
                    || [
                        device.ip_address.clone(),
                        device.mac_address.clone().unwrap_or_default(),
                        device.hostname.clone().unwrap_or_default(),
                        device.interface_name.clone(),
                        device.state.clone(),
                        device.source.clone(),
                    ]
                    .iter()
                    .any(|value| value.to_lowercase().contains(&query))
            })
            .map(|device| GridRow {
                key: device.ip_address.clone(),
                cells: vec![
                    device.ip_address.clone(),
                    device.hostname.clone().unwrap_or_default(),
                    device.mac_address.clone().unwrap_or_default(),
                    device.interface_name.clone(),
                    device.state.clone(),
                    device.source.clone(),
                ],
                online: device.reachable,
            })
            .collect();
        self.grid.set_rows(rows);
    }
}
