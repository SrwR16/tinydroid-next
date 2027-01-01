//! The Bluetooth adapter of the computer, through BlueZ's `bluetoothctl`: its state, address, name, bonded
//! devices and discovery. Nothing is made up when there is no adapter or no BlueZ.
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tinydroid_core::vm::{BtAdapter, BtDevice};

const SCAN_SECONDS: &str = "12";

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\x1b' && it.peek() == Some(&'[') {
            it.next();
            while let Some(n) = it.next() { if n.is_ascii_alphabetic() { break; } }
        } else if c != '\r' {
            out.push(c);
        }
    }
    out
}

fn clean_name(s: &str) -> String { s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().to_string() }

fn is_address(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 17 && (0..17).all(|i| if i % 3 == 2 { b[i] == b':' } else { b[i].is_ascii_hexdigit() })
}

fn device_name(address: &str, name: &str) -> String {
    let n = name.trim();
    if n.is_empty() || n.eq_ignore_ascii_case(address) || n.eq_ignore_ascii_case(&address.replace(':', "-")) { String::new() } else { clean_name(n) }
}

fn parse_class(v: &str) -> Option<i32> {
    let v = v.trim();
    if let Some(h) = v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")) {
        let h = h.split_whitespace().next()?;
        return u32::from_str_radix(h, 16).ok().map(|x| x as i32);
    }
    v.split_whitespace().next()?.parse::<i32>().ok()
}

fn parse_show(text: &str) -> Option<BtAdapter> {
    let (mut address, mut name, mut alias, mut powered) = (None, None, None, None);
    for raw in text.lines() {
        let line = strip_ansi(raw);
        let line = line.trim();
        if let Some(r) = line.strip_prefix("Controller ") {
            if let Some(a) = r.split_whitespace().next() { if is_address(a) { address = Some(a.to_string()); } }
        } else if let Some(v) = line.strip_prefix("Name: ") {
            name = Some(clean_name(v));
        } else if let Some(v) = line.strip_prefix("Alias: ") {
            alias = Some(clean_name(v));
        } else if let Some(v) = line.strip_prefix("Powered: ") {
            powered = Some(v.trim().eq_ignore_ascii_case("yes"));
        }
    }
    let address = address?;
    let name = alias.filter(|s| !s.is_empty()).or(name.filter(|s| !s.is_empty())).unwrap_or_default();
    Some(BtAdapter { address, name, powered: powered.unwrap_or(false) })
}

fn parse_bonded(text: &str) -> Vec<BtDevice> {
    let mut v = Vec::new();
    for raw in text.lines() {
        let line = strip_ansi(raw);
        let Some(rest) = line.trim().strip_prefix("Device ") else { continue };
        let (address, name) = rest.split_once(' ').unwrap_or((rest, ""));
        if !is_address(address) || v.iter().any(|d: &BtDevice| d.address == address) { continue; }
        v.push(BtDevice { address: address.to_string(), name: device_name(address, name), class: 0, kind: 0, bonded: true, rssi: None });
    }
    v
}

fn parse_info(text: &str) -> Option<BtDevice> {
    let (mut address, mut name, mut alias, mut class, mut bonded, mut rssi) = (None, None, None, 0, false, None);
    for raw in text.lines() {
        let line = strip_ansi(raw);
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("Device ") {
            if let Some(a) = rest.split_whitespace().next() { if is_address(a) { address = Some(a.to_string()); } }
        } else if let Some(v) = line.strip_prefix("Name: ") {
            name = Some(v.trim().to_string());
        } else if let Some(v) = line.strip_prefix("Alias: ") {
            alias = Some(v.trim().to_string());
        } else if let Some(v) = line.strip_prefix("Class: ") {
            class = parse_class(v).unwrap_or(0);
        } else if let Some(v) = line.strip_prefix("Paired: ") {
            bonded |= v.trim().eq_ignore_ascii_case("yes");
        } else if let Some(v) = line.strip_prefix("Bonded: ") {
            bonded |= v.trim().eq_ignore_ascii_case("yes");
        } else if let Some(v) = line.strip_prefix("RSSI: ") {
            rssi = v.trim().parse::<i16>().ok();
        }
    }
    let address = address?;
    let raw = name.filter(|s| !s.is_empty()).or(alias.filter(|s| !s.is_empty())).unwrap_or_default();
    let name = device_name(&address, &raw);
    Some(BtDevice { address, name, class, kind: 0, bonded, rssi })
}

#[derive(Debug, PartialEq)]
enum ScanEvent { Device { address: String, name: Option<String>, class: Option<i32>, rssi: Option<i16> }, Gone { address: String } }

