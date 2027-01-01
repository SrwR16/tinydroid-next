//! Windows has no Bluetooth adapter support here yet: apps see none rather than a made-up one.
use tinydroid_core::vm::{BtAdapter, BtDevice};

#[derive(Default)]
pub struct Bt;

impl Bt {
    pub fn adapter(&mut self) -> Option<BtAdapter> { None }
    pub fn power(&mut self, _on: bool) -> bool { false }
    pub fn name(&mut self, _name: &str) -> bool { false }
    pub fn bonded(&mut self) -> Vec<BtDevice> { Vec::new() }
    pub fn discover(&mut self, _on: bool) -> bool { false }
    pub fn discovering(&mut self) -> bool { false }
    pub fn found(&mut self) -> Vec<BtDevice> { Vec::new() }
    pub fn device(&mut self, _address: &str) -> Option<BtDevice> { None }
}
