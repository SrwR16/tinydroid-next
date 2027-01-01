//! The wireless interface of this computer through Linux wireless extensions. It only reads what the kernel and the driver report: no invented link or scan.
use tinydroid_core::vm::{WifiLink, WifiScan};

#[cfg(target_os = "linux")]
mod linux {
    use super::*;

    const SIOCGIWFREQ: libc::c_ulong = 0x8B05;
    const SIOCGIWSTATS: libc::c_ulong = 0x8B0F;
    const SIOCGIWAP: libc::c_ulong = 0x8B15;
    const SIOCSIWSCAN: libc::c_ulong = 0x8B18;
    const SIOCGIWSCAN: libc::c_ulong = 0x8B19;
    const SIOCGIWESSID: libc::c_ulong = 0x8B1B;
    const SIOCGIWRATE: libc::c_ulong = 0x8B21;
    const IWEVQUAL: u16 = 0x8C01;
    const IW_QUAL_DBM: u8 = 0x08;
    const IW_QUAL_LEVEL_INVALID: u8 = 0x20;
    const IW_ESSID_MAX_SIZE: usize = 32;
    const IFF_UP: u32 = 1;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct IwPoint { ptr: *mut u8, len: u16, flags: u16 }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct IwFreq { m: i32, e: i16, i: u8, flags: u8 }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct IwParam { value: i32, fixed: u8, disabled: u8, flags: u16 }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct SockAddr { family: u16, data: [u8; 14] }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct IwQuality { qual: u8, level: u8, noise: u8, updated: u8 }
    #[repr(C)]
    #[derive(Clone, Copy)]
    union IwU { point: IwPoint, freq: IwFreq, param: IwParam, ap: SockAddr, qual: IwQuality, raw: [u8; 16] }
    #[repr(C)]
    struct Iwreq { name: [u8; 16], u: IwU }
    const _: () = assert!(std::mem::size_of::<Iwreq>() == 32);
    const _: () = assert!(std::mem::size_of::<IwU>() == 16);