fn scan_event(raw: &str) -> Option<ScanEvent> {
    let line = strip_ansi(raw);
    let l = line.trim();
    let (tag, rest) = if let Some(r) = l.strip_prefix("[NEW] ") { (0, r) } else if let Some(r) = l.strip_prefix("[CHG] ") { (1, r) } else if let Some(r) = l.strip_prefix("[DEL] ") { (2, r) } else { return None };
    let rest = rest.strip_prefix("Device ")?;
    let (address, tail) = rest.split_once(' ').unwrap_or((rest, ""));
    if !is_address(address) { return None; }
    let tail = tail.trim();
    match tag {
        0 => {
            let name = if tail.is_empty() || tail.starts_with("RSSI: ") || tail.starts_with("Class: ") || tail.starts_with("Name: ") || tail.starts_with("Alias: ") { None } else { Some(device_name(address, tail)) };
            Some(ScanEvent::Device { address: address.to_string(), name, class: None, rssi: None })
        }
        1 => {
            if let Some(v) = tail.strip_prefix("RSSI: ") { Some(ScanEvent::Device { address: address.to_string(), name: None, class: None, rssi: v.trim().parse().ok() }) }
            else if let Some(v) = tail.strip_prefix("Name: ") { Some(ScanEvent::Device { address: address.to_string(), name: Some(clean_name(v)), class: None, rssi: None }) }
            else if let Some(v) = tail.strip_prefix("Alias: ") { Some(ScanEvent::Device { address: address.to_string(), name: Some(clean_name(v)), class: None, rssi: None }) }
            else if let Some(v) = tail.strip_prefix("Class: ") { Some(ScanEvent::Device { address: address.to_string(), name: None, class: parse_class(v), rssi: None }) }
            else { None }
        }
        _ => Some(ScanEvent::Gone { address: address.to_string() }),
    }
}

fn query_adapter() -> Option<BtAdapter> {
    if let Ok(o) = Command::new("bluetoothctl").arg("show").stdin(Stdio::null()).stderr(Stdio::null()).output() {
        if let Some(a) = parse_show(&String::from_utf8_lossy(&o.stdout)) { return Some(a); }
    }
    sysfs_adapter()
}

fn sysfs_adapter() -> Option<BtAdapter> {
    let mut names: Vec<String> = std::fs::read_dir("/sys/class/bluetooth").ok()?.flatten().filter_map(|e| {
        let n = e.file_name().to_string_lossy().into_owned();
        n.starts_with("hci").then_some(n)
    }).collect();
    names.sort();
    let base = format!("/sys/class/bluetooth/{}", names.first()?);
    let address = std::fs::read_to_string(format!("{base}/address")).ok()?.trim().to_string();
    if !is_address(&address) { return None; }
    let name = std::fs::read_to_string(format!("{base}/name")).unwrap_or_default().trim().to_string();
    Some(BtAdapter { address, name: clean_name(&name), powered: false })
}

fn query_bonded() -> Vec<BtDevice> {
    match Command::new("bluetoothctl").args(["devices", "Paired"]).stdin(Stdio::null()).stderr(Stdio::null()).output() {
        Ok(o) if o.status.success() => parse_bonded(&String::from_utf8_lossy(&o.stdout)),
        _ => Vec::new(),
    }
}

fn query_device(address: &str) -> Option<BtDevice> {
    if !is_address(address) { return None; }
    let o = Command::new("bluetoothctl").args(["info", address]).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    if !o.status.success() { return None; }
    parse_info(&String::from_utf8_lossy(&o.stdout))
}

#[derive(Default)]
struct ScanState { active: bool, seen: HashMap<String, BtDevice>, pending: Vec<BtDevice> }
struct Scan { child: Child, state: Arc<Mutex<ScanState>> }

fn apply(s: &mut ScanState, ev: ScanEvent) {
    match ev {
        ScanEvent::Device { address, name, class, rssi } => {
            let d = s.seen.entry(address.clone()).or_insert_with(|| BtDevice { address, name: String::new(), class: 0, kind: 0, bonded: false, rssi: None });
            if let Some(n) = name { d.name = n; }
            if let Some(c) = class { d.class = c; }
            if let Some(r) = rssi { d.rssi = Some(r); }
            s.pending.push(d.clone());
        }
        ScanEvent::Gone { address } => { s.seen.remove(&address); }
    }
}

#[derive(Default)]
pub struct Bt {
    scan: Option<Scan>,
    cache: Option<(Instant, Option<BtAdapter>)>,
    bonded: Option<(Instant, Vec<BtDevice>)>,
    devices: HashMap<String, (Instant, Option<BtDevice>)>,
}

