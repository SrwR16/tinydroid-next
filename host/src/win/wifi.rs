//! Windows wireless link and scan state through `netsh wlan`. It only reports what Windows knows: no invented adapter.
use std::process::Command;
use tinydroid_core::vm::{WifiLink, WifiScan};

fn run(args: &[&str]) -> Option<String> {
    let o = Command::new("netsh").args(args).output().ok()?;
    if !o.status.success() { return None; }
    Some(String::from_utf8_lossy(&o.stdout).into_owned())
}

fn mac(raw: &str) -> Option<[u8; 6]> {
    let s: String = raw.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if s.len() != 12 { return None; }
    let mut b = [0u8; 6];
    for i in 0..6 { b[i] = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?; }
    Some(b)
}

fn channel_freq(ch: u32) -> u32 {
    if (1..=13).contains(&ch) { 2407 + 5 * ch } else if ch == 14 { 2484 } else { 5000 + 5 * ch }
}

fn percent_to_rssi(v: &str) -> Option<i32> {
    let p: f32 = v.trim().trim_end_matches('%').trim().parse().ok()?;
    Some((-100.0 + p.clamp(0.0, 100.0) * 0.5).round() as i32)
}

fn fields(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        out.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
    }
    out
}

fn get(f: &[(String, String)], key: &str) -> Option<String> {
    f.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
}

pub fn link() -> Option<WifiLink> {
    let out = run(&["wlan", "show", "interfaces"])?;
    let f = fields(&out);
    let name = get(&f, "name")?;
    let state = get(&f, "state").unwrap_or_default();
    let up = state.eq_ignore_ascii_case("connected") || state.eq_ignore_ascii_case("disconnected");
    let mut w = WifiLink { interface: name, up: state.eq_ignore_ascii_case("connected"), ..Default::default() };
    if let Some(v) = get(&f, "ssid") { if !v.is_empty() { w.ssid = v.into_bytes(); } }
    if let Some(v) = get(&f, "bssid").and_then(|v| mac(&v)) { w.bssid = Some(v); }
    if let Some(v) = get(&f, "signal").and_then(|v| percent_to_rssi(&v)) { w.rssi = Some(v); }
    if let Some(v) = get(&f, "channel").and_then(|v| v.parse::<u32>().ok()) { if v > 0 { w.frequency = Some(channel_freq(v)); } }
    if let Some(v) = get(&f, "receive rate (mbps)").or_else(|| get(&f, "transmit rate (mbps)")) {
        if let Ok(n) = v.parse::<f32>() { if n > 0.0 { w.link_speed = Some(n.round() as u32); } }
    }
    let _ = up;
    Some(w)
}

pub fn scan_trigger() -> bool {
    // Reading the scan list asks Windows for the current BSS list. Windows owns the radio scan schedule.
    run(&["wlan", "show", "networks", "mode=bssid"]).is_some()
}

pub fn scan() -> Option<Vec<WifiScan>> {
    let out = run(&["wlan", "show", "networks", "mode=bssid"])?;
    let mut list: Vec<WifiScan> = Vec::new();
    let (mut ssid, mut auth, mut enc): (Vec<u8>, String, String) = (Vec::new(), String::new(), String::new());
    let mut cur_bssid: Option<[u8; 6]> = None;
    let mut cur_rssi: i32 = -100;
    let mut cur_freq: u32 = 0;
    let flush = |list: &mut Vec<WifiScan>, bssid: &mut Option<[u8; 6]>, rssi: &mut i32, freq: &mut u32, ssid: &[u8], auth: &str, enc: &str| {
        if let Some(b) = bssid.take() {
            if !ssid.is_empty() {
                let cap = if auth.is_empty() && enc.is_empty() { String::new() } else { format!("[{}-{}]", auth.replace(' ', "-"), enc.replace(' ', "-")) };
                list.push(WifiScan { ssid: ssid.to_vec(), bssid: b, frequency: *freq, rssi: *rssi, capabilities: cap });
            }
        }
        *rssi = -100; *freq = 0;
    };
    for raw in out.lines() {
        let Some((k, v)) = raw.split_once(':') else { continue };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        if key.starts_with("ssid ") {
            flush(&mut list, &mut cur_bssid, &mut cur_rssi, &mut cur_freq, &ssid, &auth, &enc);
            ssid = val.as_bytes().to_vec(); auth.clear(); enc.clear();
        } else if key.starts_with("authentication") { auth = val.to_string(); }
        else if key.starts_with("encryption") { enc = val.to_string(); }
        else if key.starts_with("bssid ") {
            flush(&mut list, &mut cur_bssid, &mut cur_rssi, &mut cur_freq, &ssid, &auth, &enc);
            cur_bssid = mac(val);
        } else if key.starts_with("signal") {
            if let Some(r) = percent_to_rssi(val) { cur_rssi = r; }
        } else if key.starts_with("channel") {
            if let Ok(ch) = val.parse::<u32>() { if ch > 0 { cur_freq = channel_freq(ch); } }
        }
    }
    flush(&mut list, &mut cur_bssid, &mut cur_rssi, &mut cur_freq, &ssid, &auth, &enc);
    if list.is_empty() && !out.contains("SSID") { None } else { Some(list) }
}