    struct Fd(i32);
    impl Drop for Fd { fn drop(&mut self) { unsafe { libc::close(self.0); } } }
    fn socket() -> Option<Fd> {
        let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
        if fd < 0 { None } else { Some(Fd(fd)) }
    }
    fn req(name: &str) -> Iwreq {
        let mut r: Iwreq = unsafe { std::mem::zeroed() };
        let b = name.as_bytes();
        let n = b.len().min(15);
        r.name[..n].copy_from_slice(&b[..n]);
        r
    }
    fn ioctl(fd: &Fd, cmd: libc::c_ulong, r: &mut Iwreq) -> bool { unsafe { libc::ioctl(fd.0, cmd as _, r as *mut Iwreq) == 0 } }
    fn interfaces() -> Vec<String> {
        let mut v = Vec::new();
        if let Ok(rd) = std::fs::read_dir("/sys/class/net") {
            for e in rd.flatten() {
                let p = e.path();
                if p.join("wireless").exists() || p.join("phy80211").exists() { v.push(e.file_name().to_string_lossy().into_owned()); }
            }
        }
        v.sort();
        v
    }
    fn is_up(name: &str) -> bool {
        std::fs::read_to_string(format!("/sys/class/net/{name}/flags")).ok().and_then(|s| u32::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok()).is_some_and(|f| f & IFF_UP != 0)
    }
    fn pick() -> Option<String> {
        let v = interfaces();
        v.iter().find(|n| is_up(n)).or_else(|| v.first()).cloned()
    }
    fn mac(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(":") }
    fn freq_mhz(m: i32, e: i16) -> Option<u32> {
        if e == 0 {
            let ch = m;
            if (1..=13).contains(&ch) { Some((2407 + 5 * ch) as u32) }
            else if ch == 14 { Some(2484) }
            else if ch >= 32 { Some((5000 + 5 * ch) as u32) }
            else { None }
        } else if m > 0 {
            let v = m as f64 * 10f64.powi(e as i32 - 6);
            if v > 0. { Some(v.round() as u32) } else { None }
        } else { None }
    }
    fn level(q: IwQuality) -> Option<i32> {
        if q.updated & IW_QUAL_LEVEL_INVALID != 0 { None }
        else if q.updated & IW_QUAL_DBM != 0 { Some(q.level as i8 as i32) }
        else { Some(q.level as i32) }
    }
    fn proc_level(name: &str) -> Option<i32> {
        let s = std::fs::read_to_string("/proc/net/wireless").ok()?;
        for l in s.lines() {
            let l = l.trim_start();
            if let Some(rest) = l.strip_prefix(name).and_then(|r| r.strip_prefix(':')) {
                let w: Vec<&str> = rest.split_whitespace().collect();
                if w.len() > 3 { return w[3].trim_end_matches('.').parse::<f32>().ok().map(|v| v.round() as i32); }
            }
        }
        None
    }
    fn ssid(r: &Iwreq, buf: &[u8]) -> Vec<u8> {
        let n = unsafe { r.u.point.len } as usize;
        if n == 0 { return Vec::new(); }
        buf[..n.min(buf.len())].to_vec()
    }
    fn bssid(r: &Iwreq) -> Option<[u8; 6]> {
        let d = unsafe { r.u.ap.data };
        let b = [d[0], d[1], d[2], d[3], d[4], d[5]];
        if b == [0; 6] { None } else { Some(b) }
    }
    pub fn link() -> Option<WifiLink> {
        let name = pick()?;
        let up = is_up(&name);
        let mut w = WifiLink { interface: name.clone(), up, ..Default::default() };
        let Some(fd) = socket() else { return Some(w) };
        let mut buf = [0u8; IW_ESSID_MAX_SIZE];
        let mut r = req(&name);
        r.u = IwU { point: IwPoint { ptr: buf.as_mut_ptr(), len: IW_ESSID_MAX_SIZE as u16, flags: 0 } };
        if ioctl(&fd, SIOCGIWESSID, &mut r) { w.ssid = ssid(&r, &buf); }
        let mut r = req(&name);
        if ioctl(&fd, SIOCGIWAP, &mut r) { w.bssid = bssid(&r); }
        let mut r = req(&name);
        if ioctl(&fd, SIOCGIWFREQ, &mut r) { let f = unsafe { r.u.freq }; w.frequency = freq_mhz(f.m, f.e); }
        let mut r = req(&name);
        if ioctl(&fd, SIOCGIWRATE, &mut r) {
            let p = unsafe { r.u.param };
            if p.value > 0 { w.link_speed = Some(((p.value as u64) / 100_000).max(1) as u32); }
        }
        let mut st = [0u8; 32];
        let mut r = req(&name);
        r.u = IwU { point: IwPoint { ptr: st.as_mut_ptr(), len: st.len() as u16, flags: 0 } };
        if ioctl(&fd, SIOCGIWSTATS, &mut r) {
            let q = IwQuality { qual: st[2], level: st[3], noise: st[4], updated: st[5] };
            w.rssi = level(q);
        }
        if w.rssi.is_none() { w.rssi = proc_level(&name); }
        Some(w)
    }
    pub fn scan_trigger() -> bool {
        let Some(name) = pick().filter(|n| is_up(n)) else { return false };
        if let Some(fd) = socket() {
            let mut r = req(&name);
            if ioctl(&fd, SIOCSIWSCAN, &mut r) { return true; }
        }
        // An unprivileged process cannot ask the driver itself; the network manager of the desktop can.
        std::process::Command::new("nmcli").args(["device", "wifi", "rescan"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success())
    }
    fn parse_scan(buf: &[u8], total: usize) -> Vec<WifiScan> {
        let end = total.min(buf.len());
        let mut out = Vec::new();
        let mut cur: Option<WifiScan> = None;
        let mut off = 0usize;
        let flush = |cur: &mut Option<WifiScan>, out: &mut Vec<WifiScan>| {
            if let Some(w) = cur.take() {
                if w.bssid != [0; 6] { out.push(w); }
            }
        };
        while off + 8 <= end {
            let len = u16::from_ne_bytes([buf[off], buf[off + 1]]) as usize;
            let cmd = u16::from_ne_bytes([buf[off + 2], buf[off + 3]]);
            if len < 8 || off + len > end { break; }
            let p = &buf[off..off + len];
            match cmd {
                cmd if cmd == SIOCGIWAP as u16 => {
                    flush(&mut cur, &mut out);
                    if p.len() >= 16 {
                        let d = &p[10..16];
                        cur = Some(WifiScan { bssid: [d[0], d[1], d[2], d[3], d[4], d[5]], frequency: 0, rssi: -127, ssid: Vec::new(), capabilities: String::new() });
                    }
                }
                cmd if cmd == SIOCGIWFREQ as u16 => {
                    if let Some(w) = cur.as_mut() {
                        if p.len() >= 14 {
                            let m = i32::from_ne_bytes([p[8], p[9], p[10], p[11]]);
                            let e = i16::from_ne_bytes([p[12], p[13]]);
                            if let Some(f) = freq_mhz(m, e) { if f > 0 { w.frequency = f; } }
                        }
                    }
                }
                cmd if cmd == SIOCGIWESSID as u16 => {
                    if let Some(w) = cur.as_mut() {
                        if p.len() >= 16 {
                            let n = u16::from_ne_bytes([p[8], p[9]]) as usize;
                            let start = 16;
                            if n > 0 && start + n <= p.len() { w.ssid = p[start..start + n].to_vec(); }
                        }
                    }
                }
                IWEVQUAL => {
                    if let Some(w) = cur.as_mut() {
                        if p.len() >= 12 {
                            let q = IwQuality { qual: p[8], level: p[9], noise: p[10], updated: p[11] };
                            if let Some(r) = level(q) { w.rssi = r; }
                        }
                    }
                }
                _ => {}
            }
            off += len;
        }
        flush(&mut cur, &mut out);
        out
    }
    pub fn scan() -> Option<Vec<WifiScan>> {
        let name = pick()?;
        let fd = socket()?;
        let mut buf = vec![0u8; 65535];
        let mut r = req(&name);
        r.u = IwU { point: IwPoint { ptr: buf.as_mut_ptr(), len: buf.len() as u16, flags: 0 } };
        if !ioctl(&fd, SIOCGIWSCAN, &mut r) { return None; }
        let total = unsafe { r.u.point.len } as usize;
        Some(parse_scan(&buf, total))
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        fn event(cmd: u16, payload: &[u8]) -> Vec<u8> {
            let mut v = vec![0u8; 8];
            v[2..4].copy_from_slice(&cmd.to_ne_bytes());
            v.extend_from_slice(payload);
            let len = v.len() as u16;
            v[0..2].copy_from_slice(&len.to_ne_bytes());
            v
        }
        #[test]
        fn frequencies() {
            assert_eq!((freq_mhz(2, 0), freq_mhz(2417, 6), freq_mhz(149, 0), freq_mhz(14, 0)), (Some(2417), Some(2417), Some(5745), Some(2484)));
        }
        #[test]
        fn scan_events() {
            let mut b = Vec::new();
            let mut ap = [0u8; 16]; ap[2..8].copy_from_slice(&[0xac, 0x15, 0xa2, 0xba, 0x31, 0xeb]);
            b.extend(event(SIOCGIWAP as u16, &ap));
            let mut f = [0u8; 8]; f[..4].copy_from_slice(&2417i32.to_ne_bytes()); f[4..6].copy_from_slice(&6i16.to_ne_bytes());
            b.extend(event(SIOCGIWFREQ as u16, &f));
            let mut e = [0u8; 8 + 15]; e[..2].copy_from_slice(&15u16.to_ne_bytes()); e[8..].copy_from_slice(b"Sherlock Holmes");
            b.extend(event(SIOCGIWESSID as u16, &e));
            let q = [41u8, (-66i8) as u8, 0, IW_QUAL_DBM | 0x01];
            b.extend(event(IWEVQUAL, &q));
            let got = parse_scan(&b, b.len());
            assert_eq!(got.len(), 1);
            assert_eq!(got[0].bssid, [0xac, 0x15, 0xa2, 0xba, 0x31, 0xeb]);
            assert_eq!((got[0].frequency, got[0].rssi, got[0].ssid.as_slice()), (2417, -66, b"Sherlock Holmes".as_slice()));
            assert_eq!(mac(&[0xac, 0x15, 0x02]), "ac:15:02");
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod linux {
    use super::*;
    pub fn link() -> Option<WifiLink> { None }
    pub fn scan_trigger() -> bool { false }
    pub fn scan() -> Option<Vec<WifiScan>> { None }
}

pub fn link() -> Option<WifiLink> { linux::link() }
pub fn scan_trigger() -> bool { linux::scan_trigger() }
pub fn scan() -> Option<Vec<WifiScan>> { linux::scan() }

