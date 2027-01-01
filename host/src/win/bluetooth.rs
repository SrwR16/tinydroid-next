//! Windows Bluetooth through the PnP state of the computer. No radio is invented when Windows reports none.
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tinydroid_core::vm::{BtAdapter, BtDevice};

fn ps(script: &str) -> Option<String> {
    let o = Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", script]).output().ok()?;
    if !o.status.success() { return None; }
    Some(String::from_utf8_lossy(&o.stdout).into_owned())
}

fn mac_from(raw: &str) -> Option<String> {
    let s: String = raw.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if s.len() != 12 { return None; }
    let u = s.to_ascii_uppercase();
    Some((0..6).map(|i| &u[i * 2..i * 2 + 2]).collect::<Vec<_>>().join(":"))
}

fn safe_name(s: &str) -> String { s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().to_string() }

fn query_adapter() -> Option<BtAdapter> {
    let out = ps("$d = Get-PnpDevice -Class Bluetooth -PresentOnly -ErrorAction SilentlyContinue | Select-Object -First 1; if ($d) { $m = (Get-NetAdapter -IncludeHidden -ErrorAction SilentlyContinue | Where-Object { $_.InterfaceDescription -match 'Bluetooth' } | Select-Object -First 1 -ExpandProperty MacAddress); Write-Output ('NAME|' + $d.FriendlyName); Write-Output ('STATUS|' + $d.Status); Write-Output ('MAC|' + $m) }")?;
    let (mut name, mut status, mut mac) = (String::new(), String::new(), String::new());
    for line in out.lines() {
        if let Some(v) = line.strip_prefix("NAME|") { name = safe_name(v); }
        else if let Some(v) = line.strip_prefix("STATUS|") { status = v.trim().to_string(); }
        else if let Some(v) = line.strip_prefix("MAC|") { mac = mac_from(v).unwrap_or_default(); }
    }
    if name.is_empty() && mac.is_empty() { return None; }
    if mac.is_empty() { mac = "00:00:00:00:00:00".into(); }
    Some(BtAdapter { address: mac, name, powered: status.eq_ignore_ascii_case("OK") || status.eq_ignore_ascii_case("Started") })
}

fn query_bonded() -> Vec<BtDevice> {
    let script = "Get-PnpDevice -Class Bluetooth -ErrorAction SilentlyContinue | ForEach-Object { if ($_.InstanceId -match '([0-9A-Fa-f]{12})') { Write-Output ($matches[1] + '|' + $_.FriendlyName) } }";
    let Some(out) = ps(script) else { return Vec::new() };
    let mut v: Vec<BtDevice> = Vec::new();
    for line in out.lines() {
        let Some((raw, name)) = line.split_once('|') else { continue };
        let Some(address) = mac_from(raw) else { continue };
        if address == "00:00:00:00:00:00" || v.iter().any(|d| d.address == address) { continue; }
        v.push(BtDevice { address, name: safe_name(name), class: 0, kind: 0, bonded: true, rssi: None });
    }
    v
}

