//! The Bluetooth service of Android (BluetoothManager, BluetoothAdapter) on top of the adapter of the host.
use crate::vm::*;

fn clean(s: &str) -> String { s.chars().map(|c| if c == '\t' || c == '\n' || c == '\r' { ' ' } else { c }).collect() }

fn record(d: &BtDevice) -> String {
    format!("{}\t{}\t{}\t{}\t{}\t{}", d.address, clean(&d.name), d.class, d.kind, if d.bonded { 1 } else { 0 }, d.rssi.map(|r| r.to_string()).unwrap_or_default())
}

pub fn register(n: &mut Nats) {
    n.class("Ltinydroid/Bluetooth;");
    n.n("adapter", |vm, _| match vm.host.bluetooth() {
        Some(a) => Ok(vm.arr_strs(&[a.address, clean(&a.name), if a.powered { "1".into() } else { "0".into() }]) as u64),
        None => Ok(0),
    });
    n.n("power", |vm, a| Ok(vm.host.bluetooth_power(a.z(0)) as u64));
    n.n("rename", |vm, a| { let s = vm.str_get(a.r(0)); Ok(vm.host.bluetooth_name(&s) as u64) });
    n.n("bonded", |vm, _| { let v: Vec<String> = vm.host.bluetooth_bonded().iter().map(record).collect(); Ok(vm.arr_strs(&v) as u64) });
    n.n("found", |vm, _| { let v: Vec<String> = vm.host.bluetooth_found().iter().map(record).collect(); Ok(vm.arr_strs(&v) as u64) });
    n.n("scan", |vm, a| Ok(vm.host.bluetooth_discover(a.z(0)) as u64));
    n.n("scanning", |vm, _| Ok(vm.host.bluetooth_discovering() as u64));
    n.n("info", |vm, a| {
        let s = vm.str_get(a.r(0));
        Ok(match vm.host.bluetooth_device(&s) { Some(d) => vm.str_new(&record(&d)) as u64, None => 0 })
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn records_are_tab_separated_and_clean() {
        let d = BtDevice { address: "AA:BB:CC:DD:EE:FF".into(), name: "a\tb\nc".into(), class: 0x240404, kind: 0, bonded: true, rssi: Some(-55) };
        assert_eq!(record(&d), "AA:BB:CC:DD:EE:FF\ta b c\t2360324\t0\t1\t-55");
        let d = BtDevice { rssi: None, bonded: false, ..d };
        assert_eq!(record(&d), "AA:BB:CC:DD:EE:FF\ta b c\t2360324\t0\t0\t");
    }
}
