use std::path::Path;
use std::time::{Duration, Instant};

use droiddiag::Steps;
use droiddiag::adb::{Adb, Device, Phone};
use droiddiag::snapshot::Snapshot;
use droiddiag::store;

pub struct Discovery {
    devices: Vec<Device>,
    started: bool,
    last_look: Option<Instant>,
    auto_open: AutoOpen,
}

impl Discovery {
    pub fn new(auto_open: bool) -> Self {
        Self {
            devices: Vec::new(),
            started: false,
            last_look: None,
            auto_open: AutoOpen::new(auto_open),
        }
    }

    pub fn devices(&self) -> &[Device] {
        &self.devices
    }

    pub fn started(&self) -> bool {
        self.started
    }

    pub fn begin(&mut self) -> bool {
        self.last_look = Some(Instant::now());
        !self.started
    }

    pub fn complete(
        &mut self,
        result: Result<Vec<Device>, String>,
    ) -> Result<Option<String>, String> {
        match result {
            Ok(devices) => {
                self.started = true;
                self.devices = devices;
                Ok(self.auto_open.choose(&self.devices))
            }
            Err(error) => {
                self.started = false;
                self.devices.clear();
                Err(error)
            }
        }
    }

    pub fn should_retry(&self) -> bool {
        self.started
            && self
                .last_look
                .is_none_or(|t| t.elapsed() > Duration::from_secs(2))
    }

    pub fn reset(&mut self) {
        self.started = false;
    }

    pub fn disable_auto_open(&mut self) {
        self.auto_open.disable();
    }
}

pub struct AutoOpen(bool);

impl AutoOpen {
    pub fn new(enabled: bool) -> Self {
        Self(enabled)
    }

    pub fn disable(&mut self) {
        self.0 = false;
    }

    pub fn choose(&mut self, devices: &[Device]) -> Option<String> {
        match devices {
            [device] if device.ready.is_ok() && std::mem::take(&mut self.0) => {
                Some(device.serial.clone())
            }
            _ => None,
        }
    }
}

pub fn discover(adb: &Adb, start: bool) -> Result<Vec<Device>, String> {
    if start {
        adb.start()?;
    }
    adb.devices()
}

pub fn read_phone(adb: &Adb, serial: &str, step: Steps<'_>) -> Result<(Phone, Snapshot), String> {
    let phone = adb.phone(serial);
    let snapshot = phone.read(step)?;
    Ok((phone, snapshot))
}

pub fn load_snapshot(path: &Path) -> Result<Snapshot, String> {
    store::read(path).and_then(|text| Snapshot::parse(&text))
}
