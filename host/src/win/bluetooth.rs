//! Windows Bluetooth through the PnP state of the computer. No radio is invented when Windows reports none.
use std::process::Command;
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

#[derive(Default)]
pub struct Bt {
    cache: Option<(Instant, Option<BtAdapter>)>,
    bonded: Option<(Instant, Vec<BtDevice>)>,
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
    pub fn discover(&mut self, _on: bool) -> bool { false }
    pub fn discovering(&mut self) -> bool { false }
    pub fn found(&mut self) -> Vec<BtDevice> { Vec::new() }
    pub fn device(&mut self, address: &str) -> Option<BtDevice> {
        self.bonded().into_iter().find(|d| d.address.eq_ignore_ascii_case(address))
    }
}