impl Bt {
    pub fn adapter(&mut self) -> Option<BtAdapter> {
        if let Some((at, a)) = &self.cache { if at.elapsed() < Duration::from_millis(500) { return a.clone(); } }
        let a = query_adapter();
        self.cache = Some((Instant::now(), a.clone()));
        a
    }
    pub fn power(&mut self, on: bool) -> bool {
        if self.adapter().is_none() { return false; }
        let ok = Command::new("bluetoothctl").args(["power", if on { "on" } else { "off" }]).stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| o.status.success()).unwrap_or(false);
        self.cache = None;
        self.bonded = None;
        if !ok { return false; }
        let a = query_adapter();
        self.cache = Some((Instant::now(), a.clone()));
        a.is_some_and(|a| a.powered == on)
    }
    pub fn name(&mut self, name: &str) -> bool {
        if self.adapter().is_none() || name.is_empty() || name.chars().any(|c| c.is_control()) { return false; }
        let ok = Command::new("bluetoothctl").args(["system-alias", name]).stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| o.status.success()).unwrap_or(false);
        self.cache = None;
        ok
    }
    pub fn bonded(&mut self) -> Vec<BtDevice> {
        if let Some((at, v)) = &self.bonded { if at.elapsed() < Duration::from_secs(1) { return v.clone(); } }
        let v = if self.adapter().is_some() { query_bonded() } else { Vec::new() };
        self.bonded = Some((Instant::now(), v.clone()));
        v
    }
    pub fn device(&mut self, address: &str) -> Option<BtDevice> {
        if !is_address(address) { return None; }
        if let Some((at, v)) = self.devices.get(address) { if at.elapsed() < Duration::from_secs(1) { return v.clone(); } }
        let v = if self.adapter().is_some() { query_device(address) } else { None };
        self.devices.insert(address.to_string(), (Instant::now(), v.clone()));
        v
    }
    pub fn discover(&mut self, on: bool) -> bool {
        if !on { self.stop(); return true; }
        self.cleanup();
        if self.scan.as_ref().and_then(|s| s.state.lock().ok().map(|x| x.active)).unwrap_or(false) { return true; }
        let Some(a) = self.adapter() else { return false; };
        if !a.powered { return false; }
        self.stop();
        let mut child = match Command::new("bluetoothctl").args(["--timeout", SCAN_SECONDS, "scan", "on"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
            Ok(c) => c,
            Err(_) => return false,
        };
        let Some(stdout) = child.stdout.take() else { let _ = child.kill(); let _ = child.wait(); return false; };
        let state = Arc::new(Mutex::new(ScanState { active: true, seen: HashMap::new(), pending: Vec::new() }));
        let st = state.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some(ev) = scan_event(&line) { if let Ok(mut s) = st.lock() { apply(&mut s, ev); } }
            }
            if let Ok(mut s) = st.lock() { s.active = false; }
        });
        self.scan = Some(Scan { child, state });
        true
    }
    pub fn discovering(&mut self) -> bool {
        self.cleanup();
        self.scan.as_ref().and_then(|s| s.state.lock().ok().map(|x| x.active)).unwrap_or(false)
    }
    pub fn found(&mut self) -> Vec<BtDevice> {
        let pending = match &self.scan {
            Some(s) => match s.state.lock() { Ok(mut st) => std::mem::take(&mut st.pending), Err(_) => Vec::new() },
            None => Vec::new(),
        };
        self.cleanup();
        let mut latest: Vec<BtDevice> = Vec::new();
        for d in pending { if let Some(i) = latest.iter().position(|x| x.address == d.address) { latest[i] = d; } else { latest.push(d); } }
        latest
    }
    fn cleanup(&mut self) {
        let finished = match &mut self.scan {
            Some(s) => {
                let (active, empty) = s.state.lock().ok().map(|x| (x.active, x.pending.is_empty())).unwrap_or((false, true));
                !active && empty && matches!(s.child.try_wait(), Ok(Some(_)))
            }
            None => false,
        };
        if finished { self.scan = None; }
    }
    fn stop(&mut self) {
        if let Some(mut s) = self.scan.take() {
            if let Ok(mut st) = s.state.lock() { st.active = false; }
            let _ = s.child.kill();
            let _ = s.child.wait();
        }
    }
}

impl Drop for Bt { fn drop(&mut self) { self.stop(); } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_checked() {
        assert!(is_address("94:E7:0B:B8:95:6A"));
        assert!(is_address("aa:bb:cc:dd:ee:ff"));
        assert!(!is_address("94:E7:0B:B8:95"));
        assert!(!is_address("94:E7:0B:B8:95:6G"));
        assert!(!is_address(""));
    }