type H = usize;
#[repr(C)]
struct SearchParams {
    size: u32,
    authenticated: i32,
    remembered: i32,
    unknown: i32,
    connected: i32,
    inquiry: i32,
    timeout: u8,
    _pad: [u8; 7],
    radio: H,
}
#[repr(C)]
struct DeviceInfo {
    size: u32,
    _pad: u32,
    address: u64,
    class: u32,
    connected: i32,
    remembered: i32,
    authenticated: i32,
    times: [u8; 32],
    name: [u16; 248],
}
const DEVICE_INFO_SIZE: u32 = std::mem::size_of::<DeviceInfo>() as u32;
fn bt_api() -> Option<(unsafe extern "system" fn(*mut SearchParams, *mut DeviceInfo) -> H, unsafe extern "system" fn(H, *mut DeviceInfo) -> i32, unsafe extern "system" fn(H) -> i32)> {
    let lib = ["bthprops.cpl", "irprops.cpl"].iter().find_map(|l| {
        let open = super::far(l, c"BluetoothFindFirstDevice");
        let next = super::far(l, c"BluetoothFindNextDevice");
        let close = super::far(l, c"BluetoothFindDeviceClose");
        if open != 0 && next != 0 && close != 0 { Some((open, next, close)) } else { None }
    })?;
    Some(unsafe { (std::mem::transmute(lib.0), std::mem::transmute(lib.1), std::mem::transmute(lib.2)) })
}
fn mac_address(addr: u64) -> String {
    let b = addr.to_le_bytes();
    format!("{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}", b[5], b[4], b[3], b[2], b[1], b[0])
}
fn inquiry() -> Vec<BtDevice> {
    let Some((first, next, close)) = bt_api() else { return Vec::new() };
    let mut params = SearchParams { size: std::mem::size_of::<SearchParams>() as u32, authenticated: 0, remembered: 0, unknown: 1, connected: 0, inquiry: 1, timeout: 2, _pad: [0; 7], radio: 0 };
    let mut info = DeviceInfo { size: DEVICE_INFO_SIZE, _pad: 0, address: 0, class: 0, connected: 0, remembered: 0, authenticated: 0, times: [0; 32], name: [0; 248] };
    let h = unsafe { first(&mut params, &mut info) };
    if h == 0 || h == usize::MAX { return Vec::new(); }
    let mut out = Vec::new();
    loop {
        let address = mac_address(info.address);
        if address != "00:00:00:00:00:00" {
            let end = info.name.iter().position(|c| *c == 0).unwrap_or(info.name.len());
            let name = safe_name(&String::from_utf16_lossy(&info.name[..end]));
            out.push(BtDevice { address, name, class: info.class as i32, kind: 0, bonded: info.remembered != 0 || info.authenticated != 0, rssi: None });
        }
        if unsafe { next(h, &mut info) } == 0 { break; }
    }
    unsafe { close(h); }
    out
}
#[derive(Default)]
struct ScanState { active: bool, cancel: bool, pending: Vec<BtDevice> }

#[derive(Default)]
pub struct Bt {
    cache: Option<(Instant, Option<BtAdapter>)>,
    bonded: Option<(Instant, Vec<BtDevice>)>,
    scan: Option<Arc<Mutex<ScanState>>>,
}

impl Bt {
    pub fn adapter(&mut self) -> Option<BtAdapter> {
        if let Some((at, a)) = &self.cache { if at.elapsed() < Duration::from_secs(1) { return a.clone(); } }
        let a = query_adapter();
        self.cache = Some((Instant::now(), a.clone()));
        a
    }
    pub fn power(&mut self, _on: bool) -> bool { false }
    pub fn name(&mut self, _name: &str) -> bool { false }
    pub fn bonded(&mut self) -> Vec<BtDevice> {
        if let Some((at, v)) = &self.bonded { if at.elapsed() < Duration::from_secs(2) { return v.clone(); } }
        let v = if self.adapter().is_some() { query_bonded() } else { Vec::new() };
        self.bonded = Some((Instant::now(), v.clone()));
        v
    }
    pub fn discover(&mut self, on: bool) -> bool {
        if !on {
            if let Some(s) = &self.scan { if let Ok(mut x) = s.lock() { x.active = false; x.cancel = true; } }
            return true;
        }
        let Some(a) = self.adapter() else { return false };
        if !a.powered { return false; }
        if self.scan.as_ref().and_then(|s| s.lock().ok().map(|x| x.active)).unwrap_or(false) { return true; }
        let state = Arc::new(Mutex::new(ScanState { active: true, cancel: false, pending: Vec::new() }));
        let st = state.clone();
        std::thread::spawn(move || {
            let found = inquiry();
            if let Ok(mut x) = st.lock() {
                if !x.cancel { x.pending.extend(found); }
                x.active = false;
            }
        });
        self.scan = Some(state);
        true
    }
    pub fn discovering(&mut self) -> bool {
        self.scan.as_ref().and_then(|s| s.lock().ok().map(|x| x.active)).unwrap_or(false)
    }
    pub fn found(&mut self) -> Vec<BtDevice> {
        match &self.scan { Some(s) => match s.lock() { Ok(mut x) => std::mem::take(&mut x.pending), Err(_) => Vec::new() }, None => Vec::new() }
    }
    pub fn device(&mut self, address: &str) -> Option<BtDevice> {
        self.bonded().into_iter().find(|d| d.address.eq_ignore_ascii_case(address))
    }
}