    #[test]
    fn show_gives_adapter() {
        let s = "Controller 94:E7:0B:B8:95:6A (public)\n\tName: tacit\n\tAlias: My Phone\n\tPowered: yes\n\tDiscovering: no\n";
        let a = parse_show(s).unwrap();
        assert_eq!(a.address, "94:E7:0B:B8:95:6A");
        assert_eq!(a.name, "My Phone");
        assert!(a.powered);
        assert!(parse_show("").is_none());
        assert!(parse_show("Name: x\n").is_none());
        let off = parse_show("Controller 00:11:22:33:44:55 (public)\n\tName: pc\n\tPowered: no\n").unwrap();
        assert_eq!(off.name, "pc");
        assert!(!off.powered);
    }

    #[test]
    fn bonded_devices_are_parsed() {
        let s = "Device 34:09:C9:A8:AB:D8 soundcore R60i NC\nDevice C9:09:34:A4:31:7F C9-09-34-A4-31-7F\nDevice bad name\n";
        let v = parse_bonded(s);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].address, "34:09:C9:A8:AB:D8");
        assert_eq!(v[0].name, "soundcore R60i NC");
        assert!(v[0].bonded);
        assert_eq!(v[1].name, "");
    }

    #[test]
    fn info_gives_name_class_and_bond() {
        let s = "Device 34:09:C9:A8:AB:D8 (public)\n\tName: soundcore R60i NC\n\tAlias: headphones\n\tClass: 0x00240404 (2360324)\n\tPaired: yes\n\tBonded: yes\n\tRSSI: -55\n";
        let d = parse_info(s).unwrap();
        assert_eq!(d.address, "34:09:C9:A8:AB:D8");
        assert_eq!(d.name, "soundcore R60i NC");
        assert_eq!(d.class, 0x00240404);
        assert!(d.bonded);
        assert_eq!(d.rssi, Some(-55));
        let unnamed = parse_info("Device 5C:83:7D:5C:48:5A (random)\n\tAlias: 5C-83-7D-5C-48-5A\n\tPaired: no\n\tBonded: no\n").unwrap();
        assert_eq!(unnamed.name, "");
        assert!(!unnamed.bonded);
    }

    #[test]
    fn scan_events_are_parsed() {
        let new = "\x1b[0;92m[NEW]\x1b[0m Device C9:09:34:A4:31:7F C9-09-34-A4-31-7F";
        assert_eq!(scan_event(new), Some(ScanEvent::Device { address: "C9:09:34:A4:31:7F".into(), name: Some(String::new()), class: None, rssi: None }));
        let named = "[NEW] Device C9:09:34:A4:31:7F My Speaker";
        assert_eq!(scan_event(named), Some(ScanEvent::Device { address: "C9:09:34:A4:31:7F".into(), name: Some("My Speaker".into()), class: None, rssi: None }));
        let rssi = "[CHG] Device C9:09:34:A4:31:7F RSSI: -61";
        assert_eq!(scan_event(rssi), Some(ScanEvent::Device { address: "C9:09:34:A4:31:7F".into(), name: None, class: None, rssi: Some(-61) }));
        let name = "[CHG] Device C9:09:34:A4:31:7F Name: Other";
        assert_eq!(scan_event(name), Some(ScanEvent::Device { address: "C9:09:34:A4:31:7F".into(), name: Some("Other".into()), class: None, rssi: None }));
        let class = "[CHG] Device C9:09:34:A4:31:7F Class: 0x00240404 (2360324)";
        assert_eq!(scan_event(class), Some(ScanEvent::Device { address: "C9:09:34:A4:31:7F".into(), name: None, class: Some(0x00240404), rssi: None }));
        assert_eq!(scan_event("[DEL] Device C9:09:34:A4:31:7F"), Some(ScanEvent::Gone { address: "C9:09:34:A4:31:7F".into() }));
        assert_eq!(scan_event("[CHG] Controller 94:E7:0B:B8:95:6A Discovering: yes"), None);
    }

    #[test]
    fn scan_state_keeps_latest() {
        let mut s = ScanState::default();
        apply(&mut s, scan_event("[NEW] Device C9:09:34:A4:31:7F Speaker").unwrap());
        apply(&mut s, scan_event("[CHG] Device C9:09:34:A4:31:7F RSSI: -61").unwrap());
        let p = std::mem::take(&mut s.pending);
        let mut latest: Vec<BtDevice> = Vec::new();
        for d in p { if let Some(i) = latest.iter().position(|x| x.address == d.address) { latest[i] = d; } else { latest.push(d); } }
        assert_eq!(latest.len(), 1);
        assert_eq!(latest[0].name, "Speaker");
        assert_eq!(latest[0].rssi, Some(-61));
    }
}
